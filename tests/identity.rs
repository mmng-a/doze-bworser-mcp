use doze_bworser_mcp::{read_config, service_lock};
use serde_json::json;
use std::process::Command;

#[test]
fn public_cli_rejects_removed_controls_without_creating_state() {
    let temporary = tempfile::tempdir().unwrap();
    let binary = env!("CARGO_BIN_EXE_doze-bworser-mcp");
    for args in [
        vec!["stop"],
        vec!["proxy", "--config", "missing.json"],
        vec!["status", "--config", "missing.json"],
        vec!["supervise"],
    ] {
        let output = Command::new(binary)
            .args(&args)
            .env("HOME", temporary.path())
            .env("USERPROFILE", temporary.path())
            .output()
            .unwrap();
        assert!(!output.status.success(), "{args:?}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("Expected [proxy|status]"));
    }
    assert!(!temporary.path().join(".config").exists());
}

#[test]
fn config_validation_and_supervisor_exclusion() {
    let temporary = tempfile::tempdir().unwrap();
    let path = temporary.path().join("config.json");
    let mut config = json!({"token":"a".repeat(64),"socket_path":"test","node_path":"node","daemon_path":"daemon.mjs","chrome_path":"chrome","operation_timeout_seconds":20});
    std::fs::write(&path, config.to_string()).unwrap();
    assert!(
        read_config(&path)
            .unwrap()
            .electron_path
            .as_os_str()
            .is_empty()
    );
    config["operation_timeout_seconds"] = json!(0);
    std::fs::write(&path, config.to_string()).unwrap();
    assert!(read_config(&path).is_err());
    let owner = service_lock(&path).unwrap();
    assert!(service_lock(&path).is_err());
    drop(owner);
    assert!(service_lock(&path).is_ok());
}

#[test]
fn regenerating_config_preserves_profile_scope() {
    let home = tempfile::tempdir().unwrap();
    let path = home.path().join(".config/doze-bworser-mcp/config.json");
    let mut status = Command::new(env!("CARGO_BIN_EXE_doze-bworser-mcp"));
    status
        .arg("status")
        .env("HOME", home.path())
        .env("USERPROFILE", home.path());
    status.output().unwrap();
    let read =
        || serde_json::from_slice::<serde_json::Value>(&std::fs::read(&path).unwrap()).unwrap();
    let mut config = read();
    assert!(config.get("profile_scope").is_none());
    for scope in [json!("shared"), json!("project"), json!(null)] {
        config["profile_scope"] = scope.clone();
        config["daemon_path"] = json!("old");
        std::fs::write(&path, config.to_string()).unwrap();
        status.output().unwrap();
        config = read();
        assert_ne!(config["daemon_path"], "old");
        assert_eq!(config.get("profile_scope"), Some(&scope));
    }
    #[cfg(unix)]
    std::fs::remove_dir(
        std::path::Path::new(config["socket_path"].as_str().unwrap())
            .parent()
            .unwrap(),
    )
    .unwrap();
}
