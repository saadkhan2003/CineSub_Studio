#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="$(grep '^version' "$ROOT_DIR/Cargo.toml" | head -n1 | cut -d'"' -f2)"
OUT_DIR="${OUT_DIR:-$ROOT_DIR/dist}"
PKG_NAME="vellum-v${VERSION}-linux-x86_64"
STAGE="$OUT_DIR/$PKG_NAME"

if [ "${SKIP_BUILD:-0}" != "1" ] && { [ ! -x "$ROOT_DIR/bin/vellum" ] || [ ! -x "$ROOT_DIR/bin/vellum-cli" ]; }; then
  "$ROOT_DIR/scripts/build.sh" --all --offline
fi

rm -rf "$STAGE"
mkdir -p "$STAGE/bin" "$STAGE/assets" "$STAGE/scripts" "$STAGE/models" "$STAGE/docs"

cp "$ROOT_DIR/bin/vellum" "$STAGE/bin/"
cp "$ROOT_DIR/bin/vellum-cli" "$STAGE/bin/"
cp -r "$ROOT_DIR/assets/"* "$STAGE/assets/" 2>/dev/null || true
cp "$ROOT_DIR/scripts/install-desktop.sh" "$STAGE/scripts/"
for doc in LICENSE EULA.md PRIVACY.md SECURITY.md THIRD_PARTY_NOTICES.md THIRD_PARTY_CRATES.md; do
  [ -f "$ROOT_DIR/$doc" ] && cp "$ROOT_DIR/$doc" "$STAGE/docs/"
done
chmod +x "$STAGE/scripts/install-desktop.sh"

cat > "$STAGE/README.txt" <<EOF
Vellum v${VERSION} — Release Bundle
==================================
1. Run ./scripts/install-desktop.sh to install the desktop app launcher & icons.
2. Or launch directly with ./bin/vellum
3. On a new PC, open Downloads & Setup and click "Install Recommended Pack"
   to auto-download Whisper GPU models, Silero VAD, Kim_Vocal_2, FFmpeg & broadcast fonts.
4. Import your .vellumprofile (or legacy .cinesubprofile) in Settings to restore glossaries, styles & presets.
EOF

tar -C "$OUT_DIR" -czf "$OUT_DIR/${PKG_NAME}.tar.gz" "$PKG_NAME"
rm -rf "$STAGE"
ls -lh "$OUT_DIR/${PKG_NAME}.tar.gz"
