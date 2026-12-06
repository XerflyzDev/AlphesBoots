use windows::core::{Error, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE,
};
use windows::Win32::System::Threading::CreateMutexW;

/// Single-instance named mutex for `alphes-tray.exe` in the interactive user's
/// local session namespace (`Local\`).
pub struct SingleInstanceGuard {
    handle: HANDLE,
}

pub enum SingleInstanceResult {
    Acquired(SingleInstanceGuard),
    AlreadyRunning,
}

impl SingleInstanceGuard {
    /// Attempt to acquire `alphes_ipc::TRAY_MUTEX_NAME` (`Local\AlphesBoots.Tray.SingleInstance`).
    /// Returns `AlreadyRunning` if another instance already holds the mutex.
    pub fn try_acquire() -> Result<SingleInstanceResult, Error> {
        let wide_name: Vec<u16> = alphes_ipc::TRAY_MUTEX_NAME
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();

        unsafe {
            let handle = CreateMutexW(None, false, PCWSTR(wide_name.as_ptr()))?;

            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(handle);
                return Ok(SingleInstanceResult::AlreadyRunning);
            }

            Ok(SingleInstanceResult::Acquired(Self { handle }))
        }
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.handle.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.handle);
            }
        }
    }
}
