//! Páginas visitadas, solo en este equipo, para las sugerencias del buscador.
use crate::{App, bloqueo::sitio, config, youtube::Video};
use serde_json::{Map, Value, json};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const MAX_VISITAS: usize = 2000;
const MAX_ICONOS: usize = 300;
const SUGERENCIAS: usize = 6;

struct Visita {
    url: String,
    titulo: String,
    veces: u64,
    ultima: u64,
}

pub struct Historial {
    visitas: Vec<Visita>,
    /// Icono de cada sitio en base64.
    iconos: Map<String, Value>,
    /// Última página anotada y su pestaña.
    actual: (u32, String),
    pendiente: bool,
    guardado: Instant,
    /// Versión del archivo que se conoce.
    visto: Option<std::time::SystemTime>,
}

pub fn ahora() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// La misma página siempre con la misma dirección: sin fragmento ni segundo del vídeo.
fn clave(url: &str) -> String {
    match Video::leer(url) {
        Some(v) => Video { segundo: 0, ..v }.normal(),
        None => url.split('#').next().unwrap_or(url).into(),
    }
}

/// Una letra minúscula sin su acento.
pub fn letra(c: char) -> char {
    match c {
        'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
        'é' | 'è' | 'ë' | 'ê' | 'ē' | 'ė' | 'ę' | 'ě' => 'e',
        'í' | 'ì' | 'ï' | 'î' | 'ī' | 'į' | 'ı' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' | 'õ' | 'ø' | 'ō' | 'ő' => 'o',
        'ú' | 'ù' | 'ü' | 'û' | 'ū' | 'ů' | 'ű' | 'ų' => 'u',
        'ñ' | 'ń' | 'ň' => 'n',
        'ç' | 'ć' | 'č' => 'c',
        'š' | 'ś' | 'ş' => 's',
        'ž' | 'ź' | 'ż' => 'z',
        'ý' | 'ÿ' => 'y',
        'ł' => 'l',
        'ř' => 'r',
        'ğ' => 'g',
        _ => c,
    }
}

/// Minúsculas y sin acentos, para comparar.
fn plano(t: &str) -> String {
    t.to_lowercase().chars().map(letra).collect()
}

/// Cuánto encaja una página con lo escrito; `None` si falta alguna palabra.
fn encaje(palabras: &[String], url: &str, titulo: &str) -> Option<f64> {
    let (host, titulo) = (sitio(url).unwrap_or_default(), plano(titulo));
    let url = plano(url.split_once("://").map_or(url, |p| p.1));
    let mut puntos = 0.0;
    for p in palabras {
        puntos += if host.starts_with(p.as_str()) {
            6.0
        } else if titulo.split(|c: char| !c.is_alphanumeric()).any(|t| t.starts_with(p.as_str())) {
            3.0
        } else if titulo.contains(p.as_str()) || url.contains(p.as_str()) {
            1.0
        } else {
            return None;
        };
    }
    Some(puntos)
}

impl Historial {
    pub fn leer(datos: &std::path::Path) -> Self {
        let v = config::leer_json(&datos.join("historial.json"));
        let visita = |v: &Value| {
            Some(Visita {
                url: v["url"].as_str().filter(|u| u.starts_with("http"))?.into(),
                titulo: v["titulo"].as_str().unwrap_or("").into(),
                veces: v["veces"].as_u64().unwrap_or(1),
                ultima: v["ultima"].as_u64().unwrap_or(0),
            })
        };
        Historial {
            visitas: v["visitas"].as_array().into_iter().flatten().filter_map(visita).take(MAX_VISITAS).collect(),
            iconos: v["iconos"].as_object().cloned().unwrap_or_default(),
            actual: (0, String::new()),
            pendiente: false,
            guardado: Instant::now(),
            visto: config::fecha(&datos.join("historial.json")),
        }
    }

