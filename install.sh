#!/usr/bin/env bash
# Production-build the viewer (if needed) and symlink it into ~/.local/bin.
set -euo pipefail

PROJECT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$PROJECT_DIR"

BIN_NAME="tui-markdown-viewer"
BIN_PATH="target/release/$BIN_NAME"
LINK_PATH="$HOME/.local/bin/markdown-viewer"

# Build only when the release binary is missing or older than the sources.
if [[ ! -x "$BIN_PATH" ]] || \
   find src Cargo.toml Cargo.lock -newer "$BIN_PATH" -print -quit | grep -q .; then
    echo "==> Building $BIN_NAME (release)..."
    cargo build --release
else
    echo "==> Release build already up to date."
fi

mkdir -p "$(dirname "$LINK_PATH")"
ln -sfn "$PROJECT_DIR/$BIN_PATH" "$LINK_PATH"
echo "==> Linked $LINK_PATH -> $PROJECT_DIR/$BIN_PATH"
