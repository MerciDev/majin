//! Sesión compartida: cada ventana mezcla sus cambios con los que hayan guardado las demás.
use crate::{
    App, Pestana, config,
    espacios::{Carpeta, Espacio},
    ruta::Ruta,
    sistema,
};
use serde_json::{Map, Value, json};
use std::{
    collections::HashSet,
    fs::{self, File},
    hash::{BuildHasher, DefaultHasher, Hash, Hasher, RandomState},
    path::Path,
    thread,
    time::{Duration, SystemTime},
};

const LISTAS: [(&str, &str); 3] = [("espacios", "id"), ("carpetas", "id"), ("pestanas", "clave")];
/// Van juntos: los de una página no sirven para otra.
const PAGINA: [&str; 4] = ["url", "titulo", "icono", "ruta"];

#[derive(Default)]
pub struct Sincronia {
    /// Lo que tenía esta ventana la última vez: lo que difiera es un cambio suyo.
    base: Value,
    visto: Option<SystemTime>,
}

pub fn azar() -> u64 {
    RandomState::new().build_hasher().finish()
}

fn lista<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v[k].as_array().map_or(&[], |l| l)
}

fn id(v: &Value) -> Option<u32> {
    v.as_u64().and_then(|n| n.try_into().ok())
}

/// Quita lo que no valga y lo repetido, y deja cada pestaña y carpeta en un espacio que exista.
pub fn normalizar(v: &Value) -> Value {
    // Las sesiones antiguas eran solo una lista de pestañas.
    let mut r = if v.is_array() { json!({"pestanas": v}) } else { json!({"espacio": v["espacio"], "pestanas": v["pestanas"]}) };
    let mut vistos = HashSet::new();
    let espacios: Vec<Value> = lista(v, "espacios").iter().filter(|e| id(&e["id"]).is_some_and(|i| vistos.insert(i))).cloned().collect();
    let primero = espacios.first().map(|e| e["id"].clone());
    let situar = |x: &mut Value| {
        if let Some(p) = &primero
            && !espacios.iter().any(|e| e["id"] == x["espacio"])
        {
            x["espacio"] = p.clone();
        }
    };
    let mut vistos = HashSet::new();
    let mut carpetas: Vec<Value> = lista(v, "carpetas").iter().filter(|c| id(&c["id"]).is_some_and(|i| vistos.insert(i))).cloned().collect();
    carpetas.iter_mut().for_each(situar);
    let mut vistas = HashSet::new();
    let mut pestanas = vec![];
    for (i, p) in lista(&r, "pestanas").iter().enumerate() {
        let Some(url) = p["url"].as_str().filter(|u| !u.is_empty()) else { continue };
        // Las guardadas antes de tener clave reciben siempre la misma.
        let clave = p["clave"].as_u64().unwrap_or_else(|| {
            let mut h = DefaultHasher::new();
            (i, url).hash(&mut h);
            h.finish()
        });
        if !vistas.insert(clave) {
            continue;
        }
        let mut p = p.clone();
        p["clave"] = json!(clave);
        situar(&mut p);
        if !p["carpeta"].is_null() && !carpetas.iter().any(|c| c["id"] == p["carpeta"] && c["espacio"] == p["espacio"]) {
            p["carpeta"] = Value::Null;
        }
        pestanas.push(p);
    }
    (r["espacios"], r["carpetas"], r["pestanas"]) = (json!(espacios), json!(carpetas), json!(pestanas));
    r
}

/// Cada dato, de quien lo haya cambiado; si lo han cambiado los dos, el de esta ventana.
fn unir_datos(base: &Value, mia: &Value, suya: &Value) -> Value {
    let mut r = Map::new();
    let claves: Vec<&String> = [suya, mia].into_iter().filter_map(Value::as_object).flat_map(Map::keys).collect();
    for k in claves {
        let mio = if PAGINA.contains(&k.as_str()) && base["url"] != mia["url"] {
            true
        } else if PAGINA.contains(&k.as_str()) && mia["url"] != suya["url"] {
            false
        } else {
            base.get(k) != mia.get(k)
        };
        if let Some(x) = if mio { mia.get(k) } else { suya.get(k) } {
            r.insert(k.clone(), x.clone());
        }
    }
    Value::Object(r)
}

