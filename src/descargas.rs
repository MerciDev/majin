//! Gestor de descargas: las de esta ventana y las últimas terminadas, que comparten todas.
use crate::{App, Pestana, bajada, config, config::Config, motor, sistema};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use wry::WebView;

const MAX: usize = 50;
const CADA: Duration = Duration::from_millis(500);

/// Lo que deciden los ajustes, también para el motor, que no ve la aplicación.
struct Reglas {
    carpeta: String,
    tipos: bool,
    preguntar: bool,
    tope: usize,
    dias: u64,
    url: bool,
    pagina: bool,
}

static REGLAS: Mutex<Reglas> = Mutex::new(Reglas { carpeta: String::new(), tipos: false, preguntar: false, tope: MAX, dias: 0, url: true, pagina: true });

fn reglas() -> MutexGuard<'static, Reglas> {
    REGLAS.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn fijar_reglas(c: &Config) {
    *reglas() = Reglas {
        carpeta: c.bajadas_carpeta.clone(),
        tipos: c.bajadas_tipos,
        preguntar: c.bajadas_preguntar,
        tope: c.bajadas_max as usize,
        dias: c.bajadas_dias,
        url: c.bajadas_url,
        pagina: c.bajadas_pagina,
    };
}

#[cfg(windows)]
pub fn preguntar() -> bool {
    reglas().preguntar
}

const TIPOS: [(&str, &[&str]); 6] = [
    ("Documentos", &["pdf", "doc", "docx", "odt", "rtf", "txt", "md", "xls", "xlsx", "ods", "csv", "ppt", "pptx", "odp", "epub"]),
    ("Imágenes", &["jpg", "jpeg", "png", "gif", "webp", "avif", "svg", "bmp", "ico", "heic", "tif", "tiff"]),
    ("Vídeos", &["mp4", "mkv", "webm", "mov", "avi", "m4v", "wmv"]),
    ("Música", &["mp3", "flac", "wav", "ogg", "m4a", "aac", "opus", "wma"]),
    ("Comprimidos", &["zip", "rar", "7z", "tar", "gz", "xz", "bz2", "zst", "iso"]),
    ("Programas", &["exe", "msi", "msix", "appx", "dmg", "pkg", "apk", "deb", "rpm", "appimage"]),
];

fn extension(nombre: &str) -> String {
    Path::new(nombre).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

pub fn tipo(nombre: &str) -> &'static str {
    let e = extension(nombre);
    TIPOS.iter().find(|(_, l)| l.contains(&e.as_str())).map_or("Otros", |t| t.0)
}

/// Lo que se ejecuta al abrirlo: nunca se abre solo.
fn peligroso(nombre: &str) -> bool {
    let e = extension(nombre);
    tipo(nombre) == "Programas" || ["bat", "cmd", "com", "scr", "ps1", "vbs", "vbe", "js", "jse", "wsf", "hta", "lnk", "reg", "jar", "sh", "app", "command", "url", "msc", "cpl"].contains(&e.as_str())
}

/// Dónde va una descarga: la carpeta elegida o la del motor, y dentro la de su tipo si se pide.
pub fn carpeta(defecto: PathBuf, nombre: &str) -> PathBuf {
    let r = reglas();
    let elegida = PathBuf::from(&r.carpeta);
    let base = if !r.carpeta.is_empty() && std::fs::create_dir_all(&elegida).is_ok() { elegida } else { defecto };
    if !r.tipos {
        return base;
    }
    let dir = base.join(tipo(nombre));
    if std::fs::create_dir_all(&dir).is_ok() { dir } else { base }
}

/// Un nombre que no pise otro archivo de esa carpeta.
pub fn libre_en(dir: &Path, nombre: &str) -> PathBuf {
    let (base, resto) = match nombre.rsplit_once('.') {
        Some((b, r)) if !b.is_empty() => (b, format!(".{r}")),
        _ => (nombre, String::new()),
    };
    std::iter::once(nombre.to_string()).chain((1..1000).map(|n| format!("{base} ({n}){resto}"))).map(|n| dir.join(n)).find(|r| !r.exists()).unwrap_or_else(|| dir.join(nombre))
}

