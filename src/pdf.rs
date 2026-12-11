//! Herramienta de PDF: una pestaña propia que el programa sirve desde dentro.
//! Sus librerías (pdf.js y pdf-lib, libres y gratuitas) solo se cargan al abrirla.
use std::borrow::Cow;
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

pub fn servir(_: wry::WebViewId, r: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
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
}
