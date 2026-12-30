#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_PATH="$ROOT_DIR/bin/vellum"
APP_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
ICON_BASE="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor"
DESKTOP_FILE="$APP_DIR/vellum.desktop"

if [[ ! -x "$BIN_PATH" ]]; then
  echo "Building Vellum release binary first..."
  "$ROOT_DIR/scripts/build.sh" --all --offline
fi

mkdir -p "$APP_DIR"
for sz in 64 128 256 512; do
  if [[ -f "$ROOT_DIR/assets/vellum-${sz}.png" ]]; then
    mkdir -p "$ICON_BASE/${sz}x${sz}/apps"
    cp "$ROOT_DIR/assets/vellum-${sz}.png" "$ICON_BASE/${sz}x${sz}/apps/vellum.png"
  fi
done
if [[ -f "$ROOT_DIR/assets/vellum.svg" ]]; then
  mkdir -p "$ICON_BASE/scalable/apps"
  cp "$ROOT_DIR/assets/vellum.svg" "$ICON_BASE/scalable/apps/vellum.svg"
fi

cat > "$DESKTOP_FILE" <<EOF
[Desktop Entry]
Type=Application
Name=Vellum
GenericName=Enterprise Subtitle & Localization Suite
Comment=Universal GPU transcription (99 languages), AI localization, .ASS mastering & MP4 burn-in
Exec="$BIN_PATH" %F
Icon=vellum
Terminal=false
Categories=AudioVideo;Video;AudioVideoEditing;
MimeType=video/mp4;video/x-matroska;video/webm;application/x-subrip;text/x-ssa;
StartupWMClass=vellum
EOF

chmod +x "$DESKTOP_FILE"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -f -t "$ICON_BASE" >/dev/null 2>&1 || true
echo "Installed Vellum launcher: $DESKTOP_FILE"
