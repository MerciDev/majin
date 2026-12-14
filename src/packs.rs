//! Packs de enlaces: se leen de un texto o de la página, se abren las carpetas de los alojamientos conocidos
//! y lo elegido entra poco a poco en las descargas, sin pasar del máximo a la vez.
use crate::{App, Ev, vpn};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    process::Command,
    time::{Duration, Instant},
};
use tao::event_loop::EventLoopProxy;

/// Lo que se lleva cada vez que se mira la página: enlaces a archivos y a alojamientos.
const LEER_PAGINA: &str = r#"JSON.stringify([...document.querySelectorAll('a[href]')].map(a => [a.href, (a.textContent || '').trim().slice(0, 200), a.hasAttribute('download')]))"#;
/// Sin tope, los que se piden a la vez.
const A_LA_VEZ: usize = 4;
/// Si en este tiempo no empieza a bajar, deja de contar como en marcha.
const ESPERA: Duration = Duration::from_secs(40);

const ARCHIVOS: &[&str] = &[
    "zip", "rar", "7z", "tar", "gz", "bz2", "xz", "zst", "iso", "img", "dmg", "exe", "msi", "apk", "deb", "rpm", "appimage", "pdf", "epub", "cbz", "cbr",
    "mp3", "flac", "wav", "ogg", "m4a", "aac", "opus", "mp4", "mkv", "avi", "mov", "webm", "wmv", "m4v", "jpg", "jpeg", "png", "gif", "webp", "psd",
    "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "csv", "txt", "srt", "torrent", "jar", "bin", "cue", "nsp", "xci", "wad",
];

#[derive(Default)]
pub struct Packs {
    /// Lo elegido que aún no se ha pedido: (dirección, si hay que sacar el enlace de su página).
    cola: VecDeque<(String, bool)>,
    /// Pestañas abiertas para pedir uno, con cuándo.
    pidiendo: Vec<(u32, Instant)>,
    /// Enlaces que se están sacando de su página.
    sacando: usize,
}

/// Pide una dirección como un navegador; por la VPN si está puesta.
fn pedir(url: &str) -> Option<String> {
    #[cfg(windows)]
    let mut c = {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new(std::path::PathBuf::from(std::env::var_os("SystemRoot")?).join("System32").join("curl.exe"));
        c.creation_flags(0x0800_0000);
        c
    };
    #[cfg(not(windows))]
    let mut c = Command::new("/usr/bin/curl");
    c.args(["-q", "-sSfL", "--proto", "=https,http", "--max-time", "30", "--max-filesize", "20000000", "--compressed"]);
    c.args(["-A", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Safari/537.36"]);
    if let Some(p) = vpn::puerto() {
        c.arg("--socks5-hostname").arg(format!("127.0.0.1:{p}"));
    }
    let r = c.arg("--").arg(url).output().ok()?;
    r.status.success().then(|| String::from_utf8_lossy(&r.stdout).into_owned())
}

fn pedir_json(url: &str) -> Value {
    pedir(url).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)
}

/// Las direcciones que haya en un texto, sin repetir.
pub fn direcciones(texto: &str) -> Vec<String> {
    let mut l: Vec<String> = vec![];
    for (i, _) in texto.match_indices("http") {
        let resto = &texto[i..];
        if !(resto.starts_with("http://") || resto.starts_with("https://")) {
            continue;
        }
        let fin = resto.find(|c: char| c.is_whitespace() || "\"'<>`".contains(c)).unwrap_or(resto.len());
        let u = resto[..fin].trim_end_matches([',', ';', ')', ']', '.']).to_string();
        if u.len() > 10 && !l.contains(&u) {
            l.push(u);
        }
    }
    l
}

fn sitio(url: &str) -> &str {
    let s = url.split("://").nth(1).unwrap_or(url);
    let s = s.split(['/', '?', '#']).next().unwrap_or(s);
    s.strip_prefix("www.").unwrap_or(s)
}

/// La dirección sin protocolo ni sitio, partida.
fn trozos(url: &str) -> Vec<&str> {
    let s = url.split("://").nth(1).unwrap_or(url).split(['?', '#']).next().unwrap_or("");
    s.split('/').skip(1).filter(|t| !t.is_empty()).collect()
}

fn decodificar(t: &str) -> String {
    let b = t.as_bytes();
    let mut r = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() && b[i + 1].is_ascii_hexdigit() && b[i + 2].is_ascii_hexdigit() => {
                let h = |c: u8| (c as char).to_digit(16).unwrap_or(0) as u8;
                r.push(h(b[i + 1]) * 16 + h(b[i + 2]));
                i += 2;
            }
            c => r.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&r).into_owned()
}

