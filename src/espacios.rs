//! Espacios, carpetas y pestañas fijadas.
use crate::{interna, App, config};
use serde_json::{Value, json};

pub struct Espacio {
    pub id: u32,
    pub nombre: String,
    pub icono: u64,
    /// Cada espacio tiene sus colores.
    pub tema: Value,
    /// Última pestaña usada.
    pub activa: u32,
    /// No se guarda: desaparece al cerrar la ventana.
    pub temporal: bool,
}

pub struct Carpeta {
    pub id: u32,
    pub nombre: String,
    pub espacio: u32,
    pub abierta: bool,
}

fn numero(v: &Value) -> Option<u32> {
    v.as_u64().and_then(|n| n.try_into().ok())
}

fn nombre(v: &Value) -> Option<String> {
    let n: String = v.as_str()?.trim().chars().take(40).collect();
    (!n.is_empty()).then_some(n)
}

impl Espacio {
    pub fn leer(e: &Value) -> Option<Self> {
        let (nombre, tema) = (nombre(&e["nombre"]).unwrap_or("Espacio".into()), config::tema(&e["tema"]));
        Some(Espacio { id: numero(&e["id"])?, nombre, icono: e["icono"].as_u64().unwrap_or(0), tema, activa: 0, temporal: false })
    }
}

impl Carpeta {
    pub fn leer(c: &Value) -> Option<Self> {
        Some(Carpeta { id: numero(&c["id"])?, nombre: nombre(&c["nombre"]).unwrap_or("Carpeta".into()), espacio: numero(&c["espacio"])?, abierta: c["abierta"] != false })
    }
}

impl App {
    /// Lee espacios y carpetas de una sesión ya normalizada. Las ventanas temporales empiezan en un espacio suyo.
    pub fn leer_espacios(&mut self, v: &Value) {
        self.espacios = v["espacios"].as_array().into_iter().flatten().filter_map(Espacio::leer).collect();
        self.carpetas = v["carpetas"].as_array().into_iter().flatten().filter_map(Carpeta::leer).collect();
        if self.sesion && self.espacios.is_empty() {
            self.espacios.push(Espacio { id: 1, nombre: "Personal".into(), icono: 0, tema: self.cfg.tema.clone(), activa: 0, temporal: false });
        }
        self.espacio_fijo = numero(&v["espacio"]).filter(|id| self.hay_espacio(*id)).or(self.espacios.first().map(|e| e.id)).unwrap_or(1);
        self.espacio = self.espacio_fijo;
        if !self.sesion {
            self.espacio = self.id_libre();
            let icono = self.espacios.len() as u64;
            self.espacios.push(Espacio { id: self.espacio, nombre: if self.privada { "Privada" } else { "Temporal" }.into(), icono, tema: self.cfg.tema.clone(), activa: 0, temporal: true });
        }
        // El color apuntado en los ajustes puede ser el de otra ventana.
        if let Some(e) = self.espacios.iter().find(|e| e.id == self.espacio) {
            self.cfg.tema = e.tema.clone();
        }
    }

    pub fn json_espacios(&self) -> (Value, Value) {
        let e = self.espacios.iter().map(|e| json!({"id": e.id, "nombre": e.nombre, "icono": e.icono, "tema": e.tema, "temporal": e.temporal})).collect();
        let c = self.carpetas.iter().map(|c| json!({"id": c.id, "nombre": c.nombre, "espacio": c.espacio, "abierta": c.abierta})).collect();
        (Value::Array(e), Value::Array(c))
    }

    pub fn es_temporal(&self, id: u32) -> bool {
        self.espacios.iter().any(|e| e.id == id && e.temporal)
    }

    pub fn hay_espacio(&self, id: u32) -> bool {
        self.espacios.iter().any(|e| e.id == id)
    }

    /// La carpeta indicada, si existe en ese espacio.
    pub fn carpeta_en(&self, v: &Value, espacio: u32) -> Option<u32> {
        numero(v).filter(|id| self.carpetas.iter().any(|c| c.id == *id && c.espacio == espacio))
    }

    /// Al azar, para que dos ventanas no usen el mismo número.
    fn id_libre(&self) -> u32 {
        loop {
            let id = crate::sesion::azar() as u32;
            if id > 1000 && !self.espacios.iter().any(|e| e.id == id) && !self.carpetas.iter().any(|c| c.id == id) {
                return id;
            }
        }
    }

    /// Mismo orden que en la barra: fijadas sueltas, carpetas y el resto.
    pub fn ordenar(&mut self) {
        let (espacios, carpetas) = (&self.espacios, &self.carpetas);
        self.pestanas.sort_by_key(|p| {
            let carpeta = p.carpeta.and_then(|id| carpetas.iter().position(|c| c.id == id)).map_or(0, |n| n + 1);
            (espacios.iter().position(|e| e.id == p.espacio), !p.fija, carpeta)
        });
        self.guardar = true;
    }

