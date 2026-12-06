use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use alphes_ipc::{
    decode_json_line, encode_json_line, IpcRequest, IpcResponse,
    MAX_IPC_LINE_BYTES, PIPE_NAME,
};
use windows::core::{Error, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, LocalFree, ERROR_BROKEN_PIPE, ERROR_IO_PENDING, ERROR_NO_DATA,
    ERROR_PIPE_CONNECTED, ERROR_PIPE_NOT_CONNECTED, HANDLE, HLOCAL,
    INVALID_HANDLE_VALUE, WAIT_EVENT, WAIT_OBJECT_0,
};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
    SDDL_REVISION_1,
};
use windows::Win32::Security::{
    GetTokenInformation, TokenUser, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES,
    TOKEN_QUERY, TOKEN_USER,
};
use windows::Win32::Storage::FileSystem::{
    FlushFileBuffers, ReadFile, WriteFile, FILE_FLAG_FIRST_PIPE_INSTANCE,
    FILE_FLAG_OVERLAPPED, PIPE_ACCESS_DUPLEX,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe,
    GetNamedPipeClientProcessId, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::{
    CreateEventW, GetCurrentProcess, OpenProcessToken, ResetEvent, SetEvent,
    WaitForMultipleObjects, INFINITE,
};

use crate::state::AppState;

const PIPE_BUFFER_BYTES: u32 = 65_536;
const MAX_PIPE_INSTANCES: u32 = 4;

/// Send/Sync wrapper for Win32 kernel object handles (`HANDLE`) owned by the pipe server.
#[derive(Clone, Copy)]
struct SendHandle(HANDLE);

impl SendHandle {
    #[inline]
    fn get(self) -> HANDLE {
        self.0
    }
}

unsafe impl Send for SendHandle {}
unsafe impl Sync for SendHandle {}

/// RAII security descriptor allocated by `ConvertStringSecurityDescriptorToSecurityDescriptorW`.
struct SecurityDescriptorGuard {
    psd: PSECURITY_DESCRIPTOR,
}

impl SecurityDescriptorGuard {
    fn from_sddl(sddl: &str) -> Result<Self, Error> {
        let wide: Vec<u16> = sddl.encode_utf16().chain(std::iter::once(0)).collect();
        let mut psd = PSECURITY_DESCRIPTOR::default();
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                PCWSTR(wide.as_ptr()),
                SDDL_REVISION_1,
                &mut psd,
                None,
            )?;
        }
        Ok(Self { psd })
    }

    fn as_security_attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.psd.0,
            bInheritHandle: false.into(),
        }
    }
}

impl Drop for SecurityDescriptorGuard {
    fn drop(&mut self) {
        if !self.psd.0.is_null() {
            unsafe {
                let _ = LocalFree(HLOCAL(self.psd.0));
            }
        }
    }
}

/// Hardened multi-instance Windows Named Pipe server (`\\.\pipe\AlphesBoots.Control.v1`).
///
/// Security invariants:
/// - Initial instance created with `FILE_FLAG_FIRST_PIPE_INSTANCE` (blocks pipe squatting).
/// - All instances enforce `PIPE_REJECT_REMOTE_CLIENTS` (blocks SMB/network access).
/// - Explicit protected SDDL DACL allowing ONLY `SY` (SYSTEM), `BA` (Administrators),
///   and the current interactive user SID — never `WD` (Everyone).
/// - Closing ephemeral `alphes-ui.exe` (`ERROR_BROKEN_PIPE`) NEVER reverts Boost.
pub struct PipeServer {
    shutdown_flag: Arc<AtomicBool>,
    shutdown_event: SendHandle,
    workers: Vec<JoinHandle<()>>,
}

