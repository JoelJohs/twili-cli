import pytest

from twili.modules.delta import (
    DeltaSet,
    PackagesState,
    ServicesState,
    StateRecord,
)


def test_packages_state_defaults():
    pkgs = PackagesState()
    assert pkgs.pacman == []
    assert pkgs.aur == []


def test_services_state_defaults():
    svcs = ServicesState()
    assert svcs.user == []


def test_state_record_roundtrip():
    record = StateRecord(
        schema_version=1,
        last_applied="2026-09-24T12:00:00Z",
        manifest_hash="a" * 64,
        packages=PackagesState(
            pacman=["hyprland", "kitty"],
            aur=["skwd-wall"],
        ),
        services=ServicesState(
            user=["skwd-daemon.service"],
        ),
        dotfiles={"/home/user/.config/kitty/kitty.conf": "dotfiles/kitty/kitty.conf"},
    )

    data = record.to_dict()
    assert data["schema_version"] == 1
    assert data["last_applied"] == "2026-09-24T12:00:00Z"
    assert data["manifest_hash"] == "a" * 64
    assert data["packages"]["pacman"] == ["hyprland", "kitty"]
    assert data["packages"]["aur"] == ["skwd-wall"]
    assert data["services"]["user"] == ["skwd-daemon.service"]
    assert "/home/user/.config/kitty/kitty.conf" in data["dotfiles"]

    restored = StateRecord.from_dict(data)
    assert restored.schema_version == record.schema_version
    assert restored.last_applied == record.last_applied
    assert restored.manifest_hash == record.manifest_hash
    assert restored.packages.pacman == record.packages.pacman
    assert restored.packages.aur == record.packages.aur
    assert restored.services.user == record.services.user
    assert restored.dotfiles == record.dotfiles


def test_delta_set_empty():
    delta = DeltaSet()
    assert not delta.has_changes()
    assert not delta.requires_privileged()

    summary = delta.summary()
    assert summary["has_changes"] is False
    assert summary["requires_privileged"] is False


def test_delta_set_user_only_changes():
    delta = DeltaSet(
        new_services=["skwd-daemon.service"],
        modified_dotfiles={"/home/user/.config/hypr/hyprland.conf": "dotfiles/hypr/hyprland.conf"},
    )
    assert delta.has_changes()
    assert not delta.requires_privileged()

    summary = delta.summary()
    assert summary["has_changes"] is True
    assert summary["requires_privileged"] is False
    assert summary["services"]["new_user"] == ["skwd-daemon.service"]


def test_delta_set_privileged_changes():
    delta_pacman = DeltaSet(new_pacman=["ripgrep"])
    assert delta_pacman.has_changes()
    assert delta_pacman.requires_privileged()

    delta_aur = DeltaSet(new_aur=["skwd-wall"])
    assert delta_aur.has_changes()
    assert delta_aur.requires_privileged()


def test_compute_delta_no_changes():
    from twili.core.config import Manifest
    from twili.modules.delta import compute_delta

    state = StateRecord(
        packages=PackagesState(pacman=["hyprland"], aur=["skwd-wall"]),
        services=ServicesState(user=["skwd-daemon.service"]),
        dotfiles={"/target": "/source"},
    )
    manifest = Manifest(
        packages_pacman={"hyprland": "latest"},
        packages_aur={"skwd-wall": "latest"},
        services_user={"skwd-daemon.service": {}},
    )
    manifest.dotfiles = {"/target": "/source"}

    delta = compute_delta(manifest, state)
    assert not delta.has_changes()
    assert not delta.requires_privileged()


def test_compute_delta_with_additions_and_removals():
    from twili.core.config import Manifest
    from twili.modules.delta import compute_delta

    state = StateRecord(
        packages=PackagesState(pacman=["hyprland", "old-pkg"], aur=[]),
        services=ServicesState(user=[]),
    )
    manifest = Manifest(
        packages_pacman={"hyprland": "latest", "ripgrep": "latest"},
        packages_aur={"skwd-wall": "latest"},
        services_user={"skwd-daemon.service": {}},
    )

    delta = compute_delta(manifest, state)
    assert delta.has_changes()
    assert delta.requires_privileged()
    assert delta.new_pacman == ["ripgrep"]
    assert delta.removed_pacman == ["old-pkg"]
    assert delta.new_aur == ["skwd-wall"]
    assert delta.new_services == ["skwd-daemon.service"]