/// La carpeta que se usa ahora.
fn carpeta_actual(c: &Config) -> PathBuf {
    Some(PathBuf::from(&c.bajadas_carpeta)).filter(|_| !c.bajadas_carpeta.is_empty()).or_else(|| std::env::home_dir().map(|h| h.join("Downloads"))).unwrap_or_default()
}

fn ahora_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Lo que cuenta el motor de cada descarga.
pub enum Baja {
    Empieza { pestana: u32, url: String, ruta: PathBuf },
    /// «baja», «pausa», «lista», «fallo», «bloqueada» o «cancelada».
    Estado(&'static str),
}

struct Descarga {
    n: u64,
    pestana: u32,
    url: String,
    ruta: PathBuf,
    estado: &'static str,
    hechos: u64,
    /// 0 si el servidor no lo dice.
    total: u64,
    /// Bytes por segundo, suavizados.
    ritmo: f64,
    /// De un espacio temporal: no se apunta.
    temporal: bool,
    /// Ya no está donde se dejó.
    falta: bool,
    /// Página desde la que se pidió.
    pagina: String,
    /// Cuándo acabó, en milisegundos; 0 si sigue.
    fin: u64,
    /// Espera en pausa a que acabe otra.
    cola: bool,
}

impl Descarga {
    fn viva(&self) -> bool {
        matches!(self.estado, "baja" | "pausa")
    }

    fn repetible(&self) -> bool {
        self.url.starts_with("http://") || self.url.starts_with("https://")
    }

    fn leer(v: &Value) -> Option<Self> {
        let estado = ["lista", "bloqueada", "cancelada"].into_iter().find(|e| v["estado"] == *e).unwrap_or("fallo");
        let total = v["total"].as_u64().unwrap_or(0);
        let ruta = PathBuf::from(v["ruta"].as_str().filter(|r| !r.is_empty())?);
        let texto = |k: &str| v[k].as_str().unwrap_or("").to_string();
        Some(Descarga {
            n: v["n"].as_u64()?,
            pestana: 0,
            url: texto("url"),
            ruta,
            estado,
            hechos: total,
            total,
            ritmo: 0.0,
            temporal: false,
            falta: false,
            pagina: texto("pagina"),
            fin: v["fin"].as_u64().unwrap_or(0),
            cola: false,
        })
    }

    /// Lo que se guarda, según lo que los ajustes dejan apuntar.
    fn apunte(&self) -> Value {
        let r = reglas();
        let (url, pagina) = (if r.url { self.url.as_str() } else { "" }, if r.pagina { self.pagina.as_str() } else { "" });
        json!({"n": self.n, "url": url, "pagina": pagina, "ruta": self.ruta.to_string_lossy(), "estado": self.estado, "total": self.total, "fin": self.fin})
    }

