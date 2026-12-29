//! Versiones nuevas en tres pasos: se comprueba si hay una (con sus notas), se baja cuando se pide
//! (comprobando que llega entera) y se pone en el sitio de la actual; vale al reiniciar.
use crate::{App, Ev, sistema};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::Path,
    time::{Duration, Instant, SystemTime},
};

pub const ACTUAL: &str = env!("CARGO_PKG_VERSION");
const SITIO: &str = "https://github.com/MerciDev/majin/releases";
const NOTAS: &str = "https://api.github.com/repos/MerciDev/majin/releases?per_page=20";
const CADA: Duration = Duration::from_secs(6 * 3600);

/// Lo que se sabe de la versión nueva antes de bajarla.
#[derive(Debug, Clone, PartialEq)]
pub struct Nueva {
    pub version: String,
    huella: String,
    /// Bytes del archivo, para la barra de progreso; 0 si no se sabe.
    tamano: u64,
    /// Notas de cada versión desde la actual, de la más nueva a la más vieja.
    pub notas: Vec<(String, String)>,
}

pub struct Version {
    /// "", "buscando", "al_dia", "disponible", "bajando", "lista" o "fallo".
    pub estado: &'static str,
    pub nueva: Option<Nueva>,
    pub progreso: f64,
    proxima: Instant,
    pub reabrir: bool,
    /// Páginas que abrir otra vez en una ventana sin sesión, que no las guarda.
    urls: Vec<String>,
    /// El programa tal como estaba en el disco al arrancar esta ventana, y cuándo fue.
    programa: Option<SystemTime>,
    arranque: SystemTime,
}

impl Default for Version {
    fn default() -> Self {
        // Después de arrancar, para no estorbar.
        Version { estado: "", nueva: None, progreso: 0.0, proxima: Instant::now() + Duration::from_secs(20), reabrir: false, urls: vec![], programa: fecha_programa(), arranque: SystemTime::now() }
    }
}

/// Solo tres números: el texto acaba en una dirección.
fn numeros(v: &str) -> Option<[u32; 3]> {
    let l: Vec<u32> = v.split('.').map(|n| n.parse().ok().filter(|k: &u32| k.to_string() == n)).collect::<Option<_>>()?;
    l.try_into().ok()
}

/// Versión y huella del archivo, si es más nueva que la actual.
fn leer(lista: &[u8], actual: &str, archivo: &str) -> Result<Option<(String, String)>, ()> {
    let v: Value = serde_json::from_slice(lista).map_err(|_| ())?;
    let nueva = v["version"].as_str().ok_or(())?;
    if numeros(nueva).ok_or(())? <= numeros(actual).ok_or(())? {
        return Ok(None);
    }
    Ok(Some((nueva.into(), v["archivos"][archivo].as_str().ok_or(())?.into())))
}

/// Notas de las versiones publicadas después de la actual hasta la nueva, y el tamaño del archivo de la nueva.
fn leer_notas(lista: &[u8], actual: &str, nueva: &str, archivo: &str) -> (Vec<(String, String)>, u64) {
    let Ok(Value::Array(l)) = serde_json::from_slice::<Value>(lista) else { return (vec![], 0) };
    let (desde, hasta) = (numeros(actual), numeros(nueva));
    let mut notas = vec![];
    let mut tamano = 0;
    for r in l.iter().filter(|r| r["draft"] != true && r["prerelease"] != true) {
        let Some(v) = r["tag_name"].as_str().and_then(|t| t.strip_prefix('v')) else { continue };
        let n = numeros(v);
        if n.is_none() || n <= desde || n > hasta {
            continue;
        }
        if v == nueva {
            tamano = r["assets"].as_array().into_iter().flatten().find(|a| a["name"] == archivo).and_then(|a| a["size"].as_u64()).unwrap_or(0);
        }
        notas.push((v.to_string(), r["body"].as_str().unwrap_or("").chars().take(20_000).collect()));
    }
    notas.sort_by(|a, b| numeros(&b.0).cmp(&numeros(&a.0)));
    (notas, tamano)
}

fn curl(url: &str, a: &Path, tope: u64) -> Option<std::process::Command> {
    let mut c = sistema::orden("curl")?;
    c.args(["-q", "-sSfL", "--proto", "=https", "--proto-redir", "=https", "--connect-timeout", "20", "--max-time", "900", "--max-filesize"]);
    c.arg(tope.to_string()).arg("-o").arg(a).arg(url);
    Some(c)
}

fn bajar(url: &str, a: &Path, tope: u64) -> Option<Vec<u8>> {
    curl(url, a, tope)?.status().ok()?.success().then_some(())?;
    fs::read(a).ok()
}

