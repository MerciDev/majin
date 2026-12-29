//! Marcadores, historial y contraseñas de otros navegadores.
use crate::{
    App, Ev, bloqueo,
    claves::{self, Dentro, Entrada, Secreto},
    config,
};
use rusqlite::{Connection, OpenFlags};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};
use zeroize::Zeroizing;

/// Lo más reciente que se lee de un historial.
const VISITAS: usize = 5000;
/// Segundos entre 1601, desde donde cuenta Chromium, y 1970.
const DESDE_1601: i64 = 11_644_473_600;
/// Un archivo de contraseñas más grande no lo es.
const CSV_MAX: u64 = 20 << 20;

struct Perfil {
    /// Navegador y carpeta: «Chrome/Default».
    id: String,
    nombre: String,
    dir: PathBuf,
    firefox: bool,
}

pub struct Pagina {
    pub url: String,
    pub titulo: String,
    pub veces: u64,
    pub ultima: u64,
}

pub struct Guardada {
    pub url: String,
    pub titulo: String,
    pub carpeta: String,
}

/// Lo leído de un perfil; nada donde no se ha podido.
pub struct Traido {
    marcadores: Option<Vec<Guardada>>,
    paginas: Option<Vec<Pagina>>,
}

#[derive(Default, PartialEq, Debug)]
pub struct Cuentas {
    nuevas: usize,
    ya: usize,
    /// Sin web o sin contraseña.
    fuera: usize,
}

/// Dónde guarda cada navegador sus perfiles.
fn sitios() -> Vec<(&'static str, PathBuf)> {
    #[cfg(windows)]
    let (raices, l) = (
        [std::env::var_os("LOCALAPPDATA"), std::env::var_os("APPDATA")],
        [
            ("Chrome", 0, "Google/Chrome/User Data"),
            ("Edge", 0, "Microsoft/Edge/User Data"),
            ("Brave", 0, "BraveSoftware/Brave-Browser/User Data"),
            ("Vivaldi", 0, "Vivaldi/User Data"),
            ("Chromium", 0, "Chromium/User Data"),
            ("Opera", 1, "Opera Software/Opera Stable"),
            ("Opera GX", 1, "Opera Software/Opera GX Stable"),
            ("Firefox", 1, "Mozilla/Firefox/Profiles"),
        ],
    );
    #[cfg(target_os = "macos")]
    let (raices, l) = (
        [std::env::var_os("HOME").map(|h| Path::new(&h).join("Library/Application Support").into_os_string())],
        [
            ("Chrome", 0, "Google/Chrome"),
            ("Edge", 0, "Microsoft Edge"),
            ("Brave", 0, "BraveSoftware/Brave-Browser"),
            ("Vivaldi", 0, "Vivaldi"),
            ("Chromium", 0, "Chromium"),
            ("Opera", 0, "com.operasoftware.Opera"),
            ("Opera GX", 0, "com.operasoftware.OperaGX"),
            ("Firefox", 0, "Firefox/Profiles"),
        ],
    );
    l.into_iter().filter_map(|(n, r, d)| Some((n, Path::new(raices[r].as_ref()?).join(d)))).collect()
}

fn perfiles() -> Vec<Perfil> {
    let mut todos = vec![];
    for (navegador, base) in sitios() {
        let firefox = navegador == "Firefox";
        // Opera guarda el suyo en la propia carpeta.
        let dentro = fs::read_dir(&base).into_iter().flatten().flatten().map(|e| e.path());
        let mut l: Vec<PathBuf> = std::iter::once(base.clone())
            .chain(dentro)
            .filter(|d| if firefox { d.join("places.sqlite").is_file() } else { ["Bookmarks", "AccountBookmarks", "History"].iter().any(|f| d.join(f).is_file()) })
            .collect();
        l.retain(|d| !["Guest Profile", "System Profile"].iter().any(|n| d.ends_with(n)));
        l.sort();
        let estado = if firefox || l.len() < 2 { Value::Null } else { config::leer_json(&base.join("Local State")) };
        let varios = l.len() > 1;
        for dir in l {
            let carpeta = dir.file_name().unwrap_or_default().to_string_lossy().to_string();
            let suyo = if firefox { carpeta.split_once('.').map(|p| p.1) } else { estado["profile"]["info_cache"][&carpeta]["name"].as_str() };
            let nombre = if varios { format!("{navegador} · {}", suyo.unwrap_or(&carpeta)) } else { navegador.into() };
            todos.push(Perfil { id: format!("{navegador}/{carpeta}"), nombre, dir, firefox });
        }
    }
    todos
}

