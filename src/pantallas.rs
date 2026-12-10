//! Disposición propia de cada pantalla: se aplica al llevar la ventana a ella.
use crate::{App, sistema};
use serde_json::{Value, json};

/// Nombre que da el sistema a la salida, identificador del monitor y nombre comercial.
pub struct Monitor {
    pub salida: String,
    pub id: String,
    pub nombre: String,
}

impl App {
    /// Salida en la que está la ventana.
    fn salida(&self) -> Option<String> {
        self.ventana.current_monitor().and_then(|m| m.name())
    }

    /// Al mover la ventana: si cambia de pantalla, toma su disposición.
    pub fn mirar_pantalla(&mut self) -> bool {
        let salida = self.salida();
        let cambia = salida.is_some() && salida != self.salida;
        if cambia {
            self.leer_pantallas();
        }
        cambia
    }

    pub fn leer_pantallas(&mut self) {
        let Some(salida) = self.salida() else { return };
        let conocidos = sistema::monitores();
        let id = |s: &str| conocidos.iter().find(|m| m.salida == s).map_or(s.to_string(), |m| m.id.clone());
        let lista: Vec<Value> = self.ventana.available_monitors().enumerate().filter_map(|(i, m)| {
            let (s, p, t) = (m.name()?, m.position(), m.size());
            let nombre = conocidos.iter().find(|m| m.salida == s).map(|m| m.nombre.clone()).filter(|n| !n.is_empty());
            Some(json!({"id": id(&s), "nombre": nombre.unwrap_or_else(|| format!("Pantalla {}", i + 1)), "x": p.x, "y": p.y, "ancho": t.width, "alto": t.height}))
        }).collect();
        self.pantallas = json!(lista);
        let aqui = id(&salida);
        self.salida = Some(salida);
        if aqui != self.cfg.pantalla {
            let antes = self.cfg.disposicion();
            self.cfg.situar(&aqui);
            if antes != self.cfg.disposicion() {
                self.asomada = false;
                self.colocar();
            }
        }
    }
}
