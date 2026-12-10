//! Extensiones de Chrome: instalación, lista y sus ventanas.
use crate::{App, Ev, config, motor};
use serde_json::{Value, json};
use std::{
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tao::platform::windows::WindowExtWindows;
use wry::{
    NewWindowResponse, Rect, WebView, WebViewBuilder, WebViewBuilderExtWindows,
    dpi::{LogicalPosition, LogicalSize},
};

const TIENDA: &str = "https://chromewebstore.google.com/category/extensions";
const SIN_VENTANA: u32 = 0x0800_0000;

pub struct Extension {
    id: String,
    ruta: PathBuf,
    activa: bool,
    /// Instalada desde la tienda; si no, desde una carpeta propia.
    tienda: bool,
}

/// Ventana abierta de una extensión y el punto del que cuelga.
pub struct Ventanita {
    vista: WebView,
    ancla: (f64, f64),
    talla: (f64, f64),
    /// Ya se ha medido: hasta entonces el motor mueve el foco por su cuenta.
    lista: bool,
    nacida: Instant,
}

fn es_id(t: &str) -> bool {
    t.len() == 32 && t.bytes().all(|b| (b'a'..=b'p').contains(&b))
}

/// Ruta de un archivo de la extensión, sin salirse de su carpeta.
fn dentro(dir: &Path, rel: &str) -> Option<PathBuf> {
    let rel = rel.split(['?', '#']).next()?.trim_start_matches(['/', '\\']);
    let sano = !rel.is_empty() && !rel.contains(':') && !rel.split(['/', '\\']).any(|p| p == "..");
    sano.then(|| dir.join(rel))
}

fn leer_json(ruta: &Path) -> Option<Value> {
    serde_json::from_str(fs::read_to_string(ruta).ok()?.trim_start_matches('\u{feff}')).ok()
}

/// Los textos «__MSG_clave__» están en la carpeta de idiomas.
fn traducir(dir: &Path, m: &Value, texto: &str) -> String {
    let Some(clave) = texto.strip_prefix("__MSG_").and_then(|t| t.strip_suffix("__")) else { return texto.into() };
    for idioma in ["es", "es_ES", m["default_locale"].as_str().unwrap_or("en")] {
        let v = dentro(dir, &format!("_locales/{idioma}/messages.json")).and_then(|r| leer_json(&r)).unwrap_or_default();
        let hallado = v.as_object().into_iter().flatten().find(|(k, _)| k.eq_ignore_ascii_case(clave));
        if let Some(t) = hallado.and_then(|(_, v)| v["message"].as_str()) {
            return t.into();
        }
    }
    clave.into()
}

fn ficha(dir: &Path) -> Option<Value> {
    let m = leer_json(&dir.join("manifest.json"))?;
    let lista = |v: &Value| v.as_array().into_iter().flatten().filter_map(|t| t.as_str().map(String::from)).collect::<Vec<_>>();
    let (webs, permisos): (Vec<_>, Vec<_>) =
        lista(&m["permissions"]).into_iter().partition(|p| p.contains("://") || p == "<all_urls>");
    let mut sitios = [webs, lista(&m["host_permissions"])].concat();
    for c in m["content_scripts"].as_array().into_iter().flatten() {
        sitios.extend(lista(&c["matches"]));
    }
    sitios.sort();
    sitios.dedup();
    let popup = m["action"]["default_popup"].as_str().or(m["browser_action"]["default_popup"].as_str());
    Some(json!({
        "nombre": traducir(dir, &m, m["name"].as_str()?), "version": m["version"].as_str().unwrap_or(""),
        "popup": popup.filter(|p| !p.is_empty()), "opciones": m["options_ui"]["page"].as_str().or(m["options_page"].as_str()),
        "permisos": permisos, "sitios": sitios,
    }))
}

/// Icono como dirección «data:», del tamaño más cercano a 48.
fn icono(dir: &Path) -> Option<String> {
    let m = leer_json(&dir.join("manifest.json"))?;
    let iconos = m["icons"].as_object().or(m["action"]["default_icon"].as_object())?;
    let cerca = |k: &&String| k.parse::<i32>().map_or(9999, |n| if n < 32 { 500 - n } else { (n - 48).abs() });
    let ruta = iconos[iconos.keys().min_by_key(cerca)?].as_str()?;
    let datos = fs::read(dentro(dir, ruta)?).ok().filter(|d| d.len() < 200_000)?;
    let tipo = if ruta.ends_with(".svg") { "svg+xml" } else { "png" };
    Some(format!("data:image/{tipo};base64,{}", motor::base64(&datos)))
}

fn varint(d: &mut &[u8]) -> Option<u64> {
    let mut n = 0u64;
    for i in 0..9 {
        let (b, resto) = d.split_first()?;
        *d = resto;
        n |= ((b & 127) as u64) << (7 * i);
        if *b < 128 {
            return Some(n);
        }
    }
    None
}

/// Primer campo de un mensaje protobuf: número, contenido y resto. Aquí solo hay de tipo bloque.
fn campo(mut d: &[u8]) -> Option<(u64, &[u8], &[u8])> {
    let clave = varint(&mut d).filter(|c| c & 7 == 2)?;
    let largo = varint(&mut d)? as usize;
    (largo <= d.len()).then(|| (clave >> 3, &d[..largo], &d[largo..]))
}

/// Separa un CRX en su clave pública, la que da nombre a la extensión, y el ZIP.
fn abrir_crx<'a>(d: &'a [u8], id: &str) -> Option<(&'a [u8], &'a [u8])> {
    let n = |i: usize| Some(u32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?));
    if !d.starts_with(b"Cr24") || n(4)? != 3 {
        return None;
    }
    let corte = 12usize.checked_add(n(8)? as usize)?;
    let (mut resto, zip) = (d.get(12..corte)?, d.get(corte..)?);
    while let Some((num, dato, mas)) = campo(resto) {
        if (num == 2 || num == 3)
            && let Some((1, clave, _)) = campo(dato)
            && nombre_de(clave).as_deref() == Some(id)
        {
            return Some((clave, zip));
        }
        resto = mas;
    }
    None
}

