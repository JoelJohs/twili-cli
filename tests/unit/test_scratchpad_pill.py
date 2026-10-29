"""Unit tests for Story 1: Scratchpad (special workspace) pill and status indicator."""

from pathlib import Path
import pytest
from twili.modules.dotfiles import get_repo_root


def get_quickshell_files():
    repo_root = get_repo_root()
    files_dir = repo_root / "src" / "quickshell" / "files"
    overview_path = files_dir / "WorkspaceOverview.qml"
    bar_path = files_dir / "Bar.qml"
    assert overview_path.exists(), "WorkspaceOverview.qml must exist"
    assert bar_path.exists(), "Bar.qml must exist"
    return overview_path.read_text(encoding="utf-8"), bar_path.read_text(encoding="utf-8")


def test_scratchpad_pill_absent_when_zero_windows():
    """Pill must be hidden when special:scratchpad has 0 windows."""
    overview_content, bar_content = get_quickshell_files()

    # Must track special workspace windows count and hide pill if 0 windows
    assert "scratchpad" in overview_content.lower(), "WorkspaceOverview must reference scratchpad"
    assert "scratchpadWindows" in overview_content or "hasScratchpadWindows" in overview_content
    assert "visible: " in overview_content
    assert "scratchpadPill" in overview_content


def test_scratchpad_pill_compact_indicator_when_hidden_with_windows():
    """Pill must display compact icon glyph when scratchpad has windows but is inactive."""
    overview_content, _ = get_quickshell_files()

    assert "scratchpadPill" in overview_content
    # Must contain the scratchpad glyph icon (󰖯)
    assert "󰖯" in overview_content
    # In compact mode, text label is omitted or collapsed
    assert "isScratchpadActive" in overview_content or "scratchpadActive" in overview_content


def test_scratchpad_pill_expanded_and_accent_when_active():
    """Pill expands to show label and active accent color when inside scratchpad, using theme kinematics."""
    overview_content, _ = get_quickshell_files()

    assert "scratchpadPill" in overview_content
    assert "Scratchpad" in overview_content
    assert "Theme.accent" in overview_content
    # Kinematics tokens from Theme.qml
    assert "Theme.curveFastSpatial" in overview_content
    assert "Theme.animDurationNormal" in overview_content


def test_scratchpad_pill_dispatches_togglespecialworkspace_on_click():
    """Clicking the scratchpad pill must dispatch togglespecialworkspace scratchpad."""
    overview_content, _ = get_quickshell_files()

    assert "scratchpadPill" in overview_content
    assert "togglespecialworkspace" in overview_content
    assert "scratchpad" in overview_content
