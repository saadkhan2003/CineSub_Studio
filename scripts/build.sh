#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export PATH="$ROOT/tools/bin:$PATH"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/.cache/vellum-target}"
TARGET_DIR="$CARGO_TARGET_DIR"

# Auto-detect newer LLVM / GCC headers on bleeding-edge Linux hosts if not set by caller.
if [ -z "${LIBCLANG_PATH:-}" ] && [ -d "/usr/lib/llvm-21/lib" ]; then
  export LIBCLANG_PATH="/usr/lib/llvm-21/lib"
fi
if [ -z "${BINDGEN_EXTRA_CLANG_ARGS:-}" ] && [ -d "/usr/lib/gcc/x86_64-linux-gnu/15/include" ]; then
  export BINDGEN_EXTRA_CLANG_ARGS="-I/usr/lib/gcc/x86_64-linux-gnu/15/include"
fi

BUILD_ALL=0
EXTRA_ARGS=()
for arg in "$@"; do
  case "$arg" in
    --all|--workspace) BUILD_ALL=1 ;;
    *) EXTRA_ARGS+=("$arg") ;;
  esac
done

cd "$ROOT"
mkdir -p "$ROOT/bin"

if [ "$BUILD_ALL" -eq 1 ]; then
  cargo build --release --workspace "${EXTRA_ARGS[@]}"
else
  # Default fast path: build only vellum-desktop (skips relinking 65MB vellum-cli on UI tweaks).
  # Pass --all to rebuild both vellum and vellum-cli.
  cargo build --release -p vellum-desktop "${EXTRA_ARGS[@]}"
fi

if [ -f "$TARGET_DIR/release/libwebgpu_dawn.so" ] && [ ! -f "$ROOT/bin/libwebgpu_dawn.so" ]; then
  cp "$TARGET_DIR/release/libwebgpu_dawn.so" "$ROOT/bin/libwebgpu_dawn.so.new"
  mv -f "$ROOT/bin/libwebgpu_dawn.so.new" "$ROOT/bin/libwebgpu_dawn.so"
fi

if [ -f "$TARGET_DIR/release/vellum" ]; then
  cp "$TARGET_DIR/release/vellum" "$ROOT/bin/vellum.new"
  mv -f "$ROOT/bin/vellum.new" "$ROOT/bin/vellum"
fi

if [ "$BUILD_ALL" -eq 1 ] && [ -f "$TARGET_DIR/release/vellum-cli" ]; then
  cp "$TARGET_DIR/release/vellum-cli" "$ROOT/bin/vellum-cli.new"
  mv -f "$ROOT/bin/vellum-cli.new" "$ROOT/bin/vellum-cli"
fi

echo ""
echo "Built native binaries (cache: $TARGET_DIR, incremental + rust-lld):"
ls -lh "$ROOT/bin/vellum" "$ROOT/bin/vellum-cli" 2>/dev/null || ls -lh "$ROOT/bin/vellum"
