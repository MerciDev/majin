//! Lo que cada web recuerda: zoom, modo oscuro, estilo propio, silencio, calidad de vídeo y si puede dormir.
use crate::{App, bloqueo, motor};
use serde_json::{Map, Value, json};
use std::collections::HashMap;

const MAX: usize = 500;
const MAX_CSS: usize = 20_000;

/// Zooms cambiados que aún no se han guardado: con la rueda llegan muchos seguidos.
pub type Zooms = HashMap<String, f64>;

/// Solo lo que vale y dice algo; una web sin nada propio no se guarda.
pub fn limpiar(v: &Value) -> Map<String, Value> {
    let mut l = Map::new();
    for (s, w) in v.as_object().into_iter().flatten().take(MAX) {
        if bloqueo::sitio(&format!("https://{s}")).as_deref() != Some(s) {
            continue;
        }
        let mut m = Map::new();
        if let Some(z) = w["zoom"].as_f64().map(|z| (z.clamp(0.25, 5.0) * 100.0).round() / 100.0).filter(|z| *z != 1.0) {
            m.insert("zoom".into(), json!(z));
        }
        if let Some(o) = w["oscuro"].as_bool() {
            m.insert("oscuro".into(), json!(o));
        }
        if let Some(c) = w["css"].as_str().filter(|c| !c.trim().is_empty() && c.len() <= MAX_CSS) {
            m.insert("css".into(), json!(c));
        }
        for k in ["despierta", "mudo", "calidad", "emergentes"] {
            if w[k] == true {
                m.insert(k.into(), json!(true));
            }
        }
        if !m.is_empty() {
            l.insert(s.clone(), m.into());
        }
    }
    l
}

/// Para la barra: el estilo puede ser largo, y basta con saber si lo hay.
pub fn vista(l: &Map<String, Value>) -> Value {
    let mut l = l.clone();
    for w in l.values_mut().filter(|w| w["css"].is_string()) {
        w["css"] = json!(true);
    }
    l.into()
}

impl App {
    pub fn web(&self, url: &str) -> &Value {
        static NADA: Value = Value::Null;
        bloqueo::sitio(url).and_then(|s| self.cfg.webs.get(&s)).unwrap_or(&NADA)
    }

    /// El sitio de una pestaña, si se puede recordar algo de él.
    fn sitio_web(&self, i: usize, url: &str) -> Option<String> {
        let p = &self.pestanas[i];
        bloqueo::sitio(url).filter(|_| !self.privada && !self.es_musica(p.id) && !self.es_temporal(p.espacio))
    }

    pub fn json_web(&self) -> Value {
        let Some((s, url)) = self.pos(self.activa).and_then(|i| Some((self.sitio_web(i, &self.pestanas[i].url)?, &self.pestanas[i].url))) else { return Value::Null };
        let mut w = self.web(url).clone();
        if w.is_null() {
            w = json!({});
        }
        w["sitio"] = json!(s);
        w
    }

    /// Un cambio nulo quita lo que hubiera.
    pub fn ajustar_web(&mut self, sitio: &str, cambios: &Value) {
        let mut webs = self.cfg.webs.clone();
        if cambios.is_null() {
            webs.remove(sitio);
            self.zooms.remove(sitio);
        }
        for (k, v) in cambios.as_object().into_iter().flatten() {
            webs.entry(sitio).or_insert_with(|| json!({}))[k] = v.clone();
        }
        self.ajustar(&json!({"webs": webs}), None);
    }

    pub fn orden_web(&mut self, m: &Value) {
        if let Some(s) = m["sitio"].as_str() {
            self.guardar_zooms();
            self.ajustar_web(s, &m["cambios"]);
        }
    }

    /// En cada página nueva y al cambiar los ajustes.
    pub fn aplicar_web(&mut self, i: usize, url: &str) {
        self.oscurecer(i, url);
        let Some(s) = self.sitio_web(i, url) else { return };
        let w = self.web(url).clone();
        let zoom = self.zooms.get(&s).copied().or(w["zoom"].as_f64()).unwrap_or(1.0);
        let p = &mut self.pestanas[i];
        // Al salir de una web silenciada, la pestaña vuelve a sonar.
        let callar = if p.sitio_web.as_ref() == Some(&s) && p.mudo_web == (w["mudo"] == true) { None } else if w["mudo"] == true { Some(true) } else { p.mudo_web.then_some(false) };
        p.sitio_web = Some(s);
        p.mudo_web = w["mudo"] == true;
        if let Some(si) = callar {
            p.sonido.mudo = si;
        }
        let Some(v) = &p.vista else { return };
        if let Some(si) = callar {
            motor::silenciar(v, si);
        }
        if (motor::zoom(v) - zoom).abs() > 0.001 {
            let _ = v.zoom(zoom);
        }
        p.zoom = zoom;
        motor::mantener(v, p.despierta || w["despierta"] == true);
        let css = w["css"].as_str().unwrap_or("");
        if !css.is_empty() || p.con_estilo {
            let _ = v.evaluate_script(&include_str!("../ui/estilo-web.js").replace("\"ESTILO\"", &json!(css).to_string()));
            p.con_estilo = !css.is_empty();
        }
        let calidad = w["calidad"] == true && bloqueo::permitido(p.sitio_web.as_deref().unwrap_or(""), &["youtube.com".to_string()]);
        if calidad || p.con_calidad {
            let _ = v.evaluate_script(&include_str!("../ui/calidad.js").replace("\"MAXIMA\"", if calidad { "true" } else { "false" }));
            p.con_calidad = calidad;
        }
    }

    /// El zoom ha cambiado. Si no lo ha puesto Majin es del usuario, y se recuerda para esa web.
    pub fn cambia_zoom(&mut self, id: u32) {
        let Some(i) = self.pos(id) else { return };
        let Some(v) = &self.pestanas[i].vista else { return };
        let (z, url) = (motor::zoom(v), v.url().unwrap_or_default());
        if (z - self.pestanas[i].zoom).abs() < 0.001 || self.es_musica(id) {
            return;
        }
        // Puesto por Majin, el motor lo mantiene en la página siguiente.
        let _ = v.zoom(z);
        self.pestanas[i].zoom = z;
        if let Some(s) = self.sitio_web(i, &url) {
            self.zooms.insert(s, z);
        }
    }

    pub fn guardar_zooms(&mut self) {
        if self.zooms.is_empty() {
            return;
        }
        let mut webs = self.cfg.webs.clone();
        for (s, z) in std::mem::take(&mut self.zooms) {
            webs.entry(s).or_insert_with(|| json!({}))["zoom"] = json!(z);
        }
        self.ajustar(&json!({"webs": webs}), None);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_queda_lo_que_dice_algo() {
        let l = limpiar(&json!({
            "a.es": {"zoom": 1.25, "css": "  ", "mudo": false, "raro": 1}, "b.es": {"zoom": 1.0}, "c.es": {"zoom": 90, "oscuro": false, "calidad": true},
            "https://d.es": {"mudo": true}, "www.e.es": {"mudo": true}, "": {"mudo": true}, "f.es": 3,
        }));
        assert_eq!(Value::from(l), json!({"a.es": {"zoom": 1.25}, "c.es": {"zoom": 5.0, "oscuro": false, "calidad": true}}));
    }
}