fn unir_lista(base: &[Value], mia: &[Value], suya: &[Value], clave: &str) -> Vec<Value> {
    let en = |l: &[Value], x: &Value| l.iter().position(|y| y[clave] == x[clave]);
    // Lo que falta en una de las dos se ha cerrado si estaba en la base; si no, es nuevo en la otra.
    let queda = |x: &Value| (en(mia, x).is_some() && en(suya, x).is_some()) || en(base, x).is_none();
    let comunes = |l: &[Value]| -> Vec<Value> { l.iter().filter(|x| [base, mia, suya].iter().all(|o| en(o, x).is_some())).map(|x| x[clave].clone()).collect() };
    let (guia, otra) = if comunes(mia) != comunes(base) { (mia, suya) } else { (suya, mia) };
    let mut orden: Vec<&Value> = guia.iter().filter(|x| queda(x)).collect();
    for (i, x) in otra.iter().enumerate().filter(|(_, x)| queda(x)) {
        if !orden.iter().any(|y| y[clave] == x[clave]) {
            // Detrás de la que tenía delante.
            let sitio = otra[..i].iter().rev().find_map(|a| orden.iter().position(|y| y[clave] == a[clave])).map_or(0, |n| n + 1);
            orden.insert(sitio, x);
        }
    }
    orden.into_iter().map(|x| match (en(mia, x), en(suya, x)) {
        (Some(m), Some(s)) => unir_datos(en(base, x).map_or(&Value::Null, |b| &base[b]), &mia[m], &suya[s]),
        _ => x.clone(),
    }).collect()
}

/// Mezcla los cambios de esta ventana desde la base con lo que hay guardado.
fn unir(base: &Value, mia: &Value, suya: &Value) -> Value {
    let mut r = json!({"espacio": if base.get("espacio") != mia.get("espacio") { &mia["espacio"] } else { &suya["espacio"] }});
    for (k, clave) in LISTAS {
        r[k] = json!(unir_lista(lista(base, k), lista(mia, k), lista(suya, k), clave));
    }
    // Entre dos ventanas pueden haber borrado todos.
    if lista(&r, "espacios").is_empty() {
        r["espacios"] = if lista(mia, "espacios").is_empty() { suya["espacios"].clone() } else { mia["espacios"].clone() };
    }
    normalizar(&r)
}

/// Una ventana cada vez; el sistema lo suelta aunque el proceso se cierre de golpe.
fn turno(datos: &Path, insistir: bool) -> Option<File> {
    let pedir = || sistema::abrir_solo(&datos.join("sesion.lock"));
    let mut t = pedir();
    for _ in 0..if insistir { 80 } else { 0 } {
        if t.is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(25));
        t = pedir();
    }
    t
}

pub fn vale(v: &Value) -> bool {
    !lista(v, "espacios").is_empty() && lista(v, "pestanas").iter().all(|p| p["clave"].is_u64())
}

impl App {
    /// Lee la sesión guardada; la ventana que la continúa deja antes una copia.
    pub fn leer_sesion(&mut self) -> Value {
        let ruta = self.datos.join("sesion.json");
        let v = config::leer_json(&ruta);
        if self.sesion && !v.is_null() {
            let _ = fs::copy(&ruta, self.datos.join("sesion.anterior.json"));
        }
        normalizar(&v)
    }

    /// Punto de partida para saber después qué ha cambiado esta ventana.
    pub fn partir_de(&mut self, leida: Value) {
        self.sincronia.base = if self.sesion { leida } else { self.json_sesion() };
    }

    pub fn se_guarda(&self, p: &Pestana) -> bool {
        !p.url.is_empty() && !self.es_temporal(p.espacio) && !self.es_musica(p.id)
    }

