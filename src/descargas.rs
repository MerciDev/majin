//! Gestor de descargas: las de esta ventana y las últimas terminadas, que comparten todas.
use crate::{App, Pestana, bajada, config, motor, sistema};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use wry::WebView;

const MAX: usize = 50;
const CADA: Duration = Duration::from_millis(500);

/// Lo que cuenta el motor de cada descarga.
pub enum Baja {
    Empieza { pestana: u32, url: String, ruta: PathBuf },
    /// «baja», «pausa», «lista», «fallo», «bloqueada» o «cancelada».
    Estado(&'static str),
}

struct Descarga {
    n: u64,
    pestana: u32,
    url: String,
    ruta: PathBuf,
    estado: &'static str,
    hechos: u64,
    /// 0 si el servidor no lo dice.
    total: u64,
    /// Bytes por segundo, suavizados.
    ritmo: f64,
    /// De un espacio temporal: no se apunta.
    temporal: bool,
    /// Ya no está donde se dejó.
    falta: bool,
}

impl Descarga {
    fn viva(&self) -> bool {
        matches!(self.estado, "baja" | "pausa")
    }

    fn repetible(&self) -> bool {
        self.url.starts_with("http://") || self.url.starts_with("https://")
    }

    fn leer(v: &Value) -> Option<Self> {
        let estado = ["lista", "bloqueada", "cancelada"].into_iter().find(|e| v["estado"] == *e).unwrap_or("fallo");
        let total = v["total"].as_u64().unwrap_or(0);
        let ruta = PathBuf::from(v["ruta"].as_str().filter(|r| !r.is_empty())?);
        Some(Descarga { n: v["n"].as_u64()?, pestana: 0, url: v["url"].as_str().unwrap_or("").into(), ruta, estado, hechos: total, total, ritmo: 0.0, temporal: false, falta: false })
    }

    fn apunte(&self) -> Value {
        json!({"n": self.n, "url": self.url, "ruta": self.ruta.to_string_lossy(), "estado": self.estado, "total": self.total})
    }

    fn vista(&self) -> Value {
        json!({
            "n": self.n, "nombre": self.ruta.file_name().map(|n| n.to_string_lossy()), "sitio": crate::bloqueo::sitio(&self.url),
            "estado": self.estado, "hechos": self.hechos, "total": self.total, "ritmo": self.ritmo as u64, "falta": self.falta, "repetible": self.repetible(),
        })
    }
}

#[derive(Default)]
pub struct Descargas {
    /// De la más nueva a la más antigua.
    lista: Vec<Descarga>,
    medida: Option<Instant>,
    /// Pestañas abiertas solo para repetir una descarga, con la que sustituyen.
    repetidas: Vec<(u32, u64)>,
    /// Páginas cerradas que aún tienen algo bajando.
    sueltas: Vec<(u32, WebView)>,
}

/// Número nuevo, que también dice cuándo empezó.
pub fn numero() -> u64 {
    thread_local!(static ULTIMO: std::cell::Cell<u64> = const { std::cell::Cell::new(0) });
    let ahora = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    ULTIMO.with(|u| {
        u.set(ahora.max(u.get() + 1));
        u.get()
    })
}

fn apuntadas(datos: &Path) -> Vec<Value> {
    config::leer_json(&datos.join("descargas.json")).as_array().cloned().unwrap_or_default()
}

/// Cambia la lista guardada sin pisar lo que apunte otra ventana.
fn apuntar(datos: &Path, cambio: impl FnOnce(&mut Vec<Value>)) {
    let pedir = || sistema::abrir_solo(&datos.join("descargas.lock"));
    let mut cerrojo = pedir();
    for _ in 0..40 {
        if cerrojo.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
        cerrojo = pedir();
    }
    if cerrojo.is_none() {
        return;
    }
    let mut l = apuntadas(datos);
    cambio(&mut l);
    l.sort_by_key(|v| std::cmp::Reverse(v["n"].as_u64()));
    l.truncate(MAX);
    config::escribir(&datos.join("descargas.json"), &Value::Array(l));
}

impl App {
    pub fn bajando(&self, pestana: u32) -> bool {
        self.descargas.lista.iter().any(|d| d.pestana == pestana && d.viva())
    }

