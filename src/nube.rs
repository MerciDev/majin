//! Sincronización sin servidor: cada equipo deja un archivo cifrado en una carpeta de la nube del usuario y lee los demás.
//!
//! Un equipo solo escribe el suyo, así que nunca chocan. De cada dato vale el cambio más reciente, y lo borrado se apunta
//! para que no vuelva. Las contraseñas van con otra llave, que solo se guarda dentro de la caja fuerte.
use crate::{App, Ev, claves::{self, Dentro, Entrada, Llave}, config, espacios::{Carpeta, Espacio}, marcadores::Marcador, notas, sesion, sistema};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs::{self, File},
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use zeroize::Zeroizing;

/// Ajustes propios de cada equipo.
const DE_AQUI: [&str; 17] = ["webs", "actualizar", "vpn_salida", "derecha", "ocultar", "arriba", "contraida", "ancho", "pantallas", "gpu", "ram_mb", "max_vivas", "minutos", "reserva_mb", "tema", "vpn", "bajadas_carpeta"];
const CADA: Duration = Duration::from_secs(5);
/// Las pestañas abiertas cambian a cada rato: se cuentan con más calma.
const CADA_ABIERTAS: Duration = Duration::from_secs(60);
const TOPE: u64 = 64 << 20;

type Locales = BTreeMap<String, Value>;

#[derive(Clone, PartialEq, Debug)]
struct Dato {
    /// Nada, si se ha borrado. No caduca: el archivo de un equipo que ya no se usa lo traería de vuelta.
    v: Value,
    /// Cuándo y en qué equipo cambió.
    t: u64,
    d: String,
}

#[derive(Default, Clone)]
struct Mapa {
    datos: BTreeMap<String, Dato>,
    /// Huella de lo que había aquí la última vez: lo que difiera lo ha cambiado este equipo.
    base: BTreeMap<String, String>,
}

fn huella(v: &Value) -> String {
    Sha256::digest(v.to_string().as_bytes())[..8].iter().map(|b| format!("{b:02x}")).collect()
}

fn ahora() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

impl Mapa {
    fn leer(v: &Value) -> Self {
        let mut m = Self::default();
        m.mezclar(&v["datos"]);
        m.base = v["base"].as_object().into_iter().flatten().filter_map(|(k, h)| Some((k.clone(), h.as_str()?.into()))).collect();
        m
    }

    fn json_datos(&self) -> Value {
        self.datos.iter().map(|(k, x)| (k.clone(), json!([x.t, x.d, x.v]))).collect::<Map<_, _>>().into()
    }

    fn json(&self) -> Value {
        json!({"datos": self.json_datos(), "base": self.base})
    }

    fn vivos<'a>(&'a self, de: &'a str) -> impl Iterator<Item = (&'a str, &'a Value)> {
        self.datos.iter().filter(|(_, x)| !x.v.is_null()).filter_map(move |(k, x)| Some((k.strip_prefix(de)?, &x.v)))
    }

    fn vivo(&self, k: &str) -> Option<&Value> {
        self.datos.get(k).map(|x| &x.v).filter(|v| !v.is_null())
    }

    /// Apunta lo que ha cambiado aquí desde la última vez. Lo de `saltar` no se ha podido leer: no significa que se haya borrado.
    fn apuntar(&mut self, local: &Locales, saltar: &[&str], aparato: &str, hora: u64) -> bool {
        // Con el reloj atrasado, lo de aquí sigue siendo lo último.
        let t = hora.max(self.datos.values().map(|x| x.t.saturating_add(1)).max().unwrap_or(0));
        let mut cambia = false;
        for (k, v) in local {
            let h = huella(v);
            if self.base.get(k) != Some(&h) {
                if self.vivo(k) != Some(v) {
                    self.datos.insert(k.clone(), Dato { v: v.clone(), t, d: aparato.into() });
                    cambia = true;
                }
                self.base.insert(k.clone(), h);
            }
        }
        let faltan: Vec<String> = self.base.keys().filter(|k| !local.contains_key(*k) && !saltar.iter().any(|s| k.starts_with(s))).cloned().collect();
        for k in faltan {
            self.base.remove(&k);
            if self.vivo(&k).is_some() {
                self.datos.insert(k, Dato { v: Value::Null, t, d: aparato.into() });
                cambia = true;
            }
        }
        cambia
    }

    /// Al unirse a otros equipos, lo de aquí solo cuenta donde no hay nada.
    fn sumar(&mut self, local: &Locales, aparato: &str) {
        for (k, v) in local {
            self.datos.entry(k.clone()).or_insert_with(|| Dato { v: v.clone(), t: 1, d: aparato.into() });
        }
    }

    /// Toma lo más reciente de otro equipo y dice qué ha cambiado.
    fn mezclar(&mut self, datos: &Value) -> Vec<String> {
        let mut cambios = vec![];
        for (k, x) in datos.as_object().into_iter().flatten() {
            let (Some(t), Some(d)) = (x[0].as_u64(), x[1].as_str()) else { continue };
            if k.len() > 100 || self.datos.get(k).is_some_and(|y| (y.t, y.d.as_str()) >= (t, d)) {
                continue;
            }
            let v = x[2].clone();
            if self.datos.get(k).map_or(&Value::Null, |y| &y.v) != &v {
                cambios.push(k.clone());
            }
            self.datos.insert(k.clone(), Dato { v, t, d: d.into() });
        }
        cambios
    }

    /// Lo que hay aquí ahora es el punto de partida, aunque algo no se haya podido aplicar.
    fn fijar(&mut self, local: &Locales, saltar: &[&str]) {
        self.base.retain(|k, _| saltar.iter().any(|s| k.starts_with(s)));
        self.base.extend(local.iter().map(|(k, v)| (k.clone(), huella(v))));
    }
}

/// De la llave común salen dos: con la de todo no se llega a la de las contraseñas.
fn derivada(comun: &Llave, uso: &str) -> Llave {
    let mut h = Sha256::new();
    h.update(uso.as_bytes());
    h.update(&comun[..]);
    Zeroizing::new(h.finalize().into())
}

fn llave_datos(comun: &Llave) -> Llave {
    derivada(comun, "majin:nube:datos:1")
}

