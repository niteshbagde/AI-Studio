use std::path::PathBuf;

use hub_websearch::{dry_run, ApplyError};

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("hub-web-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn dry_run_diffs_without_writing_then_apply_and_rollback() {
    let dir = tmp("apply");
    let file = dir.join("c.toml");
    std::fs::write(&file, "a = 1\n").unwrap();
    let plan = dry_run(&file, "a = 2\n").unwrap();
    assert!(plan.diff.contains("-a = 1") && plan.diff.contains("+a = 2"));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "a = 1\n");

    let snap = plan.apply(&dir, |_| Ok(())).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "a = 2\n");
    snap.restore().unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "a = 1\n");
}

#[test]
fn failed_verification_rolls_back() {
    let dir = tmp("verify");
    let file = dir.join("c.toml");
    std::fs::write(&file, "good\n").unwrap();
    let result = dry_run(&file, "bad\n").unwrap().apply(&dir, |_| Err("no".into()));
    assert!(matches!(result, Err(ApplyError::Verification(_))));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "good\n");

    let new = dir.join("new.toml");
    let result = dry_run(&new, "x\n").unwrap().apply(&dir, |_| Err("no".into()));
    assert!(result.is_err());
    assert!(!new.exists());
}

#[test]
fn stale_plan_is_refused() {
    let dir = tmp("stale");
    let file = dir.join("c.toml");
    std::fs::write(&file, "one\n").unwrap();
    let plan = dry_run(&file, "two\n").unwrap();
    std::fs::write(&file, "edited by user\n").unwrap();
    assert!(matches!(plan.apply(&dir, |_| Ok(())), Err(ApplyError::Stale(_))));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "edited by user\n");
}
