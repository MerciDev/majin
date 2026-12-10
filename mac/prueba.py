"""Webs de mentira para probar Majin en un Mac sin nadie delante; apunta lo que se le pide."""
import http.server, sys, threading, urllib.parse

PAGINA = """<!doctype html><title>Prueba {n}</title><link rel=icon href=/icono.png>
<style>body{{font:20px sans-serif;background:{c};height:2000px}}#AD_300{{width:300px;height:50px;background:red}}</style>
<h1>Prueba {n}</h1><a id=e href=/b>Enlace</a> <input id=i placeholder=texto> <div id=AD_300>anuncio</div>
<script src=/wppas.min.js></script><script src="http://000491b06a.com:8123/dominio.js"></script>
<p><button id=aviso onclick="alert('Hola')">Aviso</button> <button id=ventana onclick="window.open('/b','v','width=400,height=300')">Ventana</button></p>
<form action=/b><input name=usuario autocomplete=username> <input name=clave type=password></form>
<iframe src="http://000491b06a.com:8123/marco" width=100 height=40></iframe>
<script>
const decir = (k, v) => fetch('/dice?' + k + '=' + encodeURIComponent(v));
let cuadros = 0, n = 0;
const cuadro = () => {{ cuadros++; requestAnimationFrame(cuadro); }};
cuadro();
if (location.search === '?ritmo') setInterval(() => {{ decir('ritmo', ++n + ' ' + document.visibilityState + ' cuadros ' + (cuadros > 5 ? 'si' : 'no')); cuadros = 0; }}, 250);
decir('ua', navigator.userAgent); decir('ipc', typeof window.ipc);
addEventListener('load', () => setTimeout(() => {{ decir('anuncio', getComputedStyle(AD_300).display); decir('ancho', innerWidth + 'x' + innerHeight); decir('visible', document.visibilityState); }}, 1500));
for (const t of ['keydown', 'input', 'click', 'contextmenu']) addEventListener(t, e => decir(t, (e.metaKey ? 'cmd+' : '') + (e.key || e.target.id || e.target.tagName) + (t === 'input' ? '=' + e.target.value : '')));
</script>"""


class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        r = urllib.parse.urlparse(self.path)
        print(self.headers.get("Host"), urllib.parse.unquote(self.path), "cookie" if self.headers.get("Cookie") else "", flush=True)
        if r.path in ("/a", "/b"):
            tipo, d = "text/html", PAGINA.format(n=r.path[1].upper(), c="#cfe8ff" if r.path == "/a" else "#ffe2c9").encode()
        elif r.path == "/icono.png":
            tipo, d = "image/png", open("docs/logo.png", "rb").read()
        elif r.path == "/archivo":
            tipo, d = "application/octet-stream", b"hola"
        else:
            tipo, d = "text/plain", b""
        self.send_response(200)
        self.send_header("Content-Type", tipo)
        self.send_header("Content-Length", str(len(d)))
        self.send_header("Cache-Control", "no-store")
        if r.path in ("/a", "/b"):
            self.send_header("Set-Cookie", "prueba=1; Max-Age=9999")
        self.end_headers()
        self.wfile.write(d)

    def log_message(self, *_):
        pass


http.server.ThreadingHTTPServer(("127.0.0.1", 8123), H).serve_forever()
