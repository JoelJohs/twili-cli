"""Unit tests for the CAVA ascii frame parser shared by AudioVisualizer.qml.

The parser is the logic that decides whether the bars move. It is extracted to
CavaParser.js so it can be executed for real (node) instead of asserted by
grepping strings out of the QML source.
"""

import json
import shutil
import subprocess
from pathlib import Path

import pytest

from twili.modules.dotfiles import get_repo_root

NODE = shutil.which("node")
PARSER_PATH = get_repo_root() / "src" / "quickshell" / "files" / "CavaParser.js"


def _load_parser_source() -> str:
    assert PARSER_PATH.exists(), f"CavaParser.js must exist at {PARSER_PATH}"
    src = PARSER_PATH.read_text(encoding="utf-8")
    # QML's `.pragma library` is not valid JS; node needs it stripped.
    lines = [ln for ln in src.splitlines() if not ln.strip().startswith(".pragma")]
    joined = "\n".join(lines)
    assert "function parseFrame" in joined, "Parser must define parseFrame"
    return joined


def _run(expr: str):
    """Evaluates `expr` in node against the real CavaParser.js source."""
    assert NODE, "node no disponible"
    # Shim: QML exposes the library globals under the import namespace, mirror
    # that in node so the exact call shape used by AudioVisualizer is tested.
    script = (
        _load_parser_source()
        + "\nvar CavaParser = { parseFrame: parseFrame };"
        + f"\nconsole.log(JSON.stringify({expr}))"
    )
    proc = subprocess.run(
        [NODE, "-e", script],
        capture_output=True,
        text=True,
        check=False,
    )
    assert proc.returncode == 0, f"node fallo: {proc.stderr}"
    return json.loads(proc.stdout)


pytestmark = pytest.mark.skipif(NODE is None, reason="node no disponible")


def test_frame_is_split_into_bar_count_slots():
    assert _run('CavaParser.parseFrame("10;20;30;", 6, 100)') == [10, 20, 30, 0, 0, 0]


def test_trailing_delimiter_does_not_add_an_extra_bar():
    # cava cierra cada frame con `;`, por eso el split genera un campo vacío final.
    assert _run('CavaParser.parseFrame("1;2;3;4;", 4, 100)') == [1, 2, 3, 4]


def test_short_frame_is_padded_with_zeros():
    assert _run('CavaParser.parseFrame("50", 3, 100)') == [50, 0, 0]


def test_values_are_clamped_and_invalid_tokens_become_zero():
    assert _run('CavaParser.parseFrame("abc;50;999;-5", 4, 100)') == [0, 50, 100, 0]


def test_silent_frame_yields_all_zeros():
    assert _run('CavaParser.parseFrame("0;0;0;0;", 4, 100)') == [0, 0, 0, 0]


def test_empty_or_blank_frame_yields_null():
    assert _run('CavaParser.parseFrame("", 3, 100)') is None
    assert _run('CavaParser.parseFrame("   ", 3, 100)') is None
    assert _run('CavaParser.parseFrame(null, 3, 100)') is None
