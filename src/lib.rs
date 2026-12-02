//! Shared tool contracts, safe process execution, and SQLite execution history for kali-mcp.
mod error;
mod executor;
mod registry;
mod repository;
mod tool;

pub use error::{RepoError, ToolError};
pub use executor::{CommandSpec, ExecutionEngine, ExecutionResult, ExecutionStatus};
pub use registry::{ToolRegistry, ToolSchema};
pub use repository::{ExecutionRecord, ExecutionRepository, SqliteExecutionRepository};
pub use tool::{AppConfig, ExternalCommandTool, Tool, ToolContext, ToolOutput};