    /// Lo que esta ventana tiene de la sesión. Dónde se quedó solo lo apunta la que la continúa.
    pub fn json_sesion(&self) -> Value {
        // Desde un espacio temporal, se vuelve al último de los que se guardan.
        let (espacio, activa) = match self.es_temporal(self.espacio) {
            true => (self.espacio_fijo, self.espacios.iter().find(|e| e.id == self.espacio_fijo).map_or(0, |e| e.activa)),
            false => (self.espacio, self.activa),
        };
        let pestanas: Vec<Value> = self.pestanas.iter().filter(|p| self.se_guarda(p)).map(|p| {
            let mut v = json!({"clave": p.clave, "url": p.url, "titulo": p.titulo, "fija": p.fija, "espacio": p.espacio, "despierta": p.despierta, "icono": p.png,
                "usada": if self.a_la_vista(p.id) { crate::archivo::hora() } else { p.usada }});
            if self.sesion {
                (v["activa"], v["ultima"]) = (json!(p.id == activa), json!(self.espacios.iter().any(|e| e.activa == p.id)));
            }
            if let Some(x) = self.json_pareja(p.id) {
                v["par"] = x;
            }
            if self.cfg.historial {
                v["ruta"] = p.ruta.guardar();
            }
            if p.fija {
                (v["carpeta"], v["origen"], v["origen_titulo"]) = (json!(p.carpeta), json!(p.origen.0), json!(p.origen.1));
            }
            v
        }).collect();
        let espacios: Vec<Value> =
            self.espacios.iter().filter(|e| !e.temporal).map(|e| json!({"id": e.id, "nombre": e.nombre, "icono": e.icono, "tema": e.tema})).collect();
        let carpetas: Vec<Value> = self.carpetas.iter().filter(|c| !self.es_temporal(c.espacio))
            .map(|c| json!({"id": c.id, "nombre": c.nombre, "espacio": c.espacio, "abierta": c.abierta})).collect();
        let mut v = json!({"espacios": espacios, "carpetas": carpetas, "pestanas": pestanas});
        if self.sesion {
            v["espacio"] = json!(espacio);
        }
        v
    }

    /// Guarda los cambios de esta ventana y toma los de las demás.
    pub fn guardar_sesion(&mut self, al_cerrar: bool) {
        let ruta = self.datos.join("sesion.json");
        if self.espera.is_some() || (!self.guardar && !al_cerrar && config::fecha(&ruta) == self.sincronia.visto) {
            return;
        }
        self.guardar = false;
        let mia = self.json_sesion();
        if mia == self.sincronia.base && config::fecha(&ruta) == self.sincronia.visto {
            return;
        }
        let turno = turno(&self.datos, al_cerrar);
        if turno.is_none() && !al_cerrar {
            self.guardar = true;
            return;
        }
        let cruda = config::leer_json(&ruta);
        // Un archivo perdido, roto o de una versión anterior no significa que se haya cerrado todo.
        let vale = vale(&cruda);
        let suya = if vale { normalizar(&cruda) } else { self.sincronia.base.clone() };
        let nueva = unir(&self.sincronia.base, &mia, &suya);
        if lista(&nueva, "espacios").is_empty() {
            return;
        }
        if (nueva != suya || (!vale && self.sesion)) && !config::escribir(&ruta, &nueva) {
            self.guardar = true;
            return;
        }
        self.sincronia.visto = config::fecha(&ruta);
        drop(turno);
        if !al_cerrar {
            if nueva != mia {
                self.aplicar(&nueva);
            }
            // Una página abierta no se cambia aunque la otra ventana haya seguido navegando: no cuenta como cambio.
            self.sincronia.base = self.json_sesion();
        }
    }