    fn vista(&self) -> Value {
        let nombre = self.ruta.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let sitio = crate::bloqueo::sitio(&self.url).or_else(|| crate::bloqueo::sitio(&self.pagina));
        json!({
            "n": self.n, "tipo": tipo(&nombre), "nombre": nombre, "sitio": sitio, "url": self.url, "pagina": self.pagina,
            "ruta": self.ruta.to_string_lossy(), "fin": self.fin, "cola": self.cola,
            "estado": self.estado, "hechos": self.hechos, "total": self.total, "ritmo": self.ritmo as u64, "falta": self.falta, "repetible": self.repetible(),
        })
    }
}

#[derive(Default)]
pub struct Descargas {
    /// De la más nueva a la más antigua.
    lista: Vec<Descarga>,
    medida: Option<Instant>,
    /// Pestañas abiertas solo para repetir una descarga, con la que sustituyen.
    repetidas: Vec<(u32, u64)>,
    /// Páginas cerradas que aún tienen algo bajando.
    sueltas: Vec<(u32, WebView)>,
}

/// Número nuevo, que también dice cuándo empezó.
pub fn numero() -> u64 {
    thread_local!(static ULTIMO: std::cell::Cell<u64> = const { std::cell::Cell::new(0) });
    let ahora = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    ULTIMO.with(|u| {
        u.set(ahora.max(u.get() + 1));
        u.get()
    })
}

/// Las guardadas, sin las que ya han caducado.
fn apuntadas(datos: &Path) -> Vec<Value> {
    let dias = reglas().dias;
    let desde = ahora_ms().saturating_sub(dias * 86_400_000);
    let mut l = config::leer_json(&datos.join("descargas.json")).as_array().cloned().unwrap_or_default();
    if dias > 0 {
        l.retain(|v| v["fin"].as_u64().filter(|f| *f > 0).or(v["n"].as_u64()).is_some_and(|t| t >= desde));
    }
    l
}

/// Cambia la lista guardada sin pisar lo que apunte otra ventana.
fn apuntar(datos: &Path, cambio: impl FnOnce(&mut Vec<Value>)) {
    let pedir = || sistema::abrir_solo(&datos.join("descargas.lock"));
    let mut cerrojo = pedir();
    for _ in 0..40 {
        if cerrojo.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
        cerrojo = pedir();
    }
    if cerrojo.is_none() {
        return;
    }
    let mut l = apuntadas(datos);
    cambio(&mut l);
    l.sort_by_key(|v| std::cmp::Reverse(v["n"].as_u64()));
    l.truncate(reglas().tope);
    config::escribir(&datos.join("descargas.json"), &Value::Array(l));
}

impl App {
    pub fn bajando(&self, pestana: u32) -> bool {
        self.descargas.lista.iter().any(|d| d.pestana == pestana && d.viva())
    }

    /// Cerrar la página cortaría lo que está bajando: se queda escondida y en blanco hasta que acabe.
    /// Alguna en marcha, en pausa o con su página aún abierta.
    pub fn hay_descargas(&self) -> bool {
        !self.descargas.sueltas.is_empty() || self.descargas.lista.iter().any(|d| d.viva())
    }

    pub fn soltar_pagina(&mut self, p: &mut Pestana) {
        if self.bajando(p.id)
            && let Some(v) = p.vista.take()
        {
            motor::silenciar(&v, true);
            let _ = v.set_visible(false);
            let _ = v.load_url("about:blank");
            self.descargas.sueltas.push((p.id, v));
        }
    }

    pub fn llega_descarga(&mut self, n: u64, b: Baja) {
        match b {
            Baja::Empieza { pestana, url, ruta } => match self.descargas.lista.iter_mut().find(|d| d.n == n) {
                Some(d) => d.ruta = ruta,
                None => {
                    let temporal = self.pos(pestana).map_or(self.espacio, |i| self.pestanas[i].espacio);
                    let temporal = self.es_temporal(temporal);
                    let pagina = self.pos(pestana).map(|i| self.pestanas[i].url.clone()).filter(|p| *p != url && !crate::interna(p).is_some()).unwrap_or_default();
                    // Si ya bajan las que se permiten, espera su turno en pausa.
                    let max = self.cfg.bajadas_simultaneas as usize;
                    let cola = max > 0 && self.descargas.lista.iter().filter(|d| d.estado == "baja" && !d.cola).count() >= max;
                    self.descargas.lista.insert(0, Descarga { n, pestana, url, ruta, estado: "baja", hechos: 0, total: 0, ritmo: 0.0, temporal, falta: false, pagina, fin: 0, cola });
                    if cola {
                        bajada::pausar(n);
                    }
                    self.descargas.medida = None;
                    self.pack_empieza(pestana);
                    if let Some(i) = self.descargas.repetidas.iter().position(|r| r.0 == pestana) {
                        let (_, vieja) = self.descargas.repetidas.remove(i);
                        self.quitar_descarga(vieja);
                        if self.activa != pestana {
                            self.cerrar(pestana);
                            self.cerradas.pop();
                        }
                    }
                }
            },
            Baja::Estado(e) => {
                let Some(d) = self.descargas.lista.iter_mut().find(|d| d.n == n) else { return };
                if let Some((hechos, total)) = bajada::medir(n) {
                    (d.hechos, d.total) = (hechos, total);
                }
                (d.estado, d.ritmo) = (e, 0.0);
                if e == "lista" {
                    d.hechos = d.hechos.max(d.total);
                    d.total = d.hechos;
                }
                let abrir = (e == "lista" && self.cfg.bajadas_abrir && !d.cola).then(|| d.ruta.clone()).filter(|r| !peligroso(&r.to_string_lossy()));
                if !d.viva() {
                    (d.fin, d.cola) = (ahora_ms(), false);
                    if !d.temporal {
                        let a = d.apunte();
                        apuntar(&self.datos, |l| {
                            l.retain(|v| v["n"] != n);
                            l.push(a);
                        });
                    }
                    // Las que fallan pueden seguir por donde iban.
                    if e != "fallo" {
                        bajada::soltar(n);
                    }
                }
                let quedan: Vec<u32> = self.descargas.lista.iter().filter(|d| d.viva()).map(|d| d.pestana).collect();
                self.descargas.sueltas.retain(|(id, _)| quedan.contains(id));
                if let Some(r) = abrir {
                    sistema::abrir_archivo(&r);
                }
                self.siguiente_en_cola();
                self.seguir_pack();
            }
        }
        self.enviar_descargas();
    }

