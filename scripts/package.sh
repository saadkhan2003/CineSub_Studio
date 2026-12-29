#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="1.0.0"
PKG_NAME="cinesub-studio-${VERSION}-linux-x86_64"
STAGE="/tmp/${PKG_NAME}"
OUT_DIR="${ROOT}/dist"
OUT_TAR="${OUT_DIR}/${PKG_NAME}.tar.gz"

echo "=== Building CineSub Studio portable package (${PKG_NAME}) ==="
"${ROOT}/scripts/build.sh" --all

rm -rf "${STAGE}"
mkdir -p "${STAGE}/bin" "${STAGE}/assets" "${OUT_DIR}"

cp "${ROOT}/bin/cinesub-studio" "${STAGE}/bin/"
cp "${ROOT}/bin/cinesub-cli" "${STAGE}/bin/"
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
DEST="${HOME}/Projects/cinesub-studio"
mkdir -p "${DEST}/bin" "${DEST}/assets" "${HOME}/.local/share/applications"
cp -f "${HERE}/bin/"* "${DEST}/bin/"
cp -rf "${HERE}/assets/." "${DEST}/assets/"
chmod +x "${DEST}/bin/cinesub-studio" "${DEST}/bin/cinesub-cli"

cat > "${HOME}/.local/share/applications/cinesub-studio.desktop" <<DESKTOP_EOF
[Desktop Entry]
Type=Application
Name=CineSub Studio
Comment=GPU Turkish Subtitle & Urdu Mastering Studio
Exec=${DEST}/bin/cinesub-studio
Icon=${DEST}/assets/icon.png
Terminal=false
Categories=AudioVideo;Video;
DESKTOP_EOF

echo "Installed CineSub Studio to ${DEST}"
echo "Launch with: ${DEST}/bin/cinesub-studio"
echo "Note: Open 'Downloads & Setup' inside CineSub Studio on a new PC to download AI models in 1 click."
INSTALL_EOF
chmod +x "${STAGE}/install.sh"

tar -C /tmp -czf "${OUT_TAR}" "${PKG_NAME}"
rm -rf "${STAGE}"

echo ""
echo "Created portable bundle:"
ls -lh "${OUT_TAR}"
