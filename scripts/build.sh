#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export PATH="$ROOT/tools/bin:$PATH"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/.cache/cinesub-studio-target}"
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
  # Default fast path: build only cinesub-desktop (skips relinking 65MB cinesub-cli on UI tweaks).
  # Pass --all to rebuild both cinesub-studio and cinesub-cli.
  cargo build --release -p cinesub-desktop "${EXTRA_ARGS[@]}"
fi

if [ -f "$TARGET_DIR/release/libwebgpu_dawn.so" ] && [ ! -f "$ROOT/bin/libwebgpu_dawn.so" ]; then
  cp "$TARGET_DIR/release/libwebgpu_dawn.so" "$ROOT/bin/libwebgpu_dawn.so.new"
  mv -f "$ROOT/bin/libwebgpu_dawn.so.new" "$ROOT/bin/libwebgpu_dawn.so"
fi

if [ -f "$TARGET_DIR/release/cinesub-studio" ]; then
  cp "$TARGET_DIR/release/cinesub-studio" "$ROOT/bin/cinesub-studio.new"
  mv -f "$ROOT/bin/cinesub-studio.new" "$ROOT/bin/cinesub-studio"
fi

if [ "$BUILD_ALL" -eq 1 ] && [ -f "$TARGET_DIR/release/cinesub-cli" ]; then
  cp "$TARGET_DIR/release/cinesub-cli" "$ROOT/bin/cinesub-cli.new"
  mv -f "$ROOT/bin/cinesub-cli.new" "$ROOT/bin/cinesub-cli"
fi

echo ""
echo "Built native binaries (cache: $TARGET_DIR, incremental + rust-lld):"
ls -lh "$ROOT/bin/cinesub-studio" "$ROOT/bin/cinesub-cli" 2>/dev/null || ls -lh "$ROOT/bin/cinesub-studio"
