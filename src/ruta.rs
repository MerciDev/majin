//! Por qué páginas ha ido pasando cada pestaña, para verlo y volver a cualquiera.
use crate::{App, motor};
use serde_json::{Value, json};

/// Páginas que se recuerdan de antes de dormir.
const TOPE: usize = 30;

#[derive(Default)]
pub struct Ruta {
    /// Dirección y título de lo recorrido antes de dormirse: el motor ya no lo tiene.
    previa: Vec<(String, String)>,
    /// Lo que guarda el motor: identificador, dirección y título.
    motor: Vec<(i64, String, String)>,
    actual: usize,
}

impl Ruta {
    /// Todo lo recorrido hasta la página actual, sin ella.
    fn anteriores(&self) -> Vec<(String, String)> {
        let mut l = self.previa.clone();
        l.extend(self.motor.iter().take(self.actual).map(|(_, u, t)| (u.clone(), t.clone())));
        l.drain(..l.len().saturating_sub(TOPE));
        l
    }

    /// La página se va a crear de nuevo y el motor empieza de cero.
    pub fn rehacer(&mut self) {
        *self = Self { previa: self.anteriores(), ..Self::default() };
    }

    pub fn leer(v: &Value) -> Self {
        let texto = |v: &Value| v.as_str().unwrap_or("").to_string();
        let previa = v.as_array().into_iter().flatten().map(|p| (texto(&p[0]), texto(&p[1]))).collect();
        Self { previa, ..Self::default() }
    }

    pub fn guardar(&self) -> Value {
        json!(self.anteriores())
    }

    fn actualizar(&mut self, v: &Value) {
        let clave = |n: usize| v["entries"][n]["id"].as_i64();
        let actual = v["currentIndex"].as_u64().and_then(|n| clave(n as usize));
        let texto = |v: &Value| v.as_str().unwrap_or("").to_string();
        self.motor = v["entries"].as_array().into_iter().flatten()
            .filter(|e| e["url"] != "about:blank")
            .filter_map(|e| Some((e["id"].as_i64()?, texto(&e["url"]), texto(&e["title"]))))
            .collect();
        self.actual = self.motor.iter().position(|e| Some(e.0) == actual).unwrap_or(0);
    }

    pub fn json(&self) -> Value {
        let pasos: Vec<_> = self.previa.iter().map(|(u, t)| (u, t)).chain(self.motor.iter().map(|(_, u, t)| (u, t))).collect();
        json!({"pasos": pasos, "actual": self.previa.len() + self.actual})
    }

    pub fn olvidar(&mut self, url: Option<&str>) {
        self.previa.retain(|p| url.is_some_and(|u| u != p.0));
    }
}

impl App {
    pub fn cambia_ruta(&mut self, id: u32, v: &Value) {
        if let Some(i) = self.pos(id).filter(|i| self.pestanas[*i].vista.is_some()) {
            self.pestanas[i].ruta.actualizar(v);
            self.guardar = true;
        }
    }

    /// Vuelve a un paso de la pestaña activa.
    pub fn ir_a_paso(&mut self, n: usize) {
        let Some(i) = self.pos(self.activa) else { return };
        let r = &self.pestanas[i].ruta;
        if let Some((url, _)) = r.previa.get(n) {
            let url = url.clone();
            self.ir(&url);
        } else if let (Some(e), Some(v)) = (r.motor.get(n - r.previa.len()), self.vista_activa()) {
            motor::ir_a_entrada(v, e.0);
            let _ = v.focus();
        }
    }
}