    /// Una página donde seguir la descarga: la suya, la que quedó suelta, la activa o cualquiera.
    fn vista_para(&self, pestana: u32) -> Option<&WebView> {
        let suelta = self.descargas.sueltas.iter().find(|s| s.0 == pestana).map(|s| &s.1);
        self.vista_de(pestana).or(suelta).or_else(|| self.vista_activa()).or_else(|| self.pestanas.iter().find_map(|p| p.vista.as_ref()))
    }

    /// La pestaña se cierra sola en cuanto empiece a bajar.
    pub fn marcar_repetida(&mut self, id: u32) {
        self.descargas.repetidas.push((id, u64::MAX));
    }

    /// Las que bajan de verdad, sin las que esperan turno.
    pub fn bajando_ahora(&self) -> usize {
        self.descargas.lista.iter().filter(|d| d.estado == "baja" && !d.cola).count()
    }

    /// Da paso a las que esperan, de la más antigua a la más nueva, mientras haya sitio.
    fn siguiente_en_cola(&mut self) {
        let max = self.cfg.bajadas_simultaneas as usize;
        loop {
            let l = &self.descargas.lista;
            if max > 0 && l.iter().filter(|d| d.estado == "baja" && !d.cola).count() >= max {
                return;
            }
            let Some(i) = l.iter().rposition(|d| d.cola) else { return };
            let (n, pestana) = (l[i].n, l[i].pestana);
            self.descargas.lista[i].cola = false;
            if self.vista_para(pestana).is_some_and(|v| bajada::seguir(n, v)) {
                self.descargas.lista[i].estado = "baja";
                self.descargas.medida = None;
            } else {
                // No se puede seguir: queda como interrumpida, para reintentarla.
                bajada::cancelar(n);
                self.descargas.lista[i].estado = "fallo";
            }
        }
    }

    /// Mide las que están en marcha; devuelve cuándo hay que volver, o nada si no baja ninguna.
    pub fn medir_descargas(&mut self) -> Option<Instant> {
        if !self.descargas.lista.iter().any(|d| d.estado == "baja") {
            self.descargas.medida = None;
            return None;
        }
        let ahora = Instant::now();
        let antes = *self.descargas.medida.get_or_insert(ahora);
        let paso = ahora - antes;
        if paso >= CADA {
            for d in self.descargas.lista.iter_mut().filter(|d| d.estado == "baja") {
                let Some((hechos, total)) = bajada::medir(d.n) else { continue };
                let va = hechos.saturating_sub(d.hechos) as f64 / paso.as_secs_f64();
                d.ritmo = if d.ritmo == 0.0 { va } else { d.ritmo * 0.7 + va * 0.3 };
                (d.hechos, d.total) = (hechos, total);
            }
            self.descargas.medida = Some(ahora);
            self.enviar_descargas();
        }
        self.descargas.medida.map(|m| m + CADA)
    }

