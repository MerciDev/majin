//! Por qué páginas ha ido pasando cada pestaña, para verlo y volver a cualquiera.
use crate::{App, motor};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

/// Páginas que se recuerdan de antes de dormir.
const TOPE: usize = 30;
/// Si una página se va sola antes de esto, solo estaba de paso.
const DE_PASO: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct Ruta {
    /// Dirección y título de lo recorrido antes de dormirse: el motor ya no lo tiene.
    previa: Vec<(String, String)>,
    /// Lo que guarda el motor: identificador, dirección y título.
    motor: Vec<(i64, String, String)>,
    actual: usize,
    /// Lo que quedaba por delante al dormirse o al volver a algo anterior.
    siguientes: Vec<(String, String)>,
    /// Páginas del motor que solo redirigen: volver a ellas devolvería a donde se estaba.
    de_paso: Vec<i64>,
    /// La actual se está yendo sola.
    se_va: Option<i64>,
    llegada: Option<Instant>,
    /// En la actual se ha pulsado algo, o es Majin quien la cambia por otra.
    tocada: bool,
}

impl Ruta {
    /// Todo lo recorrido hasta la página actual, sin ella.
    fn anteriores(&self) -> Vec<(String, String)> {
        let mut l = self.previa.clone();
        l.extend(self.motor.iter().take(self.actual).filter(|e| !self.de_paso.contains(&e.0)).map(|(_, u, t)| (u.clone(), t.clone())));
        l.drain(..l.len().saturating_sub(TOPE));
        l
    }

    /// La página se va a crear de nuevo y el motor empieza de cero.
    pub fn rehacer(&mut self) {
        let siguientes = self.motor.iter().skip(self.actual + 1).map(|(_, u, t)| (u.clone(), t.clone())).chain(self.siguientes.iter().cloned()).collect();
        *self = Self { previa: self.anteriores(), siguientes, ..Self::default() };
    }

    /// Va a otra página por su cuenta: ya no hay nada por delante.
    pub fn cortar(&mut self) {
        self.motor.truncate(self.actual + 1);
        self.siguientes.clear();
        self.tocada = true;
    }

    pub fn tocar(&mut self) {
        self.tocada = true;
    }

    /// Todos los pasos, con lo de antes y lo de después.
    fn pasos(&self) -> Vec<(String, String)> {
        let motor = self.motor.iter().map(|(_, u, t)| (u.clone(), t.clone()));
        self.previa.iter().cloned().chain(motor).chain(self.siguientes.iter().cloned()).collect()
    }

    /// Se coloca en un paso que el motor no tiene y da su dirección.
    fn saltar(&mut self, n: usize) -> Option<String> {
        let mut previa = self.pasos();
        let siguientes = previa.split_off((n + 1).min(previa.len()));
        let (url, _) = previa.pop()?;
        *self = Self { previa, siguientes, ..Self::default() };
        Some(url)
    }

    pub fn leer(v: &Value) -> Self {
        let texto = |v: &Value| v.as_str().unwrap_or("").to_string();
        let previa = v.as_array().into_iter().flatten().map(|p| (texto(&p[0]), texto(&p[1]))).collect();
        Self { previa, ..Self::default() }
    }

    pub fn guardar(&self) -> Value {
        json!(self.anteriores())
    }

    /// La pestaña empieza a ir a otra página: si nadie ha pulsado nada, se va sola.
    pub fn sale(&mut self) {
        let sola = !self.tocada && self.llegada.is_some_and(|t| t.elapsed() < DE_PASO);
        self.se_va = self.motor.get(self.actual).filter(|_| sola).map(|e| e.0);
    }

    /// Devuelve a qué paso seguir si se ha vuelto a una página que solo redirige.
    fn actualizar(&mut self, v: &Value) -> Option<usize> {
        let antes = self.motor.get(self.actual).map(|e| e.0);
        let habia: Vec<i64> = self.motor.iter().map(|e| e.0).collect();
        let clave = |n: usize| v["entries"][n]["id"].as_i64();
        let actual = v["currentIndex"].as_u64().and_then(|n| clave(n as usize));
        let texto = |v: &Value| v.as_str().unwrap_or("").to_string();
        self.motor = v["entries"].as_array().into_iter().flatten()
            .filter(|e| e["url"] != "about:blank")
            .filter_map(|e| Some((e["id"].as_i64()?, texto(&e["url"]), texto(&e["title"]))))
            .collect();
        self.actual = self.motor.iter().position(|e| Some(e.0) == actual).unwrap_or(0);
        if self.motor.len() > 1 {
            self.siguientes.clear();
        }
        let esta = self.motor.get(self.actual)?.0;
        if antes == Some(esta) {
            return None;
        }
        (self.llegada, self.tocada) = (Some(Instant::now()), false);
        let desde = self.motor.iter().position(|e| Some(e.0) == antes);
        if let Some(x) = self.se_va.take().filter(|x| Some(*x) == antes && desde.is_some_and(|d| d + 1 == self.actual) && !habia.contains(&esta)) {
            self.de_paso.push(x);
        }
        if !self.de_paso.contains(&esta) {
            return None;
        }
        let firme = |n: &usize| !self.de_paso.contains(&self.motor[*n].0);
        if desde.is_some_and(|d| d < self.actual) {
            (self.actual + 1..self.motor.len()).find(firme).map(|n| self.previa.len() + n)
        } else {
            (0..self.actual).rev().find(firme).map(|n| self.previa.len() + n).or(self.previa.len().checked_sub(1))
        }
    }

