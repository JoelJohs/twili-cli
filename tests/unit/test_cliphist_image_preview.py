"""Unit tests for Story 5: Image previews in clipboard history (cliphist)."""

from pathlib import Path
import pytest
from twili.modules.dotfiles import get_repo_root


def get_dynamic_island_content():
    repo_root = get_repo_root()
    di_path = repo_root / "src" / "quickshell" / "files" / "DynamicIsland.qml"
    assert di_path.exists(), "DynamicIsland.qml must exist"
    return di_path.read_text(encoding="utf-8")


def test_cliphist_detects_binary_images():
    """Ensure clipboard parsing identifies binary image entries from cliphist list."""
    content = get_dynamic_island_content()

    # Must check for binary data marker in cliphist stdout processing
    assert "binary data" in content, "Must recognize 'binary data' signature from cliphist"
    assert "isImage" in content, "Must assign 'isImage' property to parsed clipboard items"
    assert "clipId" in content or "clipItemId" in content or "itemId" in content, "Must extract numeric clip ID"


def test_cliphist_thumbnail_generation_command():
    """Ensure DynamicIsland generates/caches image thumbnails in runtime directory."""
    content = get_dynamic_island_content()

    assert "cliphist-thumbs" in content, "Must store thumbnails in cliphist-thumbs directory"
    assert "cliphist decode" in content, "Must use cliphist decode to extract binary image data"
    assert "ensureClipThumbnail" in content or "generateClipThumbnail" in content or "clipThumbPath" in content, "Must provide function to resolve thumbnail path"


def test_cliphist_ui_renders_image_preview_card():
    """Ensure the clipboard ListView renders an Image preview card when modelData.isImage is true."""
    content = get_dynamic_island_content()

    assert "modelData.isImage" in content, "Delegate must check modelData.isImage"
    assert "modelData.thumbUrl" in content or "ensureClipThumbnail" in content, "Must bind thumbnail URL to Image element"
    assert "Image {" in content or "Image{" in content, "Must instantiate Image QML element in clipboard delegate"
    assert "󰋩" in content or "Imagen" in content, "Must display an image badge/indicator"


def test_cliphist_copy_image_item_mime_dispatch():
    """Ensure copyClipItem accepts isImage flag and gives dedicated feedback for images."""
    content = get_dynamic_island_content()

    assert "copyClipItem(rawItem, isImage)" in content or "copyClipItem(rawItem," in content, "copyClipItem must accept isImage parameter"
    assert "cliphist decode" in content
    assert "wl-copy" in content
    assert "Imagen copiada" in content or "󰋩" in content, "Must provide distinct toast feedback for copied image"



