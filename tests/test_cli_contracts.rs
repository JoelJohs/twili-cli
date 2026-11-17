use assert_cmd::Command;
use predicates::prelude::*;

#[test]
fn test_cli_version_flag() {
    let mut cmd = Command::cargo_bin("twili").expect("twili binary should exist");
    cmd.arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::contains("twili 1.0.0"));
}

#[test]
fn test_cli_help_flag() {
    let mut cmd = Command::cargo_bin("twili").expect("twili binary should exist");
    cmd.arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Twili desktop orchestrator"));
}

#[test]
fn test_cli_doctor_contract() {
    let mut cmd = Command::cargo_bin("twili").expect("twili binary should exist");
    cmd.arg("doctor");
    let assert = cmd.assert();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout).to_string();
    assert!(
        stdout.contains("Diagnóstico del Sistema Twili") || stdout.contains("Doctor"),
        "stdout must contain doctor header, got: {}",
        stdout
    );
}

#[test]
fn test_cli_battery_contract() {
    let mut cmd = Command::cargo_bin("twili").expect("twili binary should exist");
    cmd.arg("battery");
    let assert = cmd.assert();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout).to_string();
    let stderr = String::from_utf8_lossy(&assert.get_output().stderr).to_string();
    let output = format!("{}\n{}", stdout, stderr);
    assert!(
        output.contains("Nodo de hardware")
            || output.contains("batería")
            || output.contains("hardware")
            || output.contains("battery")
            || output.contains("Preferencia persistida"),
        "twili battery contract violated. Output was: {}",
        output
    );
}

#[test]
fn test_cli_delta_contract() {
    let mut cmd = Command::cargo_bin("twili").expect("twili binary should exist");
    cmd.arg("delta");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("Deltas de Configuración del Sistema"));
}

#[test]
fn test_cli_doctor_json_contract() {
    let mut cmd = Command::cargo_bin("twili").expect("twili binary should exist");
    let output = cmd.args(["doctor", "--json"]).output().expect("doctor --json runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value =
        serde_json::from_str(stdout.trim()).expect("doctor --json must emit valid JSON");
    assert!(parsed.get("total").and_then(|v| v.as_u64()).is_some());
    assert!(parsed.get("ok").and_then(|v| v.as_u64()).is_some());
    assert!(parsed.get("failed").and_then(|v| v.as_u64()).is_some());
    assert!(parsed.get("checks").and_then(|v| v.as_array()).is_some());
}

#[test]
fn test_cli_delta_json_contract() {
    let mut cmd = Command::cargo_bin("twili").expect("twili binary should exist");
    cmd.args(["delta", "--json"]).assert().success();
    let output = Command::cargo_bin("twili")
        .unwrap()
        .args(["delta", "--json"])
        .output()
        .expect("delta --json runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value =
        serde_json::from_str(stdout.trim()).expect("delta --json must emit valid JSON");
    assert!(parsed.get("synced_dotfiles").and_then(|v| v.as_u64()).is_some());
    assert!(parsed.get("missing_dotfiles").and_then(|v| v.as_u64()).is_some());
    assert!(parsed.get("divergent_dotfiles").and_then(|v| v.as_u64()).is_some());
    assert!(parsed.get("has_changes").and_then(|v| v.as_bool()).is_some());
}

#[test]
fn test_cli_invalid_subcommand() {
    let mut cmd = Command::cargo_bin("twili").expect("twili binary should exist");
    cmd.arg("nonexistent_subcommand")
        .assert()
        .failure()
        .stderr(predicate::str::contains("error: unrecognized subcommand"));
}

#[test]
fn test_no_hardcoded_twili_repo_paths_in_units_and_scripts() {
    let dirs = [
        "packaging/polkit",
        "privileged",
        "../twili-dots/systemd/user",
        "../twili-dots/hyprland/binds",
    ];
    for dir in dirs.into_iter().filter(|d| std::path::Path::new(d).is_dir()) {
        for entry in std::fs::read_dir(dir).expect("failed to read dir").flatten() {
            let path = entry.path();
            if path.is_file() {
                let content = std::fs::read_to_string(&path).expect("failed to read file");
                assert!(
                    !content.contains("/Twili/"),
                    "File {} must not hardcode /Twili/ repo path",
                    path.display()
                );
            }
        }
    }
}
