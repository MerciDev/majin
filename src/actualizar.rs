//! Versiones nuevas: se bajan, se comprueba su firma y se ponen en el sitio de la actual; valen al reiniciar.
use crate::{App, Ev, sistema};
use base64ct::{Base64, Encoding};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};

pub const ACTUAL: &str = env!("CARGO_PKG_VERSION");
const SITIO: &str = "https://github.com/MerciDev/majin-releases/releases";
/// Mitad pública de la clave con la que GitHub firma cada versión (`instalador/firmar.mjs`).
const PUBLICA: &str = include_str!("../instalador/publica.txt");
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

/// Versión y huella del archivo, si la lista está firmada y es más nueva que la actual.
fn leer(lista: &[u8], firma: &str, publica: &str, actual: &str, archivo: &str) -> Result<Option<(String, String)>, ()> {
    let publica = Base64::decode_vec(publica.trim()).ok().filter(|p| p.len() == 64).ok_or(())?;
    let firma = Base64::decode_vec(firma.trim()).ok().filter(|f| f.len() == 64).ok_or(())?;
    if !sistema::verificar_p256(&publica, &Sha256::digest(lista), &firma) {
        return Err(());
    }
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
    let traer = |que: &str| bajar(&format!("{SITIO}/latest/download/{que}"), &obra.join(que), 1 << 16).ok_or(());
    let lista = traer("version.json")?;
    let firma = String::from_utf8(traer("version.firma")?).map_err(|_| ())?;
    let Some((nueva, huella)) = leer(&lista, &firma, PUBLICA, ACTUAL, sistema::ARCHIVO)? else { return Ok(None) };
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

    // Firmado con una clave de usar y tirar, con el mismo código que `instalador/firmar.mjs`.
    const LISTA: &str = r#"{"version":"1.10.0","archivos":{"a.zip":"00ff"}}"#;
    const DE_PRUEBA: (&str, &str) = (include_str!("../instalador/prueba-publica.txt"), include_str!("../instalador/prueba-firma.txt"));

    #[test]
    fn solo_lo_firmado_y_mas_nuevo() {
        let (publica, firma) = DE_PRUEBA;
        let con = |lista: &str, actual: &str, archivo: &str| leer(lista.as_bytes(), firma, publica, actual, archivo);
        assert_eq!(con(LISTA, "1.9.9", "a.zip"), Ok(Some(("1.10.0".into(), "00ff".into()))));
        assert_eq!(con(LISTA, "1.10.0", "a.zip"), Ok(None));
        assert_eq!(con(LISTA, "2.0.0", "a.zip"), Ok(None));
        assert_eq!(con(LISTA, "1.9.9", "b.zip"), Err(()));
        assert_eq!(con(&LISTA.replace("00ff", "11ff"), "1.9.9", "a.zip"), Err(()));
        assert_eq!(leer(LISTA.as_bytes(), "", publica, "1.9.9", "a.zip"), Err(()));
        assert_eq!(leer(LISTA.as_bytes(), firma, "", "1.9.9", "a.zip"), Err(()));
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
