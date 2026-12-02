//! Thread-safe registration and name-based resolution of tools.
use crate::Tool;
use serde_json::Value;
use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};

#[derive(Debug, Clone)]
pub struct ToolSchema {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}
pub struct ToolRegistry {
    tools: RwLock<HashMap<String, Arc<dyn Tool>>>,
}
impl Default for ToolRegistry {
    fn default() -> Self {
        Self::new()
    }
}
impl ToolRegistry {
    pub fn new() -> Self {
        Self {
            tools: RwLock::new(HashMap::new()),
        }
    }
    pub fn register(&self, tool: Arc<dyn Tool>) {
        self.tools
            .write()
            .expect("registry lock poisoned")
            .insert(tool.name().to_string(), tool);
    }
    pub fn resolve(&self, name: &str) -> Option<Arc<dyn Tool>> {
        self.tools.read().ok()?.get(name).cloned()
    }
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