/// Copia de una base de datos que otro navegador puede tener abierta. Se borra al soltarla.
struct Copia(PathBuf);

impl Copia {
    fn de(archivo: &Path, donde: &Path) -> Option<Self> {
        let _ = fs::remove_dir_all(donde);
        fs::create_dir_all(donde).ok()?;
        let c = Copia(donde.into());
        fs::copy(archivo, donde.join("base")).ok()?;
        // Lo último puede estar todavía en su archivo de al lado.
        for x in ["-wal", "-journal"] {
            let mut lado = archivo.as_os_str().to_owned();
            lado.push(x);
            if Path::new(&lado).is_file() {
                fs::copy(&lado, donde.join(format!("base{x}"))).ok()?;
            }
        }
        Some(c)
    }

    fn abrir(&self) -> Option<Connection> {
        Connection::open_with_flags(self.0.join("base"), OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX).ok()
    }
}

impl Drop for Copia {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn paginas(c: &Connection, firefox: bool) -> rusqlite::Result<Vec<Pagina>> {
    let sql = if firefox {
        "SELECT url, title, visit_count, last_visit_date FROM moz_places WHERE hidden = 0 AND visit_count > 0 AND url LIKE 'http%' ORDER BY last_visit_date DESC LIMIT ?1"
    } else {
        "SELECT url, title, visit_count, last_visit_time FROM urls WHERE hidden = 0 AND url LIKE 'http%' ORDER BY last_visit_time DESC LIMIT ?1"
    };
    let mut q = c.prepare(sql)?;
    q.query_map([VISITAS as i64], |f| {
        let s = f.get::<_, Option<i64>>(3)?.unwrap_or(0) / 1_000_000 - if firefox { 0 } else { DESDE_1601 };
        Ok(Pagina { url: f.get(0)?, titulo: f.get::<_, Option<String>>(1)?.unwrap_or_default(), veces: f.get::<_, Option<i64>>(2)?.unwrap_or(1).max(1) as u64, ultima: s.max(0) as u64 })
    })?
    .collect()
}

/// Los de Firefox, sin las etiquetas, que repiten la página dentro de cada una.
fn marcadores_firefox(c: &Connection) -> rusqlite::Result<Vec<Guardada>> {
    struct Nodo {
        padre: i64,
        titulo: String,
        guid: String,
        url: Option<String>,
    }
    let mut q = c.prepare("SELECT b.id, b.parent, b.title, b.guid, p.url FROM moz_bookmarks b LEFT JOIN moz_places p ON p.id = b.fk ORDER BY b.parent, b.position")?;
    let filas: Vec<(i64, Nodo)> = q
        .query_map([], |f| Ok((f.get(0)?, Nodo { padre: f.get(1)?, titulo: f.get::<_, Option<String>>(2)?.unwrap_or_default(), guid: f.get::<_, Option<String>>(3)?.unwrap_or_default(), url: f.get(4)? })))?
        .collect::<Result<_, _>>()?;
    let nodos: HashMap<i64, &Nodo> = filas.iter().map(|(i, n)| (*i, n)).collect();
    let mut l = vec![];
    for (_, n) in &filas {
        let Some(url) = &n.url else { continue };
        let mut arriba = std::iter::successors(nodos.get(&n.padre), |p| nodos.get(&p.padre)).take(50);
        if arriba.any(|p| p.guid == "tags________") {
            continue;
        }
        let carpeta = nodos.get(&n.padre).filter(|p| !p.guid.ends_with("_____")).map(|p| p.titulo.clone()).unwrap_or_default();
        l.push(Guardada { url: url.clone(), titulo: n.titulo.clone(), carpeta });
    }
    Ok(l)
}

fn marcadores_chromium(nodo: &Value, carpeta: &str, hondo: usize, l: &mut Vec<Guardada>) {
    for h in nodo["children"].as_array().into_iter().flatten() {
        let titulo = h["name"].as_str().unwrap_or("");
        if let Some(url) = h["url"].as_str() {
            l.push(Guardada { url: url.into(), titulo: titulo.into(), carpeta: carpeta.into() });
        } else if hondo < 50 {
            marcadores_chromium(h, titulo, hondo + 1, l);
        }
    }
}

fn traer(p: &Perfil, donde: &Path) -> Traido {
    if p.firefox {
        let copia = Copia::de(&p.dir.join("places.sqlite"), donde);
        let c = copia.as_ref().and_then(Copia::abrir);
        return Traido { marcadores: c.as_ref().and_then(|c| marcadores_firefox(c).ok()), paginas: c.as_ref().and_then(|c| paginas(c, true).ok()) };
    }
    let (mut l, mut bien) = (vec![], true);
    for f in ["Bookmarks", "AccountBookmarks"].map(|f| p.dir.join(f)).iter().filter(|f| f.is_file()) {
        match fs::read(f).ok().and_then(|t| serde_json::from_slice::<Value>(&t).ok()) {
            Some(v) => {
                // El orden de siempre: la barra primero.
                for r in ["bookmark_bar", "other", "synced"] {
                    marcadores_chromium(&v["roots"][r], "", 0, &mut l);
                }
            }
            None => bien = false,
        }
    }
    let historial = p.dir.join("History");
    let paginas = if historial.is_file() {
        let copia = Copia::de(&historial, donde);
        copia.as_ref().and_then(Copia::abrir).and_then(|c| paginas(&c, false).ok())
    } else {
        Some(vec![])
    };
    Traido { marcadores: (bien || !l.is_empty()).then_some(l), paginas }
}

/// Filas de un CSV: comillas dobles, y comas o saltos dentro de ellas.
fn csv(t: &str) -> Vec<Vec<Secreto>> {
    let (mut filas, mut fila, mut campo, mut dentro) = (vec![], vec![], Secreto::default(), false);
    let mut l = t.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = l.next() {
        match c {
            '"' if dentro && l.peek() == Some(&'"') => {
                campo.push('"');
                l.next();
            }
            '"' if dentro => dentro = false,
            _ if dentro => campo.push(c),
            '"' if campo.is_empty() => dentro = true,
            ',' => fila.push(std::mem::take(&mut campo)),
            '\r' if l.peek() == Some(&'\n') => {}
            '\n' => {
                fila.push(std::mem::take(&mut campo));
                filas.push(std::mem::take(&mut fila));
            }
            _ => campo.push(c),
        }
    }
    if !campo.is_empty() || !fila.is_empty() {
        fila.push(campo);
        filas.push(fila);
    }
    filas.retain(|f| f.len() > 1 || !f[0].is_empty());
    filas
}

/// Cuentas del archivo que exporta un navegador; nada si no lo es.
fn cuentas(t: &str) -> Option<(Vec<Entrada>, usize)> {
    let filas = csv(t);
    let cabeza = filas.first()?;
    let columna = |nombres: &[&str]| cabeza.iter().position(|c| nombres.contains(&c.trim().to_lowercase().as_str()));
    let (web, clave) = (columna(&["url", "login_uri", "website"])?, columna(&["password", "login_password"])?);
    let (usuario, nombre) = (columna(&["username", "login_username"]), columna(&["name", "title"]));
    let (mut l, mut fuera) = (vec![], 0);
    for f in &filas[1..] {
        let de = |i: Option<usize>| i.and_then(|i| f.get(i)).map_or("", |c| c.trim());
        let origen = claves::origen(de(Some(web)));
        let (Some(o), Some(c)) = (origen, f.get(clave).filter(|c| !c.is_empty())) else {
            fuera += 1;
            continue;
        };
        let nombre = Some(de(nombre)).filter(|n| !n.is_empty()).map(Into::into).or_else(|| bloqueo::sitio(&o)).unwrap_or_else(|| o.clone());
        l.push(Entrada { uid: claves::hex(&claves::azar::<8>()), nombre, webs: vec![o], usuario: de(usuario).into(), clave: c.clone(), subir: false, accesos: vec![] });
    }
    Some((l, fuera))
}

/// Añade las que no están. Con otra contraseña entra aparte: nunca se pisa una guardada.
fn sumar(d: &mut Dentro, l: Vec<Entrada>, fuera: usize) -> Cuentas {
    let mut r = Cuentas { fuera, ..Default::default() };
    for e in l {
        let esta = |x: &Entrada| x.usuario == e.usuario && x.clave == e.clave && x.webs.iter().any(|w| claves::coincide(w, &e.webs[0]));
        if d.lista.iter().chain(d.bw.iter().flat_map(|b| &b.1)).any(esta) {
            r.ya += 1;
        } else {
            r.nuevas += 1;
            d.lista.push(e);
        }
    }
    r
}

/// Lo que se cuenta tras importar un archivo, o por qué no se ha podido.
pub fn importar_cuentas(datos: &Path, llave: &claves::Llave, archivo: &Path) -> Result<Cuentas, &'static str> {
    if fs::metadata(archivo).map_err(|_| "leer")?.len() > CSV_MAX {
        return Err("formato");
    }
    let t = Zeroizing::new(fs::read(archivo).map_err(|_| "leer")?);
    let (l, fuera) = std::str::from_utf8(&t).ok().and_then(cuentas).ok_or("formato")?;
    let mut r = Cuentas::default();
    claves::modificar(datos, llave, |d| r = sumar(d, l, fuera)).map_err(|_| "guardar")?;
    Ok(r)
}

