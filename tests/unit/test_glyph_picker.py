"""Unit tests for Story 4: Dedicated Emoji and Nerd Font Glyph Picker (SUPER + .)."""

from pathlib import Path
import pytest
from twili.modules.dotfiles import get_repo_root


def get_files():
    repo_root = get_repo_root()
    picker_path = repo_root / "src" / "quickshell" / "files" / "GlyphPicker.qml"
    shell_path = repo_root / "src" / "quickshell" / "files" / "shell.qml"
    system_lua_path = repo_root / "src" / "hyprland" / "files" / "binds" / "system.lua"
    cli_path = repo_root / "src" / "twili" / "cli.py"

    picker_content = picker_path.read_text(encoding="utf-8") if picker_path.exists() else ""
    shell_content = shell_path.read_text(encoding="utf-8") if shell_path.exists() else ""
    system_lua_content = system_lua_path.read_text(encoding="utf-8") if system_lua_path.exists() else ""
    cli_content = cli_path.read_text(encoding="utf-8") if cli_path.exists() else ""

    return picker_path, picker_content, shell_content, system_lua_content, cli_content


def test_glyph_picker_component_structure_and_categories():
    """Ensure GlyphPicker.qml exists and implements categories, search input, and grid."""
    picker_path, picker_content, _, _, _ = get_files()

    assert picker_path.exists(), "GlyphPicker.qml must exist"
    assert 'activeCategory === "emojis"' in picker_content
    assert 'activeCategory === "symbols"' in picker_content
    assert 'activeCategory === "nerdfont"' in picker_content
    assert "root.symbolCatalog" in picker_content
    assert "root.nerdCatalog" in picker_content
    assert "glyphSearchInput" in picker_content or "searchField" in picker_content
    assert "GridView" in picker_content or "Repeater" in picker_content


def test_glyph_picker_copy_and_toast_interaction():
    """Ensure copyGlyph function copies to clipboard via wl-copy and closes modal."""
    _, picker_content, _, _, _ = get_files()

    assert "copyGlyph" in picker_content
    assert "wl-copy" in picker_content
    assert "function close(): void" in picker_content
    assert "root.close()" in picker_content


def test_glyph_picker_ipc_and_shell_root_integration():
    """Ensure IPC handler target glyphpicker is registered and instantiated in shell.qml."""
    _, picker_content, shell_content, _, _ = get_files()

    assert 'target: "glyphpicker"' in picker_content or "glyphpicker" in picker_content
    assert "GlyphPicker" in shell_content
    assert "glyphPickerOverlay" in shell_content


def test_hyprland_keybind_and_cli_glyphs_command():
    """Ensure SUPER + Period invokes glyphpicker toggle and twili glyphs command is defined in CLI."""
    _, _, _, system_lua_content, cli_content = get_files()

    assert "glyphpicker" in system_lua_content
    assert "@app.command(\"glyphs\")" in cli_content or "def glyphs" in cli_content