    fn escribir(&mut self, datos: &std::path::Path) {
        self.pendiente = false;
        self.guardado = Instant::now();
        let visitas: Vec<Value> =
            self.visitas.iter().map(|v| json!({"url": v.url, "titulo": v.titulo, "veces": v.veces, "ultima": v.ultima})).collect();
        config::escribir(&datos.join("historial.json"), &json!({"visitas": visitas, "iconos": self.iconos}));
        self.visto = config::fecha(&datos.join("historial.json"));
    }

    /// Suma lo visitado en otro navegador. Lo de aquí no se pierde: lo importado ocupa el hueco que quede, lo más reciente primero.
    fn sumar(&mut self, mut l: Vec<crate::importar::Pagina>) -> usize {
        l.sort_by_key(|p| std::cmp::Reverse(p.ultima));
        let mut donde: std::collections::HashMap<String, usize> = self.visitas.iter().enumerate().map(|(i, v)| (v.url.clone(), i)).collect();
        let antes = self.visitas.len();
        for p in l.into_iter().filter(|p| p.url.starts_with("http")) {
            let url = clave(&p.url);
            if let Some(&i) = donde.get(&url) {
                // El mayor y no la suma: importar dos veces no cambia nada.
                let v = &mut self.visitas[i];
                (v.veces, v.ultima) = (v.veces.max(p.veces), v.ultima.max(p.ultima));
                if v.titulo.is_empty() {
                    v.titulo = p.titulo;
                }
            } else if self.visitas.len() < MAX_VISITAS {
                donde.insert(url.clone(), self.visitas.len());
                self.visitas.push(Visita { url, titulo: p.titulo, veces: p.veces, ultima: p.ultima });
            }
        }
        self.visitas.len() - antes
    }

    /// Olvida los iconos de los sitios que ya no aparecen.
    fn podar(&mut self) {
        let sitios: std::collections::HashSet<String> = self.visitas.iter().filter_map(|v| sitio(&v.url)).collect();
        self.iconos.retain(|s, _| sitios.contains(s));
    }
}

impl App {
    /// Anota la página a la vista; así no cuentan las redirecciones ni lo que se abre de fondo.
    /// Si otra ventana lo ha cambiado, vale lo suyo: puede haber borrado algo.
    fn historial_al_dia(&mut self) {
        if config::fecha(&self.datos.join("historial.json")) != self.historial.visto {
            let actual = std::mem::take(&mut self.historial.actual);
            self.historial = Historial::leer(&self.datos);
            self.historial.actual = actual;
        }
    }

    pub fn sumar_historial(&mut self, l: Vec<crate::importar::Pagina>) -> usize {
        self.historial_al_dia();
        if !self.cfg.historial {
            return 0;
        }
        let nuevas = self.historial.sumar(l);
        self.historial.escribir(&self.datos);
        nuevas
    }

    pub fn anotar_visita(&mut self) {
        self.historial_al_dia();
        if !self.cfg.historial {
            return;
        }
        if let Some(p) = self.pos(self.activa).map(|i| &self.pestanas[i]).filter(|p| p.vista.is_some() && p.url.starts_with("http") && !self.es_temporal(p.espacio)) {
            let (h, url) = (&mut self.historial, clave(&p.url));
            let nueva = h.actual != (p.id, url.clone());
            if let Some(v) = h.visitas.iter_mut().find(|v| v.url == url) {
                if nueva || (!p.titulo.is_empty() && v.titulo != p.titulo) {
                    v.titulo = if p.titulo.is_empty() { std::mem::take(&mut v.titulo) } else { p.titulo.clone() };
                    v.veces += nueva as u64;
                    v.ultima = ahora();
                    h.pendiente = true;
                }
            } else if nueva {
                if h.visitas.len() >= MAX_VISITAS
                    && let Some(i) = (0..h.visitas.len()).min_by_key(|&i| h.visitas[i].ultima)
                {
                    h.visitas.swap_remove(i);
                }
                h.visitas.push(Visita { url: url.clone(), titulo: p.titulo.clone(), veces: 1, ultima: ahora() });
                h.pendiente = true;
            }
            h.actual = (p.id, url);
            if let Some(s) = sitio(&p.url).filter(|_| !p.png.is_empty() && p.png.len() < 12_000)
                && h.iconos.get(&s).is_none_or(|i| *i != p.png)
            {
                if h.iconos.len() >= MAX_ICONOS {
                    h.podar();
                }
                if h.iconos.len() < MAX_ICONOS {
                    h.iconos.insert(s, json!(p.png));
                    h.pendiente = true;
                }
            }
        }
        if self.historial.guardado.elapsed().as_secs() >= 60 {
            self.guardar_historial();
        }
    }