    /// Cerrar la página cortaría lo que está bajando: se queda escondida y en blanco hasta que acabe.
    pub fn soltar_pagina(&mut self, p: &mut Pestana) {
        if self.bajando(p.id)
            && let Some(v) = p.vista.take()
        {
            motor::silenciar(&v, true);
            let _ = v.set_visible(false);
            let _ = v.load_url("about:blank");
            self.descargas.sueltas.push((p.id, v));
        }
    }

    pub fn llega_descarga(&mut self, n: u64, b: Baja) {
        match b {
            Baja::Empieza { pestana, url, ruta } => match self.descargas.lista.iter_mut().find(|d| d.n == n) {
                Some(d) => d.ruta = ruta,
                None => {
                    let temporal = self.pos(pestana).map_or(self.espacio, |i| self.pestanas[i].espacio);
                    let temporal = self.es_temporal(temporal);
                    self.descargas.lista.insert(0, Descarga { n, pestana, url, ruta, estado: "baja", hechos: 0, total: 0, ritmo: 0.0, temporal, falta: false });
                    self.descargas.medida = None;
                    if let Some(i) = self.descargas.repetidas.iter().position(|r| r.0 == pestana) {
                        let (_, vieja) = self.descargas.repetidas.remove(i);
                        self.quitar_descarga(vieja);
                        if self.activa != pestana {
                            self.cerrar(pestana);
                            self.cerradas.pop();
                        }
                    }
                }
            },
            Baja::Estado(e) => {
                let Some(d) = self.descargas.lista.iter_mut().find(|d| d.n == n) else { return };
                if let Some((hechos, total)) = bajada::medir(n) {
                    (d.hechos, d.total) = (hechos, total);
                }
                (d.estado, d.ritmo) = (e, 0.0);
                if e == "lista" {
                    d.hechos = d.hechos.max(d.total);
                    d.total = d.hechos;
                }
                if !d.viva() {
                    if !d.temporal {
                        let a = d.apunte();
                        apuntar(&self.datos, |l| {
                            l.retain(|v| v["n"] != n);
                            l.push(a);
                        });
                    }
                    // Las que fallan pueden seguir por donde iban.
                    if e != "fallo" {
                        bajada::soltar(n);
                    }
                }
                let quedan: Vec<u32> = self.descargas.lista.iter().filter(|d| d.viva()).map(|d| d.pestana).collect();
                self.descargas.sueltas.retain(|(id, _)| quedan.contains(id));
            }
        }
        self.enviar_descargas();
    }

    /// Mide las que están en marcha; devuelve cuándo hay que volver, o nada si no baja ninguna.
    pub fn medir_descargas(&mut self) -> Option<Instant> {
        if !self.descargas.lista.iter().any(|d| d.estado == "baja") {
            self.descargas.medida = None;
            return None;
        }
        let ahora = Instant::now();
        let antes = *self.descargas.medida.get_or_insert(ahora);
        let paso = ahora - antes;
        if paso >= CADA {
            for d in self.descargas.lista.iter_mut().filter(|d| d.estado == "baja") {
                let Some((hechos, total)) = bajada::medir(d.n) else { continue };
                let va = hechos.saturating_sub(d.hechos) as f64 / paso.as_secs_f64();
                d.ritmo = if d.ritmo == 0.0 { va } else { d.ritmo * 0.7 + va * 0.3 };
                (d.hechos, d.total) = (hechos, total);
            }
            self.descargas.medida = Some(ahora);
            self.enviar_descargas();
        }
        self.descargas.medida.map(|m| m + CADA)
    }

    fn enviar_descargas(&self) {
        let l: Vec<Value> = self.descargas.lista.iter().map(Descarga::vista).collect();
        if let Some(b) = &self.barra {
            let _ = b.evaluate_script(&format!("window.pintarDescargas && pintarDescargas({})", Value::Array(l)));
        }
    }

    /// Lo apuntado por todas las ventanas, más lo que solo sabe esta.
    fn leer_descargas(&mut self) {
        let l = &mut self.descargas.lista;
        l.retain(|d| d.viva() || d.temporal);
        for d in apuntadas(&self.datos).iter().filter_map(Descarga::leer) {
            if l.iter().all(|o| o.n != d.n) {
                l.push(d);
            }
        }
        l.sort_by_key(|d| std::cmp::Reverse(d.n));
        for d in l.iter_mut().filter(|d| d.estado == "lista") {
            d.falta = !d.ruta.exists();
        }
        self.enviar_descargas();
    }

