//! Pestañas archivadas: las que llevan mucho sin abrirse salen de la lista y se pueden recuperar.
use crate::{App, bloqueo, config, historial, interna, sesion};
use serde_json::{Map, Value, json};
use std::{
    path::PathBuf,
    time::{Duration, Instant, SystemTime},
};

const DIA: u64 = 86_400;
const CADA: Duration = Duration::from_secs(600);
/// Las más antiguas se olvidan.
const MAX: usize = 2000;

#[derive(Default)]
pub struct Archivo {
    lista: Vec<Value>,
    visto: Option<SystemTime>,
    mirado: Option<Instant>,
}

/// De hora en hora, para no reescribir la sesión a cada rato.
pub fn hora() -> u64 {
    historial::ahora() / 3600 * 3600
}

/// Con el reloj adelantado y vuelto a su sitio, una fecha futura cuenta como ahora.
fn caduca(usada: u64, ahora: u64, dias: u64) -> bool {
    dias > 0 && ahora.saturating_sub(usada) >= dias * DIA
}

impl App {
    fn ruta_archivo(&self) -> PathBuf {
        self.datos.join("archivadas.json")
    }

    /// Otra ventana puede haberlo cambiado.
    fn archivo_al_dia(&mut self) {
        let fecha = config::fecha(&self.ruta_archivo());
        if fecha != self.archivo.visto {
            self.archivo.visto = fecha;
            if let Value::Array(l) = &config::leer_json(&self.ruta_archivo())["lista"] {
                self.archivo.lista = l.iter().filter(|x| x["url"].is_string() && x["id"].is_u64()).cloned().collect();
            }
        }
    }

    fn escribir_archivo(&mut self) -> bool {
        let sobran = self.archivo.lista.len().saturating_sub(MAX);
        self.archivo.lista.drain(..sobran);
        let bien = config::escribir(&self.ruta_archivo(), &json!({"lista": self.archivo.lista}));
        self.archivo.visto = config::fecha(&self.ruta_archivo());
        bien
    }

    /// En cada pulso. Solo la ventana que continúa la sesión, para que no lo hagan dos a la vez.
    pub fn archivar_viejas(&mut self) {
        if !self.sesion || self.espera.is_some() || self.archivo.mirado.is_some_and(|t| t.elapsed() < CADA) {
            return;
        }
        self.archivo.mirado = Some(Instant::now());
        let ahora = historial::ahora();
        let viejas: Vec<u32> = self.pestanas.iter()
            .filter(|p| caduca(p.usada, ahora, self.cfg.archivar_dias) && !p.despierta && self.web(&p.url)["despierta"] != true && !p.protegida && p.sonido.desde.is_none() && !p.reproduce())
            .filter(|p| !self.a_la_vista(p.id) && self.se_archiva(p.id)).map(|p| p.id).collect();
        let n = self.archivar(&viejas);
        if n > 0 {
            let titulo = if n == 1 { "1 pestaña archivada".into() } else { format!("{n} pestañas archivadas") };
            self.ensenar_aviso(json!({"n": 0, "id": self.activa, "titulo": titulo, "texto": "", "corto": true}));
        }
    }

    fn se_archiva(&self, id: u32) -> bool {
        self.pos(id).map(|i| &self.pestanas[i]).is_some_and(|p| !p.fija && self.se_guarda(p) && interna(&p.url).is_none() && !self.bajando(id))
    }

    /// Primero se apuntan y después se cierran: si no se puede escribir, se quedan donde están.
    fn archivar(&mut self, ids: &[u32]) -> usize {
        if ids.is_empty() {
            return 0;
        }
        self.archivo_al_dia();
        let antes = self.archivo.lista.clone();
        for p in self.pestanas.iter().filter(|p| ids.contains(&p.id)) {
            let espacio = self.espacios.iter().find(|e| e.id == p.espacio).map(|e| &e.nombre);
            self.archivo.lista.push(json!({"id": sesion::azar() >> 12, "url": p.url, "titulo": p.titulo, "espacio": p.espacio, "nombre": espacio, "usada": p.usada}));
        }
        if !self.escribir_archivo() {
            self.archivo.lista = antes;
            return 0;
        }
        // No son cerradas por el usuario: «Reabrir» sigue con las suyas.
        let cerradas = self.cerradas.clone();
        for id in ids {
            self.cerrar(*id);
        }
        self.cerradas = cerradas;
        self.ver_archivo();
        ids.len()
    }

    fn ver_archivo(&mut self) {
        self.archivo_al_dia();
        let iconos: Map<String, Value> = self.archivo.lista.iter().filter_map(|x| bloqueo::sitio(x["url"].as_str()?)).filter_map(|s| Some((s.clone(), self.icono_sitio(&s)?))).collect();
        let filas: Vec<Value> = self.archivo.lista.iter().rev().map(|x| {
            let mut x = x.clone();
            x["sitio"] = json!(x["url"].as_str().and_then(bloqueo::sitio));
            x
        }).collect();
        if let Some(b) = &self.barra {
            let _ = b.evaluate_script(&format!("window.archivoLlega && archivoLlega({})", json!({"filas": filas, "iconos": iconos})));
        }
    }

    pub fn orden_archivo(&mut self, m: &Value, id: u32) {
        match m["que"].as_str().unwrap_or("") {
            "archivar" => {
                if self.se_archiva(id) {
                    self.archivar(&[id]);
                }
            }
            "sacar" => {
                self.archivo_al_dia();
                let Some(i) = self.archivo.lista.iter().position(|x| x["id"] == m["cual"]) else { return };
                let x = self.archivo.lista.remove(i);
                self.escribir_archivo();
                let texto = |k: &str| x[k].as_str().unwrap_or("").to_string();
                let nueva = self.anadir(texto("url"), texto("titulo"), false);
                let espacio = x["espacio"].as_u64().map(|e| e as u32).filter(|e| self.hay_espacio(*e) && !self.es_temporal(*e));
                if let (Some(e), Some(i)) = (espacio, self.pos(nueva)) {
                    self.pestanas[i].espacio = e;
                }
                self.ordenar();
                self.activar(nueva);
                self.guardar = true;
            }
            "quitar" => {
                self.archivo_al_dia();
                self.archivo.lista.retain(|x| x["id"] != m["cual"]);
                self.escribir_archivo();
                self.ver_archivo();
            }
            "vaciar" => {
                self.archivo_al_dia();
                self.archivo.lista.clear();
                self.escribir_archivo();
                self.ver_archivo();
            }
            _ => self.ver_archivo(),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn caduca_a_los_dias() {
        let ahora = 1000 * DIA;
        assert!(caduca(ahora - 30 * DIA, ahora, 30) && !caduca(ahora - 30 * DIA + 1, ahora, 30));
        assert!(!caduca(0, ahora, 0) && !caduca(ahora + 90 * DIA, ahora, 30));
        assert_eq!(hora() % 3600, 0);
    }
}
