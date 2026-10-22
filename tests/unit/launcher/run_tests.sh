#!/usr/bin/env bash
set -euo pipefail

NODE_BIN="/usr/bin/node"
if [ ! -x "$NODE_BIN" ]; then
    if command -v node >/dev/null 2>&1; then
        NODE_BIN="$(command -v node)"
    else
        echo "Error: Node.js no está instalado en el sistema (/usr/bin/node no encontrado)." >&2
        echo "Node.js es requerido exclusivamente como tooling de desarrollo para ejecutar los tests headless del launcher." >&2
        exit 1
    fi
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
exec "$NODE_BIN" "$SCRIPT_DIR/runner.js" "$@"
