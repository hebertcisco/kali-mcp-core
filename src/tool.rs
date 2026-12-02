//! Contracts for implementing tools and the execution context passed to them.
use crate::{CommandSpec, ExecutionEngine, ExecutionRepository, ExecutionResult, ToolError};
use async_trait::async_trait;
use serde_json::Value;
use std::sync::Arc;

/// Runtime settings shared by registered tools.
#[derive(Debug, Clone)]
pub struct AppConfig {
    /// SQLite database path used by the configured repository.
    pub db_path: String,
    /// Maximum duration of an external command, in seconds.
    pub timeout_secs: u64,
    /// When true, tools return their command specification without execution.
    pub dry_run: bool,
}
/// Dependencies made available to a tool during execution.
pub struct ToolContext {
    /// Persistent execution history.
    pub repo: Arc<dyn ExecutionRepository>,
    /// Process runner used by external command tools.
    pub executor: Arc<ExecutionEngine>,
    /// Application-wide settings.
    pub config: Arc<AppConfig>,
}
/// User-facing result returned by a tool implementation.
#[derive(Debug, Clone)]
pub struct ToolOutput {
    /// Text presented to the MCP client.
    pub content: String,
    /// Whether the tool completed with an operational error.
    pub is_error: bool,
}

/// A named tool with a JSON Schema input contract.
#[async_trait]
pub trait Tool: Send + Sync {
    /// Stable tool name used for registration and MCP calls.
    fn name(&self) -> &'static str;
    /// Human-readable purpose of the tool.
    fn description(&self) -> &'static str;
    /// JSON Schema describing accepted arguments.
    fn input_schema(&self) -> Value;
    /// Execute the tool using shared application dependencies.
    async fn execute(&self, args: Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError>;
}

/// A tool that constructs and runs a direct executable plus argv command.
#[async_trait]
pub trait ExternalCommandTool: Tool {
    /// Validate arguments and build a command without executing it.
    fn build_command(&self, args: &Value) -> Result<CommandSpec, ToolError>;
    /// Build and execute the command, respecting dry-run, timeout, and history settings.
    async fn run_external(&self, args: Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
        let spec = self.build_command(&args)?;
        if ctx.config.dry_run {
            return Ok(ToolOutput {
                content: serde_json::to_string(&spec).unwrap_or_default(),
                is_error: false,
            });
        }
        let result = ctx.executor.run(&spec, ctx.config.timeout_secs).await;
        if let Ok(ref r) = result {
            ctx.repo.record(self.name(), &args, r)?;
        }
        match result {
            Ok(r) => Ok(ToolOutput {
                content: format!(
                    "{}{}",
                    r.stdout,
                    if r.stderr.is_empty() {
                        String::new()
                    } else {
                        format!("\n[stderr]\n{}", r.stderr)
                    }
                ),
                is_error: r.exit_code != Some(0),
            }),
            Err(e) => {
                let record = ExecutionResult {
                    exit_code: None,
                    stdout: String::new(),
                    stderr: String::new(),
                    duration_ms: 0,
                    status: if matches!(&e, ToolError::Timeout) {
                        crate::ExecutionStatus::Timeout
                    } else {
                        crate::ExecutionStatus::Error
                    },
                    error_message: Some(e.to_string()),
                };
                ctx.repo.record(self.name(), &args, &record)?;
                Err(e)
            }
        }
    }
}
