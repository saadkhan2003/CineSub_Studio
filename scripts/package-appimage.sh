#!/usr/bin/env bash
# Builds a portable, optionally GPG-signed Linux AppImage (uses appimagetool when available).
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="$(grep '^version' "$ROOT_DIR/Cargo.toml" | head -n1 | cut -d'"' -f2)"
ARCH="$(uname -m)"
OUT_DIR="${OUT_DIR:-$ROOT_DIR/dist}"
APPDIR="$(mktemp -d)/CineSub_Studio.AppDir"
trap 'rm -rf "$(dirname "$APPDIR")"' EXIT

if [ ! -x "$ROOT_DIR/bin/cinesub-studio" ] || [ ! -x "$ROOT_DIR/bin/cinesub-cli" ]; then
  "$ROOT_DIR/scripts/build.sh" --all --offline
fi

mkdir -p \
  "$OUT_DIR" \
  "$APPDIR/usr/bin" \
  "$APPDIR/usr/share/applications" \
  "$APPDIR/usr/share/icons/hicolor/256x256/apps" \
  "$APPDIR/usr/share/cinesub-studio/assets"

install -m 0755 "$ROOT_DIR/bin/cinesub-studio" "$APPDIR/usr/bin/cinesub-studio"
install -m 0755 "$ROOT_DIR/bin/cinesub-cli" "$APPDIR/usr/bin/cinesub-cli"
install -m 0644 "$ROOT_DIR/assets/cinesub-studio-256.png" "$APPDIR/cinesub-studio.png"
install -m 0644 "$ROOT_DIR/assets/cinesub-studio-256.png" \
  "$APPDIR/usr/share/icons/hicolor/256x256/apps/cinesub-studio.png"
cp -r "$ROOT_DIR/assets/"* "$APPDIR/usr/share/cinesub-studio/assets/"

cat > "$APPDIR/cinesub-studio.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=CineSub Studio
Comment=Commercial Vulkan GPU Subtitle, AI Localization & Mastering Studio
Exec=cinesub-studio %F
Icon=cinesub-studio
Categories=AudioVideo;Video;AudioVideoEditing;
StartupWMClass=cinesub-studio
EOF
cp "$APPDIR/cinesub-studio.desktop" "$APPDIR/usr/share/applications/"

cat > "$APPDIR/AppRun" <<'EOF'
#!/usr/bin/env bash
HERE="$(dirname "$(readlink -f "$0")")"
export PATH="$HERE/usr/bin:$PATH"
exec "$HERE/usr/bin/cinesub-studio" "$@"
EOF
chmod +x "$APPDIR/AppRun"

APPIMAGE_OUT="$OUT_DIR/CineSub_Studio-${VERSION}-${ARCH}.AppImage"
if command -v appimagetool >/dev/null 2>&1; then
  SIGN_ARGS=()
  if [ -n "${GPG_KEY_ID:-}" ]; then
    SIGN_ARGS=(--sign --sign-key "$GPG_KEY_ID")
  fi
  ARCH="$ARCH" appimagetool "${SIGN_ARGS[@]}" "$APPDIR" "$APPIMAGE_OUT"
  (cd "$OUT_DIR" && sha256sum "$(basename "$APPIMAGE_OUT")" > SHA256SUMS.appimage)
  echo "Built AppImage: $APPIMAGE_OUT"
else
  TAR_OUT="$OUT_DIR/CineSub_Studio-${VERSION}-linux-${ARCH}-AppDir.tar.gz"
  tar -C "$(dirname "$APPDIR")" -czf "$TAR_OUT" "$(basename "$APPDIR")"
  (cd "$OUT_DIR" && sha256sum "$(basename "$TAR_OUT")" > SHA256SUMS.appdir)
  echo "appimagetool not installed locally; packaged portable AppDir archive: $TAR_OUT"
  echo "GitHub Actions (.github/workflows/release.yml) automatically builds & signs the .AppImage on every v* tag!"
fi