impl Cuentas {
    pub fn json(&self) -> Value {
        json!({"nuevas": self.nuevas, "ya": self.ya, "fuera": self.fuera})
    }
}

impl App {
    fn decir_importar(&self, v: Value) {
        if let Some(b) = &self.barra {
            let _ = b.evaluate_script(&format!("window.importarLlega && importarLlega({v})"));
        }
    }

    pub fn orden_importar(&mut self, m: &Value) {
        let mut l = perfiles();
        let Some(id) = m["id"].as_str() else {
            let l: Vec<Value> = l.iter().map(|p| json!({"id": p.id, "nombre": p.nombre})).collect();
            return self.decir_importar(json!({"perfiles": l}));
        };
        let Some(i) = l.iter().position(|p| p.id == id).filter(|_| !self.importando) else { return };
        self.importando = true;
        let (p, proxy, donde) = (l.swap_remove(i), self.proxy.clone(), self.datos.join(format!("importar-{}", std::process::id())));
        std::thread::spawn(move || {
            let t = traer(&p, &donde);
            let _ = proxy.send_event(Ev::Importado(p.id, Box::new(t)));
        });
    }

    pub fn llega_importado(&mut self, id: String, t: Traido) {
        self.importando = false;
        self.marcadores_al_dia();
        let marcadores = t.marcadores.map(|l| self.marcadores.sumar(&self.datos, l));
        let paginas = t.paginas.map(|l| self.sumar_historial(l));
        self.pintar();
        self.ver_marcadores();
        self.decir_importar(json!({"id": id, "marcadores": marcadores, "paginas": paginas}));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_contrasenas_de_chrome_y_de_firefox() {
        let t = "\u{feff}name,url,username,password,note\r\na.com,https://a.com/entrar,ana,\"x,\"\"y\"\"\nz\",\r\n,https://b.com,,solo,\r\napp,android://hash@com.app/,eva,1,\r\nvacia,https://c.com,eva,,\r\n";
        let (l, fuera) = cuentas(t).unwrap();
        assert_eq!((l.len(), fuera), (2, 2));
        assert_eq!((l[0].webs[0].as_str(), l[0].usuario.as_str(), l[0].clave.as_str()), ("https://a.com", "ana", "x,\"y\"\nz"));
        assert_eq!((l[1].nombre.as_str(), l[1].usuario.as_str()), ("b.com", ""));
        let (l, _) = cuentas("\"url\",\"username\",\"password\",\"httpRealm\"\n\"https://a.com\",\"ana\",\" con espacios \",\"\"").unwrap();
        assert_eq!((l[0].nombre.as_str(), l[0].clave.as_str()), ("a.com", " con espacios "));
        assert!(cuentas("hola\nque tal").is_none());
        assert!(cuentas("").is_none());
    }

    #[test]
    fn no_repite_ni_pisa_cuentas() {
        let t = "url,username,password\nhttps://a.com,ana,1\nhttps://www.a.com/x,ana,1\nhttps://a.com,ana,2\n";
        let mut d = Dentro::default();
        let mut otra = || {
            let (l, f) = cuentas(t).unwrap();
            sumar(&mut d, l, f)
        };
        assert_eq!(otra(), Cuentas { nuevas: 2, ya: 1, fuera: 0 });
        assert_eq!(otra(), Cuentas { nuevas: 0, ya: 3, fuera: 0 });
        assert!(d.lista.iter().all(|e| !e.subir));
    }
}
