"""Unit tests for Story 3: Continuous Kelvin slider for night light in DynamicIsland."""

from pathlib import Path
import pytest
from twili.modules.dotfiles import get_repo_root


def get_dynamic_island_content():
    repo_root = get_repo_root()
    di_path = repo_root / "src" / "quickshell" / "files" / "DynamicIsland.qml"
    assert di_path.exists(), "DynamicIsland.qml must exist"
    return di_path.read_text(encoding="utf-8")


def test_dynamic_island_kelvin_property_and_range():
    """Ensure nightLightKelvin property exists with range 3000 to 6500."""
    content = get_dynamic_island_content()

    assert "nightLightKelvin" in content, "Must declare nightLightKelvin property"
    # El clamp debe existir en la logica, no solo el literal en algun comentario
    assert "Math.max(3000, Math.min(6500" in content, "applyNightLightTemperature must clamp to 3000..6500"
    assert (
        "root.nightLightKelvin = Math.max(3000, Math.min(6500, k))" in content
    ), "The slider must write back a clamped 3000..6500 value"


def test_dynamic_island_kelvin_slider_ui_structure():
    """Ensure the night light card contains an interactive slider track and label."""
    content = get_dynamic_island_content()

    assert "id: kelvinSliderTrack" in content
    assert "id: kelvinSliderThumb" in content
    assert "Luz Nocturna" in content


def test_dynamic_island_apply_kelvin_temperature_backend():
    """Ensure applyNightLightTemperature function dispatches hyprsunset with target Kelvin."""
    content = get_dynamic_island_content()

    assert "function applyNightLightTemperature(k: int): void" in content
    assert 'hyprsunset -t " + clamped' in content, "hyprsunset must receive the clamped Kelvin value"


def test_dynamic_island_kill_nightlight_at_neutral_6500():
    """Ensure setting 6500K or disabling kills hyprsunset to free GPU resources."""
    content = get_dynamic_island_content()

    assert "pkill -x hyprsunset" in content
    assert "applyNightLightTemperature(6500)" in content, "Turning off must go through the 6500K path"