fn nombre_de(clave: &[u8]) -> Option<String> {
    let h = motor::sha256(clave)?;
    Some(h[..16].iter().flat_map(|b| [b >> 4, b & 15]).map(|n| (b'a' + n) as char).collect())
}

/// Descarga de la tienda y descomprime con las herramientas de Windows.
fn bajar(id: &str, dir: &Path) -> Option<()> {
    let sistema = PathBuf::from(std::env::var_os("SystemRoot")?).join("System32");
    fs::create_dir_all(dir).ok()?;
    let (crx, zip) = (dir.with_extension("crx"), dir.with_extension("zip"));
    let url = format!(
        "https://clients2.google.com/service/update2/crx?response=redirect&prodversion=140.0&acceptformat=crx3&x=id%3D{id}%26uc"
    );
    let hecho = (|| {
        let mut curl = Command::new(sistema.join("curl.exe"));
        curl.args(["-q", "-sSfL", "--proto", "=https", "--proto-redir", "=https", "--max-time", "180"]);
        curl.args(["--max-filesize", "200000000", "-o"]).arg(&crx).arg(url);
        curl.creation_flags(SIN_VENTANA).status().ok()?.success().then_some(())?;
        let datos = fs::read(&crx).ok()?;
        let (clave, contenido) = abrir_crx(&datos, id)?;
        fs::write(&zip, contenido).ok()?;
        let mut tar = Command::new(sistema.join("tar.exe"));
        tar.arg("-xf").arg(&zip).arg("-C").arg(dir);
        tar.creation_flags(SIN_VENTANA).status().ok()?.success().then_some(())?;
        // El motor rechaza esta carpeta, y sin la clave la extensión cambiaría de identificador.
        let _ = fs::remove_dir_all(dir.join("_metadata"));
        let mut m = leer_json(&dir.join("manifest.json"))?;
        m["key"] = json!(motor::base64(clave));
        m.as_object_mut()?.remove("update_url");
        fs::write(dir.join("manifest.json"), m.to_string()).ok()
    })();
    let _ = (fs::remove_file(crx), fs::remove_file(zip));
    hecho
}