    fn enviar_descargas(&self) {
        let l: Vec<Value> = self.descargas.lista.iter().map(Descarga::vista).collect();
        if let Some(b) = &self.barra {
            let _ = b.evaluate_script(&format!("window.pintarDescargas && pintarDescargas({})", Value::Array(l)));
        }
    }

    /// Lo apuntado por todas las ventanas, más lo que solo sabe esta.
    fn leer_descargas(&mut self) {
        let l = &mut self.descargas.lista;
        l.retain(|d| d.viva() || d.temporal);
        for d in apuntadas(&self.datos).iter().filter_map(Descarga::leer) {
            if l.iter().all(|o| o.n != d.n) {
                l.push(d);
            }
        }
        l.sort_by_key(|d| std::cmp::Reverse(d.n));
        for d in l.iter_mut().filter(|d| d.estado == "lista") {
            d.falta = !d.ruta.exists();
        }
        self.enviar_descargas();
    }

    pub fn abrir_descargas(&mut self) {
        self.leer_descargas();
        if let Some(b) = &self.barra {
            let _ = b.focus();
            let _ = b.evaluate_script("window.abrirDescargas && abrirDescargas()");
        }
    }

    /// De la lista, nunca del disco.
    fn quitar_descarga(&mut self, n: u64) {
        self.descargas.lista.retain(|d| d.n != n || d.viva());
        bajada::soltar(n);
        apuntar(&self.datos, |l| l.retain(|v| v["n"] != n));
    }

