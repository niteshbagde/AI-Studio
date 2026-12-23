use std::path::PathBuf;

use hub_core::{Decision, HubConfig, HubError, Ledger, PolicyGate, Snapshot};

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("hub-core-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn config_defaults_partial_and_invalid() {
    let dir = tmp("config");
    let path = dir.join("c.json");
    assert_eq!(HubConfig::load_or_default(&path).unwrap(), HubConfig::default());
    std::fs::write(&path, "\u{feff}{\"port\": 9000}").unwrap();
    assert_eq!(HubConfig::load_or_default(&path).unwrap().port, 9000);
    for bad in ["{", "{\"prot\": 1}", "{\"port\": 70000}"] {
        std::fs::write(&path, bad).unwrap();
        assert!(matches!(
            HubConfig::load_or_default(&path),
            Err(HubError::Json { .. })
        ));
    }
}

#[test]
fn ledger_appends_and_reports_damaged_lines() {
    let dir = tmp("ledger");
    let path = dir.join("nested/runs.jsonl");
    let ledger = Ledger::new(&path);
    assert!(ledger.read_all().unwrap().is_empty());
    ledger.append("r1", "start", serde_json::json!({"a": 1})).unwrap();
    ledger.append("r1", "end", serde_json::json!(null)).unwrap();
    let kinds: Vec<_> = ledger.read_all().unwrap().into_iter().map(|e| e.kind).collect();
    assert_eq!(kinds, ["start", "end"]);

    // A cut-off write must not swallow the next entry.
    let mut text = std::fs::read_to_string(&path).unwrap();
    text.push_str("{\"ts\":");
    std::fs::write(&path, text).unwrap();
    ledger.append("r2", "start", serde_json::json!(null)).unwrap();
    assert!(matches!(ledger.read_all(), Err(HubError::Json { line: 3, .. })));
    let last = std::fs::read_to_string(&path).unwrap();
    assert!(last.lines().last().unwrap().contains("\"r2\""));
}

#[test]
fn policy_defaults_to_approval_and_deny_is_final() {
    let mut gate = PolicyGate::new();
    assert_eq!(gate.check("write"), Decision::NeedsApproval);
    gate.set("read", Decision::Allow);
    assert_eq!(gate.check("read"), Decision::Allow);
    gate.set("rm", Decision::Deny);
    gate.set("rm", Decision::Allow);
    assert_eq!(gate.check("rm"), Decision::Deny);
}

#[test]
fn snapshot_restores_content_and_removes_new_files() {
    let dir = tmp("snap");
    let file = dir.join("a.txt");
    std::fs::write(&file, "v1").unwrap();
    let first = Snapshot::take(&file, &dir).unwrap();
    std::fs::write(&file, "v2").unwrap();
    let second = Snapshot::take(&file, &dir).unwrap();
    assert_ne!(first.copy, second.copy);
    assert!(first.copy.as_ref().unwrap().starts_with(dir.join(".snapshots")));
    first.restore().unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "v1");

    let new = dir.join("new.txt");
    let none = Snapshot::take(&new, &dir).unwrap();
    std::fs::write(&new, "x").unwrap();
    none.restore().unwrap();
    none.restore().unwrap();
    assert!(!new.exists());
}

#[test]
fn restore_fails_when_copy_is_gone() {
    let dir = tmp("gone");
    let file = dir.join("a.txt");
    std::fs::write(&file, "v1").unwrap();
    let snap = Snapshot::take(&file, &dir).unwrap();
    std::fs::remove_file(snap.copy.as_ref().unwrap()).unwrap();
    assert!(matches!(snap.restore(), Err(HubError::Io { .. })));
}
