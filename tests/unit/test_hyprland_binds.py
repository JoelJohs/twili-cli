import re
from pathlib import Path
from twili.modules.dotfiles import get_repo_root


def test_hyprland_windows_lua_layout_args():
    """Ensure hl.dsp.layout calls in windows.lua have at most 1 argument."""
    repo_root = get_repo_root()
    windows_lua = repo_root / "src" / "hyprland" / "files" / "binds" / "windows.lua"
    assert windows_lua.exists()

    content = windows_lua.read_text(encoding="utf-8")

    # hl.dsp.layout takes at most 1 argument in Hyprland's Lua dispatcher API.
    # Passing multiple arguments like hl.dsp.layout("a", "b", "c") raises a runtime syntax error.
    layout_calls = re.findall(r'hl\.dsp\.layout\((.*?)\)', content)
    assert layout_calls, "Should find at least one hl.dsp.layout call"

    for call in layout_calls:
        # A single argument string will not have commas outside quotes
        # Or simply ensure no comma separating arguments
        assert "," not in call, f"hl.dsp.layout expects at most 1 argument, but got multiple: {call}"
