//! Varias ventanas a la vez: cada una es un proceso con el mismo perfil y los mismos ajustes.
use crate::{App, config, sistema};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{Seek, Write},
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
    if let Some(mut f) = sistema::abrir_solo(&ruta) {
        let _ = f.set_len(0).and_then(|_| f.write_all(mio.to_string().as_bytes()));
    }
    let abierto = sistema::compartir(&ruta);
    let v = config::leer_json(&ruta);
    (if v.is_object() { v } else { mio }, abierto)
}

fn avisos(datos: &Path) -> impl Iterator<Item = fs::DirEntry> {
    fs::read_dir(datos.join("ventanas")).into_iter().flatten().flatten().filter(|a| sistema::aviso_vigente(&a.path()))
}

/// Sitios abiertos en las ventanas que no son la de la sesión.
pub fn sitios(datos: &Path) -> Vec<String> {
    avisos(datos).filter_map(|a| fs::read_to_string(a.path()).ok()).flat_map(|t| t.lines().map(String::from).collect::<Vec<_>>()).collect()
}

/// Esquina de una ventana nueva. En Windows la pantalla se mide en píxeles, que valen para todos los monitores;
/// en el Mac, en puntos.
pub fn punto((x, y): (f64, f64)) -> tao::dpi::Position {
    if cfg!(target_os = "macos") { tao::dpi::LogicalPosition::new(x, y).into() } else { tao::dpi::PhysicalPosition::new(x, y).into() }
}

impl App {
    /// Abre otra ventana con un espacio temporal; la privada, además, con datos de las webs aparte.
    pub fn nueva_ventana(&self, privada: bool) {
        self.abrir_ventana(privada, &[]);
    }

    fn abrir_ventana(&self, privada: bool, mas: &[String]) -> bool {
        let (Ok(exe), Ok(datos)) = (std::env::current_exe(), std::path::absolute(&self.datos)) else { return false };
        let modo = if privada { "--privada" } else { "--temporal" };
        std::process::Command::new(exe).arg("--datos").arg(datos).arg(modo).args(mas).spawn().is_ok()
    }

    /// Dónde está el ratón si ha salido de la ventana, en la misma medida que `punto`.
    fn raton_fuera(&self) -> Option<(f64, f64)> {
        let v = &self.ventana;
        let (c, o, t) = (v.cursor_position().ok()?, v.outer_position().ok()?, v.outer_size());
        // En el Mac el ratón se mide con la escala de la pantalla principal y la ventana con la suya.
        let (c, o, t, escala) = if cfg!(target_os = "macos") {
            let (e, p) = (v.scale_factor(), v.primary_monitor().map_or(1.0, |m| m.scale_factor()));
            ((c.x / p, c.y / p), (o.x as f64 / e, o.y as f64 / e), (t.width as f64 / e, t.height as f64 / e), 1.0)
        } else {
            ((c.x, c.y), (o.x as f64, o.y as f64), (t.width as f64, t.height as f64), v.scale_factor())
        };
        let dentro = c.0 >= o.0 && c.0 < o.0 + t.0 && c.1 >= o.1 && c.1 < o.1 + t.1;
        // La ventana nueva queda con el ratón sobre su barra, como si se la llevara de ahí.
        (!dentro).then(|| (c.0 - 140.0 * escala, c.1 - 20.0 * escala))
    }

    /// Una pestaña soltada fuera de la ventana se va a otra nueva, abierta donde se soltó.
    /// La fijada se queda también aquí: es un sitio guardado, no solo una página.
    pub fn sacar_pestana(&mut self, id: u32) {
        let Some(i) = self.pos(id) else { return };
        let (url, fija) = (self.pestanas[i].url.clone(), self.pestanas[i].fija);
        let otras = self.pestanas.iter().any(|p| p.id != id && !self.es_musica(p.id));
        if !(url.starts_with("http://") || url.starts_with("https://")) || !(otras || fija) {
            return;
        }
        let Some((x, y)) = self.raton_fuera() else { return };
        if self.abrir_ventana(self.privada, &["--en".into(), format!("{},{}", x.round(), y.round()), url]) && !fija {
            self.cerrar(id);
        }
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
            self.otras.aviso = sistema::abrir_aviso(&dir.join(format!("{}.txt", std::process::id())));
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