impl PipeServer {
    /// Starts the Named Pipe server pool, synchronously creating the initial
    /// `FILE_FLAG_FIRST_PIPE_INSTANCE` pipe before returning so sibling `alphes-ui.exe`
    /// can connect immediately without race conditions.
    pub fn start(state: Arc<AppState>) -> Result<Self, String> {
        let sddl = build_hardened_sddl()
            .map_err(|e| format!("Failed to build Named Pipe SDDL: {e}"))?;

        let shutdown_event_raw = unsafe { CreateEventW(None, true, false, None) }
            .map_err(|e| format!("Failed to create pipe shutdown event: {e}"))?;
        let shutdown_event = SendHandle(shutdown_event_raw);
        let shutdown_flag = Arc::new(AtomicBool::new(false));

        // Create instance #0 synchronously with FILE_FLAG_FIRST_PIPE_INSTANCE so
        // pipe-squatting is caught immediately and the pipe exists before returning.
        let first_pipe = create_pipe_instance(&sddl, true)
            .map_err(|e| format!("Failed to create initial Named Pipe instance: {e}"))?;

        let mut pipes = Vec::with_capacity(MAX_PIPE_INSTANCES as usize);
        pipes.push(SendHandle(first_pipe));

        // Create additional listener instances so concurrent UI calls (e.g. startup
        // GetStatus + RunAdvisor) never hit ERROR_PIPE_BUSY.
        for _ in 1..MAX_PIPE_INSTANCES {
            if let Ok(pipe) = create_pipe_instance(&sddl, false) {
                pipes.push(SendHandle(pipe));
            }
        }

        let mut workers = Vec::with_capacity(pipes.len());
        for (idx, pipe_handle) in pipes.into_iter().enumerate() {
            let worker_state = Arc::clone(&state);
            let worker_shutdown = Arc::clone(&shutdown_flag);
            let worker_event = shutdown_event;

            let handle = thread::Builder::new()
                .name(format!("alphes-pipe-{idx}"))
                .spawn(move || {
                    pipe_worker_loop(
                        pipe_handle.get(),
                        worker_event.get(),
                        worker_shutdown,
                        worker_state,
                    );
                })
                .map_err(|e| format!("Failed to spawn pipe worker {idx}: {e}"))?;

            workers.push(handle);
        }

        Ok(Self {
            shutdown_flag,
            shutdown_event,
            workers,
        })
    }

    /// Signals all pipe listener threads to cancel pending I/O and exit cleanly.
    pub fn stop(mut self) {
        self.shutdown_flag.store(true, Ordering::Release);
        unsafe {
            let _ = SetEvent(self.shutdown_event.0);
        }

        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }

        unsafe {
            if !self.shutdown_event.0.is_invalid() {
                let _ = CloseHandle(self.shutdown_event.0);
            }
        }
    }
}

/// Builds an explicit protected SDDL DACL allowing ONLY SYSTEM (`SY`),
/// Builtin Administrators (`BA`), and the current interactive user's SID.
/// Never includes `WD` (Everyone) or `AU` (Authenticated Users).
fn build_hardened_sddl() -> Result<String, Error> {
    let user_sid = current_process_user_sid()?;
    Ok(format!("D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;{user_sid})"))
}

fn current_process_user_sid() -> Result<String, Error> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)?;

        struct TokenGuard(HANDLE);
        impl Drop for TokenGuard {
            fn drop(&mut self) {
                if !self.0.is_invalid() {
                    unsafe {
                        let _ = CloseHandle(self.0);
                    }
                }
            }
        }
        let _token_guard = TokenGuard(token);

        let mut needed: u32 = 0;
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut needed);
        if needed == 0 {
            return Err(Error::from_win32());
        }

        let mut buffer = vec![0u8; needed as usize];
        GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr() as *mut c_void),
            needed,
            &mut needed,
        )?;

        let token_user = &*(buffer.as_ptr() as *const TOKEN_USER);
        let mut sid_pwstr = PWSTR::null();
        ConvertSidToStringSidW(token_user.User.Sid, &mut sid_pwstr)?;

        let sid_result = sid_pwstr
            .to_string()
            .map_err(|_| Error::from_win32());
        let _ = LocalFree(HLOCAL(sid_pwstr.0 as *mut c_void));

        sid_result
    }
}

