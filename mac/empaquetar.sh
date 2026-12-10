#!/bin/bash
# Monta Majin.app y su .dmg en target/mac. Sin argumentos, para Apple Silicon e Intel; con uno, solo para ese destino.
set -euo pipefail
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=14.0
destinos=("${1:-aarch64-apple-darwin}")
[ $# -eq 0 ] && destinos+=(x86_64-apple-darwin)
salida=target/mac app=target/mac/Majin.app
rm -rf "$salida" && mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
# Sin rutas de quien compila dentro del programa.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=~ --remap-path-prefix=$PWD=majin"
hechos=()
for d in "${destinos[@]}"; do
  cargo build --release --locked --target "$d"
  hechos+=("target/$d/release/majin")
done
lipo -create -output "$app/Contents/MacOS/majin" "${hechos[@]}"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
sed "s/VERSION/$version/" mac/Info.plist > "$app/Contents/Info.plist"
iconos=$(mktemp -d)/majin.iconset && mkdir "$iconos"
for t in 16 32 128 256 512; do
  sips -z $t $t docs/logo.png --out "$iconos/icon_${t}x$t.png" > /dev/null
  sips -z $((t * 2)) $((t * 2)) docs/logo.png --out "$iconos/icon_${t}x$t@2x.png" > /dev/null
done
iconutil -c icns "$iconos" -o "$app/Contents/Resources/majin.icns"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
# Para instalarlo: se abre y se arrastra a Aplicaciones.
mkdir "$salida/disco"
ditto "$app" "$salida/disco/Majin.app"
ln -s /Applications "$salida/disco/Applications"
hdiutil create -quiet -volname Majin -srcfolder "$salida/disco" -fs HFS+ -format UDZO "$salida/Majin-macos.dmg"
hdiutil verify -quiet "$salida/Majin-macos.dmg"
lipo -info "$app/Contents/MacOS/majin"
ls -l "$salida"
