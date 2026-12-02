# kali-mcp-core

Shared contracts and infrastructure for the kali-mcp ecosystem. This crate provides tool traits, a concurrent registry, safe argument-vector process execution with timeouts, and a SQLite execution history repository.

## Use

```toml
[dependencies]
kali-mcp-core = "0.1"
```

Implement `Tool` for an in-process tool or `ExternalCommandTool` for an adapter that builds a `CommandSpec`. Commands are invoked directly without a shell. Provide a `ToolContext` with an `ExecutionRepository`, `ExecutionEngine`, and `AppConfig`.

```rust,no_run
use kali_mcp_core::{AppConfig, ExecutionEngine, SqliteExecutionRepository, ToolContext};
use std::sync::Arc;

let context = ToolContext {
    repo: Arc::new(SqliteExecutionRepository::new("executions.sqlite3")?),
    executor: Arc::new(ExecutionEngine),
    config: Arc::new(AppConfig { db_path: "executions.sqlite3".into(), timeout_secs: 60, dry_run: true }),
};
# Ok::<(), Box<dyn std::error::Error>>(())
```

See the crate Rustdoc for public contracts. Run `cargo test` and `cargo doc --open` for development.

## License

MIT; see [LICENSE](LICENSE).
