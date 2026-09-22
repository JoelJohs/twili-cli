from pathlib import Path

from twili.utils.xdg import get_xdg_config_home, get_xdg_data_home


def test_get_xdg_config_home_with_env(monkeypatch):
    monkeypatch.setenv("XDG_CONFIG_HOME", "/custom/config")
    assert get_xdg_config_home() == Path("/custom/config")

def test_get_xdg_config_home_fallback(monkeypatch):
    monkeypatch.delenv("XDG_CONFIG_HOME", raising=False)
    monkeypatch.setenv("HOME", "/mock/home")
    assert get_xdg_config_home() == Path("/mock/home/.config")

def test_get_xdg_data_home_with_env(monkeypatch):
    monkeypatch.setenv("XDG_DATA_HOME", "/custom/data")
    assert get_xdg_data_home() == Path("/custom/data")

def test_get_xdg_data_home_fallback(monkeypatch):
    monkeypatch.delenv("XDG_DATA_HOME", raising=False)
    monkeypatch.setenv("HOME", "/mock/home")
    assert get_xdg_data_home() == Path("/mock/home/.local/share")
