//! Música: la web de un servicio en una pestaña aparte, que no se duerme ni sale en los espacios.
//! Se abre encima de la página y, al cerrarla, sigue sonando; la manejan los controles del lateral.
use crate::{App, motor};
use serde_json::{Value, json};
use wry::{
    Rect,
    dpi::{LogicalPosition, LogicalSize},
};

/// El panel: del ancho de un móvil (o más amplio), junto al lateral y separado de los bordes.
const ANCHO: f64 = 410.0;
const AMPLIO: f64 = 640.0;
const AIRE: f64 = 10.0;
/// Lo que se manda a la web: guion propio con los ajustes dentro.
pub fn guion(sin_anuncios: bool) -> String {
    include_str!("../ui/musica-web.js").replace("\"SIN_ANUNCIOS\"", if sin_anuncios { "true" } else { "false" })
}

pub const SERVICIOS: &[(&str, &str, &str)] = &[
    ("spotify", "Spotify", "https://open.spotify.com/"),
    ("ytmusic", "YouTube Music", "https://music.youtube.com/"),
    ("apple", "Apple Music", "https://music.apple.com/"),
    ("deezer", "Deezer", "https://www.deezer.com/"),
    ("soundcloud", "SoundCloud", "https://soundcloud.com/"),
    ("tidal", "Tidal", "https://listen.tidal.com/"),
];

fn servicio(clave: &str) -> (&'static str, &'static str) {
    let s = SERVICIOS.iter().find(|s| s.0 == clave).unwrap_or(&SERVICIOS[0]);
    (s.1, s.2)
}

impl App {
    pub fn es_musica(&self, id: u32) -> bool {
        self.musica == Some(id)
    }

    /// Abre o cierra la música; la primera vez carga su web.
    pub fn alternar_musica(&mut self) {
        let abrir = !self.musica_abierta;
        self.ensenar_musica(abrir);
    }

    pub fn ensenar_musica(&mut self, abrir: bool) {
        if abrir && self.musica.and_then(|id| self.pos(id)).is_none() {
            let (nombre, url) = servicio(&self.cfg.musica);
            let id = self.anadir(url.into(), nombre.into(), false);
            let i = self.pestanas.len() - 1;
            // Fuera de los espacios y siempre despierta.
            (self.pestanas[i].espacio, self.pestanas[i].despierta) = (0, true);
            self.musica = Some(id);
            self.cargar(i, false);
        }
        self.musica_abierta = abrir && self.musica.is_some();
        if self.completa && abrir {
            self.pantalla_completa(false, false);
        }
        self.colocar();
        self.pintar();
        let v = if self.musica_abierta { self.musica.and_then(|id| self.vista_de(id)) } else { self.vista_activa() };
        if let Some(v) = v {
            let _ = v.focus();
        }
    }

    /// Quita la música: se para y deja de verse en el lateral hasta que se vuelva a abrir.
    pub fn cerrar_musica(&mut self) {
        let Some(id) = self.musica.take() else { return };
        self.musica_abierta = false;
        self.musica_apertura = 0.0;
        if let Some(i) = self.pos(id) {
            let mut p = self.pestanas.remove(i);
            self.soltar_pagina(&mut p);
        }
        self.colocar();
        self.pintar();
    }

    /// Otro servicio en los ajustes: la misma pestaña va a su web.
    pub fn cambiar_musica(&mut self) {
        let Some(i) = self.musica.and_then(|id| self.pos(id)) else { return };
        let (nombre, url) = servicio(&self.cfg.musica);
        (self.pestanas[i].url, self.pestanas[i].titulo) = (url.into(), nombre.into());
        if let Some(v) = &self.pestanas[i].vista {
            let _ = v.load_url(url);
        }
        self.pintar();
    }

    /// Encima de la página mientras está abierta; si no, fuera de la vista y sonando.
    pub fn colocar_musica(&self) {
        let Some(v) = self.musica.and_then(|id| self.pos(id)).and_then(|i| self.pestanas[i].vista.as_ref()) else { return };
        if self.musica_apertura > 0.0 && !self.completa {
            let r = self.rect_musica();
            // Spotify y otras piden unos 800 px: en el panel amplio se alejan un poco para caber enteras.
            let ancho = r.size.to_logical::<f64>(self.ventana.scale_factor()).width;
            let z = if ancho >= 560.0 { (ancho / 820.0).clamp(0.6, 1.0) } else { 1.0 };
            if (motor::zoom(v) - z).abs() > 0.01 {
                let _ = v.zoom(z);
            }
            motor::colocar(v, r);
            motor::descansar(v, false);
        } else {
            motor::tapar(v);
        }
    }

    /// Panel lateral, en el borde de la página que da al lateral.
    pub fn rect_musica(&self) -> Rect {
        let escala = self.ventana.scale_factor();
        let z = self.zonas().1;
        let (p, s) = (z.position.to_logical::<f64>(escala), z.size.to_logical::<f64>(escala));
        let ancho = if self.cfg.musica_ancho == "amplio" { AMPLIO } else { ANCHO }.min(s.width - 2.0 * AIRE).max(0.0);
        let x = if self.cfg.derecha { p.x + s.width - ancho - AIRE } else { p.x + AIRE };
        Rect { position: LogicalPosition::new(x, p.y + AIRE).into(), size: LogicalSize::new(ancho, (s.height - 2.0 * AIRE).max(0.0)).into() }
    }

    /// Lo que suena en la música, tal cual a la barra (ya validado como JSON).
    pub fn llega_musica(&mut self, id: u32, t: &str) {
        if !self.es_musica(id) {
            return;
        }
        let Ok(v) = serde_json::from_str::<Value>(t) else { return };
        if !v.is_object() {
            return;
        }
        if let Some(b) = &self.barra {
            let _ = b.evaluate_script(&format!("window.estadoMusica && estadoMusica({v})"));
        }
    }

    pub fn orden_musica(&mut self, m: &Value) {
        let Some(v) = self.musica.and_then(|id| self.vista_de(id)) else { return };
        match m["que"].as_str().unwrap_or("") {
            q @ ("pausa" | "previoustrack" | "nexttrack") => motor::mandar_medio(v, json!(q)),
            "saltar" => {
                if let Some(x) = m["valor"].as_f64().filter(|x| (0.0..=1.0).contains(x)) {
                    motor::mandar_medio(v, json!({"saltar": x}));
                }
            }
            _ => {}
        }
    }

    pub fn json_musica(&self) -> Value {
        let (nombre, url) = servicio(&self.cfg.musica);
        json!({"abierta": self.musica_abierta, "nombre": nombre, "clave": self.cfg.musica, "url": url, "cargada": self.musica.is_some()})
    }
}
