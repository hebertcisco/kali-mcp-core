//! Errors returned by tool execution and persistence operations.
use thiserror::Error;

/// Failure while validating or executing a tool.
#[derive(Debug, Error)]
pub enum ToolError {
    #[error("argument validation failed: {0}")]
    Validation(String),
    #[error("command failed: {0}")]
    Execution(String),
    #[error("execution timed out")]
    Timeout,
    #[error("repository error: {0}")]
    Repository(#[from] RepoError),
}

/// Failure while reading or writing execution history.
#[derive(Debug, Error)]
pub enum RepoError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("pool error: {0}")]
    Pool(#[from] r2d2::Error),
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}
