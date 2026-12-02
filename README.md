# kali-mcp-core

`kali-mcp-core` is the tool-agnostic foundation for the kali-mcp ecosystem. It defines contracts for tools and adapters, a thread-safe `ToolRegistry`, direct process execution with timeouts, and a persistence interface with a SQLite implementation.

The core has no dependency on Nmap, sqlmap, Nuclei, MCP transport, or a specific application. A tool can wrap a local executable, call another service, or implement in-process behavior. Applications decide which adapters to register and how to expose them.

## Register tools

Implement the `Tool` contract, then register the adapter with `ToolRegistry`. The registry stores implementations by their stable name, resolves them for execution, and exposes their JSON input schemas.

```rust,no_run
use kali_mcp_core::ToolRegistry;

let registry = ToolRegistry::new();
// Register any type that implements `Tool`:
// registry.register(std::sync::Arc::new(MyAdapter));
for schema in registry.schemas() {
    println!("{}: {}", schema.name, schema.description);
}
```

Use `Tool` for any adapter. Use `ExternalCommandTool` when the adapter builds a `CommandSpec`; its helper runs the executable directly without a shell and applies the supplied timeout, dry-run setting, and execution-history repository. Provide a `ToolContext` when executing tools.

Registering a tool with an existing name replaces that entry. Choose stable, unique names when composing adapters from multiple sources.

## Persistence and execution

`ExecutionRepository` separates tools from the storage backend. `SqliteExecutionRepository` records tool name, arguments, process status, duration, and captured output. Applications can supply another repository by implementing that trait.

```toml
[dependencies]
kali-mcp-core = "0.1"
```

See the Rustdoc for the `Tool`, `ExternalCommandTool`, `ToolContext`, `ToolRegistry`, and `ExecutionRepository` contracts. Run `cargo test`, `cargo clippy --all-targets --all-features -- -D warnings`, and `cargo doc --open` for development.

## License

MIT; see [LICENSE](LICENSE).
