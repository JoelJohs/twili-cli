from unittest.mock import patch

from twili.modules.dotfiles import (
    apply_dotfiles,
    apply_fragments,
    get_repo_root,
    remove_dotfile,
    remove_dotfiles,
)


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
    
    with patch("twili.modules.dotfiles.get_repo_root", return_value=repo_dir):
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

    with patch("twili.modules.dotfiles.get_repo_root", return_value=repo_dir):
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
    assert "Variants" in content
    assert "TopBar" in content
    assert "ScreenFrame" in content

    # Check theme module reactivity
    theme_file = repo_root / "src/quickshell/files/twili/theme/Theme.qml"
    assert theme_file.is_file()
    theme_content = theme_file.read_text(encoding="utf-8")
    assert "FileView" in theme_content
    assert "watchChanges: true" in theme_content or "watchChanges" in theme_content
    assert "colors.json" in theme_content
    assert "background" in theme_content
    assert "primary" in theme_content


@patch("twili.modules.dotfiles.get_xdg_config_home")
def test_remove_dotfile_safe_symlink_inside_repo(mock_config_home, tmp_path):
    mock_home = tmp_path / "config_home"
    mock_home.mkdir()
    mock_config_home.return_value = mock_home

    repo_root = tmp_path / "repo"
    repo_root.mkdir()
    source_file = repo_root / "config" / "hypr" / "hyprland.conf"
    source_file.parent.mkdir(parents=True)
    source_file.write_text("config")

    target_file = mock_home / "hypr" / "hyprland.conf"
    target_file.parent.mkdir(parents=True)
    target_file.symlink_to(source_file)

    target_str = "$XDG_CONFIG_HOME/hypr/hyprland.conf"
    success = remove_dotfile(target_str, repo_root=repo_root)

    assert success is True
    assert not target_file.exists()
    assert not target_file.is_symlink()
    assert source_file.exists()  # source file remains in repo


@patch("twili.modules.dotfiles.get_xdg_config_home")
def test_remove_dotfile_broken_symlink_inside_repo(mock_config_home, tmp_path):
    mock_home = tmp_path / "config_home"
    mock_home.mkdir()
    mock_config_home.return_value = mock_home

    repo_root = tmp_path / "repo"
    repo_root.mkdir()
    nonexistent_source = repo_root / "config" / "hypr" / "removed.conf"

    target_file = mock_home / "hypr" / "removed.conf"
    target_file.parent.mkdir(parents=True)
    target_file.symlink_to(nonexistent_source)

    target_str = "$XDG_CONFIG_HOME/hypr/removed.conf"
    success = remove_dotfile(target_str, repo_root=repo_root)

    assert success is True
    assert not target_file.is_symlink()


@patch("twili.modules.dotfiles.get_xdg_config_home")
def test_remove_dotfile_symlink_outside_repo(mock_config_home, tmp_path, capsys):
    mock_home = tmp_path / "config_home"
    mock_home.mkdir()
    mock_config_home.return_value = mock_home

    repo_root = tmp_path / "repo"
    repo_root.mkdir()

    outside_dir = tmp_path / "outside"
    outside_dir.mkdir()
    outside_file = outside_dir / "external.conf"
    outside_file.write_text("external")

    target_file = mock_home / "external.conf"
    target_file.symlink_to(outside_file)

    target_str = "$XDG_CONFIG_HOME/external.conf"
    success = remove_dotfile(target_str, repo_root=repo_root)

    assert success is False
    assert target_file.is_symlink()
    assert target_file.exists()
    captured = capsys.readouterr()
    assert "apunta fuera del repositorio" in captured.out


@patch("twili.modules.dotfiles.get_xdg_config_home")
def test_remove_dotfile_regular_file_or_dir_not_removed(mock_config_home, tmp_path, capsys):
    mock_home = tmp_path / "config_home"
    mock_home.mkdir()
    mock_config_home.return_value = mock_home

    repo_root = tmp_path / "repo"
    repo_root.mkdir()

    regular_file = mock_home / "important.json"
    regular_file.write_text("{}")

    target_str = "$XDG_CONFIG_HOME/important.json"
    success = remove_dotfile(target_str, repo_root=repo_root)

    assert success is False
    assert regular_file.exists()
    assert not regular_file.is_symlink()
    captured = capsys.readouterr()
    assert "no es un enlace simbólico" in captured.out


@patch("twili.modules.dotfiles.get_xdg_config_home")
def test_remove_dotfiles_batch(mock_config_home, tmp_path):
    mock_home = tmp_path / "config_home"
    mock_home.mkdir()
    mock_config_home.return_value = mock_home

    repo_root = tmp_path / "repo"
    repo_root.mkdir()

    source1 = repo_root / "f1"
    source1.write_text("1")
    t1 = mock_home / "f1"
    t1.symlink_to(source1)

    t2 = mock_home / "f2"
    t2.write_text("regular file")

    removed = remove_dotfiles(["$XDG_CONFIG_HOME/f1", "$XDG_CONFIG_HOME/f2"], repo_root=repo_root)
    assert removed == ["$XDG_CONFIG_HOME/f1"]
    assert not t1.exists()
    assert t2.exists()


def test_get_repo_root_deterministic():
    root = get_repo_root()
    assert (root / "packages.toml").is_file()
    assert (root / "pyproject.toml").is_file()


@patch("twili.modules.dotfiles.get_xdg_config_home")
def test_apply_dotfiles_preserves_quickshell_theme_colors(mock_config_home, tmp_path):
    mock_home = tmp_path / "config_home"
    mock_home.mkdir()
    mock_config_home.return_value = mock_home

    repo_dir = tmp_path / "repo"
    repo_dir.mkdir()
    qs_shell_src = repo_dir / "src" / "quickshell" / "files" / "shell.qml"
    qs_shell_src.parent.mkdir(parents=True)
    qs_shell_src.write_text("// shell qml")
    qs_twili_src = repo_dir / "src" / "quickshell" / "files" / "twili"
    qs_twili_src.mkdir(parents=True)
    (qs_twili_src / "qmldir").write_text("module twili")

    # Simulate existing generated theme colors under ~/.config/quickshell/theme/colors.json
    theme_dir = mock_home / "quickshell" / "theme"
    theme_dir.mkdir(parents=True)
    colors_file = theme_dir / "colors.json"
    initial_colors = '{"colors": {"primary": "#ff00ff", "surface": "#121212"}}'
    colors_file.write_text(initial_colors)

    dotfiles_config = {
        "quickshell": {
            "source": "src/quickshell/files/shell.qml",
            "target": "$XDG_CONFIG_HOME/quickshell/shell.qml",
        },
        "quickshell_twili": {
            "source": "src/quickshell/files/twili",
            "target": "$XDG_CONFIG_HOME/quickshell/twili",
        },
    }

    with patch("twili.modules.dotfiles.get_repo_root", return_value=repo_dir):
        apply_dotfiles(dotfiles_config)

    # Verify colors.json is preserved untouched
    assert colors_file.exists()
    assert colors_file.read_text() == initial_colors

    # Verify quickshell dotfiles were deployed correctly alongside it
    shell_target = mock_home / "quickshell" / "shell.qml"
    twili_target = mock_home / "quickshell" / "twili"
    assert shell_target.is_symlink()
    assert shell_target.resolve() == qs_shell_src.resolve()
    assert twili_target.is_symlink()
    assert twili_target.resolve() == qs_twili_src.resolve()


