//! Herramienta de PDF: una pestaña propia que el programa sirve desde dentro.
//! Sus librerías (pdf.js y pdf-lib, libres y gratuitas) solo se cargan al abrirla.
use std::{borrow::Cow, sync::Mutex};
use wry::http::{Request, Response, header::CONTENT_TYPE};

pub const ESQUEMA: &str = "majinpdf";
/// Dirección de la herramienta tal como la ve cada motor.
#[cfg(windows)]
pub const URL: &str = "http://majinpdf.localhost/";
#[cfg(not(windows))]
pub const URL: &str = "majinpdf://localhost/";

/// Ninguna web de fuera: todo lo que usa va dentro del programa.
const CSP: &str = "default-src 'self' blob: data:; img-src 'self' blob: data:; style-src 'self' 'unsafe-inline'; script-src 'self'; worker-src 'self' blob:; connect-src 'self' blob: data:; object-src 'none'";

pub fn es_pdf(url: &str) -> bool {
    url.starts_with(URL)
}

/// PDF de webs que esperan a que la herramienta los recoja: número, nombre y bytes.
static TRAIDOS: Mutex<Vec<(u32, String, Vec<u8>)>> = Mutex::new(Vec::new());
const TOPE: u64 = 200 << 20;

/// Lo deja listo para la herramienta y da la dirección con la que lo abre.
pub fn dejar(nombre: String, bytes: Vec<u8>) -> String {
    let mut l = TRAIDOS.lock().unwrap_or_else(|e| e.into_inner());
    let n = l.last().map_or(1, |t| t.0 + 1);
    // Solo los últimos: si nadie los recoge, no se acumulan.
    if l.len() >= 3 {
        l.remove(0);
    }
    let url = format!("{URL}?abrir={n}");
    l.push((n, nombre, bytes));
    url
}

fn recoger(n: &str) -> Option<(String, Vec<u8>)> {
    let mut l = TRAIDOS.lock().unwrap_or_else(|e| e.into_inner());
    let i = l.iter().position(|t| t.0.to_string() == n)?;
    let (_, nombre, bytes) = l.remove(i);
    Some((nombre, bytes))
}

fn descifrar(t: &str) -> String {
    let b = t.as_bytes();
    let mut s = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match (b[i], b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(c)) => {
                s.push(c);
                i += 3;
            }
            (c, _) => {
                s.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&s).into()
}

/// Nombre del archivo según la dirección.
fn nombre(url: &str) -> String {
    let ruta = url.split(['?', '#']).next().unwrap_or("");
    let n = descifrar(ruta.rsplit('/').next().unwrap_or("")).replace(['\\', ':', '*', '?', '"', '<', '>', '|'], "");
    let n = n.trim();
    match n {
        "" => "documento.pdf".into(),
        n if n.to_lowercase().ends_with(".pdf") => n.into(),
        n => format!("{n}.pdf"),
    }
}

/// El PDF que enseña una pestaña: del disco o bajado otra vez (por la VPN si está puesta).
pub fn traer(url: &str) -> Option<(String, Vec<u8>)> {
    let bytes = if let Some(r) = url.strip_prefix("file://") {
        let r = descifrar(r.split(['?', '#']).next()?);
        #[cfg(windows)]
        let r = r.trim_start_matches('/').to_string();
        (std::fs::metadata(&r).ok()?.len() <= TOPE).then_some(())?;
        std::fs::read(r).ok()?
    } else if url.starts_with("https://") || url.starts_with("http://") {
        let a = std::env::temp_dir().join(format!("majin-pdf-{}-{}.pdf", std::process::id(), crate::sesion::azar()));
        let mut c = crate::sistema::orden("curl")?;
        c.args(["-q", "-sSfL", "--proto", "=https,http", "--connect-timeout", "20", "--max-time", "300", "--max-filesize"]).arg(TOPE.to_string());
        if let Some(p) = crate::vpn::puerto() {
            c.arg("--proxy").arg(format!("socks5h://127.0.0.1:{p}"));
        }
        let bien = c.arg("-o").arg(&a).arg(url).status().is_ok_and(|e| e.success());
        let b = std::fs::read(&a).ok().filter(|_| bien);
        let _ = std::fs::remove_file(&a);
        b?
    } else {
        return None;
    };
    bytes.windows(5).take(1024).any(|w| w == b"%PDF-").then(|| (nombre(url), bytes))
}

pub fn servir(_: wry::WebViewId, r: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    if let Some(n) = r.uri().path().strip_prefix("/traido/") {
        return match recoger(n) {
            Some((nombre, bytes)) => Response::builder()
                .header(CONTENT_TYPE, "application/pdf")
                .header("X-Nombre", nombre.bytes().map(|c| format!("%{c:02X}")).collect::<String>())
                .header("Cache-Control", "no-store")
                .body(Cow::Owned(bytes)),
            None => Response::builder().status(404).body(Cow::Borrowed(&[][..])),
        }
        .unwrap_or_else(|_| Response::new(Cow::Borrowed(&[][..])));
    }
    let (tipo, cuerpo): (&str, &'static [u8]) = match r.uri().path() {
        "/" | "/index.html" => ("text/html; charset=utf-8", include_bytes!("../ui/pdf/index.html")),
        "/pdf.css" => ("text/css; charset=utf-8", include_bytes!("../ui/pdf/pdf.css")),
        "/app.js" => ("text/javascript; charset=utf-8", include_bytes!("../ui/pdf/app.js")),
        "/pdf.min.mjs" => ("text/javascript; charset=utf-8", include_bytes!("../ui/pdf/vendor/pdf.min.mjs")),
        "/pdf.worker.min.mjs" => ("text/javascript; charset=utf-8", include_bytes!("../ui/pdf/vendor/pdf.worker.min.mjs")),
        "/pdf-lib.min.js" => ("text/javascript; charset=utf-8", include_bytes!("../ui/pdf/vendor/pdf-lib.min.js")),
        _ => ("text/plain", b""),
    };
    let estado = if cuerpo.is_empty() { 404 } else { 200 };
    Response::builder()
        .status(estado)
        .header(CONTENT_TYPE, tipo)
        .header("Content-Security-Policy", CSP)
        .header("Cache-Control", "no-store")
        .body(Cow::Borrowed(cuerpo))
        .unwrap_or_else(|_| Response::new(Cow::Borrowed(&[][..])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sirve_lo_suyo() {
        let pedir = |p: &str| servir("x", Request::builder().uri(format!("{URL}{p}")).body(Vec::new()).unwrap());
        assert_eq!(pedir("").status(), 200);
        assert_eq!(pedir("pdf-lib.min.js").status(), 200);
        assert_eq!(pedir("../Cargo.toml").status(), 404);
        assert!(es_pdf(&format!("{URL}?x")));
    }

    #[test]
    fn recoge_una_vez() {
        let url = dejar("a.pdf".into(), b"%PDF-1".to_vec());
        let n = url.rsplit('=').next().unwrap();
        let pedir = || servir("x", Request::builder().uri(format!("{URL}traido/{n}")).body(Vec::new()).unwrap());
        assert_eq!(pedir().status(), 200);
        assert_eq!(pedir().status(), 404);
    }

    #[test]
    fn nombres() {
        assert_eq!(nombre("https://x.com/a/Factura%20Enero.pdf?t=1"), "Factura Enero.pdf");
        assert_eq!(nombre("https://x.com/descargar"), "descargar.pdf");
        assert_eq!(nombre("https://x.com/"), "documento.pdf");
    }
}
