use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("数据库错误: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("IO 错误: {0}")]
    Io(#[from] std::io::Error),

    #[error("Git 执行失败: {0}")]
    Git(String),

    #[error("Git 命令超时: {0}")]
    Timeout(String),

    #[error("未找到目标: {0}")]
    NotFound(String),

    #[error("无效参数: {0}")]
    InvalidInput(String),

    #[error("系统平台错误: {0}")]
    Platform(String),

    #[error("JSON 序列化错误: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("内部状态错误: {0}")]
    Internal(String),

    #[error("安全护栏拦截: {0}")]
    SafetyGuard(String),
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SerializedError {
    code: String,
    message: String,
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let code = match self {
            AppError::Database(_) => "DATABASE_ERROR",
            AppError::Io(_) => "IO_ERROR",
            AppError::Git(_) => "GIT_ERROR",
            AppError::Timeout(_) => "TIMEOUT",
            AppError::NotFound(_) => "NOT_FOUND",
            AppError::InvalidInput(_) => "INVALID_INPUT",
            AppError::Platform(_) => "PLATFORM_ERROR",
            AppError::Serde(_) => "SERDE_ERROR",
            AppError::Internal(_) => "INTERNAL_ERROR",
            AppError::SafetyGuard(_) => "SAFETY_GUARD",
        };
        SerializedError {
            code: code.to_string(),
            message: self.to_string(),
        }
        .serialize(serializer)
    }
}

pub type AppResult<T> = Result<T, AppError>;