fn llave_claves(comun: &Llave) -> Llave {
    derivada(comun, "majin:nube:claves:1")
}

fn sellar(k: &Llave, uso: &str, id: &str, v: &Value) -> String {
    let t = Zeroizing::new(v.to_string());
    claves::hex(&claves::cifrar(k, &format!("majin:nube:{uso}:1:{id}"), t.as_bytes()))
}

fn abrir(k: &Llave, uso: &str, id: &str, v: &Value) -> Option<Value> {
    let claro = claves::descifrar(k, &format!("majin:nube:{uso}:1:{id}"), &claves::deshex(v)?)?;
    serde_json::from_slice(&claro).ok()
}

type Sello = (Option<SystemTime>, u64);

/// Por cada archivo leído, cómo estaba y de qué equipo es.
type Vistos = HashMap<PathBuf, (Sello, String)>;

#[derive(Default)]
pub struct Carpetada {
    /// Los que han cambiado desde la última vez.
    leidos: Vec<(PathBuf, Sello, Value)>,
    todos: BTreeSet<PathBuf>,
}

fn leer_carpeta(dir: &Path, vistos: &Vistos) -> Option<Carpetada> {
    let todos: BTreeSet<PathBuf> = fs::read_dir(dir).ok()?.flatten().map(|a| a.path()).filter(|a| a.extension().is_some_and(|e| e == "majin")).collect();
    let leidos = todos.iter().filter_map(|a| {
        let m = fs::metadata(a).ok()?;
        let sello = (m.modified().ok(), m.len());
        if m.len() > TOPE || vistos.get(a).is_some_and(|v| v.0 == sello) {
            return None;
        }
        // A medio bajar no se entiende: se mira otra vez.
        let v = config::leer_json(a);
        (v["majin"] == 1 && v["id"].is_string()).then_some((a.clone(), sello, v))
    }).collect();
    Some(Carpetada { leidos, todos })
}

/// Las carpetas que las nubes de siempre dejan en el equipo.
fn nube_del_equipo() -> Option<PathBuf> {
    let casa = std::env::home_dir()?;
    let mut l: Vec<PathBuf> = ["OneDrive", "OneDriveConsumer"].iter().filter_map(|v| std::env::var_os(v)).map(PathBuf::from).collect();
    l.extend(["OneDrive", "iCloudDrive", "Google Drive", "Mi unidad", "Dropbox", "Library/Mobile Documents/com~apple~CloudDocs"].map(|c| casa.join(c)));
    l.into_iter().find(|d| d.is_dir()).map(|d| d.join("Majin"))
}

fn nombre_equipo() -> String {
    let n = std::env::var("COMPUTERNAME").ok().or_else(|| {
        let s = std::process::Command::new("hostname").output().ok()?;
        String::from_utf8(s.stdout).ok()
    });
    n.map(|n| n.trim().trim_end_matches(".local").chars().take(40).collect::<String>()).filter(|n| !n.is_empty()).unwrap_or_else(|| "Equipo".into())
}

#[derive(Default)]
pub struct Nube {
    /// Solo una ventana se ocupa.
    turno: Option<File>,
    carpeta: Option<PathBuf>,
    propuesta: Option<PathBuf>,
    /// Este equipo.
    id: String,
    /// La llave común, envuelta con la contraseña: va en cada archivo para que otro equipo pueda unirse.
    sobre: Value,
    llave: Option<Llave>,
    mapa: Mapa,
    /// Los demás equipos, y sus contraseñas tal como llegan.
    equipos: BTreeMap<String, Value>,
    suyas: BTreeMap<String, Value>,
    con_claves: bool,
    /// La de las contraseñas, hasta que se pueda guardar en la caja.
    para_caja: Option<Llave>,
    mias: String,
    caja_vista: Option<SystemTime>,
    caja_toca: bool,
    pide_clave: bool,
    vistos: Vistos,
    /// Equipos que van con otra llave.
    ajenos: BTreeSet<String>,
    ocupada: bool,
    /// Aquí se ha perdido la sesión o los ajustes: vale lo de la nube, y no cuenta como borrado.
    rehacer: bool,
    proxima: Option<Instant>,
    escrito: String,
    escritas: (String, Option<Instant>),
    aviso: &'static str,
}

pub enum Recado {
    /// Se ha entrado con la contraseña: carpeta, llave común, su sobre, lo que había y si es la primera vez.
    Dentro(Result<(PathBuf, Llave, Value, Vec<Value>, bool), &'static str>),
    /// Lo leído, lo que se ha escrito y si la carpeta sigue ahí.
    Llega(Option<Carpetada>, Option<(String, String)>, bool),
}

/// Con la contraseña, la llave de los equipos que ya hay; si no hay ninguno, una nueva.
fn entrar(dir: &Path, clave: &str, mio: Option<Value>) -> Result<(PathBuf, Llave, Value, Vec<Value>, bool), &'static str> {
    fs::create_dir_all(dir).map_err(|_| "carpeta")?;
    let c = leer_carpeta(dir, &Vistos::new()).ok_or("carpeta")?;
    let falta = c.leidos.len() < c.todos.len();
    let l: Vec<Value> = c.leidos.into_iter().map(|x| x.2).collect();
    // El de aquí, el último: si hay equipos con otra llave, se trata de juntarse con ellos.
    let mut sobres: Vec<Value> = vec![];
    for s in l.iter().map(|v| &v["sobre"]).filter(|s| Some(*s) != mio.as_ref()).chain(&mio) {
        if !sobres.contains(s) {
            sobres.push(s.clone());
        }
    }
    for sobre in &sobres {
        if let Some(k) = claves::abrir_sobre(clave, sobre) {
            return Ok((dir.into(), k, sobre.clone(), l, false));
        }
    }
    // Con otro equipo a medio bajar no se estrena llave: serían dos sincronizaciones distintas.
    if falta {
        return Err("bajando");
    }
    if !sobres.is_empty() {
        return Err("mal");
    }
    if clave.chars().count() < claves::MAESTRA_MIN {
        return Err("corta");
    }
    let k = Llave::new(claves::azar());
    let sobre = claves::sobre(clave, &k).ok_or("carpeta")?;
    Ok((dir.into(), k, sobre, vec![], true))
}

