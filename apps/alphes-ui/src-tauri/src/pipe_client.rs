use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::path::PathBuf;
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

/// Sends a single newline-delimited JSON IPC request to the `AlphesBoots.exe --tray`
/// daemon over `\\.\pipe\AlphesBoots.Control.v1` and reads back one `IpcResponse` frame.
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

/// Sends an IPC request, automatically launching `std::env::current_exe() --tray`
/// if the background tray daemon is not yet listening on the Named Pipe.
pub fn ensure_tray_and_send(request: &IpcRequest) -> Result<IpcResponse, String> {
    match send_request(request) {
        Ok(resp) => Ok(resp),
        Err(PipeError::NotFound(initial_err)) => {
            if !alphes_tray::is_tray_already_running() {
                spawn_self_tray()?;
            }

            // Wait briefly for the `--tray` daemon to initialize its FILE_FLAG_FIRST_PIPE_INSTANCE pipe.
            const STARTUP_ATTEMPTS: u32 = 20;
            let mut last_err = initial_err;
            for _ in 0..STARTUP_ATTEMPTS {
                thread::sleep(Duration::from_millis(125));
                match send_request(request) {
                    Ok(resp) => return Ok(resp),
                    Err(err) => {
                        last_err = err.to_string();
                    }
                }
            }

            Err(format!(
                "Started AlphesBoots.exe --tray, but Named Pipe did not become ready in time ({last_err})"
            ))
        }
        Err(err) => Err(err.to_string()),
    }
}

/// Resolves the current executable path for self-spawning `--tray` mode in our
/// single-file multi-mode `AlphesBoots.exe` architecture.
pub fn resolve_self_exe() -> Result<PathBuf, String> {
    std::env::current_exe()
        .map_err(|e| format!("Failed to resolve current AlphesBoots executable path: {e}"))
}

/// Spawns `std::env::current_exe()` with `["--tray"]` detached with `CREATE_NO_WINDOW`.
pub fn spawn_self_tray() -> Result<(), String> {
    let self_exe = resolve_self_exe()?;
    let mut cmd = Command::new(&self_exe);
    cmd.arg("--tray")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    if let Some(parent) = self_exe.parent() {
        cmd.current_dir(parent);
    }

    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("Failed to launch {} --tray: {e}", self_exe.display()))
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
    fn resolve_self_exe_points_to_existing_binary() {
        let exe = resolve_self_exe().expect("current_exe should resolve");
        assert!(exe.is_file());
    }
}
