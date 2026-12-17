#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
APP_NAME="XMLInvoiceParser"
BIN_NAME="xml-invoice-parser"
VERSION="${APP_VERSION:-1.0.0}"
ARCH="${ARCH:-x86_64}"

APPDIR="${PROJECT_DIR}/target/appimage/${APP_NAME}.AppDir"
OUT_DIR="${PROJECT_DIR}/dist-linux"
APPIMAGE_NAME="${APP_NAME}-${VERSION}-${ARCH}.AppImage"
APPIMAGE_PATH="${OUT_DIR}/${APPIMAGE_NAME}"

echo "==> [1/5] Building 100% native Rust release binary..."
cd "${PROJECT_DIR}"
cargo build --release --locked 2>/dev/null || cargo build --release

BIN_PATH="${PROJECT_DIR}/target/release/${BIN_NAME}"
if [[ ! -f "${BIN_PATH}" ]]; then
  echo "ERROR: Compiled binary not found at ${BIN_PATH}" >&2
  exit 1
fi

echo "==> [2/5] Assembling ${APP_NAME}.AppDir..."
rm -rf "${APPDIR}"
mkdir -p \
  "${APPDIR}/usr/bin" \
  "${APPDIR}/usr/share/applications" \
  "${APPDIR}/usr/share/icons/hicolor/128x128/apps" \
  "${APPDIR}/usr/share/icons/hicolor/256x256/apps" \
  "${APPDIR}/usr/share/metainfo" \
  "${APPDIR}/usr/share/fonts" \
  "${OUT_DIR}"

cp "${BIN_PATH}" "${APPDIR}/usr/bin/${BIN_NAME}"
chmod +x "${APPDIR}/usr/bin/${BIN_NAME}"

# Copy Desktop Entry & AppStream Metainfo
cp "${SCRIPT_DIR}/xml-invoice-parser.desktop" "${APPDIR}/xml-invoice-parser.desktop"
cp "${SCRIPT_DIR}/xml-invoice-parser.desktop" "${APPDIR}/usr/share/applications/xml-invoice-parser.desktop"
cp "${SCRIPT_DIR}/com.hieu.xmlparser.metainfo.xml" "${APPDIR}/usr/share/metainfo/com.hieu.xmlparser.metainfo.xml"

# Copy Icons
cp "${PROJECT_DIR}/assets/icons/128x128.png" "${APPDIR}/xml-invoice-parser.png"
cp "${PROJECT_DIR}/assets/icons/128x128.png" "${APPDIR}/usr/share/icons/hicolor/128x128/apps/xml-invoice-parser.png"
cp "${PROJECT_DIR}/assets/icons/128x128@2x.png" "${APPDIR}/usr/share/icons/hicolor/256x256/apps/xml-invoice-parser.png"
ln -sf "xml-invoice-parser.png" "${APPDIR}/.DirIcon"

# Bundle a Vietnamese-capable sans font inside AppDir so UI never lacks diacritics on minimal distros
for FONT_CAND in \
  /usr/share/fonts/truetype/noto/NotoSans-Regular.ttf \
  /usr/share/fonts/noto/NotoSans-Regular.ttf \
  /usr/share/fonts/truetype/dejavu/DejaVuSans.ttf; do
  if [[ -f "${FONT_CAND}" ]]; then
    cp "${FONT_CAND}" "${APPDIR}/usr/share/fonts/NotoSans-Regular.ttf"
    echo "    Bundled font: ${FONT_CAND}"
    break
  fi
done

# Create AppRun entrypoint
cat > "${APPDIR}/AppRun" << 'EOF'
#!/usr/bin/env bash
HERE="$(dirname "$(readlink -f "${0}")")"
export APPDIR="${HERE}"
export PATH="${HERE}/usr/bin:${PATH}"
exec "${HERE}/usr/bin/xml-invoice-parser" "$@"
EOF
chmod +x "${APPDIR}/AppRun"

echo "==> [3/5] Locating or fetching appimagetool..."
APPIMAGETOOL_BIN="${APPIMAGETOOL:-}"
if [[ -z "${APPIMAGETOOL_BIN}" ]]; then
  if command -v appimagetool >/dev/null 2>&1; then
    APPIMAGETOOL_BIN="$(command -v appimagetool)"
  else
    TOOL_CACHE="${PROJECT_DIR}/target/appimage/appimagetool-${ARCH}.AppImage"
    if [[ ! -x "${TOOL_CACHE}" ]]; then
      curl -fsSL \
        "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-${ARCH}.AppImage" \
        -o "${TOOL_CACHE}"
      chmod +x "${TOOL_CACHE}"
    fi
    APPIMAGETOOL_BIN="${TOOL_CACHE}"
  fi
fi

echo "==> [4/5] Packaging ${APPIMAGE_NAME}..."
export ARCH="${ARCH}"
export VERSION="${VERSION}"

if "${APPIMAGETOOL_BIN}" --appimage-extract-and-run "${APPDIR}" "${APPIMAGE_PATH}" 2>/dev/null; then
  true
else
  "${APPIMAGETOOL_BIN}" "${APPDIR}" "${APPIMAGE_PATH}"
fi

chmod +x "${APPIMAGE_PATH}"

echo "==> [5/5] Generating SHA-256 checksum..."
(cd "${OUT_DIR}" && sha256sum "${APPIMAGE_NAME}" > "${APPIMAGE_NAME}.sha256")

echo ""
echo "DONE! Native Linux AppImage built successfully:"
ls -lh "${APPIMAGE_PATH}" "${APPIMAGE_PATH}.sha256"