fn numero(v: &Value) -> Option<u32> {
    v.as_u64().and_then(|n| n.try_into().ok())
}

/// Pone en orden según una lista de identificadores; lo que no esté en ella, detrás y como estaba.
fn en_orden<T>(l: &mut [T], orden: Option<&Value>, id: impl Fn(&T) -> String) {
    let sitios: HashMap<&str, usize> = orden.and_then(Value::as_array).into_iter().flatten().enumerate().filter_map(|(i, x)| Some((x.as_str()?, i))).collect();
    l.sort_by_key(|x| sitios.get(id(x).as_str()).copied().unwrap_or(usize::MAX));
}

fn entrada_json(e: &Entrada) -> Value {
    json!({"nombre": e.nombre, "webs": e.webs, "usuario": e.usuario, "clave": *e.clave})
}

fn entrada_leer(uid: &str, v: &Value) -> Entrada {
    let t = |v: &Value| v.as_str().unwrap_or("").to_string();
    Entrada {
        uid: uid.into(), nombre: t(&v["nombre"]), webs: v["webs"].as_array().into_iter().flatten().map(t).collect(),
        usuario: t(&v["usuario"]), clave: Zeroizing::new(t(&v["clave"])), subir: false, accesos: vec![],
    }
}

/// Mezcla las contraseñas de la caja con las de los demás. `nuevo` es que la caja se une ahora.
fn mezclar_claves(mapa: &mut Mapa, lista: &mut Vec<Entrada>, suyas: &[Value], nuevo: bool, yo: &str, hora: u64) -> (bool, bool) {
    let locales = |l: &[Entrada]| -> Locales { l.iter().filter(|e| !e.subir).map(|e| (format!("s/{}", e.uid), entrada_json(e))).collect() };
    let mut mio = !nuevo && mapa.apuntar(&locales(lista), &[], yo, hora);
    let mut cambios: Vec<String> = suyas.iter().flat_map(|s| mapa.mezclar(s)).collect();
    if nuevo {
        // La misma cuenta en los dos equipos no se repite.
        for e in lista.iter_mut().filter(|e| !e.subir && !mapa.datos.contains_key(&format!("s/{}", e.uid))) {
            let igual = mapa.vivos("s/").find(|(_, v)| **v == entrada_json(e)).map(|(uid, _)| uid.to_string());
            e.uid = igual.unwrap_or_else(|| e.uid.clone());
        }
        let mut vistas = std::collections::HashSet::new();
        lista.retain(|e| vistas.insert(e.uid.clone()));
        mapa.sumar(&locales(lista), yo);
        cambios = mapa.datos.keys().cloned().collect();
        mio = true;
    }
    for k in &cambios {
        let Some(uid) = k.strip_prefix("s/") else { continue };
        let i = lista.iter().position(|e| e.uid == uid);
        match (mapa.vivo(k), i) {
            (Some(v), Some(i)) if !lista[i].subir => lista[i] = entrada_leer(uid, v),
            (Some(v), None) => lista.push(entrada_leer(uid, v)),
            (None, Some(i)) if !lista[i].subir => _ = lista.remove(i),
            _ => {}
        }
    }
    mapa.fijar(&locales(lista), &[]);
    (mio, !cambios.is_empty())
}

impl App {
    /// Al arrancar, y en las ventanas que no se ocupan solo para enseñar cómo va.
    pub fn abrir_nube(&mut self) {
        let v = config::leer_json(&self.datos.join("nube.json"));
        let n = &mut self.nube;
        n.id = claves::hex(&claves::azar::<8>());
        let llave = claves::deshex(&v["llave"]).and_then(|d| sistema::cuenta(&d, false)).and_then(|d| claves::como_llave(&d));
        if let (Some(dir), Some(k)) = (v["carpeta"].as_str(), llave) {
            (n.carpeta, n.llave, n.sobre, n.mapa) = (Some(dir.into()), Some(k), v["sobre"].clone(), Mapa::leer(&v["mapa"]));
            (n.con_claves, n.mias) = (v["con_claves"] == true, v["mias"].as_str().unwrap_or("").into());
            // La llave solo se abre en este equipo: una copia en otro no se hace pasar por él.
            n.id = v["id"].as_str().map_or(std::mem::take(&mut n.id), Into::into);
            n.caja_toca = true;
            n.rehacer = !sesion::vale(&config::leer_json(&self.datos.join("sesion.json"))) || !config::leer_json(&self.datos.join("config.json")).is_object();
        }
    }

    fn guardar_nube(&mut self) {
        let n = &self.nube;
        let Some((dir, k)) = n.carpeta.as_ref().zip(n.llave.as_ref()) else { return };
        let Some(llave) = sistema::cuenta(&k[..], true) else { return };
        let v = json!({"id": n.id, "carpeta": dir, "sobre": n.sobre, "llave": claves::hex(&llave), "mapa": n.mapa.json(), "con_claves": n.con_claves, "mias": n.mias});
        config::escribir(&self.datos.join("nube.json"), &v);
    }

    pub fn json_nube(&self) -> Value {
        let n = &self.nube;
        let claves = match (n.con_claves, self.llave_caja().is_some()) {
            (false, _) => "no",
            (true, false) => "cerrada",
            (true, true) if n.pide_clave => "pide",
            _ => "si",
        };
        let equipos: Vec<Value> = n.equipos.iter().map(|(id, e)| json!({"id": id, "nombre": e["nombre"], "hora": e["hora"], "abiertas": e["abiertas"].as_array().map_or(0, Vec::len)})).collect();
        json!({
            "activa": n.llave.is_some(), "carpeta": n.carpeta.as_ref().or(n.propuesta.as_ref()), "claves": claves, "equipos": equipos,
            "aviso": if n.aviso.is_empty() && !n.ajenos.is_empty() { "otra" } else { n.aviso }, "ocupada": n.ocupada && n.llave.is_none(), "aqui": self.sesion && (n.turno.is_some() || n.llave.is_none()), "nombre": nombre_equipo(),
        })
    }

