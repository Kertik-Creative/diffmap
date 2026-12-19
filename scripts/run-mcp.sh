#!/bin/sh
# Auto-bootstrapping stdio MCP launcher for diffmap.
# Ensures stdout stays 100% clean JSON-RPC 2.0 by sending any install logs to stderr.
set -eu

SCRIPT_DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
ROOT_DIR="$(CDPATH= cd -- "${SCRIPT_DIR}/.." && pwd)"

find_bin() {
  if command -v diffmap >/dev/null 2>&1; then
    command -v diffmap
    return 0
  fi
  for candidate in \
    "$HOME/.local/bin/diffmap" \
    "$HOME/.cargo/bin/diffmap" \
    "${ROOT_DIR}/target/release/diffmap"; do
    if [ -x "$candidate" ]; then
      printf '%s\n' "$candidate"
      return 0
    fi
  done
  return 1
}

if ! BIN="$(find_bin)"; then
  sh "${ROOT_DIR}/install.sh" >&2
  BIN="$(find_bin)"
fi

exec "$BIN" mcp "$@"
