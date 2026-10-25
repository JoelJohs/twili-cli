from unittest.mock import call, patch

import pytest

from twili.core.config import Manifest
from twili.modules.services import apply_services


def test_wallpaper_guard_service_unit_file():
    from pathlib import Path
    service_path = Path("src/systemd/user/twili-wallpaper-guard.service")
    assert service_path.exists()
    content = service_path.read_text(encoding="utf-8")
    assert "ExecStart=%h/Twili/.venv/bin/twili wallpaper watch" in content
    assert "uv run" not in content


@patch("twili.modules.services.run_command")
def test_apply_services(mock_run):

    mock_run.return_value = (0, "success", "")
    manifest = Manifest(
        services_user={
            "waybar": {"enabled": True, "active": True},
            "hyprpaper": {"enabled": False, "active": False},
        }
    )

    result = apply_services(manifest)
    assert result is True

    mock_run.assert_has_calls([
        call(["systemctl", "--user", "enable", "waybar"]),
        call(["systemctl", "--user", "start", "waybar"]),
        call(["systemctl", "--user", "disable", "hyprpaper"]),
        call(["systemctl", "--user", "stop", "hyprpaper"]),
    ], any_order=True)


@patch("twili.modules.services.run_command")
def test_apply_services_propagates_failure(mock_run):
    mock_run.return_value = (1, "", "Failed to start unit")
    manifest = Manifest(
        services_user={
            "waybar": {"enabled": True, "active": True},
        }
    )

    result = apply_services(manifest)
    assert result is False


@pytest.mark.integration
def test_apply_services_real_systemd():
    """Integration test: exercise real systemd --user service lifecycle.

    This test installs a harmless oneshot unit (ExecStart=/usr/bin/true),
    enables + starts it, verifies the state, then cleans up completely.
    It touches ~/.config/systemd/user/ — only run in environments where
    that is acceptable (developer machine, not shared CI without systemd).
    """
    import shutil
    import subprocess
    from pathlib import Path

    SERVICE_NAME = "twili-test-dummy"
    UNIT_FILE = Path(__file__).resolve().parent.parent / "fixtures" / f"{SERVICE_NAME}.service"
    USER_UNIT_DIR = Path.home() / ".config" / "systemd" / "user"
    DEST = USER_UNIT_DIR / f"{SERVICE_NAME}.service"

    # ── Guard: skip if systemd --user is not reachable ──────────────────
    r = subprocess.run(
        ["systemctl", "--user", "status"],
        capture_output=True, text=True,
    )
    if r.returncode != 0:
        pytest.skip("systemctl --user not available in this environment")

    # ── Guard: fixture file must exist ──────────────────────────────────
    assert UNIT_FILE.exists(), f"Fixture missing: {UNIT_FILE}"

    # ── Setup: install the unit file ────────────────────────────────────
    USER_UNIT_DIR.mkdir(parents=True, exist_ok=True)
    shutil.copy2(UNIT_FILE, DEST)

    try:
        # Reload so systemd sees the new unit
        subprocess.run(
            ["systemctl", "--user", "daemon-reload"],
            check=True, capture_output=True, text=True,
        )

        # ── BEFORE: capture initial state ───────────────────────────────
        r_active_before = subprocess.run(
            ["systemctl", "--user", "is-active", SERVICE_NAME],
            capture_output=True, text=True,
        )
        r_enabled_before = subprocess.run(
            ["systemctl", "--user", "is-enabled", SERVICE_NAME],
            capture_output=True, text=True,
        )
        state_active_before = r_active_before.stdout.strip()
        state_enabled_before = r_enabled_before.stdout.strip()

        assert state_active_before in ("inactive", "not-found"), (
            f"Expected inactive/not-found before, got: {state_active_before!r}"
        )
        assert state_enabled_before in ("disabled", "not-found"), (
            f"Expected disabled/not-found before, got: {state_enabled_before!r}"
        )

        # ── ACT: invoke the real apply_services ─────────────────────────
        manifest = Manifest(
            services_user={
                SERVICE_NAME: {"enabled": True, "active": True},
            }
        )
        apply_services(manifest)

        # ── AFTER: capture state post-apply ─────────────────────────────
        r_active_after = subprocess.run(
            ["systemctl", "--user", "is-active", SERVICE_NAME],
            capture_output=True, text=True,
        )
        r_enabled_after = subprocess.run(
            ["systemctl", "--user", "is-enabled", SERVICE_NAME],
            capture_output=True, text=True,
        )
        state_active_after = r_active_after.stdout.strip()
        state_enabled_after = r_enabled_after.stdout.strip()

        assert state_active_after == "active", (
            f"Expected active after apply_services, got: {state_active_after!r}"
        )
        assert state_enabled_after == "enabled", (
            f"Expected enabled after apply_services, got: {state_enabled_after!r}"
        )

        # ── Store evidence for later collection ─────────────────────────
        test_apply_services_real_systemd._evidence = {
            "before": {
                "is-active": state_active_before,
                "is-enabled": state_enabled_before,
            },
            "after": {
                "is-active": state_active_after,
                "is-enabled": state_enabled_after,
            },
        }

    finally:
        # ── Cleanup: stop, disable, remove unit, reload ─────────────────
        subprocess.run(
            ["systemctl", "--user", "stop", SERVICE_NAME],
            capture_output=True, text=True,
        )
        subprocess.run(
            ["systemctl", "--user", "disable", SERVICE_NAME],
            capture_output=True, text=True,
        )
        DEST.unlink(missing_ok=True)
        subprocess.run(
            ["systemctl", "--user", "daemon-reload"],
            check=True, capture_output=True, text=True,
        )
