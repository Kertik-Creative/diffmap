#!/bin/sh
# One-line installer for diffmap (prebuilt binary with cargo fallback).
# Usage: curl -fsSL https://raw.githubusercontent.com/Kertik-Creative/diffmap/main/install.sh | sh
set -eu

REPO="Kertik-Creative/diffmap"
INSTALL_DIR="${DIFFMAP_INSTALL_DIR:-$HOME/.local/bin}"

log() {
  printf '[diffmap] %s\n' "$*" >&2
}

OS="$(uname -s)"
ARCH="$(uname -m)"

case "$OS" in
  Darwin) OS_PART="apple-darwin" ;;
  Linux)  OS_PART="unknown-linux-gnu" ;;
  *)
    log "Unsupported OS ($OS) for prebuilt tarball; falling back to cargo install."
    OS_PART=""
    ;;
esac

case "$ARCH" in
  x86_64|amd64)  ARCH_PART="x86_64" ;;
  arm64|aarch64) ARCH_PART="aarch64" ;;
  *)
    log "Unsupported CPU ($ARCH) for prebuilt tarball; falling back to cargo install."
    ARCH_PART=""
    ;;
esac

mkdir -p "$INSTALL_DIR"

if [ -n "$OS_PART" ] && [ -n "$ARCH_PART" ]; then
  TARGET="${ARCH_PART}-${OS_PART}"
  URL="https://github.com/${REPO}/releases/latest/download/diffmap-${TARGET}.tar.gz"
  TMP_DIR="$(mktemp -d)"
  trap 'rm -rf "$TMP_DIR"' EXIT

  log "Downloading prebuilt diffmap (${TARGET})..."
  if curl -fsSL "$URL" -o "${TMP_DIR}/diffmap.tar.gz" 2>/dev/null; then
    tar -xzf "${TMP_DIR}/diffmap.tar.gz" -C "$TMP_DIR"
    if [ -f "${TMP_DIR}/diffmap" ]; then
      mv "${TMP_DIR}/diffmap" "${INSTALL_DIR}/diffmap"
      chmod +x "${INSTALL_DIR}/diffmap"
      log "Installed diffmap to ${INSTALL_DIR}/diffmap"
      case ":${PATH}:" in
        *":${INSTALL_DIR}:"*) ;;
        *) log "Add ${INSTALL_DIR} to your PATH: export PATH=\"${INSTALL_DIR}:\$PATH\"" ;;
      esac
      exit 0
    fi
  fi
  log "Prebuilt binary not available for ${TARGET} yet; falling back to cargo..."
fi

if command -v cargo >/dev/null 2>&1; then
  log "Building from source via cargo install..."
  cargo install --git "https://github.com/${REPO}.git" >&2
  exit 0
elif [ -x "$HOME/.cargo/bin/cargo" ]; then
  log "Building from source via ~/.cargo/bin/cargo..."
  "$HOME/.cargo/bin/cargo" install --git "https://github.com/${REPO}.git" >&2
  exit 0
fi

log "Error: could not download prebuilt binary and cargo is not installed."
log "Install Rust via https://rustup.rs or download a release from https://github.com/${REPO}/releases"
exit 1
