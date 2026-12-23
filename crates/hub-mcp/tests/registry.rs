use hub_mcp::{call, registry, ToolError};

#[test]
fn lists_required_tools_and_rejects_calls() {
    let names: Vec<_> = registry().iter().map(|t| t.name).collect();
    assert!(names.contains(&"local_helper_consult"));
    assert!(names.contains(&"browser_fetch"));
    let args = serde_json::json!({});
    assert_eq!(
        call("browser_fetch", &args),
        Err(ToolError::NotImplemented("browser_fetch".into()))
    );
    assert_eq!(call("nope", &args), Err(ToolError::Unknown("nope".into())));
}