    /// Pone esta ventana como la sesión, sin tocar sus espacios temporales ni las páginas que tiene abiertas.
    pub fn aplicar(&mut self, v: &Value) {
        let orden: Vec<u32> = lista(v, "espacios").iter().filter_map(|e| id(&e["id"])).collect();
        let Some(&primero) = orden.first() else { return };
        let texto = |x: &Value| x.as_str().unwrap_or("").to_string();
        for e in lista(v, "espacios") {
            let Some(leido) = Espacio::leer(e) else { continue };
            match self.espacios.iter_mut().find(|x| x.id == leido.id) {
                Some(x) => {
                    if x.id == self.espacio {
                        self.cfg.tema = leido.tema.clone();
                    }
                    (x.nombre, x.icono, x.tema) = (leido.nombre, leido.icono, leido.tema);
                }
                None => self.espacios.push(leido),
            }
        }
        let temporales: Vec<u32> = self.espacios.iter().filter(|e| e.temporal).map(|e| e.id).collect();
        self.carpetas.retain(|c| temporales.contains(&c.espacio));
        self.carpetas.extend(lista(v, "carpetas").iter().filter_map(Carpeta::leer));

        let fuera: HashSet<u32> = self.pestanas.iter().filter(|p| self.se_guarda(p))
            .filter(|p| !lista(v, "pestanas").iter().any(|q| q["clave"] == p.clave)).map(|p| p.id).collect();
        for p in lista(v, "pestanas") {
            let espacio = id(&p["espacio"]).unwrap_or(primero);
            let activa = self.activa;
            let Some(q) = self.pestanas.iter_mut().find(|q| p["clave"] == q.clave) else {
                self.recuperar(p, espacio, id(&p["carpeta"]));
                continue;
            };
            (q.espacio, q.fija, q.despierta) = (espacio, p["fija"] == true, p["despierta"] == true);
            q.carpeta = id(&p["carpeta"]).filter(|_| q.fija);
            q.usada = q.usada.max(p["usada"].as_u64().unwrap_or(0));
            if p["origen"].is_string() {
                q.origen = (texto(&p["origen"]), texto(&p["origen_titulo"]));
            }
            if q.vista.is_none() && q.id != activa {
                let png = texto(&p["icono"]);
                if png != q.png {
                    (q.png, q.png_enviado) = (png, false);
                }
                if q.url != texto(&p["url"]) {
                    (q.url, q.png_sitio, q.png_intentos) = (texto(&p["url"]), None, 0);
                }
                (q.titulo, q.ruta) = (texto(&p["titulo"]), Ruta::leer(&p["ruta"]));
            }
        }

        // Los espacios que ya no están, con lo que quede en ellos.
        let sobra = |e: u32| !orden.contains(&e) && !temporales.contains(&e);
        for p in self.pestanas.iter_mut().filter(|p| sobra(p.espacio)) {
            (p.espacio, p.carpeta) = (primero, None);
        }
        if let Some(i) = self.pos(self.activa) {
            self.entrar(self.pestanas[i].espacio);
        }
        if sobra(self.espacio_fijo) {
            self.espacio_fijo = primero;
        }
        self.espacios.retain(|e| !sobra(e.id));
        self.espacios.sort_by_key(|e| orden.iter().position(|o| *o == e.id).unwrap_or(usize::MAX));
        let sitio = |p: &Pestana| lista(v, "pestanas").iter().position(|q| q["clave"] == p.clave).unwrap_or(usize::MAX);
        self.pestanas.sort_by_cached_key(sitio);
        self.ordenar();

        // La que se está viendo, al final: así no se pasa por otra que también se cierra.
        let mut fuera: Vec<u32> = fuera.into_iter().collect();
        fuera.sort_by_key(|id| *id == self.activa);
        for id in fuera {
            self.cerrar(id);
        }
        self.leer_parejas(v);
        self.colocar();
    }
}

#[cfg(test)]
mod tests {
    use super::{lista, normalizar, unir};
    use serde_json::{Value, json};

    fn p(clave: u64, url: &str, espacio: u32) -> Value {
        json!({"clave": clave, "url": url, "titulo": url, "espacio": espacio, "fija": false})
    }
    fn s(espacios: &[u32], pestanas: Vec<Value>) -> Value {
        normalizar(&json!({"espacio": 1, "espacios": espacios.iter().map(|i| json!({"id": i, "nombre": format!("E{i}")})).collect::<Vec<_>>(), "carpetas": [], "pestanas": pestanas}))
    }
    fn claves(v: &Value) -> Vec<u64> {
        lista(v, "pestanas").iter().filter_map(|p| p["clave"].as_u64()).collect()
    }

    #[test]
    fn cada_ventana_conserva_lo_de_la_otra() {
        let base = s(&[1, 2], vec![p(1, "a", 1), p(2, "b", 1), p(3, "c", 2)]);
        // Una cierra la 1 y abre la 10 tras la 2; la otra cierra la 3 y abre la 20 tras la 1.
        let mia = s(&[1, 2], vec![p(2, "b", 1), p(10, "x", 1), p(3, "c", 2)]);
        let suya = s(&[1, 2], vec![p(1, "a", 1), p(20, "y", 1), p(2, "b", 1)]);
        let r = unir(&base, &mia, &suya);
        assert_eq!(claves(&r), [20, 2, 10]);
        // Sin más cambios, la otra ventana llega a lo mismo y nadie vuelve a escribir.
        assert_eq!(unir(&suya, &suya, &r), r);
        assert_eq!(unir(&mia, &mia, &r), r);
    }

