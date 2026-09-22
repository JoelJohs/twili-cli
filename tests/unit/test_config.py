import tempfile
from pathlib import Path

import pytest

from twili.core.config import Manifest, parse_manifest


def test_parse_manifest_success():
    toml_content = """
    [packages.pacman]
    hyprland = "latest"
    
    [packages.aur]
    quickshell-git = "latest"
    
    [services.user]
    waybar = { enabled = true, active = true }
    """
    with tempfile.NamedTemporaryFile(mode='w', suffix='.toml', delete=False) as f:
        f.write(toml_content)
        f_path = Path(f.name)
    
    try:
        manifest = parse_manifest(f_path)
        assert isinstance(manifest, Manifest)
        assert manifest.packages_pacman["hyprland"] == "latest"
        assert manifest.packages_aur["quickshell-git"] == "latest"
        assert manifest.services_user["waybar"]["enabled"] is True
    finally:
        f_path.unlink()

def test_parse_manifest_missing_sections():
    toml_content = """
    [packages.pacman]
    hyprland = "latest"
    """
    with tempfile.NamedTemporaryFile(mode='w', suffix='.toml', delete=False) as f:
        f.write(toml_content)
        f_path = Path(f.name)
        
    try:
        manifest = parse_manifest(f_path)
        assert "hyprland" in manifest.packages_pacman
        assert manifest.packages_aur == {}
        assert manifest.services_user == {}
    finally:
        f_path.unlink()

def test_parse_manifest_file_not_found():
    with pytest.raises(FileNotFoundError):
        parse_manifest(Path("/nonexistent/file.toml"))
