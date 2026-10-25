"""Unit tests for Quickshell shell component declaration and structure."""

from pathlib import Path
import tomllib
import pytest

from twili.modules.dotfiles import get_repo_root


def test_packages_toml_contains_quickshell():
    repo_root = get_repo_root()
    packages_path = repo_root / "packages.toml"
    assert packages_path.exists()

    with open(packages_path, "rb") as f:
        data = tomllib.load(f)

    assert "quickshell" in data.get("packages", {}).get("pacman", {})
    assert "quickshell" in data.get("dotfiles", {})
    qs_dotfile = data["dotfiles"]["quickshell"]
    assert qs_dotfile["source"] == "src/quickshell/files"
    assert qs_dotfile["target"] == "$XDG_CONFIG_HOME/quickshell"


def test_quickshell_manifest_valid():
    repo_root = get_repo_root()
    manifest_path = repo_root / "src" / "quickshell" / "manifest.toml"
    assert manifest_path.exists()

    with open(manifest_path, "rb") as f:
        data = tomllib.load(f)

    assert data.get("schema_version") == 1
    assert data.get("component", {}).get("id") == "quickshell"


def test_quickshell_files_exist():
    repo_root = get_repo_root()
    files_dir = repo_root / "src" / "quickshell" / "files"
    assert files_dir.exists()

    expected_files = ["shell.qml", "Bar.qml", "Theme.qml", "Clock.qml", "Workspaces.qml", "qmldir"]
    for f in expected_files:
        p = files_dir / f
        assert p.exists(), f"Expected file {f} is missing in {files_dir}"
        assert p.stat().st_size > 0, f"File {f} is empty"


def test_theme_has_no_polling_timer():
    repo_root = get_repo_root()
    theme_qml = (repo_root / "src" / "quickshell" / "files" / "Theme.qml").read_text(encoding="utf-8")
    assert "Timer" not in theme_qml, "Theme.qml must be event-driven via FileView, without polling Timers"
    assert "FileView" in theme_qml
    assert "watchChanges: true" in theme_qml


def test_clock_has_single_timer():
    repo_root = get_repo_root()
    clock_qml = (repo_root / "src" / "quickshell" / "files" / "Clock.qml").read_text(encoding="utf-8")
    assert clock_qml.count("Timer {") == 1, "Clock.qml must have exactly one Timer"


def test_bar_has_fixed_layer_and_input_mask():
    repo_root = get_repo_root()
    bar_qml = (repo_root / "src" / "quickshell" / "files" / "Bar.qml").read_text(encoding="utf-8")
    assert "PanelWindow" in bar_qml
    assert "exclusiveZone: 36" in bar_qml
    assert "height: 36" in bar_qml
    assert "mask: Region" in bar_qml
    assert 'WlrLayershell.namespace: "twili:bar"' in bar_qml


def test_workspaces_connected_to_hyprland_ipc():
    repo_root = get_repo_root()
    ws_qml = (repo_root / "src" / "quickshell" / "files" / "Workspaces.qml").read_text(encoding="utf-8")
    assert "Quickshell.Hyprland" in ws_qml
    assert "Hyprland.monitorFor" in ws_qml
    assert 'Hyprland.dispatch("workspace "' in ws_qml
    assert "Timer" not in ws_qml, "Workspaces.qml must not use polling Timers"
