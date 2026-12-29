//! Pantalla dividida: dos pestañas del mismo espacio, una al lado de la otra. La activa es la que manda.
use crate::{App, MARGEN, interna, motor};
use serde_json::{Value, json};
use wry::{Rect, dpi::{LogicalPosition, LogicalSize}};

/// Franjas a los lados donde se suelta una pestaña.
pub const FRANJA: f64 = 120.0;
const MINIMO: f64 = 0.2;

pub struct Pareja {
    izq: u32,
    der: u32,
    /// Lo que ocupa la de la izquierda.
    parte: f64,
}

impl Pareja {
    fn otra(&self, id: u32) -> Option<u32> {
        if id == self.izq { Some(self.der) } else if id == self.der { Some(self.izq) } else { None }
    }
}

fn parte(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.5).clamp(MINIMO, 1.0 - MINIMO)
}

/// El trozo de una zona (x y ancho) que le toca a cada lado.
fn repartir(x: f64, ancho: f64, parte: f64, izquierda: bool) -> (f64, f64) {
    let util = (ancho - MARGEN).max(0.0);
    let primera = (util * parte).round();
    if izquierda { (x, primera) } else { (x + primera + MARGEN, util - primera) }
}

impl App {
    fn dividible(&self, id: u32) -> bool {
        self.pos(id).is_some_and(|i| !self.pestanas[i].url.is_empty() && interna(&self.pestanas[i].url).is_none()) && !self.es_musica(id)
    }

    fn pareja(&self, id: u32) -> Option<&Pareja> {
        let p = self.parejas.iter().find(|p| p.otra(id).is_some())?;
        let espacio = |id: u32| self.pos(id).map(|i| self.pestanas[i].espacio);
        (espacio(p.izq) == espacio(p.der) && self.dividible(p.izq) && self.dividible(p.der)).then_some(p)
    }

    pub fn companera_de(&self, id: u32) -> Option<u32> {
        self.pareja(id).and_then(|p| p.otra(id))
    }

    /// Las que se ven: la activa y, si la hay, la de al lado.
    pub fn a_la_vista(&self, id: u32) -> bool {
        id == self.activa || self.companera_de(self.activa) == Some(id)
    }

    /// El sitio de una pestaña: toda la página o su lado.
    pub fn trozo(&self, id: u32) -> Rect {
        let z = self.zonas().1;
        let Some(p) = self.pareja(id).filter(|_| !self.completa) else { return z };
        let escala = self.ventana.scale_factor();
        let (o, t) = (z.position.to_logical::<f64>(escala), z.size.to_logical::<f64>(escala));
        let (x, ancho) = repartir(o.x, t.width, p.parte, id == p.izq);
        Rect { position: LogicalPosition::new(x, o.y).into(), size: LogicalSize::new(ancho, t.height).into() }
    }

    /// Lo que se le quita a una página por cada lado, en píxeles, si a toda la zona se le quita `izq` y `der`.
    pub fn cortes(&self, w: Rect, (izq, der): (f64, f64)) -> (i32, i32) {
        let escala = self.ventana.scale_factor();
        let borde = |r: Rect| {
            let x = r.position.to_logical::<f64>(escala).x;
            (x, x + r.size.to_logical::<f64>(escala).width)
        };
        let ((a, b), (x, y)) = (borde(self.zonas().1), borde(w));
        let franja = if self.soltando { FRANJA } else { 0.0 };
        let quitar = |n: f64, lejos: f64| ((n.max(franja) - lejos).clamp(0.0, y - x) * escala) as i32;
        (quitar(izq, x - a), quitar(der, b - y))
    }

    /// La de al lado también se carga y se enseña.
    pub fn acompanar(&mut self) {
        let Some(i) = self.companera_de(self.activa).and_then(|id| self.pos(id)) else { return };
        if self.pestanas[i].vista.is_none() {
            self.cargar(i, true);
        }
        (self.pestanas[i].uso, self.pestanas[i].usada) = (std::time::Instant::now(), crate::archivo::hora());
        if let Some(v) = &self.pestanas[i].vista {
            motor::descansar(v, false);
            let _ = v.set_visible(true);
        }
    }

    /// Deshace la pareja de una pestaña y dice con quién estaba.
    pub fn separar(&mut self, id: u32) -> Option<u32> {
        let i = self.parejas.iter().position(|p| p.otra(id).is_some())?;
        let otra = self.companera_de(id);
        let visible = self.companera_de(self.activa).filter(|_| self.a_la_vista(id));
        self.parejas.remove(i);
        self.guardar = true;
        if let Some(i) = visible.and_then(|c| self.pos(c)) {
            self.esconder(i);
        }
        otra
    }

