//! Devolver la memoria que el motor se guarda al dormir pestañas: sus cachés y, con todo en calma, la de los gráficos.
use crate::{App, Ev, Pestana, motor, sistema};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

/// Entre dos reinicios de los gráficos sin que nadie los pida.
const CADA: Duration = Duration::from_secs(1800);
/// Lo que tienen que haber crecido para que merezca la pena.
const SOBRA_MB: u64 = 30;
/// Sin tocar el ordenador.
const SIN_USAR: Duration = Duration::from_secs(60);
/// Un lienzo se queda en blanco al irse los gráficos, y un marco grande puede ser un juego. El de YouTube es solo la luz.
const LIENZO: &str = "(() => { const grande = e => { const r = e.getBoundingClientRect(); return r.width * r.height > innerWidth * innerHeight / 8; };
  return !!(!/(^|\\.)youtube\\.com$/.test(location.hostname) && document.querySelector('canvas')) || [...document.querySelectorAll('iframe,embed,object')].some(grande); })()";

#[derive(Default)]
pub struct Reposo {
    /// Cuándo vaciar lo que dejaron las últimas pestañas dormidas o cerradas.
    vaciar: Option<Instant>,
    /// «Liberar memoria»: sin esperar a que nadie use el ordenador.
    pedido: bool,
    /// Lo que ocupan los gráficos recién arrancados; solo se sabe tras reiniciarlos aquí.
    base: u64,
    reiniciado: bool,
    /// Qué páginas dibujan por su cuenta.
    lienzos: HashMap<u32, bool>,
}

impl App {
    /// La página tarda unos segundos en irse del todo.
    pub fn vaciar_luego(&mut self) {
        self.reposo.vaciar = Some(Instant::now() + Duration::from_secs(4));
    }

    pub fn liberar_motor(&mut self) {
        self.reposo.pedido = true;
        self.vaciar_luego();
    }

    pub fn llega_lienzo(&mut self, id: u32, hay: bool) {
        self.reposo.lienzos.insert(id, hay);
    }

    /// Nada que se pierda o se corte al reiniciar los gráficos: ni sonido, ni vídeo, ni páginas que dibujan.
    fn en_calma(&self) -> bool {
        let quieta = |p: &Pestana| p.vista.is_none() || (p.sonido.desde.is_none() && !p.reproduce() && self.reposo.lienzos.get(&p.id) == Some(&false));
        self.pestanas.iter().all(quieta) && self.ventanita.is_none() && self.emergentes.is_empty()
    }

    fn buscar_lienzos(&self) {
        for p in &self.pestanas {
            let Some(v) = &p.vista else { continue };
            let (id, proxy) = (p.id, self.proxy.clone());
            let _ = v.evaluate_script_with_callback(LIENZO, move |r| _ = proxy.send_event(Ev::Lienzo(id, r != "false")));
        }
    }

    /// En cada pulso. El motor es de todas las ventanas, así que cada una dice a las demás si está en calma.
    pub fn reposar(&mut self) {
        let sin_usar = motor::quieto() > SIN_USAR;
        let calma = self.en_calma();
        sistema::decir_calma(&self.ventana, calma);
        // Lo que dibuja cada página cambia: solo vale lo que se acaba de mirar.
        self.reposo.lienzos.clear();
        if sin_usar || self.reposo.pedido {
            self.buscar_lienzos();
        }
        let toca = self.reposo.vaciar.is_some_and(|t| Instant::now() >= t);
        if !toca && (!calma || self.reposo.vaciar.is_some()) {
            return;
        }
        let todas = calma && sistema::demas_en_calma();
        let Some(b) = &self.barra else { return };
        if toca {
            // Con páginas en uso se pide con suavidad, para que no den un tirón.
            motor::vaciar(b, !todas);
            self.reposo.vaciar = None;
        }
        let pedido = toca && std::mem::take(&mut self.reposo.pedido);
        if !todas {
            return;
        }
        let Some((pid, mb, edad)) = motor::graficos(b) else { return };
        if self.reposo.reiniciado && edad > Duration::from_secs(20) {
            (self.reposo.base, self.reposo.reiniciado) = (mb, false);
        }
        let han_crecido = mb > self.reposo.base.max(30) + SOBRA_MB && edad > CADA;
        // Al volver, la ventana parpadea: mejor sin nadie delante.
        if pedido || (han_crecido && sin_usar) {
            motor::reiniciar_graficos(pid);
            self.reposo.reiniciado = true;
        }
    }
}
