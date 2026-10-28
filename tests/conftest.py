import pytest


@pytest.fixture(autouse=True)
def isolate_xdg_state(tmp_path, monkeypatch):
    state_dir = tmp_path / "state"
    state_dir.mkdir(parents=True, exist_ok=True)
    monkeypatch.setenv("XDG_STATE_HOME", str(state_dir))


@pytest.fixture(autouse=True)
def prevent_real_privileged_execution(monkeypatch):
    """Protección de seguridad: evita que ningún test automatizado invoque comandos privilegiados en vivo."""
    import subprocess
    from unittest.mock import MagicMock

    orig_run = subprocess.run

    def safe_run(cmd, *args, **kwargs):
        if isinstance(cmd, list) and len(cmd) > 0 and cmd[0] in ("sudo", "pacman", "paru", "btrfs"):
            res = MagicMock()
            res.returncode = 0
            res.stdout = ""
            res.stderr = ""
            return res
        return orig_run(cmd, *args, **kwargs)

    monkeypatch.setattr(subprocess, "run", safe_run)


