//! Tool registry. Stub: no MCP transport and no tool execution yet (Gates 2-3).

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub input_schema: serde_json::Value,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ToolError {
    #[error("unknown tool '{0}'")]
    Unknown(String),
    #[error("tool '{0}' is not implemented yet")]
    NotImplemented(String),
}

fn spec(name: &'static str, description: &'static str, arg: &str) -> ToolSpec {
    ToolSpec {
        name,
        description,
        input_schema: serde_json::json!({
            "type": "object",
            "properties": { arg: { "type": "string" } },
            "required": [arg],
        }),
    }
}

pub fn registry() -> Vec<ToolSpec> {
    vec![
        spec("local_helper_consult", "Ask the local helper model", "prompt"),
        spec("browser_fetch", "Fetch a page with obscura", "url"),
        spec("web_search", "Search the web", "query"),
        spec("config_apply", "Apply a config change with rollback", "path"),
    ]
}

pub fn call(name: &str, _args: &serde_json::Value) -> Result<serde_json::Value, ToolError> {
    if registry().iter().any(|t| t.name == name) {
        Err(ToolError::NotImplemented(name.into()))
    } else {
        Err(ToolError::Unknown(name.into()))
    }
}