fn create_pipe_instance(sddl: &str, is_first_instance: bool) -> Result<HANDLE, Error> {
    create_pipe_instance_named(PIPE_NAME, sddl, is_first_instance)
}

fn create_pipe_instance_named(
    pipe_name: &str,
    sddl: &str,
    is_first_instance: bool,
) -> Result<HANDLE, Error> {
    let sd_guard = SecurityDescriptorGuard::from_sddl(sddl)?;
    let sa = sd_guard.as_security_attributes();

    let wide_pipe_name: Vec<u16> = pipe_name
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let mut open_mode = PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED;
    if is_first_instance {
        open_mode |= FILE_FLAG_FIRST_PIPE_INSTANCE;
    }

    let pipe_mode =
        PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;

    let handle = unsafe {
        CreateNamedPipeW(
            PCWSTR(wide_pipe_name.as_ptr()),
            open_mode,
            pipe_mode,
            MAX_PIPE_INSTANCES,
            PIPE_BUFFER_BYTES,
            PIPE_BUFFER_BYTES,
            0,
            Some(&sa),
        )
    };

    if handle == INVALID_HANDLE_VALUE {
        return Err(Error::from_win32());
    }

    Ok(handle)
}

fn pipe_worker_loop(
    pipe: HANDLE,
    shutdown_event: HANDLE,
    shutdown_flag: Arc<AtomicBool>,
    state: Arc<AppState>,
) {
    let io_event = match unsafe { CreateEventW(None, true, false, None) } {
        Ok(ev) => ev,
        Err(_) => {
            unsafe {
                let _ = CloseHandle(pipe);
            }
            return;
        }
    };

    while !shutdown_flag.load(Ordering::Acquire) {
        match wait_for_client(pipe, io_event, shutdown_event) {
            ConnectOutcome::Connected => {
                if is_allowed_interactive_client(pipe) {
                    serve_client_connection(
                        pipe,
                        io_event,
                        shutdown_event,
                        &shutdown_flag,
                        &state,
                    );
                }

                // CRITICAL EPHEMERAL UI RULE:
                // Disconnecting or closing `alphes-ui.exe` (`ERROR_BROKEN_PIPE`)
                // MUST NEVER revert Boost! Cleanly disconnect this pipe instance
                // and loop back to accept the next dashboard connection.
                unsafe {
                    let _ = FlushFileBuffers(pipe);
                    let _ = DisconnectNamedPipe(pipe);
                }
            }
            ConnectOutcome::Shutdown => break,
            ConnectOutcome::Retry => {
                thread::sleep(Duration::from_millis(50));
            }
        }
    }

    unsafe {
        let _ = CloseHandle(io_event);
        let _ = CloseHandle(pipe);
    }
}

enum ConnectOutcome {
    Connected,
    Shutdown,
    Retry,
}