    /// Todo lo que se comparte, tal como está aquí, y lo que no se ha podido leer.
    fn locales(&mut self) -> (Locales, Vec<&'static str>) {
        let mut l = Locales::new();
        for (k, v) in self.cfg.json().as_object().into_iter().flatten().filter(|(k, _)| !DE_AQUI.contains(&k.as_str())) {
            // Dentro de una lista, porque los hay sin valor y eso no es borrarlos.
            l.insert(format!("c/{k}"), json!([v]));
        }
        // De una en una, para que un cambio en una web no pise los de otra.
        l.extend(self.cfg.webs.iter().map(|(s, w)| (format!("w/{s}"), w.clone())));
        self.marcadores_al_dia();
        let mut saltar = if self.sin_marcadores() { vec!["m/", "om"] } else { vec![] };
        for m in &self.marcadores.lista {
            l.insert(format!("m/{}", m.id), json!({"url": m.url, "titulo": m.titulo, "carpeta": m.carpeta}));
        }
        if !saltar.contains(&"om") {
            l.insert("om".into(), self.marcadores.lista.iter().map(|m| m.id.as_str()).collect());
        }
        self.notas_al_dia();
        if self.sin_notas() {
            saltar.push("n/");
        }
        l.extend(self.notas.lista.iter().map(|(id, t)| (format!("n/{id}"), json!(t))));
        let orden = |v: Vec<String>| json!(v);
        let espacios: Vec<&Espacio> = self.espacios.iter().filter(|e| !e.temporal).collect();
        for e in &espacios {
            l.insert(format!("e/{}", e.id), json!({"nombre": e.nombre, "icono": e.icono, "tema": e.tema}));
        }
        l.insert("oe".into(), orden(espacios.iter().map(|e| e.id.to_string()).collect()));
        let carpetas: Vec<&Carpeta> = self.carpetas.iter().filter(|c| !self.es_temporal(c.espacio)).collect();
        for c in &carpetas {
            l.insert(format!("k/{}", c.id), json!({"nombre": c.nombre, "espacio": c.espacio}));
        }
        l.insert("ok".into(), orden(carpetas.iter().map(|c| c.id.to_string()).collect()));
        let fijas: Vec<_> = self.pestanas.iter().filter(|p| p.fija && self.se_guarda(p)).collect();
        for p in &fijas {
            l.insert(format!("p/{}", p.clave), json!({"url": p.origen.0, "titulo": p.origen.1, "espacio": p.espacio, "carpeta": p.carpeta, "despierta": p.despierta}));
        }
        l.insert("op".into(), orden(fijas.iter().map(|p| p.clave.to_string()).collect()));
        (l, saltar)
    }

    /// No hay archivo o no se entiende, que no es lo mismo que haberlos quitado todos.
    fn sin_marcadores(&self) -> bool {
        self.marcadores.lista.is_empty() && config::leer_json(&self.datos.join("marcadores.json")).is_null()
    }

    /// Las pestañas normales no se mezclan: cada equipo ve las de los demás.
    fn abiertas(&self) -> Value {
        let l = self.pestanas.iter().filter(|p| !p.fija && p.url.starts_with("http") && self.se_guarda(p));
        l.take(500).map(|p| json!({"url": p.url, "titulo": p.titulo, "espacio": self.espacios.iter().find(|e| e.id == p.espacio).map(|e| &e.nombre)})).collect()
    }

    /// En cada pulso.
    pub fn mirar_nube(&mut self) {
        if !self.sesion || self.espera.is_some() || self.nube.llave.is_none() {
            return;
        }
        if self.nube.turno.is_none() {
            self.nube.turno = sistema::abrir_solo(&self.datos.join("nube.lock"));
            if self.nube.turno.is_none() {
                return;
            }
        }
        if self.nube.ocupada || self.nube.proxima.is_some_and(|t| Instant::now() < t) {
            return;
        }
        self.nube.proxima = Some(Instant::now() + CADA);
        self.marcadores_al_dia();
        let perdidos = self.nube.mapa.vivos("m/").next().is_some() && self.sin_marcadores();
        if std::mem::take(&mut self.nube.rehacer) || perdidos {
            self.juntar_nube();
        }
        let cambia = self.apuntar_nube();
        self.claves_nube();
        if cambia {
            self.guardar_nube();
        }
        let abiertas = self.abiertas();
        let n = &mut self.nube;
        let (Some(dir), Some(k)) = (n.carpeta.clone(), n.llave.as_ref()) else { return };
        let (datos, suyas) = (huella(&json!([n.mapa.json_datos(), n.mias, n.sobre])), huella(&abiertas));
        let toca = n.escrito != datos || (n.escritas.0 != suyas && n.escritas.1.is_none_or(|t| t.elapsed() > CADA_ABIERTAS));
        let archivo = toca.then(|| {
            let dentro = json!({"nombre": nombre_equipo(), "hora": ahora(), "abiertas": abiertas, "datos": n.mapa.json_datos()});
            json!({"majin": 1, "id": n.id, "sobre": n.sobre, "datos": sellar(k, "datos", &n.id, &dentro), "claves": n.mias})
        });
        n.ocupada = true;
        let (vistos, ruta, proxy) = (n.vistos.clone(), dir.join(format!("{}.majin", n.id)), self.proxy.clone());
        // La nube puede tardar en traer un archivo.
        std::thread::spawn(move || {
            let escrito = archivo.map(|v| config::escribir(&ruta, &v));
            let leidos = leer_carpeta(&dir, &vistos);
            let bien = leidos.is_some() && escrito != Some(false);
            let _ = proxy.send_event(Ev::Nube(Recado::Llega(leidos, escrito.filter(|e| *e).map(|_| (datos, suyas)), bien)));
        });
    }

    fn apuntar_nube(&mut self) -> bool {
        let (l, saltar) = self.locales();
        self.nube.mapa.apuntar(&l, &saltar, &self.nube.id, ahora())
    }