fn extension(nombre: &str) -> String {
    nombre.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default()
}

/// Un archivo para elegir. `pagina`: el enlace se saca de su página justo antes de bajarlo, porque caduca.
fn archivo(url: String, nombre: String, tam: u64, pagina: bool, carpeta: &str) -> Value {
    json!({"url": url, "tipo": crate::descargas::tipo(&nombre), "nombre": nombre, "tam": tam, "pagina": pagina, "sitio": sitio(&url), "carpeta": carpeta})
}

fn numero(v: &Value) -> u64 {
    v.as_u64().or_else(|| v.as_str()?.parse().ok()).unwrap_or(0)
}

/// Una carpeta de MediaFire, con sus subcarpetas.
fn mediafire_carpeta(clave: &str, ruta: &str, l: &mut Vec<Value>, vueltas: &mut usize) {
    *vueltas += 1;
    if *vueltas > 60 || l.len() > 5000 {
        return;
    }
    for tipo in ["files", "folders"] {
        for trozo in 1..=50 {
            let v = pedir_json(&format!(
                "https://www.mediafire.com/api/1.5/folder/get_content.php?folder_key={clave}&content_type={tipo}&chunk={trozo}&response_format=json"
            ));
            let c = &v["response"]["folder_content"];
            for f in c["files"].as_array().into_iter().flatten() {
                let (Some(qk), Some(n)) = (f["quickkey"].as_str(), f["filename"].as_str()) else { continue };
                let url = f["links"]["normal_download"].as_str().map_or_else(|| format!("https://www.mediafire.com/file/{qk}"), String::from);
                l.push(archivo(url, n.into(), numero(&f["size"]), true, ruta));
            }
            for f in c["folders"].as_array().into_iter().flatten() {
                let (Some(k), Some(n)) = (f["folderkey"].as_str(), f["name"].as_str()) else { continue };
                let sub = if ruta.is_empty() { n.to_string() } else { format!("{ruta}/{n}") };
                mediafire_carpeta(k, &sub, l, vueltas);
            }
            if c["more_chunks"].as_str() != Some("yes") {
                break;
            }
        }
    }
}

/// Lo que hay detrás de una dirección: los archivos de una carpeta o el propio archivo.
pub fn resolver(url: &str) -> Vec<Value> {
    let (s, t) = (sitio(url).to_lowercase(), trozos(url));
    let mut l = vec![];
    if s.ends_with("mediafire.com") {
        if t.first() == Some(&"folder") && t.len() > 1 {
            let mut vueltas = 0;
            mediafire_carpeta(t[1], "", &mut l, &mut vueltas);
            return l;
        }
        if t.first().is_some_and(|f| f.starts_with("file")) && t.len() > 1 {
            let v = pedir_json(&format!("https://www.mediafire.com/api/1.5/file/get_info.php?quick_key={}&response_format=json", t[1]));
            let i = &v["response"]["file_info"];
            let nombre = i["filename"].as_str().map_or_else(|| decodificar(t.get(2).copied().unwrap_or(t[1])), String::from);
            return vec![archivo(url.into(), nombre, numero(&i["size"]), true, "")];
        }
    }
    if s.ends_with("pixeldrain.com") && t.len() > 1 {
        let id = t[1];
        if t[0] == "l" {
            let v = pedir_json(&format!("https://pixeldrain.com/api/list/{id}"));
            for f in v["files"].as_array().into_iter().flatten() {
                let (Some(id), Some(n)) = (f["id"].as_str(), f["name"].as_str()) else { continue };
                l.push(archivo(format!("https://pixeldrain.com/api/file/{id}?download"), n.into(), numero(&f["size"]), false, ""));
            }
            return l;
        }
        if t[0] == "u" {
            let v = pedir_json(&format!("https://pixeldrain.com/api/file/{id}/info"));
            let n = v["name"].as_str().unwrap_or(id).to_string();
            return vec![archivo(format!("https://pixeldrain.com/api/file/{id}?download"), n, numero(&v["size"]), false, "")];
        }
    }
    let nombre = t.last().map(|n| decodificar(n)).filter(|n| !n.is_empty()).unwrap_or_else(|| sitio(url).to_string());
    vec![archivo(url.into(), nombre, 0, false, "")]
}