    pub fn orden_descarga(&mut self, m: &Value) {
        let que = m["que"].as_str().unwrap_or("");
        match que {
            "ver" => return self.leer_descargas(),
            "todas" => return self.abrir_interna(crate::DESCARGAS),
            "carpeta_abrir" => {
                let c = carpeta_actual(&self.cfg);
                let _ = std::fs::create_dir_all(&c);
                return sistema::abrir_archivo(&c);
            }
            "carpeta_elegir" => {
                if let Some(c) = sistema::elegir_carpeta(Some(&carpeta_actual(&self.cfg))) {
                    self.ajustar(&json!({"bajadas_carpeta": c.to_string_lossy()}), None);
                }
                return;
            }
            "carpeta_defecto" => return self.ajustar(&json!({"bajadas_carpeta": ""}), None),
            "limpiar" => {
                for d in self.descargas.lista.extract_if(.., |d| !d.viva()) {
                    bajada::soltar(d.n);
                }
                apuntar(&self.datos, Vec::clear);
                return self.enviar_descargas();
            }
            _ => {}
        }
        let Some(i) = m["n"].as_u64().and_then(|n| self.descargas.lista.iter().position(|d| d.n == n)) else { return };
        let d = &self.descargas.lista[i];
        let (n, viva, pestana) = (d.n, d.viva(), d.pestana);
        match que {
            "abrir" | "carpeta" if d.estado == "lista" => {
                if !d.ruta.exists() {
                    return self.leer_descargas();
                }
                if que == "abrir" { sistema::abrir_archivo(&d.ruta) } else { sistema::ensenar_archivo(&d.ruta) }
            }
            "pausar" if d.estado == "baja" => bajada::pausar(n),
            "cancelar" if viva => bajada::cancelar(n),
            "seguir" if d.estado != "baja" || d.cola => {
                self.descargas.lista[i].cola = false;
                if self.vista_para(pestana).is_some_and(|v| bajada::seguir(n, v)) {
                    self.descargas.lista[i].estado = "baja";
                    self.descargas.medida = None;
                    self.enviar_descargas();
                } else if self.descargas.lista[i].repetible() {
                    // No se puede seguir por donde iba: se pide otra vez en una pestaña que se cierra al empezar.
                    self.descargas.lista[i].estado = "cancelada";
                    let id = self.siguiente;
                    self.nueva_de_fondo(self.descargas.lista[i].url.clone());
                    self.descargas.repetidas.push((id, n));
                }
            }
            "quitar" if !viva => {
                self.quitar_descarga(n);
                self.enviar_descargas();
            }
            // A la papelera: se puede recuperar. Sigue en la lista como eliminada.
            "borrar" if d.estado == "lista" && d.ruta.exists() => {
                let ruta = d.ruta.clone();
                if sistema::a_la_papelera(&ruta) {
                    self.descargas.lista[i].falta = !ruta.exists();
                    self.enviar_descargas();
                }
            }
            "mover" if d.estado == "lista" && d.ruta.exists() => {
                let (vieja, nombre) = (d.ruta.clone(), d.ruta.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
                let Some(dir) = sistema::elegir_carpeta(vieja.parent()) else { return };
                let nueva = libre_en(&dir, &nombre);
                if dir == vieja.parent().unwrap_or(Path::new("")) || !mover(&vieja, &nueva) {
                    return;
                }
                self.descargas.lista[i].ruta = nueva;
                if !self.descargas.lista[i].temporal {
                    let a = self.descargas.lista[i].apunte();
                    apuntar(&self.datos, |l| {
                        if let Some(v) = l.iter_mut().find(|v| v["n"] == n) {
                            *v = a;
                        }
                    });
                }
                self.enviar_descargas();
            }
            "copiar" if !d.url.is_empty() => {
                let url = d.url.clone();
                let _ = motor::copiar_secreto(&self.ventana, &url);
            }
            "pagina" if !d.pagina.is_empty() => {
                let p = d.pagina.clone();
                self.nueva(p);
            }
            "repetir" if !viva && d.repetible() => {
                let url = d.url.clone();
                let id = self.siguiente;
                self.nueva_de_fondo(url);
                // Su pestaña se cierra al empezar; la de antes se queda en la lista.
                self.descargas.repetidas.push((id, u64::MAX));
            }
            _ => {}
        }
    }

    /// Al salir no queda nada a medias en la carpeta, y se pueden repetir la próxima vez; o nada, si se borra al cerrar.
    pub fn cortar_descargas(&mut self) {
        let cortadas: Vec<Descarga> = self.descargas.lista.extract_if(.., |d| d.viva()).collect();
        for d in &cortadas {
            bajada::cancelar(d.n);
        }
        let nuevas: Vec<Value> = cortadas.into_iter().filter(|d| !d.temporal).map(|d| Descarga { estado: "fallo", fin: ahora_ms(), ..d }.apunte()).collect();
        if self.cfg.bajadas_salir {
            apuntar(&self.datos, Vec::clear);
        } else if !nuevas.is_empty() {
            apuntar(&self.datos, |l| l.extend(nuevas));
        }
        for d in &self.descargas.lista {
            bajada::soltar(d.n);
        }
        self.descargas.sueltas.clear();
    }
}

/// Mueve el archivo; entre discos, copiándolo y borrando el de antes.
fn mover(de: &Path, a: &Path) -> bool {
    std::fs::rename(de, a).is_ok() || (std::fs::copy(de, a).is_ok() && std::fs::remove_file(de).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apuntes() {
        let dir = std::env::temp_dir().join(format!("majin-descargas-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for n in 0..60u64 {
            apuntar(&dir, |l| l.push(json!({"n": n, "url": "https://a.es/x", "ruta": "x.zip", "estado": if n == 59 { "baja" } else { "lista" }, "total": 7})));
        }
        let l: Vec<Descarga> = apuntadas(&dir).iter().filter_map(Descarga::leer).collect();
        assert_eq!((l.len(), l[0].n, l[MAX - 1].n), (MAX, 59, 10));
        // Una que se quedó a medias no vuelve como si siguiera bajando.
        assert_eq!((l[0].estado, l[1].estado, l[1].total), ("fallo", "lista", 7));
        assert!(Descarga::leer(&json!({"n": 1})).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn numeros() {
        let (a, b) = (numero(), numero());
        assert!(b > a);
    }
}
