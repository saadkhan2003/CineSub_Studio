#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_PATH="$ROOT_DIR/bin/cinesub-studio"
ICON_SRC="$ROOT_DIR/assets/cinesub-studio-256.png"
APP_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
ICON_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/256x256/apps"
DESKTOP_FILE="$APP_DIR/cinesub-studio.desktop"

if [[ ! -x "$BIN_PATH" ]]; then
  echo "Building CineSub Studio release binary first..."
  "$ROOT_DIR/scripts/build.sh" --all --offline
fi

mkdir -p "$APP_DIR" "$ICON_DIR"
if [[ -f "$ICON_SRC" ]]; then
  cp "$ICON_SRC" "$ICON_DIR/cinesub-studio.png"
fi

cat > "$DESKTOP_FILE" <<EOF
[Desktop Entry]
Type=Application
Name=CineSub Studio
GenericName=Broadcast Subtitle & Localization Studio
Comment=GPU Turkish transcription, bilingual AI translation, .ASS mastering & MP4 burn-in
Exec="$BIN_PATH" %F
Icon=cinesub-studio
Terminal=false
Categories=AudioVideo;Video;AudioVideoEditing;
MimeType=video/mp4;video/x-matroska;video/webm;application/x-subrip;text/x-ssa;
StartupWMClass=cinesub-studio
EOF

chmod +x "$DESKTOP_FILE"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
echo "Installed CineSub Studio launcher: $DESKTOP_FILE"
