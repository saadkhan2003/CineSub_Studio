#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="$(grep '^version' "$ROOT/Cargo.toml" | head -n1 | cut -d'"' -f2)"
PKG_NAME="vellum-${VERSION}-linux-x86_64"
STAGE="/tmp/${PKG_NAME}"
OUT_DIR="${ROOT}/dist"
OUT_TAR="${OUT_DIR}/${PKG_NAME}.tar.gz"

echo "=== Building Vellum portable package (${PKG_NAME}) ==="
"${ROOT}/scripts/build.sh" --all

rm -rf "${STAGE}"
mkdir -p "${STAGE}/bin" "${STAGE}/assets" "${OUT_DIR}"

cp "${ROOT}/bin/vellum" "${STAGE}/bin/"
cp "${ROOT}/bin/vellum-cli" "${STAGE}/bin/"
if [ -f "${ROOT}/bin/libwebgpu_dawn.so" ]; then
  cp "${ROOT}/bin/libwebgpu_dawn.so" "${STAGE}/bin/"
fi
if [ -d "${ROOT}/assets" ]; then
  cp -r "${ROOT}/assets/." "${STAGE}/assets/"
fi

cat > "${STAGE}/install.sh" <<'INSTALL_EOF'
#!/usr/bin/env bash
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DEST="${HOME}/.local/share/vellum-app"
mkdir -p "${DEST}/bin" "${DEST}/assets" "${HOME}/.local/share/applications"
cp -f "${HERE}/bin/"* "${DEST}/bin/"
cp -rf "${HERE}/assets/." "${DEST}/assets/"
chmod +x "${DEST}/bin/vellum" "${DEST}/bin/vellum-cli"

cat > "${HOME}/.local/share/applications/vellum.desktop" <<DESKTOP_EOF
[Desktop Entry]
Type=Application
Name=Vellum
Comment=Enterprise Subtitle & AI Localization Suite
Exec=${DEST}/bin/vellum %F
Icon=${DEST}/assets/vellum-256.png
Terminal=false
Categories=AudioVideo;Video;AudioVideoEditing;
StartupWMClass=vellum
DESKTOP_EOF

echo "Installed Vellum to ${DEST}"
echo "Launch with: ${DEST}/bin/vellum"
echo "Note: Open 'Downloads & Setup' inside Vellum on a new PC to download AI models in 1 click."
INSTALL_EOF
chmod +x "${STAGE}/install.sh"

tar -C /tmp -czf "${OUT_TAR}" "${PKG_NAME}"
rm -rf "${STAGE}"

echo ""
echo "Created portable bundle:"
ls -lh "${OUT_TAR}"
