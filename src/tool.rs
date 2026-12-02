//! Contracts for implementing tools and the execution context passed to them.
use crate::{CommandSpec, ExecutionEngine, ExecutionRepository, ExecutionResult, ToolError};
use async_trait::async_trait;
use serde_json::Value;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub db_path: String,
    pub timeout_secs: u64,
    pub dry_run: bool,
}
pub struct ToolContext {
    pub repo: Arc<dyn ExecutionRepository>,
    pub executor: Arc<ExecutionEngine>,
    pub config: Arc<AppConfig>,
}
#[derive(Debug, Clone)]
pub struct ToolOutput {
    pub content: String,
    pub is_error: bool,
}

#[async_trait]
pub trait Tool: Send + Sync {
    fn name(&self) -> &'static str;
    fn description(&self) -> &'static str;
    fn input_schema(&self) -> Value;
    async fn execute(&self, args: Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError>;
}

#[async_trait]
pub trait ExternalCommandTool: Tool {
    fn build_command(&self, args: &Value) -> Result<CommandSpec, ToolError>;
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
