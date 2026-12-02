//! Persistence contracts and SQLite-backed execution history.
use crate::{ExecutionResult, RepoError};
use r2d2::{Pool, PooledConnection};
use r2d2_sqlite::SqliteConnectionManager;
use serde_json::Value;

/// A persisted tool execution and its captured output.
#[derive(Debug, Clone)]
pub struct ExecutionRecord {
    /// Database row identifier.
    pub id: i64,
    /// Name of the tool that ran.
    pub tool_name: String,
    /// Arguments supplied to the tool.
    pub arguments: Value,
    /// Process exit code, when available.
    pub exit_code: Option<i32>,
    /// Captured standard output.
    pub stdout: String,
    /// Captured standard error.
    pub stderr: String,
    /// Wall-clock duration in milliseconds.
    pub duration_ms: i64,
    /// Serialized [`ExecutionStatus`](crate::ExecutionStatus).
    pub status: String,
    /// SQLite timestamp for the record.
    pub created_at: String,
}

/// Storage interface for execution history.
pub trait ExecutionRepository: Send + Sync {
    /// Persist one execution and return its record identifier.
    fn record(
        &self,
        tool_name: &str,
        arguments: &Value,
        result: &ExecutionResult,
    ) -> Result<i64, RepoError>;
    /// Return recent executions, newest first; implementations may cap the limit.
    fn history(&self, limit: usize) -> Result<Vec<ExecutionRecord>, RepoError>;
}

/// SQLite implementation of [`ExecutionRepository`].
pub struct SqliteExecutionRepository {
    pool: Pool<SqliteConnectionManager>,
}
impl SqliteExecutionRepository {
    /// Open or create a SQLite database at `path`; `:memory:` creates an in-memory database.
    pub fn new(path: &str) -> Result<Self, RepoError> {
        let manager = if path == ":memory:" {
            SqliteConnectionManager::memory()
        } else {
            SqliteConnectionManager::file(path)
        };
        // A single pooled connection keeps SQLite's in-memory database stable in tests.
        let pool = Pool::builder().max_size(1).build(manager)?;
        let conn = pool.get()?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; CREATE TABLE IF NOT EXISTS executions (id INTEGER PRIMARY KEY AUTOINCREMENT, tool_name TEXT NOT NULL, arguments_json TEXT NOT NULL, exit_code INTEGER, stdout TEXT, stderr TEXT, duration_ms INTEGER, status TEXT NOT NULL, error_message TEXT, created_at TEXT NOT NULL DEFAULT (datetime('now'))); CREATE INDEX IF NOT EXISTS idx_executions_tool ON executions(tool_name); CREATE INDEX IF NOT EXISTS idx_executions_status ON executions(status); CREATE INDEX IF NOT EXISTS idx_executions_time ON executions(created_at); CREATE TABLE IF NOT EXISTS tool_catalog (name TEXT PRIMARY KEY, description TEXT NOT NULL, input_schema TEXT NOT NULL, binary_path TEXT, enabled INTEGER NOT NULL DEFAULT 1);")?;
        Ok(Self { pool })
    }
    fn conn(&self) -> Result<PooledConnection<SqliteConnectionManager>, RepoError> {
        Ok(self.pool.get()?)
    }
}
impl ExecutionRepository for SqliteExecutionRepository {
    fn record(
        &self,
        tool_name: &str,
        arguments: &Value,
        result: &ExecutionResult,
    ) -> Result<i64, RepoError> {
        let conn = self.conn()?;
        conn.execute("INSERT INTO executions (tool_name,arguments_json,exit_code,stdout,stderr,duration_ms,status,error_message) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)", rusqlite::params![tool_name,serde_json::to_string(arguments)?,result.exit_code,result.stdout,result.stderr,result.duration_ms,format!("{:?}",result.status).to_lowercase(),result.error_message])?;
        Ok(conn.last_insert_rowid())
    }
    fn history(&self, limit: usize) -> Result<Vec<ExecutionRecord>, RepoError> {
        let conn = self.conn()?;
        let mut stmt=conn.prepare("SELECT id,tool_name,arguments_json,exit_code,stdout,stderr,duration_ms,status,created_at FROM executions ORDER BY id DESC LIMIT ?1")?;
        let rows = stmt.query_map([limit.min(1000) as i64], |r| {
            let raw: String = r.get(2)?;
            Ok((
                r.get(0)?,
                r.get(1)?,
                raw,
                r.get(3)?,
                r.get::<_, Option<String>>(4)?.unwrap_or_default(),
                r.get::<_, Option<String>>(5)?.unwrap_or_default(),
                r.get::<_, Option<i64>>(6)?.unwrap_or_default(),
                r.get(7)?,
                r.get(8)?,
            ))
        })?;
        rows.map(|row| {
            let (id, tool_name, raw, exit_code, stdout, stderr, duration_ms, status, created_at) =
                row?;
            Ok(ExecutionRecord {
                id,
                tool_name,
                arguments: serde_json::from_str(&raw)?,
                exit_code,
                stdout,
                stderr,
                duration_ms,
                status,
                created_at,
            })
        })
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ExecutionStatus;

    #[test]
    fn records_and_reads_history() {
        let repo = SqliteExecutionRepository::new(":memory:").unwrap();
        let result = ExecutionResult {
            exit_code: Some(0),
            stdout: "ok".into(),
            stderr: String::new(),
            duration_ms: 12,
            status: ExecutionStatus::Success,
            error_message: None,
        };
        repo.record("demo", &serde_json::json!({"target":"host"}), &result)
            .unwrap();
        let history = repo.history(10).unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].tool_name, "demo");
        assert_eq!(history[0].arguments["target"], "host");
        assert_eq!(history[0].stdout, "ok");
    }
}
