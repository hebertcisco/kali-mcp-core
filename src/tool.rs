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
            let mut safe = spec.clone();
            redact_header_args(&mut safe.args);
            return Ok(ToolOutput {
                content: serde_json::to_string(&safe).unwrap_or_default(),
                is_error: false,
            });
        }
        let result = ctx.executor.run(&spec, ctx.config.timeout_secs).await;
        if let Ok(ref r) = result {
            let safe_args = redact_arguments(&args);
            let safe_result = redact_result(r, &args);
            ctx.repo.record(self.name(), &safe_args, &safe_result)?;
        }
        match result {
            Ok(r) => Ok(ToolOutput {
                content: format!(
                    "{}{}",
                    redact_output(&r.stdout, &args),
                    if r.stderr.is_empty() {
                        String::new()
                    } else {
                        format!("\n[stderr]\n{}", redact_output(&r.stderr, &args))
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
                let safe_args = redact_arguments(&args);
                ctx.repo.record(self.name(), &safe_args, &record)?;
                Err(e)
            }
        }
    }
}

fn sensitive_values(args: &Value) -> Vec<String> {
    let mut values = Vec::new();
    if let Some(headers) = args.get("headers").and_then(Value::as_object) {
        for (name, value) in headers {
            if name.eq_ignore_ascii_case("authorization") || name.eq_ignore_ascii_case("cookie") {
                if let Some(value) = value.as_str() {
                    values.push(value.to_string());
                }
            }
        }
    }
    values
}
fn redact_arguments(args: &Value) -> Value {
    let mut safe = args.clone();
    if let Some(headers) = safe.get_mut("headers").and_then(Value::as_object_mut) {
        for (name, value) in headers.iter_mut() {
            if name.eq_ignore_ascii_case("authorization") || name.eq_ignore_ascii_case("cookie") {
                *value = Value::String("[REDACTED]".into());
            }
        }
    }
    safe
}
fn redact_output(value: &str, args: &Value) -> String {
    sensitive_values(args)
        .iter()
        .filter(|v| !v.is_empty())
        .fold(value.to_string(), |out, secret| {
            out.replace(secret, "[REDACTED]")
        })
}
fn redact_result(result: &crate::ExecutionResult, args: &Value) -> crate::ExecutionResult {
    let mut safe = result.clone();
    safe.stdout = redact_output(&safe.stdout, args);
    safe.stderr = redact_output(&safe.stderr, args);
    safe.error_message = safe.error_message.map(|s| redact_output(&s, args));
    safe
}
fn redact_header_args(args: &mut [String]) {
    for arg in args {
        let redacted = arg
            .split('\n')
            .map(|line| {
                if let Some((name, _)) = line.split_once(':') {
                    if name.eq_ignore_ascii_case("authorization")
                        || name.eq_ignore_ascii_case("cookie")
                    {
                        return format!("{name}: [REDACTED]");
                    }
                }
                line.to_string()
            })
            .collect::<Vec<_>>()
            .join("\n");
        if *arg != redacted {
            *arg = redacted;
        }
    }
}

#[cfg(test)]
mod redaction_tests {
    use super::*;
    #[test]
    fn redacts_sensitive_request_headers_but_keeps_public_headers() {
        let args = serde_json::json!({"headers":{"Authorization":"Bearer secret","Cookie":"sid=secret","X-Test":"visible"}});
        let safe = redact_arguments(&args);
        assert_eq!(safe["headers"]["Authorization"], "[REDACTED]");
        assert_eq!(safe["headers"]["Cookie"], "[REDACTED]");
        assert_eq!(safe["headers"]["X-Test"], "visible");
        assert!(!redact_output("Bearer secret sid=secret", &args).contains("secret"));
        let mut cli = vec!["Authorization: Bearer secret\nX-Test: visible".into()];
        redact_header_args(&mut cli);
        assert_eq!(cli[0], "Authorization: [REDACTED]\nX-Test: visible");
    }
}
