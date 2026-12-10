"""Webs de mentira para probar Majin en un Mac sin nadie delante; apunta lo que se le pide."""
import http.server, time, urllib.parse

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


VIDEO = """<!doctype html><meta charset=utf-8><title>Vídeo</title><body style="margin:0;background:#111">
<canvas id=c width=320 height=180 hidden></canvas><video id=v width=640 height=360 autoplay playsinline></video>
<script>
const c = document.getElementById('c'), x = c.getContext('2d'), v = document.getElementById('v'), decir = t => fetch('/dice?pip=' + t);
let n = 0;
setInterval(() => { x.fillStyle = `hsl(${n++ * 4} 70% 50%)`; x.fillRect(0, 0, 320, 180); }, 50);
v.srcObject = c.captureStream(20);
v.play();
for (const t of ['enterpictureinpicture', 'leavepictureinpicture', 'webkitpresentationmodechanged']) v.addEventListener(t, () => decir(t + '-' + (v.webkitPresentationMode || !!document.pictureInPictureElement)));
</script>"""

GRANDE = (bytes(range(251)) * 47809)[:12_000_000]


class H(http.server.BaseHTTPRequestHandler):
    def grande(self):
        """12 MB a 1 MB/s, que se pueden seguir por donde iban."""
        desde = int((self.headers.get("Range") or "bytes=0-")[6:].split("-")[0])
        print("grande desde", desde, flush=True)
        self.send_response(206 if desde else 200)
        self.send_header("Content-Type", "application/octet-stream")
        self.send_header("Content-Disposition", 'attachment; filename="grande.bin"')
        self.send_header("Content-Length", str(len(GRANDE) - desde))
        self.send_header("Accept-Ranges", "bytes")
        self.send_header("Cache-Control", "no-store")
        self.send_header("ETag", '"grande-1"')
        self.send_header("Last-Modified", "Thu, 10 Dec 2026 10:00:00 GMT")
        if desde:
            self.send_header("Content-Range", f"bytes {desde}-{len(GRANDE) - 1}/{len(GRANDE)}")
        self.end_headers()
        try:
            for i in range(desde, len(GRANDE), 100_000):
                self.wfile.write(GRANDE[i:i + 100_000])
                time.sleep(.1)
        except OSError:
            print("grande cortada", flush=True)

    def do_GET(self):
        r = urllib.parse.urlparse(self.path)
        print(self.headers.get("Host"), urllib.parse.unquote(self.path), "cookie" if self.headers.get("Cookie") else "", flush=True)
        if r.path == "/grande":
            return self.grande()
        if r.path == "/video":
            tipo, d = "text/html", VIDEO.encode()
        elif r.path in ("/a", "/b"):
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
