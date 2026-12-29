//! Permisos y avisos de las webs, preguntados y enseñados por Majin.
use crate::{App, avisos, bloqueo, emergentes, motor, sistema};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

/// Tiempo en el que pulsar un aviso de Windows trae su pestaña.
const VALE: Duration = Duration::from_secs(24 * 3600);

struct Pedido {
    n: u32,
    /// Pestaña o ventana de inicio de sesión que lo pide.
    id: u32,
    origen: String,
    que: &'static str,
}

#[derive(Default)]
pub struct Permisos {
    pedidos: Vec<Pedido>,
    /// Último aviso de cada pestaña.
    avisaron: HashMap<u32, Instant>,
}

impl App {
    pub fn llega_permiso(&mut self, n: u32, id: u32, origen: String, que: &'static str) {
        self.permisos.pedidos.push(Pedido { n, id, origen, que });
    }

    /// La página que lo pedía se ha ido: se le contesta que no, sin recordarlo.
    pub fn soltar_permisos(&mut self, se_va: impl Fn(&Self, u32) -> bool) {
        for p in std::mem::take(&mut self.permisos.pedidos) {
            if se_va(self, p.id) {
                avisos::responder(p.n, false, false);
            } else {
                self.permisos.pedidos.push(p);
            }
        }
    }

    pub fn podar_permisos(&mut self) {
        if !self.permisos.pedidos.is_empty() {
            self.soltar_permisos(|a, id| a.emergente(id).is_none() && a.pos(id).is_none_or(|i| a.pestanas[i].vista.is_none()));
        }
    }

    /// Lo que pide a la vez una misma web de las que se ven.
    pub fn json_permiso(&self) -> Value {
        let se_ve = |id: u32| if emergentes::es(id) { self.delante().is_some_and(|e| e.id == id) } else { self.a_la_vista(id) || (self.es_musica(id) && self.musica_abierta) };
        let Some(p) = self.permisos.pedidos.iter().find(|p| se_ve(p.id)) else { return Value::Null };
        let l: Vec<&Pedido> = self.permisos.pedidos.iter().filter(|x| x.id == p.id && x.origen == p.origen).collect();
        // Al volver a una pestaña el motor repite lo que ya había pedido.
        let mut que: Vec<&str> = vec![];
        for x in &l {
            if !que.contains(&x.que) {
                que.push(x.que);
            }
        }
        json!({"sitio": bloqueo::sitio(&p.origen).unwrap_or_else(|| p.origen.clone()), "que": que, "n": l.iter().map(|x| x.n).collect::<Vec<_>>()})
    }

    pub fn orden_permiso(&mut self, m: &Value) {
        match m["que"].as_str().unwrap_or("") {
            "responder" => {
                let n: Vec<u64> = m["n"].as_array().into_iter().flatten().filter_map(Value::as_u64).collect();
                let (si, recuerda) = match m["como"].as_str().unwrap_or("") {
                    "si" => (true, true),
                    "una" => (true, false),
                    "no" => (false, true),
                    _ => (false, false),
                };
                self.permisos.pedidos.retain(|p| {
                    let este = n.contains(&(p.n as u64));
                    if este {
                        avisos::responder(p.n, si, recuerda);
                    }
                    !este
                });
            }
            "ver" => self.ver_permisos(),
            "cambiar" => {
                if let Some(b) = &self.barra {
                    avisos::cambiar(b, m["origen"].as_str().unwrap_or(""), m["permiso"].as_str().unwrap_or(""), m["valor"].as_bool(), &self.proxy);
                }
            }
            _ => {}
        }
    }

    pub fn ver_permisos(&self) {
        if let Some(b) = &self.barra {
            avisos::guardados(b, &self.proxy);
        }
    }

    pub fn llegan_permisos(&self, mut l: Vec<(String, &'static str, bool)>) {
        l.retain(|x| x.0.starts_with("http"));
        l.sort();
        let l: Vec<Value> = l.into_iter().map(|(origen, que, si)| json!({"origen": origen, "sitio": bloqueo::sitio(&origen), "que": que, "si": si})).collect();
        if let Some(b) = &self.barra {
            let _ = b.evaluate_script(&format!("window.permisosLlegan && permisosLlegan({})", json!(l)));
        }
    }

    /// Con `n` a cero lo ha enseñado Windows.
    pub fn llega_aviso(&mut self, n: u32, id: u32, origen: String, [titulo, texto]: [String; 2]) {
        self.permisos.avisaron.insert(id, Instant::now());
        if n > 0 {
            let sitio = bloqueo::sitio(&origen).unwrap_or(origen);
            self.ensenar_aviso(json!({"n": n, "id": id, "titulo": titulo, "texto": texto, "sitio": sitio}));
        }
    }

    pub fn ensenar_aviso(&self, a: Value) {
        if let Some(b) = &self.barra {
            let _ = b.evaluate_script(&format!("window.avisoLlega && avisoLlega({a})"));
        }
    }

    pub fn orden_aviso(&mut self, m: &Value, id: u32) {
        let pulsado = m["pulsado"] == true;
        avisos::acabar(m["n"].as_u64().unwrap_or(0) as u32, pulsado);
        if pulsado {
            self.activar(id);
        }
    }

    /// La web dice que se ha pulsado su aviso. Solo se le hace caso si lo ha habido y alguien acaba de pulsar algo.
    pub fn pulsa_aviso(&mut self, id: u32) {
        if self.permisos.avisaron.get(&id).is_none_or(|t| t.elapsed() > VALE) || motor::quieto() > Duration::from_secs(3) || self.pos(id).is_none() {
            return;
        }
        self.permisos.avisaron.remove(&id);
        if !sistema::delante(&self.ventana) {
            self.ventana.set_minimized(false);
            self.ventana.set_focus();
        }
        self.activar(id);
    }

    pub fn abrir_fondo(&mut self, url: String) {
        self.nueva_de_fondo(url.clone());
        if let Some(p) = self.pestanas.iter().filter(|p| p.url == url).max_by_key(|p| p.id) {
            self.ensenar_aviso(json!({"n": 0, "id": p.id, "titulo": "Abierta en segundo plano", "texto": bloqueo::sitio(&url).unwrap_or(url), "corto": true}));
        }
    }
}