    pub fn llega_nube(&mut self, r: Recado) {
        self.nube.ocupada = false;
        match r {
            Recado::Dentro(Err(e)) => self.nube.aviso = e,
            Recado::Dentro(Ok((dir, comun, sobre, archivos, primera))) => self.unirse(dir, comun, sobre, archivos, primera),
            Recado::Llega(leidos, escrito, bien) => {
                let Some(k) = self.nube.llave.clone() else {
                    // Se ha desactivado mientras se escribía.
                    if let Some(d) = &self.nube.propuesta {
                        let _ = fs::remove_file(d.join(format!("{}.majin", self.nube.id)));
                    }
                    return;
                };
                self.nube.aviso = if bien { "" } else { "carpeta" };
                if let Some((datos, abiertas)) = escrito {
                    (self.nube.escrito, self.nube.escritas) = (datos, (abiertas, Some(Instant::now())));
                }
                let mut nuevos = vec![];
                if let Some(c) = leidos {
                    for (ruta, sello, v) in c.leidos {
                        self.nube.vistos.insert(ruta, (sello, v["id"].as_str().unwrap_or("").into()));
                        nuevos.extend(self.leer_equipo(&k, &v));
                    }
                    // Los que se han desactivado ya no salen.
                    let n = &mut self.nube;
                    n.vistos.retain(|a, _| c.todos.contains(a));
                    let quedan: BTreeSet<String> = n.vistos.values().map(|v| v.1.clone()).collect();
                    n.equipos.retain(|id, _| quedan.contains(id));
                    n.suyas.retain(|id, _| quedan.contains(id));
                    n.ajenos.retain(|id| quedan.contains(id));
                }
                if !nuevos.is_empty() {
                    self.apuntar_nube();
                    let cambios: Vec<String> = nuevos.iter().flat_map(|d| self.nube.mapa.mezclar(d)).collect();
                    if !cambios.is_empty() {
                        self.aplicar_nube(&cambios);
                    }
                    self.guardar_nube();
                }
                self.claves_nube();
            }
        }
        self.pintar();
    }

    /// Apunta un equipo y da sus datos; si va con otra llave, hay que volver a poner la contraseña.
    fn leer_equipo(&mut self, k: &Llave, v: &Value) -> Option<Value> {
        let id = v["id"].as_str()?;
        let Some(mut d) = abrir(k, "datos", id, &v["datos"]) else {
            if id != self.nube.id {
                self.nube.ajenos.insert(id.into());
            }
            return None;
        };
        self.nube.ajenos.remove(id);
        let datos = d["datos"].take();
        if id != self.nube.id {
            d["abiertas"] = d["abiertas"].as_array().into_iter().flatten().filter(|p| p["url"].as_str().is_some_and(|u| u.starts_with("http"))).cloned().collect();
            self.nube.equipos.insert(id.into(), d);
            if self.nube.suyas.insert(id.into(), v["claves"].clone()) != Some(v["claves"].clone()) {
                self.nube.caja_toca = true;
            }
        }
        Some(datos)
    }

    fn unirse(&mut self, dir: PathBuf, comun: Llave, sobre: Value, archivos: Vec<Value>, primera: bool) {
        let k = llave_datos(&comun);
        let n = &mut self.nube;
        // Ya se estaba: solo hacía falta la llave de las contraseñas.
        if n.llave.as_ref() == Some(&k) {
            (n.para_caja, n.caja_toca, n.aviso) = (Some(llave_claves(&comun)), true, "");
            return self.claves_nube();
        }
        (n.equipos, n.suyas, n.mapa, n.vistos, n.ajenos) = Default::default();
        (n.escrito, n.escritas, n.aviso, n.mias) = Default::default();
        (n.carpeta, n.sobre, n.llave) = (Some(dir), sobre, Some(k.clone()));
        (n.para_caja, n.caja_toca, n.pide_clave) = (Some(llave_claves(&comun)), true, false);
        n.con_claves = self.llavero.disco.0;
        if primera {
            self.apuntar_nube();
        } else {
            for v in &archivos {
                if let Some(d) = self.leer_equipo(&k, v) {
                    self.nube.mapa.mezclar(&d);
                }
            }
            self.juntar_nube();
        }
        self.guardar_nube();
    }

    /// Une lo de aquí con lo de la nube, sin que nada cuente como cambiado ni borrado aquí.
    fn juntar_nube(&mut self) {
        self.casar();
        let (l, _) = self.locales();
        let mias = self.notas.lista.clone();
        self.nube.mapa.sumar(&l, &self.nube.id);
        let todo: Vec<String> = self.nube.mapa.datos.keys().cloned().collect();
        self.aplicar_nube(&todo);
        // Dos notas del mismo espacio se juntan; sale de aquí como un cambio más.
        for (id, t) in mias {
            let junta = self.notas.lista.get(&id).map_or(t.clone(), |otra| notas::juntar(otra, &t));
            self.poner_nota(id, &junta);
        }
    }

    /// Antes de juntarse: lo que es lo mismo en los dos sitios pasa a llamarse igual, y lo distinto, distinto.
    fn casar(&mut self) {
        self.marcadores_al_dia();
        self.notas_al_dia();
        let m = &self.nube.mapa;
        let igual = |a: &str, b: &Value| b.as_str().is_some_and(|b| a.to_lowercase() == b.to_lowercase());
        let mut nuevo: HashMap<u32, u32> = HashMap::new();
        for e in self.espacios.iter_mut().filter(|e| !e.temporal) {
            let suyo = m.vivos("e/").find(|(id, v)| igual(&e.nombre, &v["nombre"]) && !nuevo.values().any(|n| n.to_string() == *id)).and_then(|(id, _)| id.parse().ok());
            let id = suyo.unwrap_or_else(|| if m.datos.contains_key(&format!("e/{}", e.id)) { sesion::azar() as u32 } else { e.id });
            nuevo.insert(e.id, id);
            e.id = id;
        }
        let espacio = |id: u32| nuevo.get(&id).copied().unwrap_or(id);
        self.notas.lista = std::mem::take(&mut self.notas.lista).into_iter().map(|(id, t)| (espacio(id), t)).collect();
        (self.espacio, self.espacio_fijo) = (espacio(self.espacio), espacio(self.espacio_fijo));
        let mut carpetas: HashMap<u32, u32> = HashMap::new();
        for c in &mut self.carpetas {
            c.espacio = espacio(c.espacio);
            let suya = m.vivos("k/").find(|(id, v)| igual(&c.nombre, &v["nombre"]) && v["espacio"] == c.espacio && !carpetas.values().any(|n| n.to_string() == *id)).and_then(|(id, _)| id.parse().ok());
            let id = suya.unwrap_or_else(|| if m.datos.contains_key(&format!("k/{}", c.id)) { sesion::azar() as u32 } else { c.id });
            carpetas.insert(c.id, id);
            c.id = id;
        }
        let mut usadas: Vec<u64> = self.pestanas.iter().map(|p| p.clave).collect();
        for p in &mut self.pestanas {
            (p.espacio, p.carpeta) = (espacio(p.espacio), p.carpeta.map(|c| carpetas.get(&c).copied().unwrap_or(c)));
            if !p.fija || m.datos.contains_key(&format!("p/{}", p.clave)) {
                continue;
            }
            let suya = m.vivos("p/").filter(|(_, v)| v["url"] == p.origen.0.as_str() && v["espacio"] == p.espacio).find_map(|(c, _)| c.parse().ok().filter(|c| !usadas.contains(c)));
            if let Some(c) = suya {
                usadas.push(c);
                p.clave = c;
            }
        }
        for x in &mut self.marcadores.lista {
            if let Some((id, _)) = m.vivos("m/").find(|(_, v)| v["url"] == x.url.as_str()) {
                x.id = id.into();
            }
        }
        let mut vistos = std::collections::HashSet::new();
        self.marcadores.lista.retain(|x| vistos.insert(x.id.clone()));
        self.marcadores.escribir(&self.datos);
        if !self.notas.lista.is_empty() {
            self.escribir_notas();
        }
        self.guardar = true;
    }

