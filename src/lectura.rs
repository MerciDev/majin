//! Modo lectura: el artículo limpio encima de la página, con la letra y el fondo que se elijan.
use crate::{App, Ev};
use serde_json::{Value, json};

const GUION: &str = include_str!("../ui/lectura.js");

/// Deja solo lo que el modo lectura entiende.
pub fn limpiar(v: &Value) -> Value {
    let uno = |k: &str, l: &[&'static str]| v[k].as_str().and_then(|t| l.iter().find(|x| **x == t).copied()).unwrap_or(l[0]);
    json!({
        "tam": v["tam"].as_u64().unwrap_or(20).clamp(14, 34),
        "letra": uno("letra", &["serif", "sans"]),
        "fondo": uno("fondo", &["oscuro", "negro", "crema", "claro"]),
        "ancho": v["ancho"].as_u64().unwrap_or(65).clamp(50, 80),
    })
}

/// Lo elegido en la propia página: «20,serif,oscuro,65».
fn leer(t: &str) -> Option<Value> {
    let p: [&str; 4] = t.split(',').collect::<Vec<_>>().try_into().ok()?;
    Some(limpiar(&json!({"tam": p[0].parse::<u64>().ok()?, "letra": p[1], "fondo": p[2], "ancho": p[3].parse::<u64>().ok()?})))
}

impl App {
    pub fn leer_pagina(&self) {
        let Some(p) = self.pos(self.activa).map(|i| &self.pestanas[i]).filter(|p| !p.pdf && (p.url.starts_with("http") || p.url.starts_with("file:"))) else { return };
        let Some(v) = &p.vista else { return };
        let _ = v.focus();
        let (id, proxy) = (p.id, self.proxy.clone());
        let _ = v.evaluate_script_with_callback(&format!("{}({})", GUION.trim_end(), self.cfg.lectura), move |r| {
            if r != "true" {
                let _ = proxy.send_event(Ev::SinArticulo(id));
            }
        });
    }

    pub fn sin_articulo(&mut self, id: u32) {
        self.ensenar_aviso(json!({"n": 0, "id": id, "titulo": "Sin artículo que leer", "texto": "", "corto": true}));
    }

    pub fn gusto_lectura(&mut self, id: u32, t: &str) {
        if let Some(l) = leer(t).filter(|l| id == self.activa && *l != self.cfg.lectura) {
            self.ajustar(&json!({"lectura": l}), Some(""));
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_acepta_lo_que_entiende() {
        assert_eq!(leer("24,sans,crema,80").unwrap(), json!({"tam": 24, "letra": "sans", "fondo": "crema", "ancho": 80}));
        assert_eq!(leer("999,x,<b>,1").unwrap(), json!({"tam": 34, "letra": "serif", "fondo": "oscuro", "ancho": 50}));
        assert!(leer("20,serif").is_none() && leer("a,b,c,d").is_none());
        assert_eq!(limpiar(&Value::Null)["tam"], 20);
    }
}
