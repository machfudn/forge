#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_DIR="${HOME}/.local/bin"
ICON_DIR="${HOME}/.local/share/icons/hicolor/128x128/apps"
APP_DIR="${HOME}/.local/share/applications"

mkdir -p "${BIN_DIR}" "${ICON_DIR}" "${APP_DIR}"

install -m 0755 "${SCRIPT_DIR}/forge-app" "${BIN_DIR}/forge-app"
install -m 0644 "${SCRIPT_DIR}/icon.png" "${ICON_DIR}/forge-desktop.png"

sed "s|^Exec=.*|Exec=${BIN_DIR}/forge-app|" \
  "${SCRIPT_DIR}/forge-desktop.desktop" > "${APP_DIR}/forge-desktop.desktop"
chmod 0644 "${APP_DIR}/forge-desktop.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "${APP_DIR}" >/dev/null 2>&1 || true
fi

echo "Installed Forge Desktop launcher to ${APP_DIR}/forge-desktop.desktop"
