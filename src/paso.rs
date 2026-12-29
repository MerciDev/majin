//! Paso animado de una página a otra: en vertical entre pestañas y en horizontal entre espacios.
use crate::{App, Ev, MARGEN, bloqueo, motor};
use std::time::{Duration, Instant};

/// Avisa cuando la página ya se ha vuelto a dibujar.
pub const FOTOGRAMA: &str = "requestAnimationFrame(() => requestAnimationFrame(() => window.ipc && window.ipc.postMessage('fotograma')))";
/// Lo más que se espera a una página que no responde.
const ESPERA: Duration = Duration::from_millis(250);
/// Lo menos que se ve la animación de carga, para que no sea un destello.
const MINIMO: Duration = Duration::from_millis(450);

pub struct Paso {
    /// La que entra aún se está redibujando; mientras, no se mueve nada.
    espera: Option<Instant>,
    /// Empieza con el primer fotograma: crear una página puede tardar.
    desde: Option<Instant>,
    pub sale: u32,
    /// Hacia dónde avanza: 1 si la nueva viene de abajo o de la derecha.
    sentido: f64,
    espacio: bool,
    /// Cuánto queda, de 1 a 0.
    resta: f64,
}

impl Paso {
    pub fn esperar(&mut self) {
        self.espera = Some(Instant::now() + ESPERA);
    }

    pub fn seguir(&mut self) {
        self.espera = None;
    }
}

impl App {
    /// La página tiene algo que enseñar; si hay un paso en marcha, sale al acabar.
    pub fn pintada(&mut self, id: u32) {
        let Some(i) = self.pos(id) else { return };
        if self.vuelve_a_su_sitio(i) {
            return;
        }
        let p = &mut self.pestanas[i];
        p.pintada = true;
        if let Some(t) = p.tapada.filter(|_| !p.lista) {
            let (visita, proxy) = (p.visitas, self.proxy.clone());
            std::thread::spawn(move || {
                std::thread::sleep(MINIMO.saturating_sub(t.elapsed()));
                let _ = proxy.send_event(Ev::Destapar(id, visita));
            });
            return;
        }
        if !self.pestanas[i].lista && (id != self.activa || self.paso.is_none()) {
            self.pestanas[i].lista = true;
            self.colocar();
            self.ir_a_lo_hallado(i);
        }
    }

    pub fn destapar(&mut self, id: u32, visita: u32) {
        if let Some(i) = self.pos(id).filter(|i| self.pestanas[*i].visitas == visita && self.pestanas[*i].pintada) {
            self.pestanas[i].tapada = None;
            self.pintada(id);
        }
    }

    /// Prepara el paso desde la pestaña activa a otra; la que sale sigue a la vista hasta el final.
    pub fn empezar_paso(&mut self, a: usize, i: usize) {
        self.terminar_paso();
        let (sale, entra) = (&self.pestanas[a], &self.pestanas[i]);
        let visible = sale.vista.is_some() || !entra.url.is_empty();
        if self.completa || !visible {
            let otra = self.companera_de(sale.id).and_then(|c| self.pos(c));
            otra.into_iter().chain([a]).for_each(|i| self.esconder(i));
            return;
        }
        let orden = |id: u32| self.espacios.iter().position(|e| e.id == id);
        let espacio = sale.espacio != entra.espacio;
        let avanza = if espacio { orden(entra.espacio) > orden(sale.espacio) } else { i > a };
        self.paso = Some(Paso { espera: None, desde: None, sale: sale.id, sentido: if avanza { 1.0 } else { -1.0 }, espacio, resta: 1.0 });
    }

    /// Al ir a otra página en la misma pestaña, la deja un momento para pintarse antes de taparla.
    pub fn vigilar_vacia(&mut self, i: usize, viaje: u64, url: &str) {
        let p = &mut self.pestanas[i];
        p.visitas += 1;
        let quieta = p.pintada;
        (p.viaje, p.cargando, p.llegada, p.pintada) = (viaje, true, false, false);
        // Dentro de la misma web se espera más: suele ir rápido.
        let sitio = bloqueo::sitio(url);
        let ms = if quieta && sitio == p.visitada { 400 } else { 120 };
        p.visitada = sitio;
        let (id, visita, proxy) = (p.id, p.visitas, self.proxy.clone());
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(ms));
            let _ = proxy.send_event(Ev::Vacia(id, visita));
        });
    }

    pub fn tapar_vacia(&mut self, id: u32, visita: u32) {
        let Some(i) = self.pos(id).filter(|_| id == self.activa && !self.completa && self.paso.is_none()) else { return };
        let p = &mut self.pestanas[i];
        if p.visitas == visita && p.lista && !p.pintada && p.cargando {
            p.lista = false;
            p.tapada = Some(Instant::now());
            // Primero la animación, que está debajo.
            self.pintar();
            self.colocar();
        }
    }

    pub fn esconder(&self, i: usize) {
        if let Some(v) = &self.pestanas[i].vista {
            let _ = v.set_visible(false);
            motor::descansar(v, true);
        }
    }

    pub fn terminar_paso(&mut self) {
        if let Some(p) = self.paso.take() {
            for id in [Some(p.sale), self.companera_de(p.sale)].into_iter().flatten().filter(|id| !self.a_la_vista(*id)) {
                if let Some(i) = self.pos(id) {
                    self.esconder(i);
                }
            }
        }
    }

    /// Avanza un fotograma; al acabar deja la página en su sitio.
    pub fn avanzar_paso(&mut self) {
        let Some(p) = &mut self.paso else { return };
        if p.espera.is_some_and(|e| Instant::now() < e) {
            return;
        }
        let ms = (self.cfg.animacion_ms as f64 * 1.3).max(1.0);
        let t = p.desde.get_or_insert_with(Instant::now).elapsed().as_secs_f64() * 1000.0 / ms;
        p.resta = (1.0 - t.min(1.0)).powi(3);
        if t >= 1.0 {
            self.terminar_paso();
            if let Some(i) = self.pos(self.activa).filter(|i| self.pestanas[*i].pintada) {
                self.pestanas[i].lista = true;
                self.ir_a_lo_hallado(i);
            }
            self.colocar();
        }
    }

    /// Desplazamiento de la página que sale y de la que entra, en píxeles.
    pub fn desplazadas(&self, ancho: f64, alto: f64, escala: f64) -> Option<(u32, (i32, i32), (i32, i32))> {
        let p = self.paso.as_ref()?;
        let entra_vista = self.vista_de(self.activa).is_some();
        let largo = (if p.espacio { ancho } else { alto }) + MARGEN * escala;
        let entra = p.sentido * p.resta * largo;
        // Entre pestañas la nueva cubre a la anterior, que apenas se mueve.
        let sale = -p.sentido * (1.0 - p.resta) * largo * if p.espacio || !entra_vista { 1.0 } else { 0.15 };
        let eje = |n: f64| if p.espacio { (n.round() as i32, 0) } else { (0, n.round() as i32) };
        Some((p.sale, eje(sale), eje(entra)))
    }

    /// La página de una pestaña, si ya se puede enseñar.
    pub fn vista_de(&self, id: u32) -> Option<&wry::WebView> {
        self.pos(id).filter(|i| self.pestanas[*i].lista).and_then(|i| self.pestanas[i].vista.as_ref()).or_else(|| self.emergente(id))
    }
}

/// Coloca una página desplazada; se llama antes que la que debe quedar encima.
pub fn poner(v: &wry::WebView, origen: (i32, i32), d: (i32, i32)) {
    motor::mover(v, origen.0 + d.0, origen.1 + d.1);
}