    fn aplicar_nube(&mut self, cambios: &[String]) {
        let toca = |l: &[&str]| cambios.iter().any(|k| l.iter().any(|p| k.starts_with(p)));
        let (antes, _) = self.locales();
        let ajustes: Map<String, Value> = cambios.iter().filter_map(|k| {
            let v = self.nube.mapa.vivo(k).filter(|v| antes.get(k) != Some(*v))?;
            let k = k.strip_prefix("c/").filter(|k| !DE_AQUI.contains(k))?;
            Some((k.into(), v[0].clone()))
        }).collect();
        if !ajustes.is_empty() {
            self.ajustar(&ajustes.into(), Some(""));
        }
        if toca(&["w/"]) {
            let webs: Map<String, Value> = self.nube.mapa.vivos("w/").map(|(s, w)| (s.to_string(), w.clone())).collect();
            if webs != self.cfg.webs {
                self.ajustar(&json!({"webs": webs}), Some(""));
            }
        }
        if toca(&["n/"]) {
            let l = self.nube.mapa.vivos("n/").filter_map(|(id, t)| Some((id.parse().ok()?, t.as_str()?.to_string()))).collect();
            if l != self.notas.lista {
                self.notas.lista = l;
                self.escribir_notas();
                self.ver_nota();
            }
        }
        if toca(&["m/", "om"]) {
            let habia: HashMap<String, usize> = self.marcadores.lista.iter().enumerate().map(|(i, m)| (m.id.clone(), i)).collect();
            let mut l: Vec<Marcador> = self.nube.mapa.vivos("m/").filter_map(|(id, v)| Marcador::leer(id, v)).collect();
            l.sort_by_key(|m| habia.get(&m.id).copied().unwrap_or(usize::MAX));
            en_orden(&mut l, self.nube.mapa.vivo("om"), |m| m.id.clone());
            self.marcadores.lista = l;
            self.marcadores.escribir(&self.datos);
            self.ver_marcadores();
        }
        if toca(&["e/", "k/", "p/", "oe", "ok", "op"]) {
            let v = self.sesion_de_nube();
            if v["espacios"].as_array().is_some_and(|l| !l.is_empty()) {
                self.aplicar(&v);
                self.guardar = true;
            }
        }
        let (l, saltar) = self.locales();
        self.nube.mapa.fijar(&l, &saltar);
    }

    /// La sesión de aquí con los espacios, carpetas y fijadas de todos.
    fn sesion_de_nube(&self) -> Value {
        let (m, mut v) = (&self.nube.mapa, self.json_sesion());
        let con_id = |id: &str, x: &Value| Some((numero(&json!(id.parse::<u64>().ok()?))?, x.clone()));
        let mut espacios: Vec<(u32, Value)> = m.vivos("e/").filter_map(|(id, x)| con_id(id, x)).collect();
        en_orden(&mut espacios, m.vivo("oe"), |e| e.0.to_string());
        let mut carpetas: Vec<(u32, Value)> = m.vivos("k/").filter_map(|(id, x)| con_id(id, x)).collect();
        en_orden(&mut carpetas, m.vivo("ok"), |c| c.0.to_string());
        for (id, x) in &mut carpetas {
            x["abierta"] = json!(self.carpetas.iter().find(|c| c.id == *id).is_none_or(|c| c.abierta));
        }
        let juntar = |l: Vec<(u32, Value)>| -> Value { l.into_iter().map(|(id, mut x)| { x["id"] = json!(id); x }).collect() };
        (v["espacios"], v["carpetas"]) = (juntar(espacios), juntar(carpetas));

        let mias: Vec<Value> = v["pestanas"].as_array().cloned().unwrap_or_default();
        let mut fijas: Vec<Value> = m.vivos("p/").filter_map(|(clave, x)| {
            let (clave, url) = (clave.parse::<u64>().ok()?, x["url"].as_str().filter(|u| !u.is_empty())?);
            let mut p = mias.iter().find(|p| p["clave"] == clave).cloned().unwrap_or_else(|| json!({"clave": clave, "url": url, "titulo": x["titulo"], "icono": ""}));
            (p["fija"], p["origen"], p["origen_titulo"]) = (json!(true), json!(url), x["titulo"].clone());
            for k in ["espacio", "carpeta", "despierta"] {
                p[k] = x[k].clone();
            }
            Some(p)
        }).collect();
        en_orden(&mut fijas, m.vivo("op"), |p| p["clave"].to_string());
        let normales = mias.into_iter().filter(|p| p["fija"] != true && !fijas.iter().any(|f| f["clave"] == p["clave"])).collect::<Vec<_>>();
        v["pestanas"] = fijas.into_iter().chain(normales).collect();
        sesion::normalizar(&v)
    }