    pub fn abrir_descargas(&mut self) {
        self.leer_descargas();
        if let Some(b) = &self.barra {
            let _ = b.focus();
            let _ = b.evaluate_script("window.abrirDescargas && abrirDescargas()");
        }
    }

    /// De la lista, nunca del disco.
    fn quitar_descarga(&mut self, n: u64) {
        self.descargas.lista.retain(|d| d.n != n || d.viva());
        bajada::soltar(n);
        apuntar(&self.datos, |l| l.retain(|v| v["n"] != n));
    }

    pub fn orden_descarga(&mut self, m: &Value) {
        let que = m["que"].as_str().unwrap_or("");
        match que {
            "ver" => return self.leer_descargas(),
            "limpiar" => {
                for d in self.descargas.lista.extract_if(.., |d| !d.viva()) {
                    bajada::soltar(d.n);
                }
                apuntar(&self.datos, Vec::clear);
                return self.enviar_descargas();
            }
            _ => {}
        }
        let Some(i) = m["n"].as_u64().and_then(|n| self.descargas.lista.iter().position(|d| d.n == n)) else { return };
        let d = &self.descargas.lista[i];
        let (n, viva, pestana) = (d.n, d.viva(), d.pestana);
        match que {
            "abrir" | "carpeta" if d.estado == "lista" => {
                if !d.ruta.exists() {
                    return self.leer_descargas();
                }
                if que == "abrir" { sistema::abrir_archivo(&d.ruta) } else { sistema::ensenar_archivo(&d.ruta) }
            }
            "pausar" if d.estado == "baja" => bajada::pausar(n),
            "cancelar" if viva => bajada::cancelar(n),
            "seguir" if d.estado != "baja" => {
                let suelta = self.descargas.sueltas.iter().find(|s| s.0 == pestana).map(|s| &s.1);
                let v = self.vista_de(pestana).or(suelta).or_else(|| self.vista_activa()).or_else(|| self.pestanas.iter().find_map(|p| p.vista.as_ref()));
                if v.is_some_and(|v| bajada::seguir(n, v)) {
                    self.descargas.lista[i].estado = "baja";
                    self.descargas.medida = None;
                    self.enviar_descargas();
                } else if self.descargas.lista[i].repetible() {
                    // No se puede seguir por donde iba: se pide otra vez en una pestaña que se cierra al empezar.
                    self.descargas.lista[i].estado = "cancelada";
                    let id = self.siguiente;
                    self.nueva_de_fondo(self.descargas.lista[i].url.clone());
                    self.descargas.repetidas.push((id, n));
                }
            }
            "quitar" if !viva => {
                self.quitar_descarga(n);
                self.enviar_descargas();
            }
            _ => {}
        }
    }

    /// Al salir no queda nada a medias en la carpeta, y se pueden repetir la próxima vez.
    pub fn cortar_descargas(&mut self) {
        let cortadas: Vec<Descarga> = self.descargas.lista.extract_if(.., |d| d.viva()).collect();
        for d in &cortadas {
            bajada::cancelar(d.n);
        }
        let nuevas: Vec<Value> = cortadas.into_iter().filter(|d| !d.temporal).map(|d| Descarga { estado: "fallo", ..d }.apunte()).collect();
        if !nuevas.is_empty() {
            apuntar(&self.datos, |l| l.extend(nuevas));
        }
        for d in &self.descargas.lista {
            bajada::soltar(d.n);
        }
        self.descargas.sueltas.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apuntes() {
        let dir = std::env::temp_dir().join(format!("majin-descargas-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for n in 0..60u64 {
            apuntar(&dir, |l| l.push(json!({"n": n, "url": "https://a.es/x", "ruta": "x.zip", "estado": if n == 59 { "baja" } else { "lista" }, "total": 7})));
        }
        let l: Vec<Descarga> = apuntadas(&dir).iter().filter_map(Descarga::leer).collect();
        assert_eq!((l.len(), l[0].n, l[MAX - 1].n), (MAX, 59, 10));
        // Una que se quedó a medias no vuelve como si siguiera bajando.
        assert_eq!((l[0].estado, l[1].estado, l[1].total), ("fallo", "lista", 7));
        assert!(Descarga::leer(&json!({"n": 1})).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn numeros() {
        let (a, b) = (numero(), numero());
        assert!(b > a);
    }
}
