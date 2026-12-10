//! Versiones nuevas: se bajan de GitHub, se comprueba que han llegado enteras y se ponen en el sitio de la actual; valen al reiniciar.
use crate::{App, Ev, sistema};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};

pub const ACTUAL: &str = env!("CARGO_PKG_VERSION");
const SITIO: &str = "https://github.com/MerciDev/majin/releases";
const CADA: Duration = Duration::from_secs(6 * 3600);

pub struct Version {
    /// "", "buscando", "al_dia", "lista" o "fallo".
    pub estado: &'static str,
    pub nueva: String,
    proxima: Instant,
    pub reabrir: bool,
}

impl Default for Version {
    fn default() -> Self {
        // Después de arrancar, para no estorbar.
        Version { estado: "", nueva: String::new(), proxima: Instant::now() + Duration::from_secs(20), reabrir: false }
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

fn bajar(url: &str, a: &Path, tope: u32) -> Option<Vec<u8>> {
    let mut curl = sistema::orden("curl")?;
    curl.args(["-q", "-sSfL", "--proto", "=https", "--proto-redir", "=https", "--connect-timeout", "20", "--max-time", "900", "--max-filesize"]);
    curl.arg(tope.to_string()).arg("-o").arg(a).arg(url).status().ok()?.success().then_some(())?;
    fs::read(a).ok()
}

/// Devuelve la versión que ha puesto, o nada si ya es la última.
fn buscar(obra: &Path) -> Result<Option<String>, ()> {
    let _ = fs::remove_dir_all(obra);
    fs::create_dir_all(obra).map_err(|_| ())?;
    let lista = bajar(&format!("{SITIO}/latest/download/version.json"), &obra.join("version.json"), 1 << 16).ok_or(())?;
    let Some((nueva, huella)) = leer(&lista, ACTUAL, sistema::ARCHIVO)? else { return Ok(None) };
    let archivo = obra.join(sistema::ARCHIVO);
    let datos = bajar(&format!("{SITIO}/download/v{nueva}/{}", sistema::ARCHIVO), &archivo, 200 << 20).ok_or(())?;
    let suya: String = Sha256::digest(&datos).iter().map(|b| format!("{b:02x}")).collect();
    if suya != huella {
        return Err(());
    }
    sistema::poner_version(&archivo, obra, &nueva).ok_or(())?;
    Ok(Some(nueva))
}

impl App {
    pub fn version(&self) -> Value {
        json!({"actual": ACTUAL, "estado": self.version.estado, "nueva": self.version.nueva})
    }

    /// En cada pulso; solo la ventana de la sesión, para no buscar varias veces.
    pub fn actualizar_si_toca(&mut self) {
        if self.sesion && self.cfg.actualizar && Instant::now() >= self.version.proxima {
            self.buscar_version();
        }
    }

    pub fn buscar_version(&mut self) {
        if matches!(self.version.estado, "buscando" | "lista") {
            return;
        }
        (self.version.estado, self.version.proxima) = ("buscando", Instant::now() + CADA);
        let (datos, proxy) = (self.datos.clone(), self.proxy.clone());
        std::thread::spawn(move || {
            let obra = datos.join("actualizacion");
            // Si otra ventana está en ello, ya lo hará.
            let r = match sistema::abrir_solo(&datos.join("actualizacion.lock")) {
                Some(_solo) => {
                    let r = buscar(&obra);
                    let _ = fs::remove_dir_all(&obra);
                    r
                }
                None => Err(()),
            };
            let _ = proxy.send_event(Ev::Version(r));
        });
    }

    pub fn llega_version(&mut self, r: Result<Option<String>, ()>) {
        self.version.estado = match r {
            Ok(Some(v)) => {
                self.version.nueva = v;
                "lista"
            }
            Ok(None) => "al_dia",
            Err(()) => {
                self.version.proxima = Instant::now() + Duration::from_secs(3600);
                "fallo"
            }
        };
    }

    pub fn orden_version(&mut self, que: &str) {
        match que {
            "buscar" => self.buscar_version(),
            "bajar" => self.nueva(format!("{SITIO}/latest")),
            "reiniciar" if self.version.estado == "lista" => {
                self.version.reabrir = true;
                self.salir();
            }
            _ => {}
        }
    }

    /// Ya con todo guardado.
    pub fn volver_a_abrir(&self) {
        if let (true, Ok(exe), Ok(datos)) = (self.version.reabrir, std::env::current_exe(), std::path::absolute(&self.datos)) {
            let mut c = std::process::Command::new(exe);
            c.arg("--datos").arg(datos);
            if !self.sesion {
                c.arg("--temporal");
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
    fn versiones() {
        assert!(numeros("0.10.0") > numeros("0.9.9"));
        for mala in ["1.2", "1.2.3.4", "1.2.x", "1.2.03", "../1.2", "1.2.+3", ""] {
            assert_eq!(numeros(mala), None, "{mala}");
        }
        assert!(numeros(ACTUAL).is_some());
    }
}
