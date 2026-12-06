use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use alphes_ipc::{
    decode_json_line, encode_json_line, IpcRequest, IpcResponse, MAX_IPC_LINE_BYTES, PIPE_NAME,
};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const ERROR_PIPE_BUSY: i32 = 231;
const ERROR_FILE_NOT_FOUND: i32 = 2;

#[derive(Debug)]
pub enum PipeError {
    NotFound(String),
    Io(String),
    Protocol(String),
}

impl std::fmt::Display for PipeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFound(msg) | Self::Io(msg) | Self::Protocol(msg) => f.write_str(msg),
        }
    }
}

/// Sends a single newline-delimited JSON IPC request to `alphes-tray.exe` over
/// `\\.\pipe\AlphesBoots.Control.v1` and reads back one `IpcResponse` frame.
pub fn send_request(request: &IpcRequest) -> Result<IpcResponse, PipeError> {
    let payload = encode_json_line(request)
        .map_err(|e| PipeError::Protocol(format!("Failed to serialize IPC request: {e}")))?;

    let file = open_pipe_with_busy_retry()?;

    (&file)
        .write_all(payload.as_bytes())
        .and_then(|()| (&file).flush())
        .map_err(|e| PipeError::Io(format!("Named Pipe write failed: {e}")))?;

    let mut reader = BufReader::new(&file).take((MAX_IPC_LINE_BYTES + 1) as u64);
    let mut line = String::new();
    let bytes_read = reader
        .read_line(&mut line)
        .map_err(|e| PipeError::Io(format!("Named Pipe read failed: {e}")))?;

    if bytes_read == 0 {
        return Err(PipeError::Io(
            "Named Pipe closed before tray engine returned a response".to_string(),
        ));
    }

    if bytes_read > MAX_IPC_LINE_BYTES {
        return Err(PipeError::Protocol(format!(
            "Named Pipe response exceeded maximum frame size of {MAX_IPC_LINE_BYTES} bytes"
        )));
    }

    decode_json_line::<IpcResponse>(&line)
        .map_err(|e| PipeError::Protocol(format!("Invalid JSON response from tray engine: {e}")))
}

fn open_pipe_with_busy_retry() -> Result<std::fs::File, PipeError> {
    const MAX_BUSY_RETRIES: u32 = 16;

    for attempt in 0..MAX_BUSY_RETRIES {
        match OpenOptions::new().read(true).write(true).open(PIPE_NAME) {
            Ok(file) => return Ok(file),
            Err(err) => {
                let raw = err.raw_os_error();
                if raw == Some(ERROR_PIPE_BUSY) && attempt + 1 < MAX_BUSY_RETRIES {
                    thread::sleep(Duration::from_millis(50));
                    continue;
                }
                if err.kind() == ErrorKind::NotFound || raw == Some(ERROR_FILE_NOT_FOUND) {
                    return Err(PipeError::NotFound(format!(
                        "Tray Named Pipe not found ({PIPE_NAME}): {err}"
                    )));
                }
                return Err(PipeError::Io(format!(
                    "Failed to open Named Pipe ({PIPE_NAME}): {err}"
                )));
            }
        }
    }

    Err(PipeError::Io(format!(
        "Named Pipe ({PIPE_NAME}) stayed busy after retries"
    )))
}

/// Sends an IPC request, automatically attempting to launch sibling `alphes-tray.exe --background`
/// if the Named Pipe is not yet active.
pub fn ensure_tray_and_send(request: &IpcRequest) -> Result<IpcResponse, String> {
    match send_request(request) {
        Ok(resp) => Ok(resp),
        Err(PipeError::NotFound(initial_err)) => {
            let Some(tray_exe) = locate_tray_executable() else {
                return Err(format!(
                    "{initial_err}. Could not find sibling alphes-tray.exe to auto-launch."
                ));
            };

            spawn_tray_background(&tray_exe).map_err(|spawn_err| {
                format!(
                    "Failed to auto-launch {}: {spawn_err}",
                    tray_exe.display()
                )
            })?;

            // Wait briefly for alphes-tray.exe to initialize its FILE_FLAG_FIRST_PIPE_INSTANCE pipe.
            const STARTUP_ATTEMPTS: u32 = 16;
            let mut last_err = initial_err;
            for _ in 0..STARTUP_ATTEMPTS {
                thread::sleep(Duration::from_millis(150));
                match send_request(request) {
                    Ok(resp) => return Ok(resp),
                    Err(err) => {
                        last_err = err.to_string();
                    }
                }
            }

            Err(format!(
                "Launched {} --background, but Named Pipe did not become ready in time ({last_err})",
                tray_exe.display()
            ))
        }
        Err(err) => Err(err.to_string()),
    }
}

/// Resolves sibling `alphes-tray.exe` next to `alphes-ui.exe`, with dev-workspace
/// fallbacks when launched from Cargo's `target/{debug,release}` directories.
pub fn locate_tray_executable() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Ok(current_exe) = std::env::current_exe() {
        if let Some(exe_dir) = current_exe.parent() {
            // 1. Portable distribution folder: alphes-tray.exe directly beside alphes-ui.exe
            candidates.push(exe_dir.join("alphes-tray.exe"));

            // 2. Development workspace layout: walk ancestors checking target/{profile}/alphes-tray.exe
            let preferred_profile = exe_dir
                .file_name()
                .and_then(|s| s.to_str())
                .filter(|&p| p == "debug" || p == "release")
                .unwrap_or("release");
            let alt_profile = if preferred_profile == "debug" {
                "release"
            } else {
                "debug"
            };

            for ancestor in exe_dir.ancestors().skip(1).take(6) {
                candidates.push(
                    ancestor
                        .join("target")
                        .join(preferred_profile)
                        .join("alphes-tray.exe"),
                );
                candidates.push(
                    ancestor
                        .join("target")
                        .join(alt_profile)
                        .join("alphes-tray.exe"),
                );
            }
        }
    }

    // 3. Compile-time workspace fallback (useful during `cargo tauri dev` / local tests)
    let manifest_workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    candidates.push(
        manifest_workspace
            .join("target")
            .join("release")
            .join("alphes-tray.exe"),
    );
    candidates.push(
        manifest_workspace
            .join("target")
            .join("debug")
            .join("alphes-tray.exe"),
    );

    candidates.into_iter().find(|path| path.is_file())
}

fn spawn_tray_background(tray_exe: &Path) -> Result<(), String> {
    let mut cmd = Command::new(tray_exe);
    cmd.arg("--background")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    if let Some(parent) = tray_exe.parent() {
        cmd.current_dir(parent);
    }

    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    cmd.spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pipe_error_display_preserves_message() {
        let not_found = PipeError::NotFound("pipe missing".to_string());
        assert_eq!(not_found.to_string(), "pipe missing");
        let io_err = PipeError::Io("broken pipe".to_string());
        assert_eq!(io_err.to_string(), "broken pipe");
        let proto = PipeError::Protocol("bad json".to_string());
        assert_eq!(proto.to_string(), "bad json");
    }

    #[test]
    fn locate_tray_executable_does_not_panic() {
        let _ = locate_tray_executable();
    }
}
