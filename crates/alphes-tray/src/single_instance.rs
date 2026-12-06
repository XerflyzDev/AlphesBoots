use windows::core::{Error, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE,
};
use windows::Win32::System::Threading::{
    CreateMutexW, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE,
};

/// Single-instance named mutex for the AlphesBoots tray controller in the
/// interactive user's local session namespace (`Local\`).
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
        Self::try_acquire_named(alphes_ipc::TRAY_MUTEX_NAME)
    }

    fn try_acquire_named(name: &str) -> Result<SingleInstanceResult, Error> {
        let wide_name: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();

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

/// Non-blocking, non-creating check for whether the AlphesBoots tray daemon
/// already owns `Local\AlphesBoots.Tray.SingleInstance`.
///
/// Uses `OpenMutexW` (never `CreateMutexW`) so probing does not momentarily
/// create the mutex or race with a concurrently starting `--tray` process.
pub fn is_tray_already_running() -> bool {
    is_mutex_running_named(alphes_ipc::TRAY_MUTEX_NAME)
}

fn is_mutex_running_named(name: &str) -> bool {
    let wide_name: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();

    unsafe {
        match OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, PCWSTR(wide_name.as_ptr())) {
            Ok(handle) => {
                let _ = CloseHandle(handle);
                true
            }
            Err(_) => false,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_blocking_mutex_probe_reflects_guard_lifecycle() {
        let test_name = format!(r"Local\AlphesBoots.Tray.TestMutex.{}", std::process::id());
        assert!(!is_mutex_running_named(&test_name));

        let guard = match SingleInstanceGuard::try_acquire_named(&test_name)
            .expect("acquire test mutex")
        {
            SingleInstanceResult::Acquired(g) => g,
            SingleInstanceResult::AlreadyRunning => panic!("unexpected existing test mutex"),
        };

        assert!(is_mutex_running_named(&test_name));

        let second = SingleInstanceGuard::try_acquire_named(&test_name)
            .expect("second probe should not fail");
        assert!(matches!(second, SingleInstanceResult::AlreadyRunning));

        drop(guard);
        assert!(!is_mutex_running_named(&test_name));
    }
}
