//! Un bloc de notas por espacio, en su propio archivo: una versión de Majin que no lo conozca no lo borra.
use crate::{App, config};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::SystemTime,
};

const TOPE: usize = 50_000;

#[derive(Default)]
pub struct Notas {
    pub lista: BTreeMap<u32, String>,
    /// Las de los espacios temporales, que no se guardan.
    temporales: BTreeMap<u32, String>,
    visto: Option<SystemTime>,
}

fn ruta(datos: &Path) -> PathBuf {
    datos.join("notas.json")
}

fn leer(v: &Value) -> BTreeMap<u32, String> {
    v.as_object().into_iter().flatten().filter_map(|(id, t)| Some((id.parse().ok()?, t.as_str().filter(|t| !t.is_empty())?.chars().take(TOPE).collect()))).collect()
}

/// Las dos, sin repetir lo que ya está.
pub fn juntar(una: &str, otra: &str) -> String {
    match (una.trim(), otra.trim()) {
        (a, b) if a.contains(b) => una.into(),
        (a, b) if b.contains(a) => otra.into(),
        (a, b) => format!("{a}\n\n{b}"),
    }
}

impl App {
    /// Otra ventana puede haberlas cambiado.
    pub fn notas_al_dia(&mut self) {
        let r = ruta(&self.datos);
        let fecha = config::fecha(&r);
        if fecha != self.notas.visto {
            self.notas.visto = fecha;
            // Si no se entiende, se sigue con lo que había.
            if let v @ Value::Object(_) = config::leer_json(&r) {
                self.notas.lista = leer(&v);
            }
        }
    }

    /// No hay archivo o no se entiende: no significa que se hayan borrado.
    pub fn sin_notas(&self) -> bool {
        config::leer_json(&ruta(&self.datos)).is_null()
    }

    pub fn escribir_notas(&mut self) {
        let v: Value = self.notas.lista.iter().map(|(id, t)| (id.to_string(), json!(t))).collect::<serde_json::Map<_, _>>().into();
        config::escribir(&ruta(&self.datos), &v);
        self.notas.visto = config::fecha(&ruta(&self.datos));
    }

    fn nota(&self, espacio: u32) -> &str {
        self.notas.temporales.get(&espacio).or_else(|| self.notas.lista.get(&espacio)).map_or("", String::as_str)
    }

    pub fn hay_nota(&self) -> bool {
        !self.nota(self.espacio).trim().is_empty()
    }

    pub fn poner_nota(&mut self, espacio: u32, texto: &str) {
        if !self.hay_espacio(espacio) || self.nota(espacio) == texto {
            return;
        }
        let texto: String = texto.chars().take(TOPE).collect();
        let temporal = self.es_temporal(espacio);
        self.notas_al_dia();
        let l = if temporal { &mut self.notas.temporales } else { &mut self.notas.lista };
        if texto.trim().is_empty() {
            l.remove(&espacio);
        } else {
            l.insert(espacio, texto);
        }
        if !temporal {
            self.escribir_notas();
        }
    }

    /// Al borrar un espacio, su nota se va con sus pestañas al vecino.
    pub fn pasar_nota(&mut self, de: u32, a: Option<u32>) {
        self.notas.temporales.remove(&de);
        self.notas_al_dia();
        if let Some(t) = self.notas.lista.remove(&de) {
            if let Some(a) = a {
                let junta = juntar(self.nota(a), &t);
                self.notas.lista.insert(a, junta);
            }
            self.escribir_notas();
        }
    }

    pub fn ver_nota(&mut self) {
        self.notas_al_dia();
        if let Some(b) = &self.barra {
            let _ = b.evaluate_script(&format!("window.notaLlega && notaLlega({}, {})", self.espacio, json!(self.nota(self.espacio))));
        }
    }

    pub fn orden_nota(&mut self, m: &Value, id: u32) {
        match m["que"].as_str().unwrap_or("") {
            "ver" => self.ver_nota(),
            "guardar" => self.poner_nota(id, m["texto"].as_str().unwrap_or("")),
            _ => {
                if let Some(b) = &self.barra {
                    let _ = b.focus();
                    let _ = b.evaluate_script("window.abrirNotas && abrirNotas()");
                }
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn junta_sin_repetir_y_lee_lo_que_vale() {
        assert_eq!(juntar("pan", "leche"), "pan\n\nleche");
        assert_eq!((juntar("pan y leche", "leche"), juntar("", "leche"), juntar("pan", "")), ("pan y leche".into(), "leche".into(), "pan".into()));
        assert_eq!(leer(&json!({"3": "a", "x": "b", "4": "", "5": 1})), BTreeMap::from([(3, "a".into())]));
    }
}
