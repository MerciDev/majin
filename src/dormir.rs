//! Dormir pestañas: la página se cierra, y al volver enseña su foto mientras carga y sigue por donde iba.
use crate::{App, Ev, hallar, motor};
use serde_json::{Value, json};
use std::time::Duration;

/// Lo más que se espera a una página para fotografiarla.
const FOTO: Duration = Duration::from_millis(1500);
/// Lo más que se retrasa una página ya pintada para volver a su sitio.
const SITIO: Duration = Duration::from_millis(1500);
/// Fotos que se guardan. Solo en memoria: pueden enseñar un correo o un banco.
const FOTOS: usize = 40;
/// Letras de una dormida que se guardan para poder buscar en ella.
const LETRAS: usize = 60_000;

/// Lo que se desplaza en una página: ella misma o, si no, el panel del centro.
const PANEL: &str = "const panel = () => { const r = document.scrollingElement; if (r && r.scrollHeight > innerHeight + 50) return r;
  for (let e = document.elementFromPoint(innerWidth / 2, innerHeight / 2); e; e = e.parentElement) if (e.scrollHeight > e.clientHeight + 50 && /auto|scroll/.test(getComputedStyle(e).overflowY)) return e;
  return null; };";

#[derive(Default)]
pub struct Dormir {
    /// Las que esperan su foto; la primera es la que se está haciendo.
    cola: Vec<u32>,
    turno: u64,
}

pub struct Recuerdo {
    url: String,
    y: Option<f64>,
    foto: String,
    texto: String,
}

impl Recuerdo {
    /// Lo que ponía, si sigue siendo la misma página.
    pub fn texto(&self, url: &str) -> Option<&str> {
        (self.url == url && !self.texto.is_empty()).then_some(self.texto.as_str())
    }
}

impl App {
    /// De una en una: para la foto, la página se dibuja un momento fuera de la ventana.
    pub fn dormir(&mut self, id: u32) {
        let Some(i) = self.pos(id).filter(|_| !self.a_la_vista(id) && !self.bajando(id) && !self.durmiendo(id)) else { return };
        let p = &self.pestanas[i];
        if p.vista.is_none() || !p.lista || p.cargando || p.pdf || !p.url.starts_with("http") {
            return self.dormir_ya(id);
        }
        self.sueno.cola.push(id);
        if self.sueno.cola.len() == 1 {
            self.retratar_siguiente();
        }
    }

    pub fn durmiendo(&self, id: u32) -> bool {
        self.sueno.cola.contains(&id)
    }

    fn retratar_siguiente(&mut self) {
        while let Some(&id) = self.sueno.cola.first() {
            let Some(v) = self.pos(id).filter(|_| !self.a_la_vista(id)).and_then(|i| self.pestanas[i].vista.as_ref()) else {
                self.sueno.cola.remove(0);
                continue;
            };
            self.sueno.turno += 1;
            let (turno, p1, p2) = (self.sueno.turno, self.proxy.clone(), self.proxy.clone());
            // Al final de un panel no se guarda: un chat vuelve solo a lo último.
            let guion = format!("(() => {{ {PANEL} const e = panel(); return [!e || e.scrollTop < 50 || (e !== document.scrollingElement && e.scrollTop + e.clientHeight > e.scrollHeight - 20) ? 0 : e.scrollTop, {}]; }})()", hallar::guion(LETRAS));
            let _ = v.evaluate_script_with_callback(&guion, move |r| {
                let r: Value = serde_json::from_str(&r).unwrap_or_default();
                let _ = p1.send_event(Ev::Sitio(turno, r[0].as_f64().unwrap_or(0.0), r[1].as_str().unwrap_or("").into()));
            });
            std::thread::spawn(move || {
                std::thread::sleep(FOTO);
                let _ = p2.send_event(Ev::Foto(turno, String::new()));
            });
            return;
        }
    }

    pub fn llega_sitio(&mut self, turno: u64, y: f64, texto: String) {
        let Some(&id) = self.sueno.cola.first().filter(|_| turno == self.sueno.turno) else { return };
        let Some(i) = self.pos(id) else { return };
        let p = &mut self.pestanas[i];
        p.recuerdo = Some(Recuerdo { url: String::new(), y: Some(y).filter(|y| *y > 0.0), foto: String::new(), texto });
        if let Some(v) = &p.vista {
            let proxy = self.proxy.clone();
            motor::retratar(v, move |f| _ = proxy.send_event(Ev::Foto(turno, f)));
        }
    }

