#!/usr/bin/env bash
# Builds a portable, optionally GPG-signed Linux AppImage (uses appimagetool when available).
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="$(grep '^version' "$ROOT_DIR/Cargo.toml" | head -n1 | cut -d'"' -f2)"
ARCH="$(uname -m)"
OUT_DIR="${OUT_DIR:-$ROOT_DIR/dist}"
APPDIR="$(mktemp -d)/Vellum.AppDir"
trap 'rm -rf "$(dirname "$APPDIR")"' EXIT

if [ ! -x "$ROOT_DIR/bin/vellum" ] || [ ! -x "$ROOT_DIR/bin/vellum-cli" ]; then
  "$ROOT_DIR/scripts/build.sh" --all --offline
fi

mkdir -p \
  "$OUT_DIR" \
  "$APPDIR/usr/bin" \
  "$APPDIR/usr/share/applications" \
  "$APPDIR/usr/share/icons/hicolor/256x256/apps" \
  "$APPDIR/usr/share/metainfo" \
  "$APPDIR/usr/share/doc/vellum" \
  "$APPDIR/usr/share/vellum/assets"

install -m 0755 "$ROOT_DIR/bin/vellum" "$APPDIR/usr/bin/vellum"
install -m 0755 "$ROOT_DIR/bin/vellum-cli" "$APPDIR/usr/bin/vellum-cli"
install -m 0644 "$ROOT_DIR/assets/vellum-256.png" "$APPDIR/vellum.png"
install -m 0644 "$ROOT_DIR/assets/vellum-256.png" \
  "$APPDIR/usr/share/icons/hicolor/256x256/apps/vellum.png"
cp -r "$ROOT_DIR/assets/"* "$APPDIR/usr/share/vellum/assets/"
install -m 0644 "$ROOT_DIR/assets/vellum.appdata.xml" \
  "$APPDIR/usr/share/metainfo/io.github.saadkhan2003.Vellum.metainfo.xml"
for doc in LICENSE EULA.md PRIVACY.md SECURITY.md THIRD_PARTY_NOTICES.md THIRD_PARTY_CRATES.md; do
  [ -f "$ROOT_DIR/$doc" ] && install -m 0644 "$ROOT_DIR/$doc" "$APPDIR/usr/share/doc/vellum/$doc"
done

cat > "$APPDIR/vellum.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Vellum
Comment=Vulkan GPU Subtitle, AI Localization & Mastering Suite
Exec=vellum %F
Icon=vellum
Categories=AudioVideo;Video;AudioVideoEditing;
StartupWMClass=vellum
EOF
cp "$APPDIR/vellum.desktop" "$APPDIR/usr/share/applications/"

cat > "$APPDIR/AppRun" <<'EOF'
#!/usr/bin/env bash
HERE="$(dirname "$(readlink -f "$0")")"
export PATH="$HERE/usr/bin:$PATH"
exec "$HERE/usr/bin/vellum" "$@"
EOF
chmod +x "$APPDIR/AppRun"

APPIMAGE_OUT="$OUT_DIR/Vellum-${VERSION}-${ARCH}.AppImage"
if command -v appimagetool >/dev/null 2>&1; then
  SIGN_ARGS=()
  if [ -n "${GPG_KEY_ID:-}" ]; then
    SIGN_ARGS=(--sign --sign-key "$GPG_KEY_ID")
  fi
  ARCH="$ARCH" appimagetool "${SIGN_ARGS[@]}" "$APPDIR" "$APPIMAGE_OUT"
  (cd "$OUT_DIR" && sha256sum "$(basename "$APPIMAGE_OUT")" > SHA256SUMS.appimage)
  echo "Built AppImage: $APPIMAGE_OUT"
else
  TAR_OUT="$OUT_DIR/Vellum-${VERSION}-linux-${ARCH}-AppDir.tar.gz"
  tar -C "$(dirname "$APPDIR")" -czf "$TAR_OUT" "$(basename "$APPDIR")"
  (cd "$OUT_DIR" && sha256sum "$(basename "$TAR_OUT")" > SHA256SUMS.appdir)
  echo "appimagetool not installed locally; packaged portable AppDir archive: $TAR_OUT"
  echo "GitHub Actions (.github/workflows/release.yml) automatically builds & signs the .AppImage on every v* tag!"
fi
