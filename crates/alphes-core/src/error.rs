use thiserror::Error;

/// Errors returned by `alphes-core` operations.
#[derive(Debug, Error)]
pub enum CoreError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON serialization error: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),

    #[error("Win32 API error in {api} (code {code}): {message}")]
    Win32 {
        api: &'static str,
        code: u32,
        message: String,
    },

    #[error("Invalid state transition: {0}")]
    InvalidStateTransition(String),
}

impl CoreError {
    pub fn win32(api: &'static str, code: u32, message: impl Into<String>) -> Self {
        Self::Win32 {
            api,
            code,
            message: message.into(),
        }
    }
}
