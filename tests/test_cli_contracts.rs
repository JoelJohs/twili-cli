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
fn test_cli_invalid_subcommand() {
    let mut cmd = Command::cargo_bin("twili").expect("twili binary should exist");
    cmd.arg("nonexistent_subcommand")
        .assert()
        .failure()
        .stderr(predicate::str::contains("error: unrecognized subcommand"));
}

#[test]
fn test_no_hardcoded_twili_repo_paths_in_units_and_scripts() {
    let dirs = ["src/systemd/user", "src/hyprland/files/binds"];
    for dir in dirs {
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