/// Si un enlace de una página parece de descarga.
fn de_descarga(url: &str, descarga: bool) -> bool {
    let (s, t) = (sitio(url).to_lowercase(), trozos(url));
    let ultimo = t.last().copied().unwrap_or("");
    descarga
        || (s.ends_with("mediafire.com") && t.first().is_some_and(|f| f.starts_with("file") || *f == "folder"))
        || (s.ends_with("pixeldrain.com") && matches!(t.first(), Some(&"u" | &"l")))
        || ARCHIVOS.contains(&extension(&decodificar(ultimo)).as_str())
}

/// El enlace de verdad de un archivo de MediaFire, que está en su página.
fn mediafire_directo(pagina: &str) -> Option<String> {
    let html = pedir(pagina)?;
    if let Some(i) = html.find("data-scrambled-url=\"") {
        let resto = &html[i + 20..];
        let b = &resto[..resto.find('"')?];
        use base64ct::{Base64, Encoding};
        let u = String::from_utf8(Base64::decode_vec(b).ok()?).ok()?;
        if u.starts_with("http") {
            return Some(u);
        }
    }
    let i = html.find("https://download")?;
    let resto = &html[i..];
    Some(resto[..resto.find(['"', '\''])?].replace("&amp;", "&"))
}

/// Lee en otro hilo lo que hay detrás de las direcciones y lo manda a la barra.
fn leer(urls: Vec<String>, proxy: EventLoopProxy<Ev>) {
    std::thread::spawn(move || {
        let mut l: Vec<Value> = vec![];
        for u in urls.into_iter().take(500) {
            for a in resolver(&u) {
                if !l.iter().any(|b| b["url"] == a["url"]) {
                    l.push(a);
                }
            }
        }
        let _ = proxy.send_event(Ev::Pack(Value::from(l)));
    });
}

impl App {
    pub fn orden_pack(&mut self, m: &Value) {
        match m["que"].as_str().unwrap_or("") {
            "texto" => {
                let urls = direcciones(m["texto"].as_str().unwrap_or(""));
                if urls.is_empty() {
                    return self.pintar_pack(json!([]));
                }
                leer(urls, self.proxy.clone());
            }
            "pagina" => {
                let Some(v) = self.vista_activa() else { return };
                let proxy = self.proxy.clone();
                let _ = v.evaluate_script_with_callback(LEER_PAGINA, move |t| {
                    // Llega como texto JSON dentro de otro.
                    let t: String = serde_json::from_str(&t).unwrap_or_default();
                    let enlaces: Vec<(String, String, bool)> = serde_json::from_str(&t).unwrap_or_default();
                    let mut urls: Vec<String> = vec![];
                    for (u, _, d) in enlaces {
                        if u.starts_with("http") && de_descarga(&u, d) && !urls.contains(&u) {
                            urls.push(u);
                        }
                    }
                    leer(urls, proxy.clone());
                });
                self.abrir_interna(crate::DESCARGAS);
                if let Some(b) = &self.barra {
                    let _ = b.evaluate_script("packEsperando?.()");
                }
            }
            "bajar" => {
                for a in m["lista"].as_array().into_iter().flatten() {
                    if let Some(u) = a["url"].as_str().filter(|u| u.starts_with("http")) {
                        self.packs.cola.push_back((u.to_string(), a["pagina"].as_bool().unwrap_or(false)));
                    }
                }
                self.seguir_pack();
            }
            "parar" => self.packs.cola.clear(),
            _ => {}
        }
        self.enviar_pack();
    }

