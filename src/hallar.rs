//! Buscar dentro del texto de todas las pestañas, también de las dormidas.
use crate::{App, Ev, bloqueo, historial};
use serde_json::{Value, json};
use std::collections::HashMap;

/// Letras que se leen de cada página.
const TOPE: usize = 400_000;
const RESULTADOS: usize = 40;
const ANTES: usize = 40;
const DESPUES: usize = 110;

/// Va a lo encontrado; la página puede estar todavía cargando.
const IR: &str = "(t => { const fin = performance.now() + 4000; let tocada = false;
  for (const e of ['wheel', 'keydown', 'pointerdown']) addEventListener(e, x => { if (x.isTrusted) tocada = true; }, { capture: true, passive: true, once: true });
  const ir = () => { if (tocada) return; getSelection().removeAllRanges(); if (!window.find(t) && performance.now() < fin) setTimeout(ir, 200); };
  ir(); })";

/// Para leer el texto de una página, sin saltos ni huecos repetidos.
pub fn guion(tope: usize) -> String {
    format!("(document.body ? document.body.innerText : '').slice(0, {}).replace(/\\s+/g, ' ').trim().slice(0, {tope})", tope * 2)
}

/// Lo leído de una página y lo mismo sin acentos ni mayúsculas, letra por letra.
struct Texto {
    texto: String,
    llano: String,
}

/// Solo mientras el buscador está abierto.
#[derive(Default)]
pub struct Hallar {
    textos: HashMap<u32, Texto>,
    busca: String,
    n: u64,
    abierto: bool,
}

/// Siempre una letra por cada letra, para poder volver al original.
fn llano(t: &str) -> String {
    t.chars().map(|c| historial::letra(c.to_lowercase().next().unwrap_or(c))).collect()
}

fn preparar(texto: String) -> Texto {
    Texto { llano: llano(&texto), texto }
}

/// Cuántas veces sale y el trozo de la primera: lo de antes, lo hallado y lo de después.
fn encontrar(t: &Texto, busca: &str) -> Option<(usize, [String; 3])> {
    let i = t.llano.find(busca)?;
    let (n, largo) = (t.llano[..i].chars().count(), busca.chars().count());
    let desde = n.saturating_sub(ANTES);
    let tramo = |de: usize, cuantas: usize| t.texto.chars().skip(de).take(cuantas).collect::<String>();
    Some((t.llano.matches(busca).count(), [tramo(desde, n - desde), tramo(n, largo), tramo(n + largo, DESPUES)]))
}

impl App {
    pub fn abrir_en_pestanas(&self) {
        if let Some(b) = &self.barra {
            let _ = b.focus();
            let _ = b.evaluate_script("window.abrirEnPestanas && abrirEnPestanas()");
        }
    }

    pub fn orden_en_pestanas(&mut self, m: &Value, id: u32) {
        match m["que"].as_str().unwrap_or("") {
            "abrir" => {
                self.hallar = Hallar { abierto: true, ..Default::default() };
                for p in self.pestanas.iter().filter(|p| bloqueo::sitio(&p.url).is_some() || p.url.starts_with("file:")) {
                    if let Some(v) = &p.vista {
                        let (id, proxy) = (p.id, self.proxy.clone());
                        let _ = v.evaluate_script_with_callback(&guion(TOPE), move |r| _ = proxy.send_event(Ev::Texto(id, serde_json::from_str(&r).unwrap_or_default())));
                    } else if let Some(t) = p.recuerdo.as_ref().and_then(|r| r.texto(&p.url)) {
                        self.hallar.textos.insert(p.id, preparar(t.into()));
                    }
                }
            }
            "buscar" => {
                self.hallar.busca = llano(&m["texto"].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" "));
                self.hallar.n = m["n"].as_u64().unwrap_or(0);
                self.decir_hallado();
            }
            "ir" => {
                self.activar(id);
                let Some(i) = self.pos(id) else { return };
                let p = &mut self.pestanas[i];
                // Manda lo encontrado, no el sitio en el que se durmió.
                p.vuelve = None;
                p.hallar = m["texto"].as_str().filter(|t| !t.is_empty()).map(Into::into);
                self.ir_a_lo_hallado(i);
            }
            "cerrar" => self.hallar = Hallar::default(),
            _ => self.abrir_en_pestanas(),
        }
    }

    pub fn llega_texto(&mut self, id: u32, t: String) {
        if self.hallar.abierto {
            self.hallar.textos.insert(id, preparar(t));
            self.decir_hallado();
        }
    }

    fn decir_hallado(&self) {
        let h = &self.hallar;
        let mut l = vec![];
        if h.busca.chars().count() > 1 {
            let mut pestanas: Vec<_> = self.pestanas.iter().filter(|p| !self.es_musica(p.id) && !p.url.is_empty()).collect();
            pestanas.sort_by_key(|p| std::cmp::Reverse(p.uso));
            for p in pestanas {
                let dentro = h.textos.get(&p.id).and_then(|t| encontrar(t, &h.busca));
                if dentro.is_none() && !llano(&p.titulo).contains(&h.busca) {
                    continue;
                }
                let espacio = self.espacios.iter().find(|e| e.id == p.espacio && e.id != self.espacio).map(|e| &e.nombre);
                let (veces, trozo) = dentro.map_or((0, None), |(n, t)| (n, Some(t)));
                l.push(json!({"id": p.id, "titulo": p.titulo, "url": p.url, "icono": p.png, "espacio": espacio, "veces": veces, "trozo": trozo}));
                if l.len() == RESULTADOS {
                    break;
                }
            }
        }
        if let Some(b) = &self.barra {
            let _ = b.evaluate_script(&format!("window.halladas && halladas({}, {})", h.n, json!(l)));
        }
    }

    /// Al enseñarse la página a la que se iba.
    pub fn ir_a_lo_hallado(&mut self, i: usize) {
        let p = &mut self.pestanas[i];
        if p.lista
            && let Some((t, v)) = p.hallar.take().zip(p.vista.as_ref())
        {
            let _ = v.evaluate_script(&format!("{IR}({})", json!(t)));
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn encuentra_sin_acentos_y_devuelve_el_original() {
        let t = preparar("El İstanbul está LEJOS. Un avión, otro Avión más".into());
        let (n, [antes, hallado, despues]) = encontrar(&t, &llano("AVION")).unwrap();
        assert_eq!((n, hallado.as_str()), (2, "avión"));
        assert!(antes.ends_with("LEJOS. Un ") && despues.starts_with(", otro"));
        assert!(encontrar(&t, "tren").is_none());
        assert_eq!(encontrar(&t, "istanbul").unwrap().1[1], "İstanbul");
    }
}