impl App {
    pub fn leer_extensiones(&mut self) {
        for v in config::leer_json(&self.datos.join("extensiones.json")).as_array().into_iter().flatten() {
            if let (Some(id), Some(ruta)) = (v["id"].as_str(), v["ruta"].as_str()) {
                let (activa, tienda) = (v["activa"] != false, v["tienda"] == true);
                self.extensiones.push(Extension { id: id.into(), ruta: ruta.into(), activa, tienda });
            }
        }
        // Restos de instalaciones a medias y versiones antiguas.
        for d in fs::read_dir(self.datos.join("extensiones")).into_iter().flatten().flatten() {
            if !self.extensiones.iter().any(|e| e.ruta.file_name() == Some(&d.file_name())) {
                let _ = fs::remove_dir_all(d.path());
            }
        }
        self.fichar();
    }

    /// Prepara lo que ve la barra; solo cambia al instalar, quitar o activar.
    fn fichar(&mut self) {
        let ver = |e: &Extension| {
            let mut v = ficha(&e.ruta)?;
            (v["id"], v["activa"], v["tienda"], v["icono"]) = (json!(e.id), json!(e.activa), json!(e.tienda), json!(icono(&e.ruta)));
            Some(v)
        };
        self.fichas = self.extensiones.iter().filter_map(ver).collect();
        self.fichas_enviadas = false;
    }

    fn guardar_extensiones(&mut self) {
        let ver = |e: &Extension| json!({"id": e.id, "ruta": e.ruta, "activa": e.activa, "tienda": e.tienda});
        let l: Vec<Value> = self.extensiones.iter().map(ver).collect();
        config::escribir(&self.datos.join("extensiones.json"), &json!(l));
        self.fichar();
    }

    pub fn enviar_extensiones(&mut self) {
        if let Some(b) = self.barra.as_ref().filter(|_| !self.fichas_enviadas) {
            let datos = format!("{}, {}", json!(self.fichas), self.instalando);
            let _ = b.evaluate_script(&format!("window.pintarExtensiones && pintarExtensiones({datos})"));
            self.fichas_enviadas = true;
        }
    }

    fn fase(&mut self, v: Value) {
        self.instalando = v;
        self.fichas_enviadas = false;
    }

