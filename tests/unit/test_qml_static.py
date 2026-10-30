"""Static checks over the QML shell that can actually fail.

These are not string presence tests: they validate the QML against real
syntax (Qt6 qmllint), against the Quickshell API installed on the machine,
and against internal consistency between the Hyprland binds and the shell.
"""

import re
import subprocess
from pathlib import Path

import pytest

from twili.modules.dotfiles import get_repo_root


def qml_files() -> list[Path]:
    files_dir = get_repo_root() / "src" / "quickshell" / "files"
    files = sorted(files_dir.glob("*.qml"))
    assert files, f"No QML files found in {files_dir}"
    return files


def test_qml_syntax_is_valid():
    """Qt6 qmllint must parse every component (broken QML must not reach the shell)."""
    qmllint = Path("/usr/lib/qt6/bin/qmllint")
    if not qmllint.exists():
        pytest.skip("qmllint de Qt6 no disponible")

    proc = subprocess.run(
        [str(qmllint), *[str(p) for p in qml_files()]],
        capture_output=True,
        text=True,
        check=False,
    )
    output = (proc.stdout or "") + (proc.stderr or "")
    assert proc.returncode == 0, f"qmllint reporta errores de sintaxis QML:\n{output}"


def test_root_function_calls_are_defined():
    """Every `root.<fn>(...)` call must have a matching `function <fn>` in the same file."""
    for path in qml_files():
        text = path.read_text(encoding="utf-8")
        defined = set(re.findall(r"function\s+([A-Za-z_]\w*)\s*\(", text))
        called = set(re.findall(r"\broot\.([A-Za-z_]\w*)\s*\(", text))
        missing = sorted(called - defined)
        assert not missing, (
            f"{path.name}: llamas a root.{missing[0]}() sin declarar esa funcion "
            f"(ejecucion rota en runtime): {missing}"
        )


def _arg_count(src: str, open_paren: int) -> int:
    """Cuenta argumentos de top-level de la llamada cuyo '(' está en `open_paren`."""
    depth = 0
    quote = None
    args = 1
    i = open_paren
    while i < len(src):
        c = src[i]
        if quote is not None:
            if c == "\\":
                i += 2
                continue
            if c == quote:
                quote = None
        elif c in "\"'":
            quote = c
        elif c in "([{":
            depth += 1
        elif c in ")]}":
            depth -= 1
            if depth == 0:
                return args
        elif c == "," and depth == 1:
            args += 1
        i += 1
    raise AssertionError("llamada sin cerrar")


def test_hyprland_dispatch_takes_a_single_request_string():
    """Quickshell declara Hyprland.dispatch(request: QString): el argumento extra se pierde."""
    for path in qml_files():
        text = path.read_text(encoding="utf-8")
        for match in re.finditer(r"\bHyprland\.dispatch\(", text):
            args = _arg_count(text, match.end() - 1)
            line = text.count("\n", 0, match.start()) + 1
            assert args == 1, (
                f"{path.name}:{line}: Hyprland.dispatch recibe {args} argumentos; "
                f"la API acepta uno solo (usa concatenacion de string: dispatch(\"a b\"))"
            )


def test_special_workspace_name_is_consistent():
    """Bind, window rule y shell deben hablar del MISMO workspace especial."""
    pattern = re.compile(r'"special(?::[\w.-]+)?"')
    names: set[str] = set()
    seen_in: dict[str, str] = {}

    repo_root = get_repo_root()
    sources = sorted((repo_root / "src" / "hyprland" / "files").rglob("*.lua")) + qml_files()
    for path in sources:
        for name in pattern.findall(path.read_text(encoding="utf-8")):
            names.add(name)
            seen_in.setdefault(name, path.name)

    assert len(names) <= 1, (
        "Workspace especial inconsistente: "
        + ", ".join(f"{n} en {seen_in[n]}" for n in sorted(names))
        + ". Bind, regla de ventana y shell deben usar un unico nombre."
    )


def test_no_unknown_quickshell_hyprland_properties():
    """qmllint must not report any Hyprland member the installed API does not expose.

    A property the installed Quickshell does not define is undefined at runtime:
    the guard silently never runs. This checks every Hyprland.<member> in use,
    not a hand-picked list, so swapping one missing property for another
    (e.g. specialWorkspace -> activeWindow) cannot pass again.
    """
    qmllint = Path("/usr/lib/qt6/bin/qmllint")
    if not qmllint.exists():
        pytest.skip("qmllint de Qt6 no disponible")

    proc = subprocess.run(
        [str(qmllint), *[str(p) for p in qml_files()]],
        capture_output=True,
        text=True,
        check=False,
    )
    output = (proc.stdout or "") + (proc.stderr or "")
    unknown = [
        line.strip()
        for line in output.splitlines()
        if re.search(r'Member "[^"]+" not found on type "[^"]*Hyprland[^"]*"', line)
    ]
    assert not unknown, (
        "El shell usa propiedades de Hyprland que Quickshell no expone "
        "(undefined en runtime, esas ramas nunca se ejecutan):\n" + "\n".join(unknown)
    )