    fn pintar_pack(&self, lista: Value) {
        if let Some(b) = &self.barra {
            let _ = b.evaluate_script(&format!("packLlega?.({lista})"));
        }
    }

    pub fn llega_pack(&mut self, lista: Value) {
        self.pintar_pack(lista);
    }

    /// Cuántos quedan por pedir, para la página.
    fn enviar_pack(&self) {
        if let Some(b) = &self.barra {
            let _ = b.evaluate_script(&format!("packCola?.({})", self.packs.cola.len() + self.packs.sacando));
        }
    }

    /// Una pestaña de un pack ya está bajando.
    pub fn pack_empieza(&mut self, pestana: u32) {
        self.packs.pidiendo.retain(|p| p.0 != pestana);
        self.seguir_pack();
    }

    /// Pide los siguientes mientras quepan.
    pub fn seguir_pack(&mut self) {
        self.packs.pidiendo.retain(|p| p.1.elapsed() < ESPERA);
        let max = match self.cfg.bajadas_simultaneas as usize {
            0 => A_LA_VEZ,
            n => n,
        };
        let antes = self.packs.cola.len();
        while self.bajando_ahora() + self.packs.pidiendo.len() + self.packs.sacando < max {
            let Some((url, pagina)) = self.packs.cola.pop_front() else { break };
            if pagina && sitio(&url).to_lowercase().ends_with("mediafire.com") {
                self.packs.sacando += 1;
                let proxy = self.proxy.clone();
                std::thread::spawn(move || {
                    let _ = proxy.send_event(Ev::PackDirecto(mediafire_directo(&url).unwrap_or(url)));
                });
            } else {
                self.pedir_pack(url);
            }
        }
        if antes != self.packs.cola.len() {
            self.enviar_pack();
        }
    }

    pub fn llega_directo(&mut self, url: String) {
        self.packs.sacando = self.packs.sacando.saturating_sub(1);
        self.pedir_pack(url);
        self.enviar_pack();
    }

    /// En una pestaña de fondo que se cierra sola al empezar a bajar.
    fn pedir_pack(&mut self, url: String) {
        let id = self.siguiente;
        self.nueva_de_fondo(url);
        self.marcar_repetida(id);
        self.packs.pidiendo.push((id, Instant::now()));
    }

    pub fn hay_pack(&self) -> bool {
        !self.packs.cola.is_empty() || !self.packs.pidiendo.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saca_direcciones_y_reconoce_descargas() {
        let t = "mira https://www.mediafire.com/folder/h2dvrdemicas7/01+-+11, y (https://x.com/a%20b.zip).\nhttps://x.com/a%20b.zip";
        let l = direcciones(t);
        assert_eq!(l, ["https://www.mediafire.com/folder/h2dvrdemicas7/01+-+11", "https://x.com/a%20b.zip"]);
        assert!(de_descarga(&l[0], false) && de_descarga(&l[1], false));
        assert!(!de_descarga("https://x.com/blog/entrada", false));
        assert_eq!(resolver("https://x.com/dir/a%20b.zip")[0]["nombre"], "a b.zip");
        assert_eq!(sitio("https://www.mediafire.com/file/x"), "mediafire.com");
        assert_eq!(decodificar("100%"), "100%");
    }
}

#[cfg(test)]
mod en_red {
    /// Pide a MediaFire de verdad: `cargo test --release -- --ignored mediafire`.
    #[test]
    #[ignore]
    fn mediafire_de_verdad() {
        let l = super::resolver("https://www.mediafire.com/folder/h2dvrdemicas7/01+-+11");
        for a in &l {
            println!("{} | {} | {}", a["nombre"], a["tam"], a["url"]);
        }
        assert!(!l.is_empty());
        let u = l[0]["url"].as_str().unwrap();
        println!("directo: {:?}", super::mediafire_directo(u));
    }
}