    pub fn json(&self) -> Value {
        json!({"pasos": self.pasos(), "actual": self.previa.len() + self.actual})
    }

    pub fn olvidar(&mut self, url: Option<&str>) {
        for l in [&mut self.previa, &mut self.siguientes] {
            l.retain(|p| url.is_some_and(|u| u != p.0));
        }
    }
}

impl App {
    pub fn cambia_ruta(&mut self, id: u32, v: &Value) {
        if let Some(i) = self.pos(id).filter(|i| self.pestanas[*i].vista.is_some()) {
            let seguir = self.pestanas[i].ruta.actualizar(v);
            self.guardar = true;
            if let Some(n) = seguir.filter(|_| id == self.activa) {
                self.ir_a_paso(n);
            }
        }
    }

    /// Vuelve a un paso de la pestaña activa.
    pub fn ir_a_paso(&mut self, n: usize) {
        let Some(i) = self.pos(self.activa) else { return };
        let r = &self.pestanas[i].ruta;
        if let (Some(e), Some(v)) = (n.checked_sub(r.previa.len()).and_then(|n| r.motor.get(n)), self.vista_activa()) {
            motor::ir_a_entrada(v, e.0);
            let _ = v.focus();
        } else {
            self.saltar_a(i, n);
        }
    }

    /// Crea la página de nuevo: cargada encima, el motor pondría la actual por detrás y se volvería siempre a ella.
    fn saltar_a(&mut self, i: usize, n: usize) {
        let Some(url) = self.pestanas[i].ruta.saltar(n) else { return };
        let p = &mut self.pestanas[i];
        (p.url, p.empezar, p.vista) = (url, true, None);
        self.activar(self.activa);
        self.guardar = true;
    }

    /// Atrás o adelante. Lo que el motor olvidó al dormirse la pestaña sale de lo que apuntó Majin.
    pub fn dar_paso(&mut self, adelante: bool) {
        // Atrás desde una ventana que tapa la página es volver a la página.
        if self.quitar_emergentes() {
            return;
        }
        let Some(i) = self.pos(self.activa) else { return };
        if self.pestanas[i].vista.as_ref().is_some_and(|v| motor::volver(v, adelante)) {
            return;
        }
        let r = &self.pestanas[i].ruta;
        let n = if adelante { (!r.siguientes.is_empty()).then(|| r.previa.len() + r.motor.len()) } else { r.previa.len().checked_sub(1) };
        match (n, self.pestanas[i].madre.filter(|m| !adelante && self.pos(*m).is_some())) {
            (Some(n), _) => self.saltar_a(i, n),
            (None, Some(madre)) => self.activar(madre),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn motor(r: &mut Ruta, l: &[&str], actual: usize) -> Option<usize> {
        let e: Vec<_> = l.iter().enumerate().map(|(n, u)| json!({"id": n, "url": u, "title": u})).collect();
        r.actualizar(&json!({"entries": e, "currentIndex": actual}))
    }

    #[test]
    fn dormir_no_pierde_el_recorrido() {
        let mut r = Ruta::default();
        motor(&mut r, &["a", "b", "c"], 1);
        r.rehacer();
        motor(&mut r, &["b"], 0);
        assert_eq!(r.json(), json!({"pasos": [["a", "a"], ["b", "b"], ["c", "c"]], "actual": 1}));
        // Atrás, y la página que se deja queda delante, no detrás.
        assert_eq!(r.saltar(0).as_deref(), Some("a"));
        r.rehacer();
        motor(&mut r, &["a"], 0);
        assert_eq!(r.json(), json!({"pasos": [["a", "a"], ["b", "b"], ["c", "c"]], "actual": 0}));
        // Al ir a otra, lo de delante se pierde.
        motor(&mut r, &["a", "d"], 1);
        assert_eq!(r.json(), json!({"pasos": [["a", "a"], ["d", "d"]], "actual": 1}));
        assert_eq!(Ruta::default().saltar(0), None);
    }

    #[test]
    fn se_salta_las_que_redirigen() {
        let mut r = Ruta::default();
        motor(&mut r, &["a"], 0);
        motor(&mut r, &["a", "redirige"], 1);
        r.sale();
        assert_eq!(motor(&mut r, &["a", "redirige", "pdf"], 2), None);
        assert_eq!(motor(&mut r, &["a", "redirige", "pdf"], 1), Some(0));
        assert_eq!(motor(&mut r, &["a", "redirige", "pdf"], 0), None);
        assert_eq!(motor(&mut r, &["a", "redirige", "pdf"], 1), Some(2));
        // Volver atrás enseguida no convierte a la que se deja en una de paso.
        motor(&mut r, &["a", "redirige", "pdf"], 2);
        r.sale();
        motor(&mut r, &["a", "redirige", "pdf"], 0);
        assert_eq!(motor(&mut r, &["a", "redirige", "pdf"], 2), None);
        // Con un clic, o avanzando a una que ya estaba, tampoco.
        motor(&mut r, &["a", "redirige", "pdf"], 0);
        r.sale();
        motor(&mut r, &["a", "redirige", "pdf", "x"], 3);
        r.tocar();
        r.sale();
        motor(&mut r, &["a", "redirige", "pdf", "x", "y"], 4);
        assert_eq!(r.de_paso, [1]);
        motor(&mut r, &["a", "redirige", "pdf"], 2);
        r.rehacer();
        assert_eq!(r.previa, [("a".to_string(), "a".to_string())]);
    }
}