fn wait_for_client(
    pipe: HANDLE,
    io_event: HANDLE,
    shutdown_event: HANDLE,
) -> ConnectOutcome {
    unsafe {
        let _ = ResetEvent(io_event);
        let mut overlapped = OVERLAPPED {
            hEvent: io_event,
            ..Default::default()
        };

        match ConnectNamedPipe(pipe, Some(&mut overlapped)) {
            Ok(()) => ConnectOutcome::Connected,
            Err(err) if err.code() == ERROR_PIPE_CONNECTED.to_hresult() => {
                ConnectOutcome::Connected
            }
            Err(err) if err.code() == ERROR_IO_PENDING.to_hresult() => {
                let wait_handles = [shutdown_event, io_event];
                let wait_res = WaitForMultipleObjects(&wait_handles, false, INFINITE);
                if wait_res == WAIT_OBJECT_0 {
                    // Shutdown signaled: cancel pending overlapped IRP and wait for
                    // kernel completion before popping `overlapped` from the stack.
                    let _ = CancelIoEx(pipe, Some(&overlapped));
                    let mut transferred = 0u32;
                    let _ = GetOverlappedResult(pipe, &overlapped, &mut transferred, true);
                    ConnectOutcome::Shutdown
                } else if wait_res == WAIT_EVENT(WAIT_OBJECT_0.0 + 1) {
                    let mut transferred = 0u32;
                    if GetOverlappedResult(pipe, &overlapped, &mut transferred, false).is_ok() {
                        ConnectOutcome::Connected
                    } else {
                        ConnectOutcome::Retry
                    }
                } else {
                    let _ = CancelIoEx(pipe, Some(&overlapped));
                    let mut transferred = 0u32;
                    let _ = GetOverlappedResult(pipe, &overlapped, &mut transferred, true);
                    ConnectOutcome::Retry
                }
            }
            Err(_) => ConnectOutcome::Retry,
        }
    }
}

/// Defense-in-depth peer check: confirms client is in an interactive session (> 0).
fn is_allowed_interactive_client(pipe: HANDLE) -> bool {
    unsafe {
        let mut client_pid = 0u32;
        if GetNamedPipeClientProcessId(pipe, &mut client_pid).is_err() || client_pid == 0 {
            return true;
        }
        let mut session_id = 0u32;
        if ProcessIdToSessionId(client_pid, &mut session_id).is_ok() {
            return session_id > 0;
        }
        true
    }
}

fn serve_client_connection(
    pipe: HANDLE,
    io_event: HANDLE,
    shutdown_event: HANDLE,
    shutdown_flag: &AtomicBool,
    state: &AppState,
) {
    let mut read_chunk = [0u8; 4096];
    let mut line_buf: Vec<u8> = Vec::with_capacity(4096);

    while !shutdown_flag.load(Ordering::Acquire) {
        match overlapped_read(pipe, io_event, shutdown_event, &mut read_chunk) {
            ReadOutcome::Bytes(n) if n > 0 => {
                line_buf.extend_from_slice(&read_chunk[..n]);

                if line_buf.len() > MAX_IPC_LINE_BYTES {
                    let err_resp = IpcResponse::Error {
                        code: "frame_too_large".to_string(),
                        message: format!(
                            "IPC request exceeded maximum frame size of {} bytes",
                            MAX_IPC_LINE_BYTES
                        ),
                    };
                    let _ = send_response(pipe, io_event, shutdown_event, &err_resp);
                    return;
                }

                // Drain all complete newline-delimited JSON frames
                while let Some(newline_pos) = line_buf.iter().position(|&b| b == b'\n') {
                    let raw_line: Vec<u8> = line_buf.drain(..=newline_pos).collect();
                    let keep_open = handle_raw_line(
                        pipe,
                        io_event,
                        shutdown_event,
                        &raw_line,
                        state,
                    );
                    if !keep_open {
                        return;
                    }
                }
            }
            ReadOutcome::Bytes(_) | ReadOutcome::Disconnected => {
                // If client sent a final line without trailing '\n' before closing write side, handle it cleanly.
                if !line_buf.iter().all(|b| b.is_ascii_whitespace()) {
                    let _ = handle_raw_line(
                        pipe,
                        io_event,
                        shutdown_event,
                        &line_buf,
                        state,
                    );
                }
                return;
            }
            ReadOutcome::Shutdown => return,
        }
    }
}