    /// Cambia de espacio y de colores, sin tocar la pestaña activa.
    pub fn entrar(&mut self, id: u32) {
        if let Some(e) = self.espacios.iter().find(|e| e.id == id).filter(|_| self.espacio != id) {
            self.espacio = id;
            if !e.temporal {
                self.espacio_fijo = id;
            }
            self.cfg.tema = e.tema.clone();
            self.cfg.guardar(&self.datos);
            self.guardar = true;
        }
    }

    fn ir_a_espacio(&mut self, id: u32) {
        let Some(ultima) = self.espacios.iter().find(|e| e.id == id).map(|e| e.activa).filter(|_| self.espacio != id) else { return };
        self.entrar(id);
        let aqui = |p: &&crate::Pestana| p.espacio == id;
        let destino = self.pestanas.iter().filter(aqui).find(|p| p.id == ultima);
        match destino.or_else(|| self.pestanas.iter().filter(aqui).find(|p| !p.fija)).map(|p| p.id) {
            Some(p) => self.activar(p),
            None => self.nueva(String::new()),
        }
    }

    /// Deja la pestaña para pasar a otra del mismo espacio, sin cargar fijadas que estén descargadas.
    pub fn relevo(&self, id: u32) -> Option<u32> {
        let i = self.pos(id)?;
        let espacio = self.pestanas[i].espacio;
        let sirve = |p: &&crate::Pestana| p.id != id && p.espacio == espacio && (!p.fija || p.vista.is_some());
        if self.cfg.reciente {
            return self.pestanas.iter().filter(sirve).max_by_key(|p| p.uso).map(|p| p.id);
        }
        let despues = self.pestanas[i..].iter().find(sirve);
        despues.or_else(|| self.pestanas[..i].iter().rev().find(sirve)).map(|p| p.id)
    }

    /// Botón y atajo de cerrar: las fijadas se descargan y se quedan en la barra.
    pub fn cerrar_o_descargar(&mut self, id: u32) {
        let Some(i) = self.pos(id) else { return };
        if !self.pestanas[i].fija || self.cfg.cierre_fijadas == "cerrar" {
            return self.cerrar(id);
        }
        let companera = self.separar(id);
        if id == self.activa {
            match companera.or_else(|| self.relevo(id)) {
                Some(otra) => self.activar(otra),
                None => self.nueva(String::new()),
            }
        }
        self.dormir_ya(id);
        self.colocar();
        if self.cfg.cierre_fijadas == "restablecer"
            && let Some(i) = self.pos(id).filter(|i| self.pestanas[*i].vista.is_none())
        {
            let p = &mut self.pestanas[i];
            (p.url, p.titulo) = p.origen.clone();
        }
        self.guardar = true;
    }

    pub fn fijar(&mut self, id: u32, si: bool) {
        let Some(i) = self.pos(id) else { return };
        let p = &mut self.pestanas[i];
        if si && (p.url.is_empty() || interna(&p.url).is_some()) {
            return;
        }
        if si && !p.fija {
            p.origen = (p.url.clone(), p.titulo.clone());
        }
        p.fija = si;
        if !si {
            p.carpeta = None;
        }
        self.ordenar();
    }

    /// Mueve una pestaña junto a otra, a una carpeta o a otro espacio.
    pub fn mover_pestana(&mut self, m: &Value, id: u32) {
        let Some(i) = self.pos(id) else { return };
        let espacio = numero(&m["espacio"]).filter(|e| self.hay_espacio(*e)).unwrap_or(self.pestanas[i].espacio);
        let carpeta = self.carpeta_en(&m["carpeta"], espacio);
        let fija = m["fija"].as_bool().unwrap_or(self.pestanas[i].fija) || carpeta.is_some();
        self.fijar(id, fija);
        let Some(i) = self.pos(id) else { return };
        let mut p = self.pestanas.remove(i);
        p.espacio = espacio;
        p.carpeta = carpeta.filter(|_| p.fija);
        let junto = numero(&m["junto"]).and_then(|j| self.pos(j)).map(|j| j + (m["despues"] == true) as usize);
        self.pestanas.insert(junto.unwrap_or(self.pestanas.len()), p);
        self.ordenar();
        if id == self.activa {
            self.activar(id);
        }
    }

    pub fn orden_carpeta(&mut self, m: &Value, id: u32) {
        match m["que"].as_str().unwrap_or("") {
            "nueva" => {
                let id = self.id_libre();
                self.carpetas.push(Carpeta { id, nombre: "Carpeta".into(), espacio: self.espacio, abierta: true });
                if let Some(p) = numero(&m["pestana"]) {
                    self.mover_pestana(&json!({"carpeta": id, "espacio": self.espacio}), p);
                }
            }
            "borrar" => {
                self.carpetas.retain(|c| c.id != id);
                for p in self.pestanas.iter_mut().filter(|p| p.carpeta == Some(id)) {
                    p.carpeta = None;
                }
            }
            que => {
                if let Some(c) = self.carpetas.iter_mut().find(|c| c.id == id) {
                    match que {
                        "abrir" => c.abierta ^= true,
                        _ => c.nombre = nombre(&m["nombre"]).unwrap_or(std::mem::take(&mut c.nombre)),
                    }
                }
            }
        }
        self.ordenar();
    }

