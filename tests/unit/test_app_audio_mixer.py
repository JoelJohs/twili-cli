"""Unit tests for Story 2: Per-app audio mixer in QuickSettings."""

from pathlib import Path
import pytest
from twili.modules.dotfiles import get_repo_root


def get_quicksettings_content():
    repo_root = get_repo_root()
    qs_path = repo_root / "src" / "quickshell" / "files" / "QuickSettings.qml"
    assert qs_path.exists(), "QuickSettings.qml must exist"
    return qs_path.read_text(encoding="utf-8")


def test_quicksettings_app_audio_streams_property():
    """Ensure appAudioStreams property exists and filters stream nodes with clean names and icons."""
    content = get_quicksettings_content()

    assert "appAudioStreams" in content, "Must declare appAudioStreams property"
    assert "isStream" in content, "Must filter streams using isStream"
    assert "getAppStreamName" in content or "appStreamName" in content
    assert "getAppStreamIcon" in content or "appStreamIcon" in content


def test_quicksettings_app_mixer_ui_section():
    """Ensure UI has a dedicated expandable app mixer section with repeaters and empty state."""
    content = get_quicksettings_content()

    assert "id: appMixerLayout" in content
    assert "model: root.appAudioStreams" in content
    assert "id: appMixerDelegate" in content
    assert "Sin aplicaciones emitiendo audio" in content


def test_quicksettings_app_volume_slider_interaction():
    """Ensure volume adjustment function exists for individual app streams."""
    content = get_quicksettings_content()

    assert "function setAppStreamVolume" in content
    assert "stream.audio.volume = clamped" in content


def test_quicksettings_app_mute_toggle_interaction():
    """Ensure mute toggle function exists for individual app streams."""
    content = get_quicksettings_content()

    assert "function toggleAppStreamMute" in content
    assert "stream.audio.muted = targetMute" in content


def test_quicksettings_app_grouping_by_application():
    """Ensure appAudioStreams consolidates multiple streams from the same application into a single card."""
    content = get_quicksettings_content()

    assert "appMap" in content, "Must consolidate streams by application name"
    assert "appMap[appName].nodes.push(n)" in content, "Each app group must accumulate its streams/nodes"