def test_save_and_load_state_record_atomic(tmp_path, monkeypatch):
    from unittest.mock import patch
    from twili.modules.delta import load_state_record, save_state_record

    target_file = tmp_path / "state.json"
    record = StateRecord(
        schema_version=1,
        last_applied="2026-09-24T12:00:00Z",
        packages=PackagesState(pacman=["hyprland"]),
    )

    replace_called = False
    real_replace = __import__("os").replace

    def tracked_replace(src, dst):
        nonlocal replace_called
        replace_called = True
        real_replace(src, dst)

    with patch("os.replace", side_effect=tracked_replace):
        save_state_record(record, target_file)

    assert target_file.is_file()
    assert replace_called is True

    loaded = load_state_record(target_file)
    assert loaded.packages.pacman == ["hyprland"]
    assert loaded.last_applied == "2026-09-24T12:00:00Z"


def test_load_state_record_missing_or_corrupt(tmp_path):
    from twili.modules.delta import load_state_record

    # Missing file
    nonexistent = tmp_path / "missing.json"
    res = load_state_record(nonexistent)
    assert res.schema_version == 1
    assert res.packages.pacman == []

    # Corrupt file
    corrupt = tmp_path / "corrupt.json"
    corrupt.write_text("{invalid json", encoding="utf-8")
    res_corrupt = load_state_record(corrupt)
    assert res_corrupt.schema_version == 1
    assert res_corrupt.packages.pacman == []


def test_compute_delta_identical_manifest_and_state_section_indexed():
    """TDD Rojo: un manifiesto y estado con los mismos dotfiles deben dar removed_dotfiles vacio."""
    from twili.core.config import Manifest
    from twili.modules.delta import compute_delta

    dotfiles_section_format = {
        "hypr_binds": {"source": "src/hyprland/files/binds", "target": "$XDG_CONFIG_HOME/hypr/binds"},
        "hypr_core": {"source": "src/hyprland/files/core", "target": "$XDG_CONFIG_HOME/hypr/core"},
    }
    state = StateRecord(
        packages=PackagesState(pacman=["hyprland"], aur=[]),
        services=ServicesState(user=[]),
        dotfiles=dotfiles_section_format,
    )
    manifest = Manifest(
        packages_pacman={"hyprland": "latest"},
        packages_aur={},
        services_user={},
    )
    manifest.dotfiles = dotfiles_section_format

    delta = compute_delta(manifest, state)
    assert delta.removed_dotfiles == []
    assert delta.modified_dotfiles == {}


def test_compute_delta_sc_007a_retained_dotfile_never_removed():
    """SC-007(a): Un dotfile que sigue en el manifiesto NUNCA se retira, y la identidad
    entre estado y deseado es consistente sin importar el nombre de seccion."""
    from twili.core.config import Manifest
    from twili.modules.delta import compute_delta

    # State recorded with section names
    state_dotfiles = {
        "hypr_binds": {"source": "src/hyprland/files/binds", "target": "$XDG_CONFIG_HOME/hypr/binds"},
        "legacy_widget": {"source": "src/quickshell/files/legacy.qml", "target": "$XDG_CONFIG_HOME/quickshell/shell.qml"},
        "kitty": {"source": "src/kitty/files/kitty.conf", "target": "$XDG_CONFIG_HOME/kitty/kitty.conf"},
    }
    state = StateRecord(
        dotfiles=state_dotfiles,
    )
    # Manifest retains hypr_binds (under new section key) and kitty, but drops legacy_widget
    manifest_dotfiles = {
        "hyprland_keybindings": {"source": "src/hyprland/files/binds", "target": "$XDG_CONFIG_HOME/hypr/binds"},
        "kitty_terminal": {"source": "src/kitty/files/kitty.conf", "target": "$XDG_CONFIG_HOME/kitty/kitty.conf"},
    }
    manifest = Manifest(packages_pacman={}, packages_aur={}, services_user={})
    manifest.dotfiles = manifest_dotfiles

    delta = compute_delta(manifest, state)
    # Retained dotfiles must NEVER be in removed_dotfiles
    assert "$XDG_CONFIG_HOME/hypr/binds" not in delta.removed_dotfiles
    assert "$XDG_CONFIG_HOME/kitty/kitty.conf" not in delta.removed_dotfiles
    # Only the dropped dotfile is in removed_dotfiles
    assert delta.removed_dotfiles == ["$XDG_CONFIG_HOME/quickshell/shell.qml"]
    # Retained unchanged dotfiles must not be in modified_dotfiles
    assert delta.modified_dotfiles == {}



