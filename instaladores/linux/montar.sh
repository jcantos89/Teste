#!/usr/bin/env bash
# Monta o AppImage a partir do programa já compilado.
# uso: montar.sh <programa> <versão> <pasta de saída>
set -euo pipefail

programa=$(realpath "$1")
versao=$2
mkdir -p "$3"
saida=$(realpath "$3")
aqui=$(cd "$(dirname "$0")" && pwd)
trabalho=$(mktemp -d)
trap 'rm -r "$trabalho"' EXIT

baixar() { # endereço, sha256, destino
    curl --fail --silent --show-error --location --retry 3 --output "$3" "$1"
    echo "$2  $3" | sha256sum --check --quiet
}
origem=https://github.com/AppImage
baixar "$origem/appimagetool/releases/download/1.9.0/appimagetool-x86_64.AppImage" \
    46fdd785094c7f6e545b61afcfb0f3d98d8eab243f644b4b17698c01d06083d1 "$trabalho/appimagetool"
baixar "$origem/type2-runtime/releases/download/20251108/runtime-x86_64" \
    2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d "$trabalho/runtime"
chmod +x "$trabalho/appimagetool"

pasta=$trabalho/AppDir
icones=$pasta/usr/share/icons/hicolor/256x256/apps
install -D -m 755 "$programa" "$pasta/usr/bin/pizzaria-gestor"
install -D -m 644 "$aqui/pizzaria-gestor.desktop" "$pasta/usr/share/applications/pizzaria-gestor.desktop"
install -D -m 644 "$aqui/../icone.png" "$icones/pizzaria-gestor.png"
ln -s usr/bin/pizzaria-gestor "$pasta/AppRun"
ln -s usr/share/applications/pizzaria-gestor.desktop "$pasta/pizzaria-gestor.desktop"
ln -s usr/share/icons/hicolor/256x256/apps/pizzaria-gestor.png "$pasta/pizzaria-gestor.png"
ln -s pizzaria-gestor.png "$pasta/.DirIcon"

# Sem depender de FUSE na máquina que monta.
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$trabalho/appimagetool" --no-appstream \
    --runtime-file "$trabalho/runtime" "$pasta" "$saida/PizzariaGestor-$versao-x86_64.AppImage"
