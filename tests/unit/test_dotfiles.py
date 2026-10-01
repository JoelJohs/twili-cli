from unittest.mock import patch

from twili.modules.dotfiles import apply_dotfiles, apply_fragments


@patch("twili.modules.dotfiles.get_xdg_config_home")
def test_apply_dotfiles_symlink(mock_config_home, tmp_path):
    # Setup mock xdg_config_home
    mock_home = tmp_path / "config_home"
    mock_home.mkdir()
    mock_config_home.return_value = mock_home
    
    # Setup fake repo directory
    repo_dir = tmp_path / "repo"
    repo_dir.mkdir()
    hypr_source = repo_dir / "config" / "hypr"
    hypr_source.mkdir(parents=True)
    
    dotfiles_config = {
        "hyprland": {
            "source": "config/hypr",
            "target": "$XDG_CONFIG_HOME/hypr"
        }
    }
    
    with patch("twili.modules.dotfiles.Path.cwd", return_value=repo_dir):
        apply_dotfiles(dotfiles_config)
    
    # Check that symlink was created correctly
    target_path = mock_home / "hypr"
    assert target_path.is_symlink()
    assert target_path.resolve() == hypr_source.resolve()


@patch("twili.modules.dotfiles.get_xdg_config_home")
def test_apply_dotfiles_delta_format_and_broken_symlink(mock_config_home, tmp_path):
    mock_home = tmp_path / "config_home"
    mock_home.mkdir()
    mock_config_home.return_value = mock_home

    repo_dir = tmp_path / "repo"
    repo_dir.mkdir()
    hypr_conf_source = repo_dir / "config" / "hypr" / "hyprland.conf"
    hypr_conf_source.parent.mkdir(parents=True)
    hypr_conf_source.write_text("test config")

    target_path = mock_home / "hypr" / "hyprland.conf"
    target_path.parent.mkdir(parents=True)
    # Create broken symlink to test replacement
    target_path.symlink_to(repo_dir / "nonexistent.conf")
    assert target_path.is_symlink()

    delta_dotfiles = {
        "$XDG_CONFIG_HOME/hypr/hyprland.conf": "config/hypr/hyprland.conf"
    }

    with patch("twili.modules.dotfiles.Path.cwd", return_value=repo_dir):
        apply_dotfiles(delta_dotfiles)

    assert target_path.is_symlink()
    assert target_path.resolve() == hypr_conf_source.resolve()

    
def test_apply_dotfiles_fragments(tmp_path):
    """Integration test: fragment regeneration preserves the fixed config file.

    Scenario (hybrid pattern):
      - ``hyprland.conf`` is the human-edited config that contains a
        ``source = colors.conf`` directive.
      - ``colors.conf`` is the auto-generated fragment that gets rewritten
        on every theme change.
      - After calling ``apply_fragments()``, the fixed file must be byte-
        identical (user edits survive), while the fragment must contain the
        newly generated content.
    """
    import hashlib

    # ── 1. Setup: create the directory structure under tmp_path ──────────
    config_dir = tmp_path / "config" / "hypr"
    config_dir.mkdir(parents=True)

    # The "fixed" main config file — simulates a symlink target in the repo
    # that the user has manually edited.
    hyprland_conf = config_dir / "hyprland.conf"
    fixed_content = (
        "monitor = , preferred, auto, 1\n"
        "source = colors.conf\n"          # <-- the include directive
        "# My custom gap setting\n"        # <-- unique user edit
        "general.gaps_in = 5\n"
    )
    hyprland_conf.write_text(fixed_content, encoding="utf-8")

    # The fragment file — initially empty (or stale from a previous theme)
    colors_conf = config_dir / "colors.conf"
    colors_conf.write_text("", encoding="utf-8")

    # Snapshot the fixed file before regeneration
    fixed_hash_before = hashlib.sha256(
        hyprland_conf.read_bytes()
    ).hexdigest()

    # ── 2. Act: regenerate only the fragment ────────────────────────────
    new_color_content = (
        "$background = #1e1e2e\n"
        "$foreground = #cdd6f4\n"
        "$accent = #89b4fa\n"
    )
    fragments_config = {
        "colors": {
            "target": str(colors_conf),
            "content": new_color_content,
        }
    }
    apply_fragments(fragments_config)

    # ── 3. Assert: fixed file is byte-identical (user edits survived) ───
    fixed_hash_after = hashlib.sha256(
        hyprland_conf.read_bytes()
    ).hexdigest()
    assert fixed_hash_before == fixed_hash_after, (
        "hyprland.conf was modified by apply_fragments — user edits lost!"
    )
    # Double-check the exact content too (defense in depth)
    assert hyprland_conf.read_text(encoding="utf-8") == fixed_content

    # ── 4. Assert: fragment was overwritten with the new content ────────
    assert colors_conf.read_text(encoding="utf-8") == new_color_content

    # ── 5. Assert: the source directive in the fixed file still points
    #          to the fragment file (the relationship is intact) ──────────
    fixed_lines = hyprland_conf.read_text(encoding="utf-8").splitlines()
    source_directives = [
        ln.strip() for ln in fixed_lines if ln.strip().startswith("source")
    ]
    assert len(source_directives) == 1
    assert "colors.conf" in source_directives[0]


def test_quickshell_dotfile_declared_and_valid():
    import tomllib
    from pathlib import Path

    repo_root = Path(__file__).resolve().parent.parent.parent
    manifest_path = repo_root / "packages.toml"
    with open(manifest_path, "rb") as f:
        data = tomllib.load(f)

    dotfiles = data.get("dotfiles", {})
    assert "quickshell" in dotfiles, "packages.toml debe declarar [dotfiles.quickshell]"
    qs_entry = dotfiles["quickshell"]
    assert qs_entry.get("source") == "src/quickshell/files/shell.qml"
    assert qs_entry.get("target") == "$XDG_CONFIG_HOME/quickshell/shell.qml"

    qml_file = repo_root / qs_entry["source"]
    assert qml_file.is_file(), f"El archivo QML no existe: {qml_file}"
    content = qml_file.read_text(encoding="utf-8")
    assert "/home/" not in content, "No debe haber rutas hardcodeadas con /home/ en el QML"
    assert "FileView" in content
    assert "watchChanges: true" in content or "watchChanges" in content
    assert "colors.json" in content
    assert "background" in content
    assert "primary" in content