fn handle_raw_line(
    pipe: HANDLE,
    io_event: HANDLE,
    shutdown_event: HANDLE,
    raw_line: &[u8],
    state: &AppState,
) -> bool {
    let Ok(text) = std::str::from_utf8(raw_line) else {
        let resp = IpcResponse::Error {
            code: "invalid_utf8".to_string(),
            message: "IPC request was not valid UTF-8".to_string(),
        };
        return send_response(pipe, io_event, shutdown_event, &resp);
    };

    if text.trim().is_empty() {
        return true;
    }

    let request: IpcRequest = match decode_json_line(text) {
        Ok(req) => req,
        Err(err) => {
            let resp = IpcResponse::Error {
                code: "invalid_request".to_string(),
                message: format!("Malformed JSON request: {err}"),
            };
            return send_response(pipe, io_event, shutdown_event, &resp);
        }
    };

    let is_shutdown = matches!(request, IpcRequest::ShutdownTray);
    let response = if is_shutdown {
        IpcResponse::Ack {
            message: "AlphesBoots tray shutdown initiated".to_string(),
        }
    } else {
        state.handle_ipc_request(request)
    };
    let wrote_ok = send_response(pipe, io_event, shutdown_event, &response);

    if is_shutdown {
        unsafe {
            let _ = FlushFileBuffers(pipe);
        }
        // Trigger tray shutdown AFTER flushing Ack so the client always receives
        // confirmation before the pipe server begins teardown.
        state.request_shutdown();
        return false;
    }

    wrote_ok
}

fn send_response(
    pipe: HANDLE,
    io_event: HANDLE,
    shutdown_event: HANDLE,
    response: &IpcResponse,
) -> bool {
    let Ok(payload) = encode_json_line(response) else {
        return false;
    };
    overlapped_write_all(pipe, io_event, shutdown_event, payload.as_bytes())
}

enum ReadOutcome {
    Bytes(usize),
    Disconnected,
    Shutdown,
}

fn overlapped_read(
    pipe: HANDLE,
    io_event: HANDLE,
    shutdown_event: HANDLE,
    buf: &mut [u8],
) -> ReadOutcome {
    unsafe {
        let _ = ResetEvent(io_event);
        let mut overlapped = OVERLAPPED {
            hEvent: io_event,
            ..Default::default()
        };

        // MSDN recommends passing None for lpNumberOfBytesRead when lpOverlapped is Some,
        // and reading the transfer count via GetOverlappedResult.
        match ReadFile(pipe, Some(buf), None, Some(&mut overlapped)) {
            Ok(()) => {
                let mut transferred = 0u32;
                match GetOverlappedResult(pipe, &overlapped, &mut transferred, false) {
                    Ok(()) if transferred > 0 => ReadOutcome::Bytes(transferred as usize),
                    _ => ReadOutcome::Disconnected,
                }
            }
            Err(err) if err.code() == ERROR_IO_PENDING.to_hresult() => {
                let wait_handles = [shutdown_event, io_event];
                let wait_res = WaitForMultipleObjects(&wait_handles, false, INFINITE);
                if wait_res == WAIT_OBJECT_0 {
                    let _ = CancelIoEx(pipe, Some(&overlapped));
                    let mut transferred = 0u32;
                    let _ = GetOverlappedResult(pipe, &overlapped, &mut transferred, true);
                    ReadOutcome::Shutdown
                } else if wait_res == WAIT_EVENT(WAIT_OBJECT_0.0 + 1) {
                    let mut transferred = 0u32;
                    match GetOverlappedResult(pipe, &overlapped, &mut transferred, false) {
                        Ok(()) if transferred > 0 => ReadOutcome::Bytes(transferred as usize),
                        _ => ReadOutcome::Disconnected,
                    }
                } else {
                    let _ = CancelIoEx(pipe, Some(&overlapped));
                    let mut transferred = 0u32;
                    let _ = GetOverlappedResult(pipe, &overlapped, &mut transferred, true);
                    ReadOutcome::Disconnected
                }
            }
            Err(err)
                if err.code() == ERROR_BROKEN_PIPE.to_hresult()
                    || err.code() == ERROR_NO_DATA.to_hresult()
                    || err.code() == ERROR_PIPE_NOT_CONNECTED.to_hresult() =>
            {
                ReadOutcome::Disconnected
            }
            Err(_) => ReadOutcome::Disconnected,
        }
    }
}

