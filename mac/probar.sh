#!/bin/bash
# Arranca Majin en el Mac de GitHub, lo maneja con el teclado y deja capturas en target/pruebas.
cd "$(dirname "$0")/.."
p=$PWD/target/pruebas d=$PWD/target/pruebas/datos
rm -rf "$p" && mkdir -p "$d"
echo "127.0.0.1 000491b06a.com" | sudo tee -a /etc/hosts > /dev/null
python3 mac/prueba.py > "$p/web.txt" 2>&1 &
web=$!
foto() { sleep "${2:-1.5}"; screencapture -x "$p/$1.png"; sips -Z 1100 -s format jpeg -s formatOptions 60 "$p/$1.png" --out "$p/$1.jpg" > /dev/null; rm "$p/$1.png"; echo "foto $1"; }
teclas() { osascript -e "tell application \"System Events\" to $1" || echo "sin teclado: $1"; }
escribir() { teclas "keystroke \"$1\""; sleep .4; teclas "key code 36"; }
target/mac/Majin.app/Contents/MacOS/majin --datos "$d" 2> "$p/errores.txt" &
majin=$!
for _ in $(seq 120); do grep -q "bloqueador 2" "$p/errores.txt" && break; kill -0 $majin 2> /dev/null || break; sleep 1; done
cat "$p/errores.txt"
foto 1-inicio
teclas 'set frontmost of (first process whose unix id is '$majin') to true'
escribir "http://localhost:8123/a"
foto 2-pagina 5
teclas 'keystroke "t" using command down'
foto 3-buscador
escribir "http://localhost:8123/b"
foto 4-otra 4
teclas 'key code 48 using control down'
foto 5-rotar 2
teclas 'keystroke "k" using command down'
teclas 'keystroke "f" using command down'
foto 6-buscar
teclas 'key code 53'
teclas 'keystroke "," using command down'
foto 7-ajustes 2
teclas 'keystroke "w" using command down'
teclas 'keystroke "f" using {command down, control down}'
foto 8-completa 4
teclas 'key code 53'
sleep 3
escribir_fallo() { teclas 'keystroke "l" using command down'; sleep .5; escribir "http://localhost:9/"; }
escribir_fallo
foto 9-fallo 3
ps -axo pid,rss,comm | grep -iE "majin|WebKit" | grep -v grep
kill -0 $majin && echo "sigue en marcha" || echo "SE HA CERRADO"
teclas 'keystroke "q" using command down'
for _ in $(seq 10); do kill -0 $majin 2> /dev/null || break; sleep 1; done
kill -0 $majin 2> /dev/null && { echo "NO SE CIERRA"; sample $majin 2 -file "$p/muestra.txt" > /dev/null; kill -9 $majin; }
wait $majin; echo "codigo $?"
echo "--- errores"; cat "$p/errores.txt"
echo "--- sesion"; head -c 1500 "$d/sesion.json"; echo
echo "--- web"; sort "$p/web.txt" | uniq -c
kill $web
ls ~/Library/Logs/DiagnosticReports/ | grep -i majin && cp ~/Library/Logs/DiagnosticReports/majin* "$p/"
rm -rf "$d"
true
