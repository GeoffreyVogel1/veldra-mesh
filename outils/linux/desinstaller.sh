#!/usr/bin/env sh
# Retire Veldra Mesh installé pour l'utilisateur courant. Votre compte, vos
# réglages et vos téléchargements sont gardés.
set -eu

DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
DEST="$DATA/veldra-mesh"

[ -x "$DEST/veldrad" ] && "$DEST/veldrad" uninstall || true
pkill -x veldra 2>/dev/null || true
rm -f "$DATA/applications/veldra-mesh.desktop" "$DATA/icons/hicolor/128x128/apps/veldra-mesh.png"
rm -f "$DEST/veldra" "$DEST/veldrad" "$DEST/veldra.ancien" "$DEST/veldrad.ancien" "$DEST/desinstaller.sh"
rmdir "$DEST" 2>/dev/null || true
update-desktop-database "$DATA/applications" >/dev/null 2>&1 || true
echo "Veldra Mesh est désinstallé. Vos données restent dans ~/.local/share/org.veldra.app."