    pub fn guardar_historial(&mut self) {
        self.historial_al_dia();
        if self.historial.pendiente {
            self.historial.escribir(&self.datos);
        }
    }

    /// Quita una página, o todas si no se indica ninguna.
    pub fn olvidar_visitas(&mut self, url: Option<&str>) {
        self.historial_al_dia();
        self.historial.visitas.retain(|v| url.is_some_and(|u| u != v.url));
        self.historial.podar();
        self.historial.escribir(&self.datos);
    }

    /// Para la página de historial: las más recientes primero, las `n` primeras que encajan con lo buscado.
    pub fn ver_historial(&mut self, texto: &str, n: usize) {
        self.guardar_historial();
        let palabras: Vec<String> = plano(texto).split_whitespace().map(Into::into).collect();
        let mut l: Vec<&Visita> = self.historial.visitas.iter().filter(|v| palabras.is_empty() || encaje(&palabras, &v.url, &v.titulo).is_some()).collect();
        l.sort_by_key(|v| std::cmp::Reverse(v.ultima));
        let mas = l.len() > n;
        l.truncate(n);
        let mut iconos = Map::new();
        for s in l.iter().filter_map(|v| sitio(&v.url)) {
            if let Some(i) = self.historial.iconos.get(&s) {
                iconos.insert(s, i.clone());
            }
        }
        let filas: Vec<Value> = l.iter().map(|v| json!({"url": v.url, "titulo": v.titulo, "ultima": v.ultima, "sitio": sitio(&v.url)})).collect();
        if let Some(b) = &self.barra {
            let _ = b.evaluate_script(&format!("window.historialLlega && historialLlega({})", json!({"filas": filas, "iconos": iconos, "mas": mas})));
        }
    }

    /// Borra una página, un sitio entero o lo visitado desde hace `segundos` (0, todo).
    pub fn borrar_historial(&mut self, m: &Value) {
        self.historial_al_dia();
        let h = &mut self.historial;
        match m["como"].as_str().unwrap_or("") {
            "url" => h.visitas.retain(|v| Some(v.url.as_str()) != m["url"].as_str()),
            "sitio" => h.visitas.retain(|v| sitio(&v.url).as_deref() != m["sitio"].as_str()),
            "desde" => match m["segundos"].as_u64() {
                Some(0) => h.visitas.clear(),
                Some(s) => {
                    let desde = ahora().saturating_sub(s);
                    h.visitas.retain(|v| v.ultima < desde);
                }
                None => return,
            },
            _ => return,
        }
        h.actual = (0, String::new());
        h.podar();
        h.escribir(&self.datos);
        self.ver_historial(m["busca"].as_str().unwrap_or(""), m["n"].as_u64().unwrap_or(300) as usize);
    }

    pub fn icono_sitio(&self, s: &str) -> Option<Value> {
        self.historial.iconos.get(s).cloned()
    }