    /// Las contraseñas solo se mezclan con la caja abierta.
    fn claves_nube(&mut self) {
        let Some(caja) = self.llave_caja().filter(|_| self.nube.con_claves) else { return };
        let fecha = config::fecha(&self.datos.join("claves.json"));
        if !self.nube.caja_toca && fecha == self.nube.caja_vista {
            return;
        }
        let Ok(d) = claves::leer(&self.datos, &caja) else { return };
        // Al entrar con la contraseña vale esa llave aunque la caja tuviera otra.
        let nueva = self.nube.para_caja.take();
        let nuevo = nueva.is_some();
        let Some(k) = nueva.or_else(|| claves::deshex(&d.nube["llave"]).and_then(|k| claves::como_llave(&k))) else {
            self.nube.pide_clave = true;
            return;
        };
        self.nube.pide_clave = false;
        let suyas: Vec<Value> = self.nube.suyas.iter().filter_map(|(id, v)| abrir(&k, "claves", id, v)).collect();
        let (yo, hora) = (self.nube.id.clone(), ahora());
        let mezclar = |d: &mut Dentro| {
            let mut mapa = if nuevo { Mapa::default() } else { Mapa::leer(&d.nube["mapa"]) };
            let r = mezclar_claves(&mut mapa, &mut d.lista, &suyas, nuevo, &yo, hora);
            d.nube = json!({"llave": claves::hex(&k[..]), "mapa": mapa.json()});
            (mapa, r)
        };
        // Primero en una copia, por si no hay nada que guardar; y al guardar, con lo que haya entonces.
        let mut d = d;
        let (mut mapa, (mio, suyo)) = mezclar(&mut d);
        if mio || suyo || nuevo || self.nube.mias.is_empty() {
            if claves::modificar(&self.datos, &caja, |x| mapa = mezclar(x).0).is_err() {
                if nuevo {
                    self.nube.para_caja = Some(k);
                }
                return;
            }
            self.nube.mias = sellar(&k, "claves", &self.nube.id, &mapa.json_datos());
            self.guardar_nube();
        }
        if suyo {
            self.enviar_lista();
        }
        (self.nube.caja_toca, self.nube.caja_vista) = (false, config::fecha(&self.datos.join("claves.json")));
    }