fn overlapped_write_all(
    pipe: HANDLE,
    io_event: HANDLE,
    shutdown_event: HANDLE,
    mut remaining: &[u8],
) -> bool {
    while !remaining.is_empty() {
        unsafe {
            let _ = ResetEvent(io_event);
            let mut overlapped = OVERLAPPED {
                hEvent: io_event,
                ..Default::default()
            };

            match WriteFile(
                pipe,
                Some(remaining),
                None,
                Some(&mut overlapped),
            ) {
                Ok(()) => {
                    let mut transferred = 0u32;
                    if GetOverlappedResult(pipe, &overlapped, &mut transferred, false).is_ok()
                        && transferred > 0
                    {
                        remaining = &remaining[transferred as usize..];
                    } else {
                        return false;
                    }
                }
                Err(err) if err.code() == ERROR_IO_PENDING.to_hresult() => {
                    let wait_handles = [shutdown_event, io_event];
                    let wait_res = WaitForMultipleObjects(&wait_handles, false, INFINITE);
                    if wait_res == WAIT_OBJECT_0 {
                        let _ = CancelIoEx(pipe, Some(&overlapped));
                        let mut transferred = 0u32;
                        let _ =
                            GetOverlappedResult(pipe, &overlapped, &mut transferred, true);
                        return false;
                    } else if wait_res == WAIT_EVENT(WAIT_OBJECT_0.0 + 1) {
                        let mut transferred = 0u32;
                        if GetOverlappedResult(pipe, &overlapped, &mut transferred, false)
                            .is_ok()
                            && transferred > 0
                        {
                            remaining = &remaining[transferred as usize..];
                        } else {
                            return false;
                        }
                    } else {
                        let _ = CancelIoEx(pipe, Some(&overlapped));
                        let mut transferred = 0u32;
                        let _ =
                            GetOverlappedResult(pipe, &overlapped, &mut transferred, true);
                        return false;
                    }
                }
                Err(_) => return false,
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hardened_sddl_allows_sy_ba_user_and_never_everyone() {
        let sddl = build_hardened_sddl().expect("build SDDL for current user");
        assert!(sddl.starts_with("D:P"));
        assert!(sddl.contains("(A;;GA;;;SY)"));
        assert!(sddl.contains("(A;;GA;;;BA)"));
        assert!(sddl.contains("(A;;GA;;;S-1-"));
        assert!(!sddl.contains(";;;WD)"));
        assert!(!sddl.contains(";;;AU)"));
        assert!(!sddl.contains(";;;AN)"));
    }

    #[test]
    fn hardened_named_pipe_creates_and_blocks_duplicate_first_instance() {
        let sddl = build_hardened_sddl().expect("build SDDL");
        let pipe_name = format!(r"\\.\pipe\AlphesBoots.UnitTest.{}", std::process::id());

        let first = create_pipe_instance_named(&pipe_name, &sddl, true)
            .expect("initial hardened named pipe should succeed");
        assert_ne!(first, INVALID_HANDLE_VALUE);

        // Creating a second instance with FILE_FLAG_FIRST_PIPE_INSTANCE must fail
        // (proves anti-squatting flag is enforced by Windows kernel).
        let duplicate_first = create_pipe_instance_named(&pipe_name, &sddl, true);
        assert!(duplicate_first.is_err());

        // Creating a legitimate second pool instance without FIRST_PIPE_INSTANCE succeeds.
        let second = create_pipe_instance_named(&pipe_name, &sddl, false)
            .expect("secondary pool instance should succeed");

        unsafe {
            let _ = CloseHandle(second);
            let _ = CloseHandle(first);
        }
    }
}
