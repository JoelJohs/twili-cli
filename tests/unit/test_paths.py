import os
from pathlib import Path
from unittest import mock

import pytest

from twili.core.paths import get_xdg_state_home


def test_get_xdg_state_home_default(monkeypatch):
    monkeypatch.delenv("XDG_STATE_HOME", raising=False)
    monkeypatch.setenv("HOME", "/tmp/dummy_home")

    state_home = get_xdg_state_home()
    assert state_home == Path("/tmp/dummy_home/.local/state")


def test_get_xdg_state_home_custom(monkeypatch):
    custom_path = "/tmp/custom_state"
    monkeypatch.setenv("XDG_STATE_HOME", custom_path)

    state_home = get_xdg_state_home()
    assert state_home == Path(custom_path)