    pub fn orden_nube(&mut self, m: &Value) {
        if !self.sesion {
            return;
        }
        match m["que"].as_str().unwrap_or("") {
            "ver" if self.nube.carpeta.is_none() && self.nube.propuesta.is_none() => self.nube.propuesta = nube_del_equipo(),
            "carpeta" if self.nube.llave.is_none() => {
                if let Some(d) = sistema::elegir_carpeta(self.nube.propuesta.as_deref().and_then(Path::parent)) {
                    (self.nube.propuesta, self.nube.aviso) = (Some(d), "");
                }
            }
            "entrar" if !self.nube.ocupada => {
                let Some(dir) = self.nube.carpeta.clone().or(self.nube.propuesta.clone()) else { return };
                let mio = self.nube.llave.is_some().then(|| self.nube.sobre.clone());
                let (clave, proxy) = (Zeroizing::new(m["clave"].as_str().unwrap_or("").to_string()), self.proxy.clone());
                (self.nube.ocupada, self.nube.aviso) = (true, "");
                std::thread::spawn(move || {
                    let _ = proxy.send_event(Ev::Nube(Recado::Dentro(entrar(&dir, &clave, mio))));
                });
            }
            "claves" => {
                self.nube.con_claves = m["si"] == true;
                self.nube.caja_toca = true;
                if !self.nube.con_claves {
                    self.nube.mias.clear();
                }
                self.claves_nube();
                self.guardar_nube();
            }
            "equipo" => {
                let id = m["id"].as_str().unwrap_or("");
                if let (Some(b), Some(e)) = (&self.barra, self.nube.equipos.get(id)) {
                    let _ = b.evaluate_script(&format!("window.equipoLlega && equipoLlega({}, {})", json!(id), e["abiertas"]));
                }
            }
            "apagar" => {
                if let Some(dir) = &self.nube.carpeta {
                    let _ = fs::remove_file(dir.join(format!("{}.majin", self.nube.id)));
                }
                let _ = fs::remove_file(self.datos.join("nube.json"));
                if let Some(k) = self.llave_caja() {
                    let _ = claves::modificar(&self.datos, &k, |d| d.nube = Value::Null);
                }
                let (turno, propuesta, id) = (self.nube.turno.take(), self.nube.carpeta.take(), std::mem::take(&mut self.nube.id));
                self.nube = Nube { turno, propuesta, id, ..Nube::default() };
            }
            _ => {}
        }
        self.pintar();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn l(x: &[(&str, &str)]) -> Locales {
        x.iter().map(|(k, v)| (k.to_string(), json!(v))).collect()
    }

    /// Como haría un equipo: apunta lo suyo, toma lo del otro y se queda con el resultado.
    fn pasar(de: &Mapa, a: &mut Mapa, local: &mut Locales) {
        for k in a.mezclar(&de.json_datos()) {
            match a.vivo(&k) {
                Some(v) => _ = local.insert(k, v.clone()),
                None => _ = local.remove(&k),
            }
        }
        a.fijar(local, &[]);
    }

    #[test]
    fn vale_lo_ultimo_y_lo_borrado_no_vuelve() {
        let (mut a, mut b) = (Mapa::default(), Mapa::default());
        let (mut la, mut lb) = (l(&[("x", "1"), ("y", "1")]), Locales::new());
        assert!(a.apuntar(&la, &[], "A", 100));
        pasar(&a, &mut b, &mut lb);
        assert_eq!(la, lb);
        assert!(!b.apuntar(&lb, &[], "B", 110) && !a.apuntar(&la, &[], "A", 110));
        // Cada uno cambia una cosa; B además borra otra, con el reloj atrasado.
        la.insert("x".into(), json!("2"));
        a.apuntar(&la, &[], "A", 200);
        lb.remove("y");
        lb.insert("z".into(), json!("1"));
        b.apuntar(&lb, &[], "B", 50);
        pasar(&b, &mut a, &mut la);
        pasar(&a, &mut b, &mut lb);
        assert_eq!(la, l(&[("x", "2"), ("z", "1")]));
        assert_eq!(la, lb);
        assert_eq!(a.datos, b.datos);
        // Leer un archivo viejo no deshace nada.
        assert!(a.mezclar(&json!({"y": [100, "A", "1"], "x": [100, "A", "1"]})).is_empty());
        // Un archivo que no se ha podido leer no borra nada; que falte de verdad, sí.
        assert!(!a.apuntar(&l(&[("x", "2")]), &["z"], "A", 300));
        assert!(a.apuntar(&l(&[("x", "2")]), &[], "A", 300));
        // Ni años después: puede quedar el archivo de un equipo viejo.
        a.apuntar(&l(&[("x", "2")]), &[], "A", u64::MAX / 2);
        assert!(a.mezclar(&json!({"z": [50, "B", "1"]})).is_empty() && a.vivo("z").is_none());
        let copia = Mapa::leer(&a.json());
        assert_eq!((copia.datos, copia.base), (a.datos, a.base));
    }

    #[test]
    fn lo_que_no_se_aplica_no_cuenta_como_cambio() {
        let mut b = Mapa::default();
        let local = l(&[("x", "viejo")]);
        b.apuntar(&local, &[], "B", 1);
        b.mezclar(&json!({"x": [5, "A", "nuevo"]}));
        b.fijar(&local, &[]);
        assert!(!b.apuntar(&local, &[], "B", 10));
        assert_eq!(b.vivo("x"), Some(&json!("nuevo")));
    }

    #[test]
    fn al_unirse_manda_lo_que_habia() {
        let mut m = Mapa::default();
        m.mezclar(&json!({"x": [5, "A", "suyo"], "borrado": [6, "A", null]}));
        m.sumar(&l(&[("x", "mio"), ("borrado", "mio"), ("solo", "mio")]), "B");
        assert_eq!((m.vivo("x"), m.vivo("borrado"), m.vivo("solo")), (Some(&json!("suyo")), None, Some(&json!("mio"))));
    }

    #[test]
    fn carpeta_y_contrasena() {
        let d = std::env::temp_dir().join(format!("majin-nube-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        assert_eq!(entrar(&d, "corta", None).unwrap_err(), "corta");
        let (_, k, sobre, _, primera) = entrar(&d, "una bien larga", None).unwrap();
        assert!(primera);
        let dk = llave_datos(&k);
        assert!(dk != llave_claves(&k) && dk != k);
        let v = json!({"majin": 1, "id": "A", "sobre": sobre, "datos": sellar(&dk, "datos", "A", &json!({"a": "secreto"})), "claves": ""});
        assert!(config::escribir(&d.join("A.majin"), &v));
        assert!(!fs::read_to_string(d.join("A.majin")).unwrap().contains("secreto"));
        assert_eq!(entrar(&d, "otra bien larga", None).unwrap_err(), "mal");
        let (_, k2, _, l, primera) = entrar(&d, "una bien larga", None).unwrap();
        assert!(!primera && k2 == k);
        assert_eq!(abrir(&dk, "datos", "A", &l[0]["datos"]).unwrap()["a"], "secreto");
        // Ni con el nombre de otro equipo ni con otra llave.
        assert!(abrir(&dk, "datos", "B", &l[0]["datos"]).is_none() && abrir(&k, "datos", "A", &l[0]["datos"]).is_none());
        let vistos = leer_carpeta(&d, &Vistos::new()).unwrap().leidos.into_iter().map(|x| (x.0, (x.1, "A".to_string()))).collect();
        assert!(leer_carpeta(&d, &vistos).unwrap().leidos.is_empty());
        // Un archivo a medio bajar no impide unirse a los demás, pero sí estrenar otra llave.
        fs::write(d.join("roto.majin"), "{").unwrap();
        assert!(leer_carpeta(&d, &vistos).unwrap().leidos.is_empty());
        assert!(entrar(&d, "una bien larga", None).is_ok());
        assert_eq!(entrar(&d, "otra bien larga", None).unwrap_err(), "bajando");
        fs::remove_file(d.join("A.majin")).unwrap();
        assert_eq!(entrar(&d, "una bien larga", None).unwrap_err(), "bajando");
        // Dos llaves con la misma contraseña: se va a la del otro.
        fs::remove_file(d.join("roto.majin")).unwrap();
        let (_, k3, suyo, ..) = entrar(&d, "una bien larga", None).unwrap();
        assert!(k3 != k && config::escribir(&d.join("C.majin"), &json!({"majin": 1, "id": "C", "sobre": suyo})) && config::escribir(&d.join("A.majin"), &v));
        assert!(entrar(&d, "una bien larga", Some(v["sobre"].clone())).unwrap().1 == k3);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn contrasenas() {
        let e = |uid: &str, clave: &str| entrada_leer(uid, &json!({"nombre": "n", "webs": ["https://a.com"], "usuario": "ana", "clave": clave}));
        let (mut a, mut b) = (Mapa::default(), Mapa::default());
        let mut la = vec![e("1", "x"), e("2", "y")];
        assert!(mezclar_claves(&mut a, &mut la, &[], true, "A", 10).0);
        // B tiene la misma cuenta con otro nombre interno, y una suya.
        let mut lb = vec![e("9", "x"), e("8", "z")];
        mezclar_claves(&mut b, &mut lb, &[a.json_datos()], true, "B", 20);
        assert_eq!(lb.len(), 3);
        mezclar_claves(&mut a, &mut la, &[b.json_datos()], false, "A", 30);
        assert_eq!(la.len(), 3);
        // Un cambio y un borrado llegan al otro lado.
        la.iter_mut().find(|e| e.uid == "1").unwrap().clave = Zeroizing::new("nueva".into());
        la.retain(|e| e.uid != "2");
        assert!(mezclar_claves(&mut a, &mut la, &[], false, "A", 40).0);
        assert_eq!(mezclar_claves(&mut b, &mut lb, &[a.json_datos()], false, "B", 50), (false, true));
        assert!(lb.len() == 2 && *lb.iter().find(|e| e.uid == "1").unwrap().clave == "nueva");
        assert_eq!(mezclar_claves(&mut b, &mut lb, &[a.json_datos()], false, "B", 60), (false, false));
    }

    #[test]
    fn orden_con_nuevos() {
        let mut v = vec!["c", "a", "n", "b"];
        en_orden(&mut v, Some(&json!(["a", "b", "c"])), |x| x.to_string());
        assert_eq!(v, ["a", "b", "c", "n"]);
    }
}
