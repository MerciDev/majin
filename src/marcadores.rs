//! Marcadores: páginas guardadas, en carpetas por nombre. Un archivo para todas las ventanas.
use crate::{App, bloqueo::sitio, config, sesion};
use serde_json::{Value, json};
use std::{path::Path, time::SystemTime};

const MAX: usize = 5000;

#[derive(Clone)]
pub struct Marcador {
    pub id: String,
    pub url: String,
    pub titulo: String,
    pub carpeta: String,
}

impl Marcador {
    pub fn leer(id: &str, m: &Value) -> Option<Self> {
        let url = m["url"].as_str().filter(|u| u.starts_with("http") || u.starts_with("file:"))?;
        Some(Marcador { id: id.into(), url: url.into(), titulo: texto(m, "titulo", 300), carpeta: texto(m, "carpeta", 80) })
    }
}

#[derive(Default)]
pub struct Marcadores {
    pub lista: Vec<Marcador>,
    visto: Option<SystemTime>,
}

fn ruta(datos: &Path) -> std::path::PathBuf {
    datos.join("marcadores.json")
}

/// La misma página sin el fragmento: `#arriba` no es otro marcador.
fn clave(url: &str) -> &str {
    url.split('#').next().unwrap_or(url)
}

fn texto(v: &Value, k: &str, tope: usize) -> String {
    v[k].as_str().unwrap_or("").trim().chars().take(tope).collect()
}

impl Marcadores {
    pub fn leer(datos: &Path) -> Self {
        let v = config::leer_json(&ruta(datos));
        let uno = |m: &Value| Marcador::leer(m["id"].as_str().filter(|i| !i.is_empty())?, m);
        Marcadores { lista: v["lista"].as_array().into_iter().flatten().filter_map(uno).take(MAX).collect(), visto: config::fecha(&ruta(datos)) }
    }

    pub fn escribir(&mut self, datos: &Path) {
        let lista: Vec<Value> = self.lista.iter().map(|m| json!({"id": m.id, "url": m.url, "titulo": m.titulo, "carpeta": m.carpeta})).collect();
        config::escribir(&ruta(datos), &json!({"lista": lista}));
        self.visto = config::fecha(&ruta(datos));
    }

    /// Añade al final las que no están; devuelve cuántas.
    pub fn sumar(&mut self, datos: &Path, l: Vec<crate::importar::Guardada>) -> usize {
        let mut hay: std::collections::HashSet<String> = self.lista.iter().map(|m| clave(&m.url).to_string()).collect();
        let antes = self.lista.len();
        for g in l {
            if self.lista.len() >= MAX {
                break;
            }
            let v = json!({"url": g.url, "titulo": g.titulo, "carpeta": g.carpeta});
            if let Some(mut m) = Marcador::leer(&format!("{:016x}", sesion::azar()), &v).filter(|m| hay.insert(clave(&m.url).to_string())) {
                if m.titulo.is_empty() {
                    m.titulo = sitio(&m.url).unwrap_or_else(|| m.url.clone());
                }
                self.lista.push(m);
            }
        }
        let nuevas = self.lista.len() - antes;
        if nuevas > 0 {
            self.escribir(datos);
        }
        nuevas
    }

    pub fn tiene(&self, url: &str) -> bool {
        !url.is_empty() && self.lista.iter().any(|m| clave(&m.url) == clave(url))
    }

    pub fn json(&self) -> Vec<Value> {
        self.lista.iter().map(|m| json!({"id": m.id, "url": m.url, "titulo": m.titulo, "carpeta": m.carpeta, "sitio": sitio(&m.url)})).collect()
    }
}

impl App {
    /// Si otra ventana los ha cambiado, valen los suyos.
    pub fn marcadores_al_dia(&mut self) {
        if config::fecha(&ruta(&self.datos)) != self.marcadores.visto {
            self.marcadores = Marcadores::leer(&self.datos);
        }
    }

    pub fn ver_marcadores(&mut self) {
        self.marcadores_al_dia();
        let iconos: serde_json::Map<String, Value> =
            self.marcadores.lista.iter().filter_map(|m| sitio(&m.url)).filter_map(|s| Some((s.clone(), self.icono_sitio(&s)?))).collect();
        if let Some(b) = &self.barra {
            let _ = b.evaluate_script(&format!("window.marcadoresLlegan && marcadoresLlegan({})", json!({"lista": self.marcadores.json(), "iconos": iconos})));
        }
    }

    /// Guarda la página de la pestaña activa, o la quita si ya estaba.
    pub fn alternar_marcador(&mut self) {
        self.marcadores_al_dia();
        let Some((url, titulo)) = self.pos(self.activa).map(|i| (self.pestanas[i].url.clone(), self.pestanas[i].titulo.clone())) else { return };
        if !(url.starts_with("http") || url.starts_with("file:")) {
            return;
        }
        let m = &mut self.marcadores;
        if m.tiene(&url) {
            m.lista.retain(|x| clave(&x.url) != clave(&url));
        } else if m.lista.len() < MAX {
            let titulo = if titulo.is_empty() { sitio(&url).unwrap_or_else(|| url.clone()) } else { titulo };
            m.lista.insert(0, Marcador { id: format!("{:016x}", sesion::azar()), url, titulo, carpeta: String::new() });
        }
        m.escribir(&self.datos);
        self.pintar();
        self.ver_marcadores();
    }

    pub fn orden_marcadores(&mut self, m: &Value) {
        self.marcadores_al_dia();
        let id = m["id"].as_str().unwrap_or("");
        let l = &mut self.marcadores.lista;
        match m["que"].as_str().unwrap_or("") {
            "ver" => return self.ver_marcadores(),
            "alternar" => return self.alternar_marcador(),
            "quitar" => l.retain(|x| x.id != id),
            "editar" => {
                let url = texto(m, "url", 4000);
                let Some(x) = l.iter_mut().find(|x| x.id == id) else { return };
                if url.starts_with("http") || url.starts_with("file:") {
                    x.url = url;
                }
                x.titulo = texto(m, "titulo", 300);
                x.carpeta = texto(m, "carpeta", 80);
            }
            // Delante de `antes`, o al final de su carpeta si no se dice; con `carpeta`, pasa a esa.
            "mover" => {
                let Some(i) = l.iter().position(|x| x.id == id) else { return };
                let mut x = l.remove(i);
                if m["carpeta"].is_string() {
                    x.carpeta = texto(m, "carpeta", 80);
                }
                let destino = m["antes"].as_str().and_then(|a| l.iter().position(|y| y.id == a)).unwrap_or(l.len());
                l.insert(destino, x);
            }
            "carpeta" => {
                let (de, a) = (texto(m, "de", 80), texto(m, "a", 80));
                l.iter_mut().filter(|x| x.carpeta == de).for_each(|x| x.carpeta = a.clone());
            }
            _ => return,
        }
        self.marcadores.escribir(&self.datos);
        self.pintar();
        self.ver_marcadores();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn misma_pagina_sin_fragmento() {
        let m = Marcadores { lista: vec![Marcador { id: "a".into(), url: "https://x.com/p#uno".into(), titulo: String::new(), carpeta: String::new() }], visto: None };
        assert!(m.tiene("https://x.com/p"));
        assert!(m.tiene("https://x.com/p#dos"));
        assert!(!m.tiene("https://x.com/q"));
        assert!(!m.tiene(""));
    }
}