    fn juntar(&mut self, id: u32, izquierda: bool) {
        let activa = self.activa;
        let juntos = |a: u32, b: u32| self.pos(a).zip(self.pos(b)).is_some_and(|(a, b)| self.pestanas[a].espacio == self.pestanas[b].espacio);
        if id == activa || !self.dividible(id) || !self.dividible(activa) || !juntos(id, activa) {
            return;
        }
        self.terminar_paso();
        self.separar(activa);
        self.separar(id);
        let (izq, der) = if izquierda { (id, activa) } else { (activa, id) };
        self.parejas.push(Pareja { izq, der, parte: 0.5 });
        self.guardar = true;
        self.acompanar();
    }

    pub fn orden_dividir(&mut self, m: &Value, id: u32) {
        match m["que"].as_str().unwrap_or("") {
            "juntar" => self.juntar(id, m["izquierda"] == true),
            "separar" => _ = self.separar(id),
            "girar" => {
                if let Some(p) = self.parejas.iter_mut().find(|p| p.otra(id).is_some()) {
                    (p.izq, p.der, p.parte) = (p.der, p.izq, 1.0 - p.parte);
                    self.guardar = true;
                }
            }
            "parte" => {
                let activa = self.activa;
                if let Some(p) = self.parejas.iter_mut().find(|p| p.otra(activa).is_some()) {
                    p.parte = parte(&m["parte"]);
                    self.guardar = true;
                }
            }
            "soltando" => self.soltando = m["si"] == true && !self.completa && self.dividible(self.activa),
            _ => return,
        }
        self.colocar();
    }

    pub fn json_dividir(&self) -> Value {
        self.pareja(self.activa).map_or(Value::Null, |p| json!({"izq": p.izq, "der": p.der, "parte": p.parte, "visible": !self.completa}))
    }

    /// Para la sesión: la de la izquierda dice con quién va.
    pub fn json_pareja(&self, id: u32) -> Option<Value> {
        let p = self.pareja(id).filter(|p| p.izq == id)?;
        self.pos(p.der).map(|i| json!([self.pestanas[i].clave, p.parte]))
    }

    pub fn leer_parejas(&mut self, v: &Value) {
        let de = |clave: &Value| self.pestanas.iter().find(|p| *clave == p.clave).map(|p| p.id);
        let mut l: Vec<Pareja> = vec![];
        for p in v["pestanas"].as_array().into_iter().flatten().filter(|p| p["par"].is_array()) {
            if let (Some(izq), Some(der)) = (de(&p["clave"]), de(&p["par"][0]))
                && izq != der
                && !l.iter().any(|x| x.otra(izq).is_some() || x.otra(der).is_some())
            {
                l.push(Pareja { izq, der, parte: parte(&p["par"][1]) });
            }
        }
        // Las de un espacio temporal no están en la sesión.
        let temporales = std::mem::take(&mut self.parejas).into_iter().filter(|x| self.pos(x.izq).is_some_and(|i| self.es_temporal(self.pestanas[i].espacio)));
        let temporales: Vec<Pareja> = temporales.collect();
        l.extend(temporales);
        let antes = self.companera_de(self.activa);
        self.parejas = l;
        if self.companera_de(self.activa) != antes {
            if let Some(i) = antes.filter(|id| *id != self.activa).and_then(|id| self.pos(id)) {
                self.esconder(i);
            }
            self.acompanar();
        }
    }

    /// Las que ya no valen: una cerrada, otro espacio, una página de Majin.
    pub fn podar_parejas(&mut self) {
        let valen: Vec<bool> = self.parejas.iter().map(|p| self.pareja(p.izq).is_some()).collect();
        let mut i = 0;
        self.parejas.retain(|_| {
            i += 1;
            valen[i - 1]
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reparto() {
        let (x, a) = repartir(10.0, 1008.0, 0.3, true);
        let (y, b) = repartir(10.0, 1008.0, 0.3, false);
        assert_eq!((x, a, y, b), (10.0, 300.0, 318.0, 700.0));
        assert_eq!(repartir(0.0, 4.0, 0.5, false).1, 0.0);
        assert_eq!((parte(&json!(0.01)), parte(&json!(2)), parte(&json!("x"))), (0.2, 0.8, 0.5));
        let p = Pareja { izq: 1, der: 2, parte: 0.5 };
        assert_eq!((p.otra(1), p.otra(2), p.otra(3)), (Some(2), Some(1), None));
    }
}
