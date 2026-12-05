#!/usr/bin/env bash
# Sur le PC du créateur : récupère, dans la dernière Release GitHub, les paquets
# Windows (64 bits, 32 bits et ARM64) compilés pour la version installée ici, et les range pour que le
# service les publie de pair à pair avec la version Linux. Ne fait rien sans
# l'outil `gh` connecté, ou quand ils sont déjà là.
set -euo pipefail

REPO="${VELDRA_REPO:-Veldra-opensource/veldra-mesh}"
INSTALLED="${XDG_DATA_HOME:-$HOME/.local/share}/veldra-mesh/veldrad"
A_PUBLIER="${XDG_DATA_HOME:-$HOME/.local/share}/org.veldra.app/maj/a-publier"

command -v gh >/dev/null || exit 0
[ -x "$INSTALLED" ] || exit 0
BUILD="$("$INSTALLED" build-id)"

# PC 64 bits, 32 bits et ARM.
for PLATFORM in windows-x86_64 windows-x86 windows-aarch64; do
  TARGET="$A_PUBLIER/$PLATFORM"
  [ "$(cat "$TARGET/build-id.txt" 2>/dev/null)" = "$BUILD" ] && continue
  TMP="$(mktemp -d)"
  if gh release download --repo "$REPO" --pattern "*-maj-$PLATFORM.zip" --dir "$TMP" >/dev/null 2>&1 \
    && unzip -q -o "$TMP"/*.zip -d "$TMP/paquet" \
    && [ "$(tr -d '\r\n ' < "$TMP/paquet/build-id.txt")" = "$BUILD" ]; then
    # Seulement si c'est exactement la version installée ici.
    rm -rf "$TARGET"
    mkdir -p "$TARGET"
    cp "$TMP/paquet/veldra.exe" "$TMP/paquet/veldrad.exe" "$TARGET/"
    echo "$BUILD" > "$TARGET/build-id.txt"
    echo "$(date -Is) : paquet $PLATFORM $BUILD prêt à publier"
  fi
  rm -rf "$TMP"
done
