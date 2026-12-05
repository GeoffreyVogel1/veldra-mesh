#!/usr/bin/env bash
# Sur le PC du créateur : récupère, dans la dernière Release GitHub, le paquet
# Windows compilé pour la version installée ici, et le range pour que le
# service le publie de pair à pair avec la version Linux. Ne fait rien sans
# l'outil `gh` connecté, ou quand le paquet est déjà là.
set -euo pipefail

REPO="${VELDRA_REPO:-Veldra-opensource/veldra-mesh}"
INSTALLED="${XDG_DATA_HOME:-$HOME/.local/share}/veldra-mesh/veldrad"
TARGET="${XDG_DATA_HOME:-$HOME/.local/share}/org.veldra.app/maj/a-publier/windows-x86_64"

command -v gh >/dev/null || exit 0
[ -x "$INSTALLED" ] || exit 0
BUILD="$("$INSTALLED" build-id)"
[ "$(cat "$TARGET/build-id.txt" 2>/dev/null)" = "$BUILD" ] && exit 0

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
gh release download --repo "$REPO" --pattern '*-maj-windows-x86_64.zip' --dir "$TMP" >/dev/null 2>&1 || exit 0
unzip -q -o "$TMP"/*.zip -d "$TMP/paquet"
# Seulement si c'est exactement la version installée ici.
[ "$(tr -d '\r\n ' < "$TMP/paquet/build-id.txt")" = "$BUILD" ] || exit 0
rm -rf "$TARGET"
mkdir -p "$TARGET"
cp "$TMP/paquet/veldra.exe" "$TMP/paquet/veldrad.exe" "$TARGET/"
echo "$BUILD" > "$TARGET/build-id.txt"
echo "$(date -Is) : paquet Windows $BUILD prêt à publier"
