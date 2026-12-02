//! Thread-safe registration and name-based resolution of tools.
use crate::Tool;
use serde_json::Value;
use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};

/// Public schema summary for one registered tool.
#[derive(Debug, Clone)]
pub struct ToolSchema {
    /// Stable tool identifier.
    pub name: String,
    /// Human-readable summary.
    pub description: String,
    /// JSON Schema input definition.
    pub input_schema: Value,
}
/// Thread-safe registry keyed by tool name.
pub struct ToolRegistry {
    tools: RwLock<HashMap<String, Arc<dyn Tool>>>,
}
impl Default for ToolRegistry {
    fn default() -> Self {
        Self::new()
    }
}
impl ToolRegistry {
    /// Create an empty registry.
    pub fn new() -> Self {
        Self {
            tools: RwLock::new(HashMap::new()),
        }
    }
    /// Register or replace a tool with the same name.
    pub fn register(&self, tool: Arc<dyn Tool>) {
        self.tools
            .write()
            .expect("registry lock poisoned")
            .insert(tool.name().to_string(), tool);
    }
    /// Resolve a tool by its stable name.
    pub fn resolve(&self, name: &str) -> Option<Arc<dyn Tool>> {
        self.tools.read().ok()?.get(name).cloned()
    }
    /// Return the registered tool schemas sorted by name.
    pub fn schemas(&self) -> Vec<ToolSchema> {
        let mut out: Vec<_> = self
            .tools
            .read()
            .expect("registry lock poisoned")
            .values()
            .map(|t| ToolSchema {
                name: t.name().into(),
                description: t.description().into(),
                input_schema: t.input_schema(),
            })
            .collect();
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ToolContext, ToolError, ToolOutput};
    use async_trait::async_trait;
    use serde_json::{json, Value};

    struct ExampleTool;

    #[async_trait]
    impl Tool for ExampleTool {
        fn name(&self) -> &'static str {
            "example"
        }

        fn description(&self) -> &'static str {
            "Example tool for registry tests."
        }

        fn input_schema(&self) -> Value {
            json!({"type":"object","properties":{}})
        }

        async fn execute(&self, _args: Value, _ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
            unreachable!("registry tests do not execute tools")
        }
    }

    #[test]
    fn registers_resolves_and_lists_tools_in_stable_order() {
        let registry = ToolRegistry::new();
        registry.register(Arc::new(ExampleTool));

        assert!(registry.resolve("example").is_some());
        assert!(registry.resolve("missing").is_none());
        assert_eq!(registry.schemas()[0].name, "example");
    }
}
