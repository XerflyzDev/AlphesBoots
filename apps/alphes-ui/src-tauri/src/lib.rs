mod pipe_client;

pub use pipe_client::spawn_self_tray;

use alphes_ipc::{
    AdvisorItem, BoostStatus, HardwareProfile, IpcRequest, IpcResponse, UserConfig,
};
use serde::Serialize;
use tauri::Manager;

#[derive(Debug, Clone, Serialize)]
pub struct AdvisorReportDto {
    pub hardware: HardwareProfile,
    pub items: Vec<AdvisorItem>,
    pub generated_at_unix_ms: u64,
}

fn expect_status(resp: IpcResponse) -> Result<BoostStatus, String> {
    match resp {
        IpcResponse::Status { status } => Ok(status),
        IpcResponse::Error { code, message } => Err(format!("Tray error [{code}]: {message}")),
        other => Err(format!("Unexpected tray IPC response: {other:?}")),
    }
}

async fn run_pipe_status(
    request: IpcRequest,
    auto_spawn: bool,
) -> Result<BoostStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let resp = if auto_spawn {
            pipe_client::ensure_tray_and_send(&request)?
        } else {
            pipe_client::send_request(&request).map_err(|e| e.to_string())?
        };
        expect_status(resp)
    })
    .await
    .map_err(|e| format!("IPC worker task failed: {e}"))?
}

#[tauri::command]
async fn ensure_tray_and_status() -> Result<BoostStatus, String> {
    run_pipe_status(IpcRequest::GetStatus, true).await
}

#[tauri::command]
async fn get_status() -> Result<BoostStatus, String> {
    run_pipe_status(IpcRequest::GetStatus, false).await
}

#[tauri::command]
async fn toggle_boost() -> Result<BoostStatus, String> {
    run_pipe_status(IpcRequest::ToggleBoost, true).await
}

#[tauri::command]
async fn apply_boost() -> Result<BoostStatus, String> {
    run_pipe_status(IpcRequest::ApplyBoost, true).await
}

#[tauri::command]
async fn revert_boost() -> Result<BoostStatus, String> {
    run_pipe_status(IpcRequest::RevertBoost, false).await
}

#[tauri::command]
async fn panic_restore() -> Result<BoostStatus, String> {
    run_pipe_status(IpcRequest::PanicRestore, true).await
}

#[tauri::command]
async fn update_config(config: UserConfig) -> Result<BoostStatus, String> {
    run_pipe_status(IpcRequest::UpdateConfig { config }, true).await
}

#[tauri::command]
async fn run_advisor() -> Result<AdvisorReportDto, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let resp = pipe_client::ensure_tray_and_send(&IpcRequest::RunAdvisor)?;
        match resp {
            IpcResponse::AdvisorReport {
                hardware,
                items,
                generated_at_unix_ms,
            } => Ok(AdvisorReportDto {
                hardware,
                items,
                generated_at_unix_ms,
            }),
            IpcResponse::Error { code, message } => {
                Err(format!("Tray error [{code}]: {message}"))
            }
            other => Err(format!("Unexpected advisor IPC response: {other:?}")),
        }
    })
    .await
    .map_err(|e| format!("Advisor worker task failed: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expect_status_formats_tray_errors_cleanly() {
        let err = expect_status(IpcResponse::Error {
            code: "invalid_request".to_string(),
            message: "bad payload".to_string(),
        })
        .expect_err("error response must return Err");
        assert!(err.contains("invalid_request"));
        assert!(err.contains("bad payload"));
    }

    #[test]
    fn advisor_report_dto_serializes_expected_fields() {
        let dto = AdvisorReportDto {
            hardware: HardwareProfile::default(),
            items: Vec::new(),
            generated_at_unix_ms: 1_700_000_000_000,
        };
        let json = serde_json::to_string(&dto).expect("serialize AdvisorReportDto");
        assert!(json.contains("\"hardware\""));
        assert!(json.contains("\"items\":[]"));
        assert!(json.contains("\"generated_at_unix_ms\":1700000000000"));
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { .. } = event {
                // CRITICAL EPHEMERAL UI GUARANTEE (0 MB RAM / 0 MB VRAM in-game):
                // Never hide to tray. Trigger a clean Tauri app exit so WebView2 COM
                // controllers and msedgewebview2.exe child processes tear down completely.
                window.app_handle().exit(0);
            }
        })
        .invoke_handler(tauri::generate_handler![
            ensure_tray_and_status,
            get_status,
            toggle_boost,
            apply_boost,
            revert_boost,
            panic_restore,
            update_config,
            run_advisor,
        ])
        .run(tauri::generate_context!())
        .expect("error while running AlphesBoots UI");
}
