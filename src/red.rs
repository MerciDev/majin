//! Peticiones con la red de Windows, que comprueba los certificados y respeta el proxy del equipo.
use windows::{Win32::Networking::WinHttp::*, core::{HSTRING, PCWSTR, w}};

const TOPE: usize = 64 << 20;

struct Asa(*mut core::ffi::c_void);

impl Drop for Asa {
    fn drop(&mut self) {
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn asa(p: *mut core::ffi::c_void) -> Option<Asa> {
    (!p.is_null()).then_some(Asa(p))
}

/// Código y cuerpo de la respuesta. No sigue redirecciones: llevarían las credenciales a otro sitio.
pub fn pedir(url: &str, cuerpo: Option<&[u8]>, cabeceras: &[(&str, &str)]) -> Option<(u32, Vec<u8>)> {
    let (protocolo, resto) = url.split_once("://")?;
    let (sitio, ruta) = resto.split_once('/').unwrap_or((resto, ""));
    let seguro = protocolo == "https";
    let (host, puerto) = match sitio.split_once(':') {
        Some((h, p)) => (h, p.parse().ok()?),
        None => (sitio, if seguro { 443 } else { 80 }),
    };
    let lineas: String = cabeceras.iter().filter(|c| !c.1.contains(['\r', '\n'])).map(|(k, v)| format!("{k}: {v}\r\n")).collect();
    unsafe {
        let s = asa(WinHttpOpen(w!("Majin"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
        WinHttpSetTimeouts(s.0, 10_000, 15_000, 30_000, 60_000).ok()?;
        let c = asa(WinHttpConnect(s.0, &HSTRING::from(host), puerto, 0))?;
        let metodo = if cuerpo.is_some() { w!("POST") } else { w!("GET") };
        let marcas = if seguro { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
        let r = asa(WinHttpOpenRequest(c.0, metodo, &HSTRING::from(format!("/{ruta}")), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), marcas))?;
        let quita = WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION;
        WinHttpSetOption(Some(r.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&quita.to_ne_bytes())).ok()?;
        let lineas: Vec<u16> = lineas.encode_utf16().collect();
        let d = cuerpo.unwrap_or_default();
        // Vacíos tienen que ir como nulos: si no, se lee una dirección que no existe.
        WinHttpSendRequest(r.0, Some(&lineas[..]).filter(|l| !l.is_empty()), (!d.is_empty()).then_some(d.as_ptr() as _), d.len() as u32, d.len() as u32, 0).ok()?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut()).ok()?;
        let (mut codigo, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut codigo as *mut u32 as _), &mut n, std::ptr::null_mut()).ok()?;
        let (mut todo, mut trozo) = (vec![], vec![0u8; 1 << 16]);
        loop {
            let mut n = 0;
            WinHttpReadData(r.0, trozo.as_mut_ptr() as _, trozo.len() as u32, &mut n).ok()?;
            if n == 0 {
                return Some((codigo, todo));
            }
            todo.extend_from_slice(&trozo[..n as usize]);
            (todo.len() <= TOPE).then_some(())?;
        }
    }
}
