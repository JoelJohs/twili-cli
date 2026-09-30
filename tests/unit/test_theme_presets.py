import pytest
from twili.modules.theme_presets import PRESETS, get_preset, apply_preset


def test_presets_catalog():
    expected_names = {
        "auto",
        "dark",
        "light",
        "pastel",
        "solid",
        "cappuccino",
        "mocha",
        "nord",
        "dracula",
        "gruvbox",
    }
    assert set(PRESETS.keys()) == expected_names


def test_get_preset_invalid():
    with pytest.raises(ValueError, match="desconocido"):
        get_preset("cyberpunk_neon")


def test_apply_presets_distinct_colors(tmp_path, monkeypatch):
    monkeypatch.setenv("XDG_STATE_HOME", str(tmp_path / "state"))
    monkeypatch.setenv("XDG_CONFIG_HOME", str(tmp_path / "config"))

    # Mock matugen color to produce distinct colors or use preset seeds
    def mock_run_command(cmd):
        if cmd[0] == "matugen" and cmd[1] == "color":
            seed = cmd[3]
            mode = cmd[5]
            return 0, f'{{"is_dark_mode": {str(mode == "dark").lower()}, "colors": {{"primary": {{"color": "{seed}"}}, "surface": {{"color": "#111111"}}, "background": {{"color": "#000000"}}, "on_surface": {{"color": "#ffffff"}}}}}}', ""
        return 0, "", ""

    monkeypatch.setattr("twili.modules.theme.run_command", mock_run_command)

    static_presets = [
        "dark",
        "light",
        "pastel",
        "solid",
        "cappuccino",
        "mocha",
        "nord",
        "dracula",
        "gruvbox",
    ]
    seen_primaries = set()
    for name in static_presets:
        state, err = apply_preset(name, reload_components=False)
        assert state is not None
        assert err == ""
        assert state.preset == name
        primary = state.colors["primary"]
        assert primary not in seen_primaries, f"Color {primary} duplicated in preset {name}"
        seen_primaries.add(primary)

    assert len(seen_primaries) == len(static_presets)
