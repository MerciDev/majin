//! Sonido de las pestañas: cuál suena, silenciarla y controlarla desde la barra.
use crate::{App, motor};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

pub const GUION: &str = include_str!("../ui/medios.js");
/// Los avisos cortos no merecen controles.
const BREVE: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct Sonido {
    pub desde: Option<Instant>,
    pub mudo: bool,
    /// En marcha, con anterior y con siguiente, según la propia web.
    estado: Option<[bool; 3]>,
    /// 0 sin vídeo, 1 con vídeo y 2 si flota en su ventanita.
    video: u8,
    volumen: u8,
    titulo: String,
}

impl Sonido {
    /// Al dormir o cambiar de página solo se recuerda el silencio.
    pub fn olvidar(&mut self) {
        (self.desde, self.estado, self.video) = (None, None, 0);
    }

    fn controlable(&self) -> bool {
        self.estado.is_some() || self.desde.is_some_and(|d| d.elapsed() > BREVE)
    }
}

impl App {
    /// El motor avisa de que una pestaña empieza o deja de sonar.
    pub fn cambia_sonido(&mut self, id: u32) {
        let Some(i) = self.pos(id) else { return };
        let p = &mut self.pestanas[i];
        let suena = p.vista.as_ref().is_some_and(motor::suena);
        if suena && p.sonido.desde.is_none() {
            p.sonido.desde = Some(Instant::now());
            self.medio = id;
        } else if !suena {
            p.sonido.desde = None;
        }
    }

    /// «1101:80:Título», con cuatro cifras, volumen y lo que suena, o nada si ya no hay qué controlar.
    pub fn estado_medio(&mut self, id: u32, t: &str) {
        if let Some(i) = self.pos(id) {
            let mut partes = t.splitn(3, ':');
            let b = partes.next().unwrap_or("").as_bytes();
            let s = &mut self.pestanas[i].sonido;
            s.estado = (b.len() == 4).then(|| [b[0] == b'1', b[1] == b'1', b[2] == b'1']);
            s.video = if b.len() == 4 { b[3].saturating_sub(b'0').min(2) } else { 0 };
            s.volumen = partes.next().and_then(|v| v.parse().ok()).unwrap_or(100).min(100);
            s.titulo = partes.next().unwrap_or("").chars().take(200).collect();
        }
    }

    pub fn silenciar(&mut self, id: u32) {
        if let Some(i) = self.pos(id) {
            let p = &mut self.pestanas[i];
            p.sonido.mudo ^= true;
            if let Some(v) = &p.vista {
                motor::silenciar(v, p.sonido.mudo);
            }
        }
    }

    pub fn orden_medio(&mut self, m: &Value) {
        let que = m["que"].as_str().unwrap_or("");
        // Mover el volumen también quita el silencio.
        if que == "volumen" && self.pos(self.medio).is_some_and(|i| self.pestanas[i].sonido.mudo) {
            self.silenciar(self.medio);
        }
        let vista = self.pos(self.medio).and_then(|i| self.pestanas[i].vista.as_ref());
        match (que, vista) {
            ("silencio", _) => self.silenciar(self.medio),
            ("pausa" | "previoustrack" | "nexttrack" | "flotar", Some(v)) => motor::mandar_medio(v, json!(que)),
            ("volumen", Some(v)) => motor::mandar_medio(v, json!(m["valor"].as_u64().unwrap_or(100).min(100))),
            _ => {}
        }
    }

    /// Lo que muestran los controles: la última pestaña que sonó o, si se fue, otra que suene.
    pub fn json_medio(&mut self) -> Value {
        let vale = |p: &&crate::Pestana| p.vista.is_some() && p.sonido.controlable() && !self.es_musica(p.id);
        let actual = self.pestanas.iter().filter(vale).find(|p| p.id == self.medio);
        let otra = || self.pestanas.iter().filter(vale).filter(|p| p.sonido.desde.is_some()).max_by_key(|p| p.sonido.desde);
        let Some(p) = actual.or_else(otra) else { return Value::Null };
        let (id, e) = (p.id, p.sonido.estado);
        let v = json!({
            "id": id, "titulo": if p.sonido.titulo.is_empty() { &p.titulo } else { &p.sonido.titulo },
            "volumen": p.sonido.volumen, "mudo": p.sonido.mudo, "video": p.sonido.video, "pausable": e.is_some(),
            "marcha": e.map_or(true, |e| e[0]), "antes": e.is_some_and(|e| e[1]), "sigue": e.is_some_and(|e| e[2]),
        });
        self.medio = id;
        v
    }
}
