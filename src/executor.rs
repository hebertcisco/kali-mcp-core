//! Executes explicit programs and argument vectors with bounded execution time.
use crate::ToolError;
use serde::{Deserialize, Serialize};
use std::{process::Stdio, time::Instant};
use tokio::{io::AsyncReadExt, process::Command, time};

/// A process invocation represented without shell parsing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandSpec {
    /// Executable name or path.
    pub program: String,
    /// Arguments passed directly to the executable.
    pub args: Vec<String>,
    /// Additional environment variables.
    #[serde(default)]
    pub env: Vec<(String, String)>,
}

/// Outcome category stored with each execution.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionStatus {
    Success,
    Error,
    Timeout,
}

/// Captured process output and status.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionResult {
    /// Process exit code, or `None` if execution did not produce one.
    pub exit_code: Option<i32>,
    /// Captured standard output.
    pub stdout: String,
    /// Captured standard error.
    pub stderr: String,
    /// Elapsed wall-clock time in milliseconds.
    pub duration_ms: i64,
    /// Normalized execution outcome.
    pub status: ExecutionStatus,
    /// Additional explanation for an execution failure.
    pub error_message: Option<String>,
}

/// Runs commands with piped output and a timeout.
#[derive(Debug, Default)]
pub struct ExecutionEngine;

impl ExecutionEngine {
    /// Run a command with a timeout in seconds.
    pub async fn run(
        &self,
        spec: &CommandSpec,
        timeout_secs: u64,
    ) -> Result<ExecutionResult, ToolError> {
        let start = Instant::now();
        let mut command = Command::new(&spec.program);
        command
            .args(&spec.args)
            .envs(spec.env.iter().cloned())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let mut child = command
            .spawn()
            .map_err(|e| ToolError::Execution(e.to_string()))?;
        let mut stdout = child
            .stdout
            .take()
            .ok_or_else(|| ToolError::Execution("stdout unavailable".into()))?;
        let mut stderr = child
            .stderr
            .take()
            .ok_or_else(|| ToolError::Execution("stderr unavailable".into()))?;
        let out_task = tokio::spawn(async move {
            let mut b = Vec::new();
            stdout.read_to_end(&mut b).await.map(|_| b)
        });
        let err_task = tokio::spawn(async move {
            let mut b = Vec::new();
            stderr.read_to_end(&mut b).await.map(|_| b)
        });
        let status = match time::timeout(
            std::time::Duration::from_secs(timeout_secs.max(1)),
            child.wait(),
        )
        .await
        {
            Ok(Ok(s)) => s,
            Ok(Err(e)) => return Err(ToolError::Execution(e.to_string())),
            Err(_) => {
                let _ = child.kill().await;
                return Err(ToolError::Timeout);
            }
        };
        let stdout = String::from_utf8_lossy(
            &out_task
                .await
                .map_err(|e| ToolError::Execution(e.to_string()))?
                .map_err(|e| ToolError::Execution(e.to_string()))?,
        )
        .into_owned();
        let stderr = String::from_utf8_lossy(
            &err_task
                .await
                .map_err(|e| ToolError::Execution(e.to_string()))?
                .map_err(|e| ToolError::Execution(e.to_string()))?,
        )
        .into_owned();
        Ok(ExecutionResult {
            exit_code: status.code(),
            stdout,
            stderr,
            duration_ms: start.elapsed().as_millis() as i64,
            status: if status.success() {
                ExecutionStatus::Success
            } else {
                ExecutionStatus::Error
            },
            error_message: None,
        })
    }
}
