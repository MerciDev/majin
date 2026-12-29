//! Apartarse mientras se juega: duerme lo que puede y, tapado por el juego, deja de dibujar y de pelearse por el procesador.
use crate::{App, motor, sistema};

#[derive(Default)]
pub struct Juego {
    /// El que estaba delante en el pulso anterior: solo cuenta si sigue ahí.
    visto: Option<isize>,
    cual: Option<isize>,
    /// La página no se dibuja.
    apartado: bool,
    frenado: bool,
}

impl App {
    /// En cada pulso, y al pasar otra ventana delante para volver al momento.
    pub fn mirar_juego(&mut self, pulso: bool) {
        self.juego.cual = self.juego.cual.filter(|j| self.cfg.modo_juego && sistema::llena_la_pantalla(*j));
        if pulso && self.juego.cual.is_none() {
            let hay = self.cfg.modo_juego.then(sistema::juego_delante).flatten();
            if hay.is_some() && hay == self.juego.visto {
                self.juego.cual = hay;
                self.hacer_sitio();
            }
            self.juego.visto = hay;
        }
        let tapada = self.juego.cual.is_some_and(|j| sistema::tapada_por(&self.ventana, j));
        // Lo que sonaba al empezar puede callarse después.
        if tapada != self.juego.apartado || (pulso && tapada) {
            self.apartar(tapada);
        }
        let callada = tapada && self.ventanita.is_none() && self.emergentes.is_empty() && self.bajando_ahora() == 0 && !self.pestanas.iter().any(|p| p.sonido.desde.is_some() || p.reproduce());
        sistema::decir_apartada(&self.ventana, callada);
        // El motor es de todas las ventanas: basta con una en uso para no frenarlo.
        let frenar = callada && sistema::demas_apartadas();
        if (frenar || self.juego.frenado)
            && let Some(b) = &self.barra
        {
            motor::frenar(b, frenar);
        }
        self.juego.frenado = frenar;
    }

    fn hacer_sitio(&mut self) {
        for (_, id) in self.dormibles() {
            self.dormir(id);
        }
        self.liberar_motor();
    }

    /// Lo que suena o se reproduce sigue como estaba.
    fn apartar(&mut self, si: bool) {
        self.juego.apartado = si;
        for p in self.pestanas.iter().filter(|p| self.a_la_vista(p.id)) {
            if let Some(v) = p.vista.as_ref().filter(|_| !si || (p.sonido.desde.is_none() && !p.reproduce())) {
                motor::descansar(v, si);
                let _ = v.set_visible(!si);
            }
        }
    }
}
