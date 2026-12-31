//! Enlaces que llegan de otros programas: van a la ventana de la sesión que ya esté abierta.
use crate::{App, AJUSTES, config, predeterminado};
use serde_json::json;
use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};

/// Lo que puede tardar en recogerlo una ventana que aún está arrancando.
const PACIENCIA: Duration = Duration::from_secs(10);
const TIPOS: [&str; 5] = ["htm", "html", "shtml", "xht", "xhtml"];

/// Solo webs y páginas guardadas en un disco de este equipo: el texto lo da otro programa.
pub fn direccion(t: &str) -> Option<String> {
    let t = t.trim();
    let min = t.get(..8).unwrap_or(t).to_ascii_lowercase();
    if min.starts_with("http://") || min.starts_with("https://") {
        return (!t.chars().any(|c| c.is_control())).then(|| t.into());
    }
    let ruta = Path::new(t);
    let suya = ruta.extension()?.to_str()?.to_ascii_lowercase();
    if !TIPOS.contains(&suya.as_str()) {
        return None;
    }
    if min.starts_with("file:///") {
        return Some(t.into());
    }
    let b = t.as_bytes();
    if b.len() < 4 || !b[0].is_ascii_alphabetic() || b[1] != b':' || !matches!(b[2], b'\\' | b'/') {
        return None;
    }
    let limpia: String = t.replace('\\', "/").bytes().map(|b| if b.is_ascii_alphanumeric() || b"/:-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    Some(format!("file:///{limpia}"))
}

/// Se lo da a la ventana de la sesión. Falso si no hay o no lo recoge: entonces toca abrirla.
pub fn entregar(datos: &Path, urls: &[String]) -> bool {
    let dir = datos.join("enlaces");
    if urls.is_empty() || !predeterminado::hay_ventana(datos) || fs::create_dir_all(&dir).is_err() {
        return false;
    }
    let papel = dir.join(format!("{:016x}.json", crate::sesion::azar()));
    if !config::escribir(&papel, &json!(urls)) || !predeterminado::avisar(datos) {
        let _ = fs::remove_file(&papel);
        return false;
    }
    let desde = Instant::now();
    while papel.exists() {
        if desde.elapsed() > PACIENCIA {
            // Si ya no se puede quitar, es que lo acaba de coger.
            return fs::remove_file(&papel).is_err();
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    true
}

/// Lo que hayan dejado para esta ventana; cada papel se lo queda solo una.
fn recoger(datos: &Path) -> Vec<String> {
    let mut l = vec![];
    for a in fs::read_dir(datos.join("enlaces")).into_iter().flatten().flatten() {
        let ruta = a.path();
        if ruta.extension().is_none_or(|e| e != "json") {
            continue;
        }
        // Uno olvidado por un cierre inesperado ya no viene a cuento.
        let viejo = config::fecha(&ruta).and_then(|f| f.elapsed().ok()).is_some_and(|t| t > PACIENCIA * 2);
        let v = config::leer_json(&ruta);
        if fs::remove_file(&ruta).is_ok() && !viejo {
            l.extend(v.as_array().into_iter().flatten().filter_map(|u| direccion(u.as_str()?)));
        }
    }
    l
}

impl App {
    pub fn llegan_enlaces(&mut self) {
        let l = recoger(&self.datos);
        self.abrir_enlaces(l);
    }

    pub fn abrir_enlaces(&mut self, urls: Vec<String>) {
        if urls.is_empty() {
            return;
        }
        // Aún está arrancando: se abren con lo demás.
        if let Some(l) = &mut self.espera {
            l.extend(urls);
            return;
        }
        let vacia = Some(self.activa).filter(|a| self.pos(*a).is_some_and(|i| self.pestanas[i].url.is_empty() && !self.pestanas[i].fija));
        for u in urls {
            self.nueva(u);
        }
        if let Some(v) = vacia {
            self.cerrar(v);
        }
        self.ventana.set_minimized(false);
        self.ventana.set_focus();
    }

    /// Mientras se ven los ajustes: se puede elegir en los del sistema en cualquier momento.
    pub fn mirar_predeterminado(&mut self) {
        if self.pos(self.activa).is_some_and(|i| self.pestanas[i].url == AJUSTES) {
            self.predeterminado = predeterminado::es();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_webs_y_paginas_de_este_equipo() {
        let d = |t| direccion(t).unwrap_or_default();
        assert_eq!(d("https://a.es/b?c=ñ"), "https://a.es/b?c=ñ");
        assert_eq!(d("HTTP://A.es"), "HTTP://A.es");
        assert_eq!(d(r"C:\Mis cosas\año #1.html"), "file:///C:/Mis%20cosas/a%C3%B1o%20%231.html");
        assert_eq!(d("file:///Users/yo/a.html"), "file:///Users/yo/a.html");
        for malo in ["", "ñññññ", "--datos", "javascript:alert(1)", "majin:ajustes", r"C:\a.exe", r"\\otro\c\a.html", "a.html", "file://otro/a.html", "https://a.es/\n--x"] {
            assert_eq!(direccion(malo), None, "{malo}");
        }
    }

    #[test]
    fn cada_papel_se_recoge_una_vez() {
        let d = std::env::temp_dir().join(format!("majin-enlaces-{}", std::process::id()));
        fs::create_dir_all(d.join("enlaces")).unwrap();
        fs::write(d.join("enlaces/a.json"), r#"["https://a.es/","javascript:1"]"#).unwrap();
        fs::write(d.join("enlaces/a.1.tmp"), "[").unwrap();
        assert_eq!(recoger(&d), ["https://a.es/"]);
        assert!(recoger(&d).is_empty());
        let _ = fs::remove_dir_all(d);
    }
}