    pub fn orden_extension(&mut self, m: &Value) {
        let id = m["id"].as_str().unwrap_or("").to_string();
        let confirmando = self.instalando["fase"] == "confirmar";
        let bajada = es_id(self.instalando["id"].as_str().unwrap_or(""));
        match m["que"].as_str().unwrap_or("") {
            "tienda" => self.nueva(TIENDA.into()),
            "bajar" if es_id(&id) && self.instalando["fase"] != "bajando" => {
                let marca = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
                let dir = self.datos.join("extensiones").join(format!("{id}-{marca}"));
                let Ok(dir) = std::path::absolute(dir) else { return };
                self.fase(json!({"fase": "bajando", "id": id}));
                let proxy = self.proxy.clone();
                std::thread::spawn(move || {
                    let bien = bajar(&id, &dir).is_some();
                    let _ = proxy.send_event(Ev::Bajada(id, dir, bien));
                });
            }
            "carpeta" => {
                let dada = m["ruta"].as_str().map(PathBuf::from);
                if let Some(dir) = dada.or_else(|| motor::elegir_carpeta(self.ventana.hwnd())) {
                    self.bajada(String::new(), dir, true);
                }
            }
            "confirmar" if confirmando => {
                let dir = PathBuf::from(self.instalando["ruta"].as_str().unwrap_or(""));
                self.fase(json!({"fase": "bajando"}));
                if !self.barra.as_ref().is_some_and(|b| motor::anadir_extension(b, dir, bajada, &self.proxy)) {
                    self.fase(json!({"fase": "error"}));
                }
            }
            "cancelar" => {
                // Solo se borra lo descargado, nunca una carpeta elegida a mano.
                if confirmando && bajada {
                    let _ = fs::remove_dir_all(self.instalando["ruta"].as_str().unwrap_or(""));
                }
                self.fase(Value::Null);
            }
            "activar" => {
                if let (Some(e), Some(b)) = (self.extensiones.iter_mut().find(|e| e.id == id), &self.barra) {
                    e.activa ^= true;
                    motor::cambiar_extension(b, &id, Some(e.activa));
                    self.guardar_extensiones();
                }
            }
            "quitar" => {
                if let (Some(i), Some(b)) = (self.extensiones.iter().position(|e| e.id == id), &self.barra) {
                    motor::cambiar_extension(b, &id, None);
                    // Su carpeta se limpia en el próximo arranque, cuando ya nadie la usa.
                    self.extensiones.remove(i);
                    self.guardar_extensiones();
                }
            }
            "opciones" => {
                if let Some(p) = self.pagina(&id, "opciones") {
                    self.nueva(p);
                }
            }
            "abrir" => {
                if let Some(p) = self.pagina(&id, "popup") {
                    self.abrir_ventanita(&p, (m["x"].as_f64().unwrap_or(8.0), m["y"].as_f64().unwrap_or(48.0)));
                }
            }
            _ => {}
        }
    }

    fn pagina(&self, id: &str, cual: &str) -> Option<String> {
        let f = self.fichas.iter().find(|f| f["id"] == id && f["activa"] == true)?;
        Some(format!("chrome-extension://{id}/{}", f[cual].as_str()?.trim_start_matches('/')))
    }

    /// Descargada y descomprimida: falta que el usuario vea qué permisos pide.
    pub fn bajada(&mut self, id: String, dir: PathBuf, bien: bool) {
        match ficha(&dir).filter(|_| bien) {
            Some(mut f) => {
                (f["fase"], f["id"], f["ruta"], f["icono"]) = (json!("confirmar"), json!(id), json!(dir), json!(icono(&dir)));
                self.fase(f);
            }
            None => {
                if es_id(&id) {
                    let _ = fs::remove_dir_all(&dir);
                }
                self.fase(json!({"fase": "error"}));
            }
        }
    }

    pub fn instalada(&mut self, id: Option<String>, ruta: PathBuf, tienda: bool) {
        let Some(id) = id else {
            return self.fase(json!({"fase": "error"}));
        };
        self.extensiones.retain(|e| e.id != id);
        self.extensiones.push(Extension { id, ruta, activa: true, tienda });
        self.guardar_extensiones();
        self.fase(Value::Null);
    }

    fn abrir_ventanita(&mut self, url: &str, ancla: (f64, f64)) {
        self.ventanita = None;
        let activa = self.pos(self.activa).map(|i| self.pestanas[i].url.clone()).unwrap_or_default();
        let (p1, p2, p3) = (self.proxy.clone(), self.proxy.clone(), self.proxy.clone());
        let origen = url.split('/').take(3).collect::<Vec<_>>().join("/") + "/";
        let zona = Rect { position: LogicalPosition::new(ancla.0, ancla.1).into(), size: LogicalSize::new(360.0, 420.0).into() };
        let vista = WebViewBuilder::new_with_web_context(&mut self.ctx)
            .with_additional_browser_args(&self.args)
            .with_browser_extensions_enabled(true)
            .with_bounds(zona)
            .with_initialization_script(include_str!("../ui/ventanita.js").replace("\"ACTIVA\"", &json!(activa).to_string()))
            .with_ipc_handler(move |m| {
                let _ = p1.send_event(Ev::Ventanita(m.into_body()));
            })
            // Dentro solo se ve la propia extensión; lo demás va a una pestaña.
            .with_navigation_handler(move |u| {
                let propia = u.starts_with(&origen) || u == "about:blank";
                if !propia {
                    let _ = p2.send_event(Ev::Ventanita(format!("abrir:{u}")));
                }
                propia
            })
            .with_new_window_req_handler(move |u, _| {
                let _ = p3.send_event(Ev::Ventanita(format!("abrir:{u}")));
                NewWindowResponse::Deny
            })
            .with_url(url)
            .build_as_child(&self.ventana);
        if let Ok(vista) = vista {
            let _ = vista.focus();
            self.ventanita = Some(Ventanita { vista, ancla, talla: (360.0, 420.0), lista: false, nacida: Instant::now() });
            self.colocar_ventanita();
        }
    }

