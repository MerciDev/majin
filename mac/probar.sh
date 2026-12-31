#!/bin/bash
# Arranca Majin en el Mac de GitHub, que empieza limpio, lo maneja con teclado y ratón y deja capturas en target/pruebas.
# Las posiciones son para su pantalla, de 1024 × 768. PARTES elige qué probar: general, descargas, flotar, escritorio o todo.
cd "$(dirname "$0")/.."
p=$PWD/target/pruebas d=$PWD/target/datos-prueba
mkdir -p "$p" "$d"
swiftc -O mac/raton.swift -o target/raton
echo "127.0.0.1 000491b06a.com" | sudo tee -a /etc/hosts > /dev/null
python3 mac/prueba.py > "$p/web.txt" 2>&1 &
web=$!
foto() { sleep "${2:-1.5}"; screencapture -x "target/foto.png"; sips -Z 1024 -s format jpeg -s formatOptions 55 target/foto.png --out "$p/$1.jpg" > /dev/null; echo "foto $1"; }
teclas() { osascript -e "tell application \"System Events\" to $1" || echo "sin teclado: $1"; }
orden() { teclas "keystroke \"$1\" using command down"; sleep .6; }
escape() { teclas 'key code 53'; sleep .5; }
escribir() { teclas "keystroke \"$1\""; sleep .4; teclas "key code 36"; }
ir() { orden l; orden a; escribir "$1"; sleep "${2:-2}"; }
raton() { target/raton "$@"; sleep .7; }
delante() { teclas 'set frontmost of (first process whose unix id is '$majin') to true'; }
abrir() {
  # Las coordenadas de las pruebas son con el lateral a la izquierda.
  [ -f "$d/config.json" ] || echo '{"derecha":false,"arriba":false}' > "$d/config.json"
  target/mac/Majin.app/Contents/MacOS/majin --datos "$d" 2>> "$p/errores.txt" &
  majin=$!
  sleep 3
  delante
}
cerrar() {
  orden q
  for _ in $(seq 10); do kill -0 $majin 2> /dev/null || break; sleep 1; done
  kill -0 $majin 2> /dev/null && { echo "NO SE CIERRA"; sample $majin 2 -file "$p/muestra.txt" > /dev/null; kill -9 $majin; }
  wait $majin; echo "codigo $?"
}
quiero() { [ "${PARTES:-todo}" = todo ] || [[ " $PARTES " == *" $1 "* ]]; }
limpio() { d=$PWD/target/datos-$1; mkdir -p "$d"; abrir; sleep 4; }
if quiero general || quiero escritorio; then
echo "--- general"
abrir
for _ in $(seq 60); do grep -q "bloqueador 2" "$p/errores.txt" && break; sleep 1; done
escribir "http://localhost:8123/a"; sleep 3
raton 216 47; foto 01-menu; raton 216 200 mover; foto 02-menu-encima .5; escape
raton 215 93; foto 03-sitio; escape
raton 198 682; foto 04-limite .3; foto 04-limite-luego 4; escape
raton 24 682; raton 100 639; foto 04-monitor 4; escape; raton 500 600
raton 278 144 der; foto 05-contextual; escape
raton 278 144 cmd; foto 06-fondo 3
raton 80 215 der; foto 07-pestana; escape
raton 80 215; raton 500 600
orden f; teclas 'keystroke "Prueba"'; foto 08-buscar; escape
raton 500 600
ir "http://localhost:8199/" 3; foto 09-fallo
ir "http://localhost:8123/archivo" 3; ls -l ~/Downloads; foto 10-descarga
ir "http://localhost:8123/a" 3; foto 11-botones
raton 270 190; foto 12-aviso; teclas 'key code 36'; sleep 1
raton 327 190; foto 13-ventana 3; orden w
foto 13-tras-cerrar
echo "ipc en /b: $(grep -c 'ipc=object' "$p/web.txt") (2 = también la emergente)"
orden ,; raton 340 262; foto 14-claves; orden w
raton 80 215; raton 500 600; orden +; orden +; foto 14-zoom; orden 0; orden r
orden n; foto 15-otra-ventana 4
pgrep -x majin | grep -vx $majin | while read -r otra; do kill "$otra"; done; sleep 1; delante
orden t; escribir "https://www.youtube.com/watch?v=jNQXAC9IVRw"; foto 16-youtube 10
orden t; escribir "https://es.wikipedia.org/wiki/WebKit"; foto 17-wikipedia 6
raton 215 93; raton 235 274; foto 17-oscura 3; escape
cerrar
fi
if quiero descargas; then
echo "--- descargas"
limpio descargas
ir "http://localhost:8123/archivo" 3
buena=$(python3 -c "import hashlib; print(hashlib.sha256((bytes(range(251)) * 39841)[:10_000_000]).hexdigest())")
baja() { stat -f %z ~/Downloads/"$1" 2> /dev/null || echo no; }
xattr -p com.apple.quarantine ~/Downloads/archivo* || echo "MAL: sin marca de internet"
orden t; escribir "http://localhost:8123/grande"; sleep 2; foto 24-bajando .1
orden j; foto 25-panel .5
raton 286 ${FILA_Y:-544}; a=$(baja grande.bin); sleep 2; echo "en pausa: $a y $(baja grande.bin)"; foto 26-pausa .1
raton 286 ${FILA_Y:-544}; sleep 2; echo "sigue: $(baja grande.bin)"; foto 27-sigue .1
escape; orden w; sleep 7; foto 28-acabada .1
[ "$(shasum -a 256 ~/Downloads/grande.bin | cut -d' ' -f1)" = "$buena" ] && echo "bien: entera tras pausar y cerrar su pestaña" || echo "MAL: no está entera"
xattr -p com.apple.quarantine ~/Downloads/grande.bin || echo "MAL: sin marca de internet"
orden j; foto 29-lista .5; escape; foto 30-escondido .6
orden t; escribir "http://localhost:8123/grande"; sleep 3; orden w; sleep 1
cerrar
ls -l ~/Downloads; cat "$d/descargas.json"
fi
if quiero flotar; then
echo "--- imagen en imagen"
limpio flotar
orden t; escribir "http://localhost:8123/video"; foto 31-video 4
raton 216 47; foto 32-menu .5; raton 300 518; foto 33-flotando 3
grep pip "$p/web.txt" || echo "MAL: no flota"
cerrar
fi
if quiero gotero; then
echo "--- cuentagotas"
limpio gotero
orden t; escribir "http://localhost:8123/a"; sleep 3
raton 216 47; raton 300 486; foto 34-muestreo 1; raton 600 420; foto 35-color 2
cerrar
grep -A3 '"colores"' "$d/config.json" | tr -d ' \n'; echo
grep -q '#cfe8ff' "$d/config.json" && echo "bien: coge el color" || echo "MAL: no coge el color"
fi
if quiero musica; then
echo "--- música"
limpio musica
orden t; escribir "http://localhost:8123/a"; sleep 3
raton 216 47; raton 300 454; foto 37-musica 10
raton 216 47; raton 300 454; foto 38-sin-musica 2
cerrar
fi
if quiero vpn; then
echo "--- vpn"
d=$PWD/target/datos-vpn; rm -rf "$d"; mkdir -p "$d"
echo '{"derecha":false,"arriba":false,"vpn":true,"vpn_salida":"tor:de"}' > "$d/config.json"
abrir; sleep 4
pu=$(python3 -c "import json;print(json.load(open('$d/motor.json'))['vpn'])")
r=""
for _ in $(seq 24); do r=$(curl -s --max-time 20 --socks5-hostname "127.0.0.1:$pu" https://check.torproject.org/api/ip); echo "$r" | grep -q '"IsTor":true' && break; sleep 5; done
echo "tor: $r"
echo "$r" | grep -q '"IsTor":true' && echo "bien: sale por Tor" || echo "MAL: no sale por Tor"
ip=$(echo "$r" | python3 -c "import json,sys;print(json.load(sys.stdin).get('IP',''))" 2>/dev/null)
[ -n "$ip" ] && echo "país: $(curl -s "https://onionoo.torproject.org/details?search=$ip" | python3 -c "import json,sys;print(json.load(sys.stdin)['relays'][0]['country'])" 2>/dev/null)"
ir "https://check.torproject.org/" 10; foto 36-tor 2
cerrar
fi
if quiero escritorio; then
echo "--- otro escritorio"
d=$PWD/target/datos-prueba
abrir
orden t; escribir "http://localhost:8123/a?ritmo"; sleep 3
otro_escritorio() {
  open -a TextEdit; sleep 2; teclas 'keystroke "n" using command down'; sleep 1
  teclas 'keystroke "f" using {command down, control down}'; sleep 4
  antes=$(grep -c ritmo "$p/web.txt"); sleep 6
  echo "$1: $(($(grep -c ritmo "$p/web.txt") - antes)) avisos en 6 s; $(grep ritmo "$p/web.txt" | tail -1)"
  foto "$2" .2; pkill -x TextEdit; sleep 3; delante; sleep 2
}
otro_escritorio "sin mantener" 19-otro-sin
foto 20-antes
activa=${ACTIVA_Y:-371}
raton 80 $activa der; foto 21-menu-pestana; raton 150 $((activa + 99)); raton 80 $activa der; foto 22-marcada; escape
otro_escritorio "mantenida" 23-otro-con
cerrar
fi
if quiero general || quiero enlaces; then
echo "--- enlaces de fuera"
d=$PWD/target/datos-enlaces app=$PWD/target/mac/Majin.app
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$app"
osascript -l JavaScript -e 'ObjC.import("AppKit"); ObjC.deepUnwrap($.NSWorkspace.sharedWorkspace.URLsForApplicationsToOpenURL($.NSURL.URLWithString("https://example.com/")).valueForKey("path")).join("\n")' | grep -q "Majin.app" && echo "bien: macOS lo ofrece como navegador" || echo "MAL: macOS no lo ofrece"
open -a "$app" "http://localhost:8123/cerrado" --args --datos "$d"; sleep 12
open -a "$app" "http://localhost:8123/abierto"; sleep 6
for x in cerrado abierto; do grep -q "/$x" "$p/web.txt" && echo "bien: enlace con Majin $x" || echo "MAL: enlace con Majin $x"; done
echo "ventanas: $(pgrep -x majin | wc -l)"
foto 24-enlaces; orden q; sleep 3; pkill -x majin
fi
if quiero general; then
echo "--- segunda vez"
d=$PWD/target/datos-prueba
abrir
foto 18-reabierto 4
ps -axo pid,rss,comm | grep -iE "majin|WebKit" | grep -v grep
footprint $majin 2> /dev/null | head -5
cerrar
fi
echo "--- errores"; cat "$p/errores.txt"
echo "--- web"; sort "$p/web.txt" | uniq -c
kill $web
cp ~/Library/Logs/DiagnosticReports/majin* "$p/" 2> /dev/null && echo "HAY INFORMES DE CIERRE"
true
