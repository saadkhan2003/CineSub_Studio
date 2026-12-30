#!/usr/bin/env bash
# Builds a signed Debian/Ubuntu .deb installer package + SHA256SUMS + latest.json manifest.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="$(grep '^version' "$ROOT_DIR/Cargo.toml" | head -n1 | cut -d'"' -f2)"
ARCH="$(dpkg --print-architecture 2>/dev/null || echo amd64)"
OUT_DIR="${OUT_DIR:-$ROOT_DIR/dist}"
PKG_DIR="$(mktemp -d)"
trap 'rm -rf "$PKG_DIR"' EXIT

if [ ! -x "$ROOT_DIR/bin/vellum" ] || [ ! -x "$ROOT_DIR/bin/vellum-cli" ]; then
  echo "Building release binaries first..."
  "$ROOT_DIR/scripts/build.sh" --all --offline
fi

mkdir -p \
  "$OUT_DIR" \
  "$PKG_DIR/DEBIAN" \
  "$PKG_DIR/usr/bin" \
  "$PKG_DIR/usr/share/applications" \
  "$PKG_DIR/usr/share/icons/hicolor/64x64/apps" \
  "$PKG_DIR/usr/share/icons/hicolor/128x128/apps" \
  "$PKG_DIR/usr/share/icons/hicolor/256x256/apps" \
  "$PKG_DIR/usr/share/icons/hicolor/512x512/apps" \
  "$PKG_DIR/usr/share/icons/hicolor/scalable/apps" \
  "$PKG_DIR/usr/share/metainfo" \
  "$PKG_DIR/usr/share/doc/vellum" \
  "$PKG_DIR/usr/share/vellum/assets"

install -m 0755 "$ROOT_DIR/bin/vellum" "$PKG_DIR/usr/bin/vellum"
install -m 0755 "$ROOT_DIR/bin/vellum-cli" "$PKG_DIR/usr/bin/vellum-cli"
for sz in 64 128 256 512; do
  [ -f "$ROOT_DIR/assets/vellum-${sz}.png" ] && install -m 0644 \
    "$ROOT_DIR/assets/vellum-${sz}.png" \
    "$PKG_DIR/usr/share/icons/hicolor/${sz}x${sz}/apps/vellum.png"
done
[ -f "$ROOT_DIR/assets/vellum.svg" ] && install -m 0644 \
  "$ROOT_DIR/assets/vellum.svg" \
  "$PKG_DIR/usr/share/icons/hicolor/scalable/apps/vellum.svg"
cp -r "$ROOT_DIR/assets/"* "$PKG_DIR/usr/share/vellum/assets/"
install -m 0644 "$ROOT_DIR/assets/vellum.appdata.xml" \
  "$PKG_DIR/usr/share/metainfo/io.github.saadkhan2003.Vellum.metainfo.xml"
for doc in LICENSE EULA.md PRIVACY.md SECURITY.md THIRD_PARTY_NOTICES.md THIRD_PARTY_CRATES.md; do
  [ -f "$ROOT_DIR/$doc" ] && install -m 0644 "$ROOT_DIR/$doc" "$PKG_DIR/usr/share/doc/vellum/$doc"
done

cat > "$PKG_DIR/usr/share/applications/vellum.desktop" <<EOF
[Desktop Entry]
Type=Application
Version=1.0
Name=Vellum
GenericName=Subtitle & Localization Suite
Comment=Vulkan GPU transcription, AI translation, Speaker Diarization, .ASS Designer & MP4 Mastering
Exec=/usr/bin/vellum %F
Icon=vellum
Terminal=false
Categories=AudioVideo;Video;AudioVideoEditing;
StartupWMClass=vellum
MimeType=video/mp4;video/x-matroska;video/webm;application/x-subrip;text/x-ssa;
EOF

INSTALLED_KB="$(du -sk "$PKG_DIR/usr" | awk '{print $1}')"
cat > "$PKG_DIR/DEBIAN/control" <<EOF
Package: vellum
Version: ${VERSION}
Section: video
Priority: optional
Architecture: ${ARCH}
Installed-Size: ${INSTALLED_KB}
Replaces: cinesub-studio
Conflicts: cinesub-studio
Maintainer: Vellum <releases@vellum.studio>
Homepage: https://github.com/saadkhan2003/Vellum
Depends: libc6, libvulkan1, libass9
Recommends: ffmpeg, mpv, zenity
Description: Vulkan GPU Subtitle, AI Localization & Mastering Suite
 Native Rust + Vulkan GPU desktop suite for cinema, broadcast, and global streaming.
 Includes 99-language Whisper GPU transcription, vocal/music separation, Speaker Diarization,
 Living Series Memory, Watch Folder automation, broadcast .ASS Designer, and MP4 burn-in.
EOF

DEB_FILE="$OUT_DIR/vellum_${VERSION}_${ARCH}.deb"
dpkg-deb --build --root-owner-group "$PKG_DIR" "$DEB_FILE"

SHA="$(sha256sum "$DEB_FILE" | awk '{print $1}')"
(cd "$OUT_DIR" && sha256sum "$(basename "$DEB_FILE")" > SHA256SUMS.deb)

if [ -n "${GPG_KEY_ID:-}" ] && command -v gpg >/dev/null 2>&1; then
  gpg --batch --yes --armor --detach-sign -u "$GPG_KEY_ID" "$DEB_FILE"
  echo "GPG signed: ${DEB_FILE}.asc"
fi

cat > "$OUT_DIR/latest.json" <<EOF
{
  "version": "${VERSION}",
  "published_at": "$(date -u +"%Y-%m-%dT%H:%M:%SZ")",
  "html_url": "https://github.com/saadkhan2003/Vellum/releases/tag/v${VERSION}",
  "notes": "Vellum v${VERSION} — Multi-Platform Release",
  "linux_deb_url": "https://github.com/saadkhan2003/Vellum/releases/download/v${VERSION}/$(basename "$DEB_FILE")",
  "sha256": "${SHA}"
}
EOF

echo "Built .deb package: $DEB_FILE"
echo "SHA256: $SHA"