    pub fn orden_espacio(&mut self, m: &Value, id: u32) {
        match m["que"].as_str().unwrap_or("") {
            "ir" => self.ir_a_espacio(id),
            "nuevo" => {
                let (id, n) = (self.id_libre(), self.espacios.len());
                let tema = self.cfg.tema.clone();
                let temporal = m["temporal"] == true;
                let nombre = if temporal { "Temporal".into() } else { format!("Espacio {}", n + 1) };
                self.espacios.push(Espacio { id, nombre, icono: n as u64, tema, activa: 0, temporal });
                self.ir_a_espacio(id);
            }
            // Sus pestañas y carpetas pasan al espacio vecino.
            "borrar" => {
                let Some(i) = self.espacios.iter().position(|e| e.id == id) else { return };
                let temporal = self.espacios[i].temporal;
                // Lo guardado nunca acaba en un espacio temporal, que se perdería.
                let sirve = |e: &&Espacio| e.id != id && (temporal || !e.temporal);
                let Some(vecino) = self.espacios[..i].iter().rev().find(sirve).or_else(|| self.espacios[i..].iter().find(sirve)).map(|e| e.id) else { return };
                if temporal {
                    // Los temporales se van con sus pestañas.
                    self.ir_a_espacio(if self.espacio == id { vecino } else { self.espacio });
                    let (fuera, quedan) = std::mem::take(&mut self.pestanas).into_iter().partition(|p| p.espacio == id);
                    self.pestanas = quedan;
                    let mut fuera: Vec<crate::Pestana> = fuera;
                    fuera.iter_mut().for_each(|p| self.soltar_pagina(p));
                    self.olvidar.extend(fuera.into_iter().map(|p| p.url));
                    self.limpiar = true;
                    self.carpetas.retain(|c| c.espacio != id);
                    self.pasar_nota(id, None);
                    self.espacios.remove(i);
                    self.ordenar();
                    return;
                }
                self.pestanas.iter_mut().filter(|p| p.espacio == id).for_each(|p| p.espacio = vecino);
                self.carpetas.iter_mut().filter(|c| c.espacio == id).for_each(|c| c.espacio = vecino);
                if self.espacio == id {
                    self.entrar(vecino);
                }
                self.pasar_nota(id, Some(vecino));
                self.espacios.remove(i);
                self.ordenar();
            }
            que => {
                if let Some(e) = self.espacios.iter_mut().find(|e| e.id == id) {
                    match que {
                        "icono" => e.icono = m["icono"].as_u64().unwrap_or(0),
                        "nombre" => e.nombre = nombre(&m["nombre"]).unwrap_or(std::mem::take(&mut e.nombre)),
                        _ => {}
                    }
                }
            }
        }
        self.guardar = true;
    }

    /// Envía a la barra los iconos que aún no tiene.
    pub fn enviar_iconos(&mut self) {
        let Some(b) = &self.barra else { return };
        for p in self.pestanas.iter_mut().filter(|p| !p.png_enviado) {
            let _ = b.evaluate_script(&format!("window.icono && icono({}, {})", p.id, json!(p.png)));
            p.png_enviado = true;
        }
    }

    pub fn rotar(&mut self, atras: bool) {
        let cerrada = |p: &crate::Pestana| p.carpeta.is_some_and(|c| self.carpetas.iter().any(|x| x.id == c && !x.abierta));
        let todas: Vec<_> = self.pestanas.iter().filter(|p| p.id == self.activa || (p.espacio == self.espacio && !cerrada(p))).collect();
        let despierta = |p: &&&crate::Pestana| p.id == self.activa || p.vista.is_some() || interna(&p.url).is_some();
        let mut ids: Vec<u32> = todas.iter().map(|p| p.id).collect();
        if self.cfg.saltar_dormidas {
            let vivas: Vec<u32> = todas.iter().filter(despierta).map(|p| p.id).collect();
            if vivas.len() > 1 {
                ids = vivas;
            }
        }
        if let Some(i) = ids.iter().position(|id| *id == self.activa) {
            self.activar(ids[(i + if atras { ids.len() - 1 } else { 1 }) % ids.len()]);
        }
    }

    /// Guarda la página que se ve como la propia de la pestaña fijada.
    pub fn renovar_origen(&mut self, id: u32) {
        if let Some(i) = self.pos(id) {
            let p = &mut self.pestanas[i];
            p.origen = (p.url.clone(), p.titulo.clone());
            self.guardar = true;
        }
    }
}
