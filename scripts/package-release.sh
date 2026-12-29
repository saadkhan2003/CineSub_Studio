#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="$(grep '^version' "$ROOT_DIR/Cargo.toml" | head -n1 | cut -d'"' -f2)"
OUT_DIR="${OUT_DIR:-$ROOT_DIR/dist}"
PKG_NAME="cinesub-studio-v${VERSION}-linux-x86_64"
STAGE="$OUT_DIR/$PKG_NAME"

if [ "${SKIP_BUILD:-0}" != "1" ] && { [ ! -x "$ROOT_DIR/bin/cinesub-studio" ] || [ ! -x "$ROOT_DIR/bin/cinesub-cli" ]; }; then
  "$ROOT_DIR/scripts/build.sh" --all --offline
fi

rm -rf "$STAGE"
mkdir -p "$STAGE/bin" "$STAGE/assets" "$STAGE/scripts" "$STAGE/models"

cp "$ROOT_DIR/bin/cinesub-studio" "$STAGE/bin/"
cp "$ROOT_DIR/bin/cinesub-cli" "$STAGE/bin/"
cp -r "$ROOT_DIR/assets/"* "$STAGE/assets/" 2>/dev/null || true
cp "$ROOT_DIR/scripts/install-desktop.sh" "$STAGE/scripts/"
chmod +x "$STAGE/scripts/install-desktop.sh"

cat > "$STAGE/README.txt" <<EOF
CineSub Studio v${VERSION} — Commercial Release Bundle
===================================================
1. Run ./scripts/install-desktop.sh to install the desktop app launcher & icon.
2. Or launch directly with ./bin/cinesub-studio
3. On a new PC, open Downloads & Setup and click "Install Recommended Pack"
   to auto-download Whisper GPU models, Silero VAD, Kim_Vocal_2, FFmpeg & Urdu fonts.
4. Import your .cinesubprofile in Settings to restore custom glossaries, styles & presets.
EOF

tar -C "$OUT_DIR" -czf "$OUT_DIR/${PKG_NAME}.tar.gz" "$PKG_NAME"
rm -rf "$STAGE"
ls -lh "$OUT_DIR/${PKG_NAME}.tar.gz"