/// Mientras baja, cuenta lo que lleva respecto a `total`.
fn bajar_contando(url: &str, a: &Path, tope: u64, total: u64, avance: impl Fn(f64)) -> Option<Vec<u8>> {
    let mut hijo = curl(url, a, tope)?.spawn().ok()?;
    let mut visto = -1.0;
    let fin = loop {
        if let Some(e) = hijo.try_wait().ok()? {
            break e;
        }
        if total > 0 {
            let p = (fs::metadata(a).map_or(0, |m| m.len()) as f64 / total as f64).min(0.99);
            if p - visto >= 0.01 {
                visto = p;
                avance(p);
            }
        }
        std::thread::sleep(Duration::from_millis(150));
    };
    fin.success().then_some(())?;
    fs::read(a).ok()
}

/// Si hay una versión más nueva, con sus notas; nada si ya es la última.
fn comprobar(obra: &Path) -> Result<Option<Nueva>, ()> {
    let lista = bajar(&format!("{SITIO}/latest/download/version.json"), &obra.join("version.json"), 1 << 16).ok_or(())?;
    let Some((version, huella)) = leer(&lista, ACTUAL, sistema::ARCHIVO)? else { return Ok(None) };
    // Sin notas se puede actualizar igual.
    let (notas, tamano) = bajar(NOTAS, &obra.join("notas.json"), 4 << 20).map_or((vec![], 0), |l| leer_notas(&l, ACTUAL, &version, sistema::ARCHIVO));
    Ok(Some(Nueva { version, huella, tamano, notas }))
}

/// Baja la versión, la comprueba y la deja puesta para el próximo arranque.
fn instalar(obra: &Path, n: &Nueva, avance: impl Fn(f64)) -> Result<(), ()> {
    let archivo = obra.join(sistema::ARCHIVO);
    let datos = bajar_contando(&format!("{SITIO}/download/v{}/{}", n.version, sistema::ARCHIVO), &archivo, 200 << 20, n.tamano, avance).ok_or(())?;
    let suya: String = Sha256::digest(&datos).iter().map(|b| format!("{b:02x}")).collect();
    if suya != n.huella {
        return Err(());
    }
    sistema::poner_version(&archivo, obra, &n.version).ok_or(())
}

/// De una en una aunque haya varias ventanas: si otra está en ello, esta no hace nada.
fn a_solas<T>(datos: &Path, f: impl FnOnce(&Path) -> Result<T, ()>) -> Result<T, ()> {
    let _solo = sistema::abrir_solo(&datos.join("actualizacion.lock")).ok_or(())?;
    let obra = datos.join("actualizacion");
    let _ = fs::remove_dir_all(&obra);
    fs::create_dir_all(&obra).map_err(|_| ())?;
    let r = f(&obra);
    let _ = fs::remove_dir_all(&obra);
    r
}

/// Su fecha dice a las demás ventanas que toca abrirse con la versión nueva.
const REABRIR: &str = "reabrir";

fn fecha_programa() -> Option<SystemTime> {
    crate::config::fecha(&std::env::current_exe().ok()?)
}

impl App {
    pub fn version(&self) -> Value {
        let n = self.version.nueva.as_ref();
        json!({
            "actual": ACTUAL,
            "estado": self.version.estado,
            "nueva": n.map_or("", |n| n.version.as_str()),
            "progreso": self.version.progreso,
            "notas": n.map_or(vec![], |n| n.notas.iter().map(|(v, t)| json!({"version": v, "texto": t})).collect()),
        })
    }

    /// En cada pulso; solo la ventana de la sesión, para no buscar varias veces.
    pub fn actualizar_si_toca(&mut self) {
        if self.sesion && Instant::now() >= self.version.proxima {
            self.buscar_version();
        }
    }

    pub fn buscar_version(&mut self) {
        if matches!(self.version.estado, "buscando" | "bajando" | "lista") {
            return;
        }
        (self.version.estado, self.version.proxima) = ("buscando", Instant::now() + CADA);
        self.pintar();
        let (datos, proxy) = (self.datos.clone(), self.proxy.clone());
        std::thread::spawn(move || {
            let _ = proxy.send_event(Ev::Version(a_solas(&datos, comprobar)));
        });
    }

    pub fn llega_version(&mut self, r: Result<Option<Nueva>, ()>) {
        self.version.estado = match r {
            Ok(Some(n)) => {
                self.version.nueva = Some(n);
                "disponible"
            }
            Ok(None) => "al_dia",
            Err(()) => {
                self.version.proxima = Instant::now() + Duration::from_secs(3600);
                "fallo"
            }
        };
        // Con «Actualizar automáticamente» se baja sola; si no, se avisa y se decide.
        if self.version.estado == "disponible" && self.cfg.actualizar {
            self.instalar_version();
        }
        self.pintar();
    }

    fn instalar_version(&mut self) {
        let Some(n) = self.version.nueva.clone().filter(|_| matches!(self.version.estado, "disponible" | "fallo")) else { return };
        (self.version.estado, self.version.progreso) = ("bajando", 0.0);
        self.pintar();
        let (datos, proxy) = (self.datos.clone(), self.proxy.clone());
        std::thread::spawn(move || {
            let p = proxy.clone();
            let r = a_solas(&datos, |obra| instalar(obra, &n, |x| _ = p.send_event(Ev::VersionAvance(x))));
            let _ = proxy.send_event(Ev::VersionPuesta(r.is_ok()));
        });
    }

