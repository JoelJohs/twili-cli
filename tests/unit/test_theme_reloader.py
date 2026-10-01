import pytest
from pathlib import Path
from twili.modules.theme import ThemeState
from twili.modules.theme_reloader import (
    reload_hyprland,
    reload_kitty,
    reload_gtk,
    reload_fish,
    reload_all_components,
)


def test_reload_hyprland(monkeypatch):
    calls = []

    def mock_run_command(cmd):
        calls.append(cmd)
        return 0, "ok", ""

    monkeypatch.setattr("twili.modules.theme_reloader.run_command", mock_run_command)
    monkeypatch.setattr("shutil.which", lambda bin: f"/usr/bin/{bin}")

    success = reload_hyprland()
    assert success is True
    assert ["hyprctl", "reload"] in calls


def test_reload_kitty(monkeypatch, tmp_path):
    calls = []

    def mock_run_command(cmd):
        calls.append(cmd)
        return 0, "", ""

    monkeypatch.setattr("twili.modules.theme_reloader.run_command", mock_run_command)
    monkeypatch.setattr("shutil.which", lambda bin: f"/usr/bin/{bin}")
    monkeypatch.setenv("KITTY_LISTEN_ON", "unix:/tmp/mykitty")

    dummy_kitty_conf = tmp_path / "colors.conf"
    dummy_kitty_conf.write_text("dummy")

    success = reload_kitty(dummy_kitty_conf)
    assert success is True
    assert ["kitty", "@", "--to", "unix:/tmp/mykitty", "set-colors", "--all", str(dummy_kitty_conf.resolve())] in calls


def test_find_kitty_sockets_abstract(monkeypatch, tmp_path):
    fake_proc_unix = tmp_path / "proc_net_unix"
    fake_proc_unix.write_text(
        "00000000cd4eb11b: 00000002 00000000 00010000 0001 01 29659 @mykitty-1234\n"
        "00000000cd4eb11c: 00000002 00000000 00010000 0001 01 29660 /tmp/other.sock\n"
    )

    monkeypatch.delenv("KITTY_LISTEN_ON", raising=False)
    from twili.modules.theme_reloader import find_kitty_sockets
    
    socks = find_kitty_sockets(proc_net_path=fake_proc_unix)
    assert "unix:@mykitty-1234" in socks


def test_reload_gtk(monkeypatch):
    calls = []

    def mock_run_command(cmd):
        calls.append(cmd)
        return 0, "", ""

    monkeypatch.setattr("twili.modules.theme_reloader.run_command", mock_run_command)
    monkeypatch.setattr("shutil.which", lambda bin: f"/usr/bin/{bin}")

    success = reload_gtk("dark")
    assert success is True
    assert [
        "gsettings",
        "set",
        "org.gnome.desktop.interface",
        "color-scheme",
        "prefer-dark",
    ] in calls

    reload_gtk("light")
    assert [
        "gsettings",
        "set",
        "org.gnome.desktop.interface",
        "color-scheme",
        "prefer-light",
    ] in calls


def test_reload_fish(monkeypatch, tmp_path):
    calls = []

    def mock_run_command(cmd):
        calls.append(cmd)
        return 0, "", ""

    monkeypatch.setattr("twili.modules.theme_reloader.run_command", mock_run_command)
    monkeypatch.setattr("shutil.which", lambda bin: f"/usr/bin/{bin}")

    dummy_fish_conf = tmp_path / "colors.fish"
    dummy_fish_conf.write_text("# dummy")

    success = reload_fish(dummy_fish_conf)
    assert success is True
    assert ["fish", "-c", f"source {dummy_fish_conf.resolve()}"] in calls


def test_reload_all_components_graceful(monkeypatch):
    # Simula que nada está instalado o todo falla
    def mock_run_command(cmd):
        return 1, "", "Cannot connect to socket"

    monkeypatch.setattr("twili.modules.theme_reloader.run_command", mock_run_command)

    state = ThemeState(
        version=1,
        mode="dark",
        mode_override="auto",
        preset="auto",
        wallpaper_path=None,
        timestamp="",
        colors={},
    )

    results = reload_all_components(state)
    assert isinstance(results, dict)
    assert "hyprland" in results
    assert "kitty" in results
    assert "gtk" in results