    pub fn llega_foto(&mut self, turno: u64, foto: String) {
        if turno != self.sueno.turno || self.sueno.cola.is_empty() {
            return;
        }
        let id = self.sueno.cola.remove(0);
        // Que no valga la de tiempo agotado para la siguiente.
        self.sueno.turno += 1;
        let recuerdo = self.pos(id).and_then(|i| self.pestanas[i].recuerdo.take());
        self.dormir_ya(id);
        if let Some(i) = self.pos(id).filter(|i| self.pestanas[*i].vista.is_none()) {
            let p = &mut self.pestanas[i];
            p.recuerdo = recuerdo.map(|r| Recuerdo { url: p.url.clone(), foto, ..r });
            self.podar_fotos();
        }
        self.pintar();
        self.retratar_siguiente();
    }

    fn podar_fotos(&mut self) {
        let mut l: Vec<_> = self.pestanas.iter_mut().filter(|p| p.recuerdo.as_ref().is_some_and(|r| !r.foto.is_empty())).collect();
        l.sort_by_key(|p| std::cmp::Reverse(p.uso));
        for p in l.into_iter().skip(FOTOS) {
            if let Some(r) = &mut p.recuerdo {
                r.foto = String::new();
            }
        }
    }

    /// Se ha vuelto a ella antes de que se durmiera.
    pub fn desvelar(&mut self, id: u32) {
        let Some(n) = self.sueno.cola.iter().position(|x| *x == id) else { return };
        self.sueno.cola.remove(n);
        if let Some(i) = self.pos(id) {
            self.pestanas[i].recuerdo = None;
        }
        if n == 0 {
            self.sueno.turno += 1;
            self.retratar_siguiente();
        }
    }

    pub fn dormir_ya(&mut self, id: u32) {
        if self.a_la_vista(id) || self.bajando(id) {
            return;
        }
        self.desvelar(id);
        if let Some(i) = self.pos(id) {
            self.leer_estado(i);
            let p = &mut self.pestanas[i];
            p.zoom = p.vista.as_ref().map_or(p.zoom, motor::zoom);
            let habia = p.vista.take().is_some();
            p.cargando = false;
            p.protegida = false;
            p.avance = None;
            p.sonido.olvidar();
            if habia {
                p.recuerdo = None;
                self.vaciar_luego();
            }
        }
    }

    /// Al cargar una dormida: su foto, si es la que se va a ver, y dónde tiene que volver.
    pub fn recordar(&mut self, i: usize) {
        let activa = self.activa;
        let p = &mut self.pestanas[i];
        (p.vuelve, p.volviendo) = (None, false);
        let r = p.recuerdo.take().filter(|r| r.url == p.url);
        p.vuelve = r.as_ref().and_then(|r| r.y);
        if p.id == activa
            && let Some(b) = &self.barra
        {
            let foto = r.map(|r| r.foto).unwrap_or_default();
            let _ = b.evaluate_script(&format!("window.fotoLlega && fotoLlega({}, {})", activa, json!(foto)));
        }
    }

    /// Si la página recién pintada tiene que volver a su sitio, aún no se enseña.
    pub fn vuelve_a_su_sitio(&mut self, i: usize) -> bool {
        let p = &mut self.pestanas[i];
        if let Some((y, v)) = p.vuelve.take().zip(p.vista.as_ref()) {
            // Mientras la página crece se sigue probando, salvo que alguien la toque.
            let guion = format!(
                "(() => {{ {PANEL} const fin = performance.now() + 4000, dicho = () => window.ipc && window.ipc.postMessage('colocada'); let tocada = false;
  for (const t of ['wheel', 'keydown', 'pointerdown']) addEventListener(t, e => {{ if (e.isTrusted) tocada = true; }}, {{ capture: true, passive: true, once: true }});
  const ir = () => {{ if (tocada) return; const e = panel(); if (e) {{ e.scrollTo({{ top: {y}, behavior: 'instant' }}); if (Math.abs(e.scrollTop - {y}) < 5) return requestAnimationFrame(() => requestAnimationFrame(dicho)); }} if (performance.now() < fin) setTimeout(ir, 80); }};
  location.href.split('#')[0] === {} ? ir() : dicho(); }})()",
                json!(p.url.split('#').next().unwrap_or(""))
            );
            let _ = v.evaluate_script(&guion);
            p.volviendo = true;
            let (id, proxy) = (p.id, self.proxy.clone());
            std::thread::spawn(move || {
                std::thread::sleep(SITIO);
                let _ = proxy.send_event(Ev::Colocada(id));
            });
        }
        p.volviendo
    }

    pub fn colocada(&mut self, id: u32) {
        if let Some(i) = self.pos(id).filter(|i| self.pestanas[*i].volviendo) {
            self.pestanas[i].volviendo = false;
            self.pintada(id);
        }
    }
}
