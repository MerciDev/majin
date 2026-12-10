#!/bin/bash
# En el Mac de GitHub: instala la versión 0.0.1, espera a que se actualice y la reinicia desde el menú.
cd "$(dirname "$0")/.."
p=$PWD/target/pruebas; mkdir -p "$p" target/datos-prueba
swiftc -O mac/raton.swift -o target/raton
app=/Applications/Majin.app
ditto target/mac/Majin.app "$app"
version() { /usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' "$app/Contents/Info.plist"; }
foto() { sleep 2; screencapture -x target/foto.png; sips -Z 1024 -s format jpeg -s formatOptions 55 target/foto.png --out "$p/$1.jpg" > /dev/null; }
echo "antes: $(version)"
"$app/Contents/MacOS/majin" --datos "$PWD/target/datos-prueba" & primero=$!
for _ in $(seq 120); do [ "$(version 2> /dev/null)" != 0.0.1 ] && break; sleep 1; done
echo "después: $(version)"
[ "$(version)" != 0.0.1 ] || { foto sin-actualizar; exit 1; }
sleep 4; osascript -e 'tell application "System Events" to key code 53'
target/raton 216 47; foto menu
target/raton 300 89; sleep 8; foto reiniciado
kill -0 $primero 2> /dev/null && { echo "MAL: no se ha reiniciado"; exit 1; }
pgrep -fl "$app/Contents/MacOS/majin" || { echo "MAL: no ha vuelto a abrirse"; exit 1; }
ls -a /Applications | grep -i majin
[ ! -e /Applications/.Majin-vieja.app ] && codesign --verify --strict "$app" && echo "bien: actualizado, reiniciado y sin restos"