    /// Pestañas abiertas y páginas visitadas que encajan con lo escrito, de mejor a peor.
    pub fn sugerir(&self, texto: &str, n: u64) {
        let palabras: Vec<String> = plano(texto).split_whitespace().map(Into::into).collect();
        let hoy = ahora();
        let uso = |v: &Visita| (v.veces as f64).ln_1p() + 4.0 / (1.0 + hoy.saturating_sub(v.ultima) as f64 / 86_400.0);
        let mut lista: Vec<(f64, String, Value)> = vec![];
        for p in self.pestanas.iter().filter(|p| p.id != self.activa && p.url.starts_with("http")) {
            let url = clave(&p.url);
            if let Some(e) = encaje(&palabras, &p.url, &p.titulo).filter(|_| !lista.iter().any(|l| l.1 == url)) {
                let visto = self.historial.visitas.iter().find(|v| v.url == url).map_or(1.0, uso);
                lista.push((e + visto, url, json!({"id": p.id, "url": p.url, "titulo": p.titulo, "icono": p.png})));
            }
        }
        let abierta = self.pos(self.activa).map(|i| clave(&self.pestanas[i].url)).unwrap_or_default();
        // Los marcadores cuentan como muy visitados.
        for m in self.marcadores.lista.iter().filter(|m| m.url != abierta) {
            if let Some(e) = encaje(&palabras, &m.url, &m.titulo).filter(|_| !lista.iter().any(|l| l.1 == m.url)) {
                lista.push((e + 4.0, m.url.clone(), json!({"url": m.url, "titulo": m.titulo, "marcador": true})));
            }
        }
        for v in self.historial.visitas.iter().filter(|v| v.url != abierta) {
            if let Some(e) = encaje(&palabras, &v.url, &v.titulo).filter(|_| !lista.iter().any(|l| l.1 == v.url)) {
                lista.push((e + uso(v), v.url.clone(), json!({"url": v.url, "titulo": v.titulo})));
            }
        }
        lista.sort_by(|a, b| b.0.total_cmp(&a.0));
        lista.truncate(SUGERENCIAS);
        for (_, url, v) in &mut lista {
            if v["icono"].as_str().unwrap_or("").is_empty() {
                v["icono"] = sitio(url).and_then(|s| self.historial.iconos.get(&s)).cloned().unwrap_or(json!(""));
            }
        }
        let filas: Vec<Value> = lista.into_iter().map(|l| l.2).collect();
        let destino = config::destino(texto, &self.cfg.buscador);
        let busca = destino.as_ref().is_some_and(|d| d.starts_with(&self.cfg.buscador));
        if let Some(b) = &self.barra {
            let _ = b.evaluate_script(&format!("sugerencias({n}, {}, {busca})", json!(filas)));
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn importar_no_echa_lo_de_aqui() {
        let mut h = Historial::leer(std::path::Path::new("no-hay"));
        h.visitas.push(Visita { url: "https://mia.es/".into(), titulo: String::new(), veces: 9, ultima: 1 });
        let l = || (0..3000).map(|i| crate::importar::Pagina { url: format!("https://a.es/{i}#x"), titulo: "a".into(), veces: 1, ultima: 100 + i }).collect::<Vec<_>>();
        assert_eq!(h.sumar(l()), MAX_VISITAS - 1);
        assert_eq!(h.sumar(l()), 0);
        assert_eq!((h.visitas[0].veces, h.visitas[1].url.as_str()), (9, "https://a.es/2999"));
    }

    #[test]
    fn encajes() {
        let p = |t: &str| plano(t).split_whitespace().map(Into::into).collect::<Vec<String>>();
        let (url, titulo) = ("https://es.wikipedia.org/wiki/Son_Goku", "Son Gokū – Ingeniería");
        assert!(encaje(&p("ingenieria"), url, titulo).is_some());
        assert!(encaje(&p("goku wiki"), url, titulo).is_some());
        assert!(encaje(&p("goku"), "https://a.es/", titulo).is_some());
        assert!(encaje(&p("goku marca"), url, titulo).is_none());
        assert!(encaje(&p("https"), url, titulo).is_none());
        assert!(encaje(&p("you"), "https://www.youtube.com/", "") > encaje(&p("you"), "https://a.es/you", ""));
        assert_eq!(clave("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=90s"), clave("https://youtu.be/dQw4w9WgXcQ"));
        assert_eq!(clave("https://a.es/b#c"), "https://a.es/b");
    }
}