    /// El avance va directo a la barra, sin repintarla entera.
    pub fn avanza_version(&mut self, p: f64) {
        if self.version.estado == "bajando" {
            self.version.progreso = p;
            if let Some(b) = &self.barra {
                let _ = b.evaluate_script(&format!("window.avanceVersion && avanceVersion({p})"));
            }
        }
    }

    pub fn version_puesta(&mut self, bien: bool) {
        (self.version.estado, self.version.progreso) = if bien { ("lista", 1.0) } else { ("fallo", 0.0) };
        self.pintar();
    }

    pub fn orden_version(&mut self, que: &str) {
        match que {
            "buscar" => self.buscar_version(),
            "instalar" => self.instalar_version(),
            "bajar" => self.nueva(format!("{SITIO}/latest")),
            "reiniciar" if self.version.estado == "lista" => {
                // Las demás ventanas también siguen con la versión vieja.
                let _ = fs::write(self.datos.join(REABRIR), "");
                self.reabrirse();
            }
            _ => {}
        }
    }

    fn reabrirse(&mut self) {
        // Las de una ventana privada no se escriben en ningún sitio.
        if !self.sesion && !self.privada {
            self.version.urls = self.pestanas.iter().filter(|p| !p.fija && p.url.starts_with("http") && !self.es_musica(p.id)).map(|p| p.url.clone()).collect();
        }
        self.version.reabrir = true;
        self.salir();
    }

    /// En cada pulso: si otra ventana ha puesto una versión nueva, esta ofrece reiniciar,
    /// y si allí ya se ha pedido, se abre otra vez ella sola en cuanto no moleste.
    pub fn mirar_ejecutable(&mut self) {
        if self.version.reabrir || matches!(self.version.estado, "buscando" | "bajando") {
            return;
        }
        let ahora = fecha_programa();
        if ahora.is_none() || ahora == self.version.programa {
            return;
        }
        if self.version.estado != "lista" {
            self.version.estado = "lista";
            self.pintar();
        }
        let pedido = crate::config::fecha(&self.datos.join(REABRIR)).is_some_and(|f| f > self.version.arranque);
        let molesta = self.privada || sistema::delante(&self.ventana) || self.hay_descargas() || self.hay_pack() || self.pestanas.iter().any(|p| p.protegida || p.sonido.desde.is_some());
        if pedido && !molesta {
            self.reabrirse();
        }
    }

    /// Ya con todo guardado.
    pub fn volver_a_abrir(&self) {
        if let (true, Ok(exe), Ok(datos)) = (self.version.reabrir, std::env::current_exe(), std::path::absolute(&self.datos)) {
            let mut c = std::process::Command::new(exe);
            c.arg("--datos").arg(datos);
            if !self.sesion {
                c.arg(if self.privada { "--privada" } else { "--temporal" }).args(&self.version.urls);
            }
            let _ = c.spawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_lo_mas_nuevo() {
        let con = |actual, archivo| leer(br#"{"version":"1.10.0","archivos":{"a.zip":"00ff"}}"#, actual, archivo);
        assert_eq!(con("1.9.9", "a.zip"), Ok(Some(("1.10.0".into(), "00ff".into()))));
        assert_eq!(con("1.10.0", "a.zip"), Ok(None));
        assert_eq!(con("2.0.0", "a.zip"), Ok(None));
        assert_eq!(con("1.9.9", "b.zip"), Err(()));
        assert_eq!(leer(b"Not Found", "1.9.9", "a.zip"), Err(()));
        assert_eq!(leer(br#"{"version":"../9.0.0"}"#, "1.9.9", "a.zip"), Err(()));
    }

    #[test]
    fn notas_desde_la_actual() {
        let l = br#"[
            {"tag_name":"v1.3.0","body":"tres","draft":true},
            {"tag_name":"v1.2.0","body":"dos","assets":[{"name":"a.zip","size":42}]},
            {"tag_name":"v1.1.0","body":"uno"},
            {"tag_name":"v1.0.0","body":"cero"},
            {"tag_name":"malo","body":"x"}
        ]"#;
        let (notas, tamano) = leer_notas(l, "1.0.0", "1.2.0", "a.zip");
        assert_eq!(notas, vec![("1.2.0".into(), "dos".into()), ("1.1.0".into(), "uno".into())]);
        assert_eq!(tamano, 42);
        assert_eq!(leer_notas(b"{}", "1.0.0", "1.2.0", "a.zip"), (vec![], 0));
    }

    #[test]
    fn versiones() {
        assert!(numeros("0.10.0") > numeros("0.9.9"));
        for mala in ["1.2", "1.2.3.4", "1.2.x", "1.2.03", "../1.2", "1.2.+3", ""] {
            assert_eq!(numeros(mala), None, "{mala}");
        }
        assert!(numeros(ACTUAL).is_some());
    }
}
