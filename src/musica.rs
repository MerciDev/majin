//! Música: la web de un servicio en una pestaña aparte, que no se duerme ni sale en los espacios.
//! Se abre encima de la página y, al cerrarla, sigue sonando; la manejan los controles del lateral.
use crate::{App, motor};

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
        if self.musica_abierta && !self.completa {
            motor::colocar(v, self.zonas().1);
            motor::descansar(v, false);
        } else {
            motor::tapar(v);
        }
    }

    pub fn json_musica(&self) -> serde_json::Value {
        serde_json::json!({"abierta": self.musica_abierta, "nombre": servicio(&self.cfg.musica).0})
    }
}
