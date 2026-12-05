#!/usr/bin/env sh
# Installe Veldra Mesh pour l'utilisateur courant, sans droits administrateur :
# binaires dans ~/.local/share/veldra-mesh, icône et entrée dans le menu des
# applications, puis service d'arrière-plan au démarrage du PC.
# Cette installation se met à jour toute seule (de pair à pair).
#
# Usage : ./installer.sh            (depuis le dossier décompressé)
#         ./installer.sh <dossier>  (binaires pris dans <dossier>)
set -eu

SRC="${1:-$(dirname "$0")}"
DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
DEST="$DATA/veldra-mesh"
APPS="$DATA/applications"
ICONS="$DATA/icons/hicolor/128x128/apps"

for f in veldra veldrad; do
    [ -x "$SRC/$f" ] || { echo "Fichier manquant : $SRC/$f" >&2; exit 1; }
done
if ! ldconfig -p 2>/dev/null | grep -q 'libwebkit2gtk-4.1'; then
    echo "Attention : la bibliothèque WebKitGTK 4.1 semble absente."
    echo "  Debian, Ubuntu : sudo apt install libwebkit2gtk-4.1-0"
    echo "  Fedora         : sudo dnf install webkit2gtk4.1"
    echo "  Arch           : sudo pacman -S webkit2gtk-4.1"
fi

mkdir -p "$DEST" "$APPS" "$ICONS"
# Remplacement par renommage : marche même si l'ancienne version tourne.
for f in veldra veldrad; do
    cp "$SRC/$f" "$DEST/$f.nouveau"
    chmod 755 "$DEST/$f.nouveau"
    mv -f "$DEST/$f.nouveau" "$DEST/$f"
done
ICON="$SRC/veldra-mesh.png"
[ -f "$ICON" ] || ICON="$(dirname "$0")/../../app/src-tauri/icons/128x128.png"
[ -f "$ICON" ] && cp "$ICON" "$ICONS/veldra-mesh.png"
cp "$(dirname "$0")/desinstaller.sh" "$DEST/desinstaller.sh" 2>/dev/null || true

cat >"$APPS/veldra-mesh.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Veldra Mesh
GenericName=Partage pair à pair
Comment=Partage de fichiers de pair à pair, sans serveur
Exec="$DEST/veldra"
Icon=veldra-mesh
Terminal=false
Categories=Network;FileTransfer;P2P;
StartupWMClass=veldra
DESKTOP
chmod 644 "$APPS/veldra-mesh.desktop"
update-desktop-database "$APPS" >/dev/null 2>&1 || true
gtk-update-icon-cache -q "$DATA/icons/hicolor" >/dev/null 2>&1 || true

# Service d'arrière-plan : démarrage avec le PC, relancé sur la nouvelle version.
"$DEST/veldrad" install || echo "Le service démarrera à l'ouverture de l'application."

echo "Veldra Mesh est installé : cherchez « Veldra Mesh » dans le menu des applications."