    pub fn colocar_ventanita(&self) {
        let Some(v) = &self.ventanita else { return };
        let escala = self.ventana.scale_factor();
        let t = self.ventana.inner_size().to_logical::<f64>(escala);
        let y = v.ancla.1.min(t.height - 120.0).max(8.0);
        let talla = LogicalSize::new(v.talla.0.min(t.width - 16.0), v.talla.1.min(t.height - y - 8.0));
        let x = v.ancla.0.min(t.width - talla.width - 8.0).max(8.0);
        let _ = v.vista.set_bounds(Rect { position: LogicalPosition::new(x, y).into(), size: talla.into() });
        motor::recortar(&v.vista, talla.to_physical(escala), (12.0 * escala) as i32, (0, 0), None, (0, 0));
    }

    /// Avisos de la ventana de una extensión: «talla:300:200», «abrir:URL», «foco» (en otra vista) o «cerrar».
    pub fn aviso_ventanita(&mut self, t: &str) {
        let Some(v) = &mut self.ventanita else { return };
        if let Some((w, h)) = t.strip_prefix("talla:").and_then(|t| t.split_once(':')) {
            if let (Ok(w), Ok(h)) = (w.parse::<f64>(), h.parse::<f64>()) {
                v.talla = (w.clamp(60.0, 800.0), h.clamp(40.0, 600.0));
                if !std::mem::replace(&mut v.lista, true) {
                    let _ = v.vista.focus();
                }
                self.colocar_ventanita();
            }
            return;
        }
        if t == "foco" && !v.lista && v.nacida.elapsed() < Duration::from_secs(1) {
            return;
        }
        self.ventanita = None;
        if let Some(u) = t.strip_prefix("abrir:")
            && ["http://", "https://", "chrome-extension://"].iter().any(|e| u.starts_with(e))
        {
            self.nueva(u.into());
        }
    }

    /// Guarda en Imágenes lo que se ve de la página.
    pub fn capturar(&self) {
        if let (Some(v), Some(dir)) = (self.vista_activa(), motor::imagenes()) {
            motor::capturar(v, dir.join("Majin"));
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn crx() {
        let clave = b"clave publica de prueba";
        let id = nombre_de(clave).unwrap();
        assert!(es_id(&id));
        let bloque = |n: u8, d: &[u8]| [&[n << 3 | 2, d.len() as u8], d].concat();
        let cabecera = [bloque(2, &bloque(1, b"otra")), bloque(2, &bloque(1, clave))].concat();
        let largo = (cabecera.len() as u32).to_le_bytes();
        let crx = [b"Cr24".as_slice(), &3u32.to_le_bytes(), &largo, &cabecera, b"PK"].concat();
        assert_eq!(abrir_crx(&crx, &id), Some((clave.as_slice(), b"PK".as_slice())));
        assert!(abrir_crx(&crx, &"a".repeat(32)).is_none());
        for n in 0..crx.len() {
            let _ = abrir_crx(&crx[..n], &id);
        }
        let d = Path::new("x");
        assert!(dentro(d, "../a").is_none() && dentro(d, "C:/a").is_none() && dentro(d, "/a/b.png").is_some());
        assert_eq!(motor::desde_base64(&motor::base64(b"hola!")), b"hola!");
    }
}