    #[test]
    fn el_orden_es_de_quien_mueve() {
        let base = s(&[1], vec![p(1, "a", 1), p(2, "b", 1), p(3, "c", 1)]);
        let movida = s(&[1], vec![p(3, "c", 1), p(1, "a", 1), p(2, "b", 1)]);
        let nueva = s(&[1], vec![p(1, "a", 1), p(9, "n", 1), p(2, "b", 1), p(3, "c", 1)]);
        assert_eq!(claves(&unir(&base, &movida, &nueva)), [3, 1, 9, 2]);
        assert_eq!(claves(&unir(&base, &nueva, &movida)), [3, 1, 9, 2]);
    }

    #[test]
    fn la_pagina_es_de_quien_navega() {
        let base = s(&[1], vec![p(1, "a", 1)]);
        let navega = s(&[1], vec![p(1, "b", 1)]);
        let mut titulo = base.clone();
        titulo["pestanas"][0]["titulo"] = json!("(3) a");
        // Un cambio de título en la página vieja no deshace la navegación.
        for r in [unir(&base, &titulo, &navega), unir(&base, &navega, &titulo)] {
            assert_eq!((&r["pestanas"][0]["url"], &r["pestanas"][0]["titulo"]), (&json!("b"), &json!("b")));
        }
        // La ventana que sigue en la página vieja no la vuelve a escribir.
        assert_eq!(unir(&base, &base, &navega), navega);
    }

    #[test]
    fn la_temporal_no_toca_donde_se_quedo_la_otra() {
        let mut suya = s(&[1], vec![p(1, "a", 1)]);
        suya["pestanas"][0]["activa"] = json!(true);
        let base = json!({"espacios": suya["espacios"], "carpetas": [], "pestanas": [p(1, "a", 1)]});
        let mut mia = base.clone();
        mia["pestanas"].as_array_mut().unwrap().push(p(2, "b", 1));
        let r = unir(&base, &mia, &suya);
        assert!(r["espacio"] == 1 && r["pestanas"][0]["activa"] == true && claves(&r) == [1, 2]);
    }

    #[test]
    fn espacios_borrados_a_la_vez() {
        let base = s(&[1, 2], vec![p(1, "a", 1), p(2, "b", 2)]);
        // Una borra el 2 y pasa su pestaña al 1; la otra abre una en el 2.
        let mia = s(&[1], vec![p(1, "a", 1), p(2, "b", 1)]);
        let suya = s(&[1, 2], vec![p(1, "a", 1), p(2, "b", 2), p(3, "c", 2)]);
        let r = unir(&base, &mia, &suya);
        assert_eq!((lista(&r, "espacios").len(), claves(&r)), (1, vec![1, 2, 3]));
        assert!(lista(&r, "pestanas").iter().all(|p| p["espacio"] == 1));
        // Nunca se queda sin ninguno ni pierde pestañas.
        let otra = s(&[2], vec![p(1, "a", 2), p(2, "b", 2)]);
        let r = unir(&base, &mia, &otra);
        assert_eq!((lista(&r, "espacios").len(), claves(&r)), (1, vec![1, 2]));
    }

    #[test]
    fn sesiones_antiguas() {
        let v = json!({"espacios": [{"id": 1}, {"id": 1}], "carpetas": [{"id": 5, "espacio": 1}],
            "pestanas": [{"url": "a", "espacio": 7, "carpeta": 5}, {"url": "a", "espacio": 1, "carpeta": 6}, {"url": ""}]});
        let r = normalizar(&v);
        assert_eq!(r, normalizar(&v));
        assert_eq!(r, normalizar(&r));
        assert!(claves(&r).len() == 2 && claves(&r)[0] != claves(&r)[1] && lista(&r, "espacios").len() == 1);
        assert!(r["pestanas"][0]["espacio"] == 1 && r["pestanas"][0]["carpeta"] == 5 && r["pestanas"][1]["carpeta"].is_null());
        assert_eq!(claves(&normalizar(&json!([{"url": "a"}, {"url": "b"}]))).len(), 2);
        assert!(claves(&normalizar(&Value::Null)).is_empty());
    }
}
