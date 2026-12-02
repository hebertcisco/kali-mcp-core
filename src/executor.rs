use crate::ToolError;
use serde::{Deserialize, Serialize};
use std::{process::Stdio, time::Instant};
use tokio::{io::AsyncReadExt, process::Command, time};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandSpec {
    pub program: String,
    pub args: Vec<String>,
    #[serde(default)]
    pub env: Vec<(String, String)>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionStatus {
    Success,
    Error,
    Timeout,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionResult {
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub duration_ms: i64,
    pub status: ExecutionStatus,
    pub error_message: Option<String>,
}

#[derive(Debug, Default)]
pub struct ExecutionEngine;

impl ExecutionEngine {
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
