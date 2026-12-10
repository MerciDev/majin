//! Varias ventanas a la vez: cada una es un proceso con el mismo perfil y los mismos ajustes.
use crate::{App, config};
use serde_json::{Value, json};
use std::{
    fs::{self, File, OpenOptions},
    io::{Seek, Write},
    os::windows::fs::OpenOptionsExt,
    path::Path,
    time::SystemTime,
};

pub struct Otras {
    /// Versión de los ajustes que se conoce.
    ajustes: Option<SystemTime>,
    /// Aquí dice una ventana sin sesión qué webs tiene abiertas.
    aviso: Option<File>,
    dicho: Option<Vec<String>>,
    abiertas: usize,
}

impl Otras {
    pub fn new(datos: &Path) -> Self {
        Otras { ajustes: config::fecha(&datos.join("config.json")), aviso: None, dicho: None, abiertas: 0 }
    }
}

/// Las ventanas abiertas a la vez comparten motor y tienen que pedirlo igual: manda la primera.
/// El archivo se queda abierto mientras viva la ventana; así se sabe si hay otra.
pub fn motor_comun(datos: &Path, mio: Value) -> (Value, Option<File>) {
    let ruta = datos.join("motor.json");
    let sola = OpenOptions::new().write(true).create(true).truncate(true).share_mode(0).open(&ruta);
    if let Ok(mut f) = sola {
        let _ = f.write_all(mio.to_string().as_bytes());
    }
    let abierto = File::open(&ruta).ok();
    let v = config::leer_json(&ruta);
    (if v.is_object() { v } else { mio }, abierto)
}

fn avisos(datos: &Path) -> impl Iterator<Item = fs::DirEntry> {
    fs::read_dir(datos.join("ventanas")).into_iter().flatten().flatten()
}

/// Sitios abiertos en las ventanas que no son la de la sesión.
pub fn sitios(datos: &Path) -> Vec<String> {
    avisos(datos).filter_map(|a| fs::read_to_string(a.path()).ok()).flat_map(|t| t.lines().map(String::from).collect::<Vec<_>>()).collect()
}

impl App {
    /// Abre otra ventana con un espacio temporal.
    pub fn nueva_ventana(&self) {
        let (Ok(exe), Ok(datos)) = (std::env::current_exe(), std::path::absolute(&self.datos)) else { return };
        let _ = std::process::Command::new(exe).arg("--datos").arg(datos).arg("--temporal").spawn();
    }

    /// Para que la ventana de la sesión no borre las cookies de las webs de esta.
    pub fn decir_sitios(&mut self) {
        if self.sesion {
            return;
        }
        let sitios = self.sitios_abiertos();
        if self.otras.dicho.as_ref() == Some(&sitios) {
            return;
        }
        if self.otras.aviso.is_none() {
            let dir = self.datos.join("ventanas");
            let _ = fs::create_dir_all(&dir);
            // Windows lo borra al cerrarse el proceso, aunque sea de golpe.
            const BORRAR_AL_CERRAR: u32 = 0x0400_0000;
            let mut o = OpenOptions::new();
            o.write(true).create(true).truncate(true).access_mode(0x4001_0000).custom_flags(BORRAR_AL_CERRAR);
            self.otras.aviso = o.open(dir.join(format!("{}.txt", std::process::id()))).ok();
        }
        if let Some(f) = &mut self.otras.aviso {
            let _ = f.set_len(0).and_then(|_| f.rewind()).and_then(|_| f.write_all(sitios.join("\n").as_bytes()));
            self.otras.dicho = Some(sitios);
        }
    }

    /// Al cerrarse otra ventana, sus webs dejan de contar.
    pub fn contar_ventanas(&mut self) {
        if self.sesion {
            let n = avisos(&self.datos).count();
            self.limpiar |= n < self.otras.abiertas;
            self.otras.abiertas = n;
        }
    }

    /// Aplica los ajustes cambiados en otra ventana; el color es de cada espacio.
    pub fn ajustes_al_dia(&mut self) {
        let ruta = self.datos.join("config.json");
        let fecha = config::fecha(&ruta);
        if fecha.is_none() || fecha == self.otras.ajustes {
            return;
        }
        self.otras.ajustes = fecha;
        let mut v = config::leer_json(&ruta);
        if !v.is_object() {
            return;
        }
        v["tema"] = json!(self.cfg.tema);
        if config::Config::desde(&v).json() != self.cfg.json() {
            self.ajustar(&v, Some(""));
            self.otras.ajustes = config::fecha(&ruta);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manda_la_primera_ventana() {
        let d = std::env::temp_dir().join(format!("majin-motor-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let (a, primera) = motor_comun(&d, json!({"reserva_mb": 40}));
        let (b, segunda) = motor_comun(&d, json!({"reserva_mb": 80}));
        assert!(a == b && a["reserva_mb"] == 40);
        drop(primera);
        assert_eq!(motor_comun(&d, json!({"reserva_mb": 80})).0["reserva_mb"], 40);
        drop(segunda);
        assert_eq!(motor_comun(&d, json!({"reserva_mb": 80})).0["reserva_mb"], 80);
        let _ = fs::remove_dir_all(&d);
    }
}
