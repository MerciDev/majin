//! Varias ventanas a la vez: cada una es un proceso con el mismo perfil y los mismos ajustes.
use crate::{App, Ev, config, sistema};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{Seek, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

pub struct Otras {
    /// Versión de los ajustes que se conoce.
    ajustes: Option<SystemTime>,
    /// Aquí dice una ventana sin sesión qué webs tiene abiertas.
    aviso: Option<File>,
    dicho: Option<Vec<String>>,
    abiertas: usize,
    /// Pestaña que se está arrastrando y el papel con el que otra ventana puede quedársela.
    ofrecida: Option<(u32, PathBuf)>,
    /// Webs que se acaban de ir a otra ventana, que tarda un poco en decir que las tiene.
    prestadas: Vec<(String, Instant)>,
}

impl Otras {
    pub fn new(datos: &Path) -> Self {
        // Papeles que dejó a medias un cierre inesperado.
        for a in fs::read_dir(datos.join("pases")).into_iter().flatten().flatten() {
            if a.metadata().and_then(|m| m.modified()).is_ok_and(|m| m.elapsed().is_ok_and(|t| t > Duration::from_secs(600))) {
                let _ = fs::remove_file(a.path());
            }
        }
        Otras { ajustes: config::fecha(&datos.join("config.json")), aviso: None, dicho: None, abiertas: 0, ofrecida: None, prestadas: vec![] }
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

fn web(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
}

/// El papel de una pestaña arrastrada; su nombre llega de fuera y solo puede ser un número en hexadecimal.
fn papel(datos: &Path, pase: &str) -> Option<PathBuf> {
    (pase.len() == 32 && pase.bytes().all(|b| b.is_ascii_hexdigit())).then(|| datos.join("pases").join(format!("{pase}.json")))
}

/// Se queda con la pestaña del papel: su dirección y su título. Solo una ventana consigue borrarlo.
fn recoger(papel: &Path) -> Option<(String, String)> {
    let v = config::leer_json(papel);
    fs::remove_file(papel).ok()?;
    let url = v["url"].as_str().filter(|u| web(u))?;
    Some((url.into(), v["titulo"].as_str().unwrap_or("").into()))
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
        if !web(&url) || !(otras || fija) {
            return;
        }
        let Some((x, y)) = self.raton_fuera() else { return };
        if self.abrir_ventana(self.privada, &["--en".into(), format!("{},{}", x.round(), y.round()), url]) && !fija {
            self.prestar(id);
            self.cerrar(id);
        }
    }

    /// Al empezar a arrastrar una pestaña se deja su dirección en un papel, por si se suelta en otra ventana.
    /// Las privadas no: no dejan nada escrito.
    pub fn ofrecer_pestana(&mut self, id: u32, pase: &str) {
        self.retirar_oferta();
        let (Some(i), Some(ruta)) = (self.pos(id), papel(&self.datos, pase)) else { return };
        let p = &self.pestanas[i];
        if self.privada || !web(&p.url) || self.es_musica(id) {
            return;
        }
        let _ = fs::create_dir_all(self.datos.join("pases"));
        if fs::write(&ruta, json!({"url": p.url, "titulo": p.titulo}).to_string()).is_ok() {
            self.otras.ofrecida = Some((id, ruta));
        }
    }

    fn retirar_oferta(&mut self) {
        if let Some((_, r)) = self.otras.ofrecida.take() {
            let _ = fs::remove_file(r);
        }
    }

    /// Fin del arrastre: `dentro` de esta ventana, en `otra` parte que la acepta o en `nada`.
    pub fn soltar_pestana(&mut self, id: u32, como: &str) {
        let oferta = self.otras.ofrecida.as_ref().filter(|o| o.0 == id).map(|o| o.1.clone());
        if oferta.as_ref().is_some_and(|r| !r.exists()) {
            self.otras.ofrecida = None;
            return self.pestana_entregada(id);
        }
        match (como, oferta) {
            // Puede que la otra ventana aún no haya recogido el papel; una web que acepte lo soltado no lo recoge nunca.
            ("otra", Some(r)) => {
                self.otras.ofrecida = None;
                let proxy = self.proxy.clone();
                std::thread::spawn(move || {
                    for _ in 0..40 {
                        if !r.exists() {
                            let _ = proxy.send_event(Ev::Entregada(id));
                            return;
                        }
                        std::thread::sleep(Duration::from_millis(50));
                    }
                    let _ = fs::remove_file(r);
                });
            }
            ("nada", _) => {
                self.retirar_oferta();
                // Con el botón aún pulsado no se ha soltado: se ha cancelado con Esc.
                if !sistema::boton_pulsado() {
                    self.sacar_pestana(id);
                }
            }
            _ => self.retirar_oferta(),
        }
    }

    /// Otra ventana ya la tiene. La fijada se queda también aquí, y una ventana que se queda sin nada se cierra.
    pub fn pestana_entregada(&mut self, id: u32) {
        let Some(i) = self.pos(id) else { return };
        if self.pestanas[i].fija {
            return;
        }
        self.prestar(id);
        if self.sesion || self.pestanas.iter().any(|p| p.id != id && !self.es_musica(p.id)) {
            self.cerrar(id);
        } else {
            self.salir();
        }
    }

    /// Una pestaña de otra ventana soltada en el lateral de esta.
    pub fn recibir_pestana(&mut self, m: &Value) {
        if self.privada {
            return;
        }
        let Some((url, titulo)) = papel(&self.datos, m["pase"].as_str().unwrap_or("")).and_then(|r| recoger(&r)) else { return };
        let vacia = Some(self.activa).filter(|a| self.pos(*a).is_some_and(|i| self.pestanas[i].url.is_empty()));
        let id = self.anadir(url, titulo, false);
        self.mover_pestana(m, id);
        if let Some(i) = self.pos(id) {
            self.pestanas[i].empezar = true;
        }
        self.activar(id);
        if let Some(v) = vacia {
            self.cerrar(v);
        }
        self.ventana.set_focus();
    }

    /// Sus cookies no se borran mientras la otra ventana arranca.
    fn prestar(&mut self, id: u32) {
        let sitio = self.pos(id).and_then(|i| crate::bloqueo::sitio(&self.pestanas[i].url));
        if let Some(h) = sitio {
            self.otras.prestadas.push((crate::cookies::base(&h), Instant::now()));
        }
    }

    pub fn sitios_prestados(&mut self) -> Vec<String> {
        self.otras.prestadas.retain(|p| p.1.elapsed() < Duration::from_secs(60));
        self.otras.prestadas.iter().map(|p| p.0.clone()).collect()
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
    fn una_pestana_solo_se_recoge_una_vez() {
        let d = std::env::temp_dir().join(format!("majin-pases-{}", std::process::id()));
        fs::create_dir_all(d.join("pases")).unwrap();
        for malo in ["", "../config", &"g".repeat(32), &"a".repeat(31)] {
            assert_eq!(papel(&d, malo), None);
        }
        let r = papel(&d, &"a1".repeat(16)).unwrap();
        fs::write(&r, r#"{"url":"https://example.com/","titulo":"Ejemplo"}"#).unwrap();
        assert_eq!(recoger(&r), Some(("https://example.com/".into(), "Ejemplo".into())));
        assert_eq!(recoger(&r), None);
        fs::write(&r, r#"{"url":"file:///C:/x"}"#).unwrap();
        assert_eq!(recoger(&r), None);
        let _ = fs::remove_dir_all(&d);
    }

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
