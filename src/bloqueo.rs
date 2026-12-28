//! Bloqueador: una extensión con reglas que aplica el propio motor y un guion que cierra los huecos.
#[cfg(not(target_os = "macos"))]
use serde_json::json;
use std::{
    cell::RefCell,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    sync::OnceLock,
};

pub const REGLAS: &str = include_str!("../bloqueo/reglas.json");
pub const OCULTAR: &str = include_str!("../bloqueo/ocultar.css");
pub const NOMBRE: &str = "Bloqueador";
pub const VERSION: &str = include_str!("../bloqueo/version.txt");
/// Sitios de anuncios que se abren en otra ventana, aparte de los de la lista grande.
pub const EMERGENTES: &str = include_str!("../bloqueo/emergentes.txt");

fn marca(datos: &Path) -> PathBuf {
    datos.join("perfil").join("bloqueo.txt")
}

fn firma(sin_bloqueo: &[String]) -> String {
    format!("{VERSION} huecos3 {}", sin_bloqueo.join(" "))
}

/// WebKit guarda sus listas aparte: hay que pedírselas en cada arranque.
#[cfg(target_os = "macos")]
pub fn preparar(datos: &Path, _: &[String]) -> Option<PathBuf> {
    Some(datos.into())
}

/// Escribe la extensión y devuelve su carpeta si hay que instalarla o actualizarla.
#[cfg(not(target_os = "macos"))]
pub fn preparar(datos: &Path, sin_bloqueo: &[String]) -> Option<PathBuf> {
    let dir = datos.join("bloqueo");
    if fs::read_to_string(marca(datos)).is_ok_and(|m| m == firma(sin_bloqueo)) && dir.join("manifest.json").exists() {
        return None;
    }
    let lista = |id: &str| json!({"id": id, "enabled": true, "path": format!("{id}.json")});
    // Las direcciones IP no admiten comodín delante.
    let es_ip = |s: &str| s.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    let patron = |s: &String| if es_ip(s) { format!("*://{s}/*") } else { format!("*://*.{s}/*") };
    let excluidos: Vec<String> = sin_bloqueo.iter().map(patron).collect();
    let manifiesto = json!({
        "manifest_version": 3, "name": NOMBRE, "version": "1.0",
        "permissions": ["declarativeNetRequest"],
        "content_scripts": [{
            "matches": ["http://*/*", "https://*/*"], "exclude_matches": excluidos,
            "css": ["ocultar.css"], "run_at": "document_start",
        }, {
            "matches": ["http://*/*", "https://*/*"], "exclude_matches": excluidos,
            "js": ["huecos.js"], "run_at": "document_end",
        }],
        "declarative_net_request": {"rule_resources": [lista("reglas"), lista("permitidos")]},
    });
    let permitidos = match sin_bloqueo {
        [] => json!([]),
        sitios => json!([{
            "id": 1, "priority": 10, "action": {"type": "allowAllRequests"},
            "condition": {"requestDomains": sitios, "resourceTypes": ["main_frame"]},
        }]),
    };
    // Hasta que acabe de instalarse, la versión anterior ya no cuenta.
    let _ = fs::remove_file(marca(datos));
    fs::create_dir_all(&dir).ok()?;
    fs::write(dir.join("reglas.json"), REGLAS).ok()?;
    fs::write(dir.join("ocultar.css"), OCULTAR).ok()?;
    fs::write(dir.join("huecos.js"), include_str!("../bloqueo/huecos.js")).ok()?;
    fs::write(dir.join("permitidos.json"), permitidos.to_string()).ok()?;
    fs::write(dir.join("manifest.json"), manifiesto.to_string()).ok()?;
    // El motor exige una ruta absoluta.
    std::path::absolute(dir).ok()
}

pub fn instalado(datos: &Path, sin_bloqueo: &[String]) {
    let _ = fs::write(marca(datos), firma(sin_bloqueo));
}

/// Dominio de una web, sin «www.»; nada en direcciones que no son de internet.
pub fn sitio(url: &str) -> Option<String> {
    let resto = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let host = resto.split(['/', '?', '#']).next()?.rsplit('@').next()?.split(':').next()?;
    let host = host.strip_prefix("www.").unwrap_or(host).to_ascii_lowercase();
    let valido = host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.');
    (valido && !host.is_empty()).then_some(host)
}

pub fn permitido(host: &str, sin_bloqueo: &[String]) -> bool {
    sin_bloqueo.iter().any(|s| host == s || host.strip_suffix(s.as_str()).is_some_and(|r| r.ends_with('.')))
}

/// Dominios de la primera regla, la de la lista grande, sin leer lo demás.
pub fn grandes(reglas: &str) -> impl Iterator<Item = &str> {
    let lista = reglas.split_once("\"requestDomains\":[").map_or("", |t| t.1);
    lista.split_once(']').map_or("", |t| t.0).split(',').map(|d| d.trim_matches('"')).filter(|d| !d.is_empty())
}

fn huella(d: &str) -> u64 {
    let mut h = DefaultHasher::new();
    d.hash(&mut h);
    h.finish()
}

/// Una lista de dominios en poco sitio: solo su huella, ordenada.
pub struct Dominios(Vec<u64>);

impl Dominios {
    pub fn de<'a>(l: impl Iterator<Item = &'a str>) -> Self {
        let mut l: Vec<u64> = l.map(huella).collect();
        l.sort_unstable();
        Self(l)
    }

    /// La de la lista grande.
    pub fn leer(reglas: &str) -> Self {
        Self::de(grandes(reglas))
    }

    /// El dominio o alguno de los que lo contienen.
    pub fn contiene(&self, host: &str) -> bool {
        let mut d = Some(host);
        while let Some(h) = d {
            if self.0.binary_search(&huella(h)).is_ok() {
                return true;
            }
            d = h.split_once('.').map(|t| t.1);
        }
        false
    }
}

/// Las listas no cambian mientras dura Majin: se leen la primera vez que una web abre otra ventana.
fn de_anuncios() -> &'static (Dominios, Dominios) {
    static LISTAS: OnceLock<(Dominios, Dominios)> = OnceLock::new();
    LISTAS.get_or_init(|| (Dominios::leer(REGLAS), Dominios::de(EMERGENTES.lines().map(str::trim).filter(|l| !l.is_empty()))))
}

thread_local! {
    /// Si el bloqueador está puesto y las pestañas en cuyas webs se ha quitado.
    static FRENO: RefCell<(bool, Vec<u32>)> = const { RefCell::new((false, vec![])) };
}

/// Lo pone al día la ventana cada vez que se pinta.
pub fn poner_freno(activo: bool, sin_bloqueo: Vec<u32>) {
    FRENO.set((activo, sin_bloqueo));
}

/// Las reglas del motor no tocan las pestañas: una web que abre otra ventana con un anuncio se queda sin ella.
pub fn frenar_emergente(de: u32, url: &str) -> bool {
    let Some(h) = sitio(url) else { return false };
    let frena = FRENO.with_borrow(|(activo, sin)| *activo && !sin.contains(&de));
    frena && {
        let (grande, emergentes) = de_anuncios();
        grande.contiene(&h) || emergentes.contiene(&h)
    }
}

/// La página que se lleva a sí misma a un anuncio, como hacen las que abren la web en otra pestaña y se quedan
/// con el anuncio: solo se frenan los sitios que se dedican a eso, que la lista grande también tiene redirecciones de enlaces.
pub fn frenar_salto(de: u32, url: &str) -> bool {
    let Some(h) = sitio(url) else { return false };
    FRENO.with_borrow(|(activo, sin)| *activo && !sin.contains(&de)) && de_anuncios().1.contiene(&h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sitios() {
        assert_eq!(sitio("https://www.ElPais.com:443/a?b").as_deref(), Some("elpais.com"));
        assert_eq!(sitio("file:///C:/a"), None);
        let lista = ["youtube.com".to_string()];
        assert!(permitido("m.youtube.com", &lista) && permitido("youtube.com", &lista));
        assert!(!permitido("noyoutube.com", &lista));
    }

    #[test]
    fn listas_de_dominios() {
        let d = Dominios::leer(REGLAS);
        assert!(d.0.len() > 100_000 && d.contiene("x.y.000491b06a.com") && !d.contiene("example.com") && !d.contiene("net"));
        let e = Dominios::de(EMERGENTES.lines());
        assert!(e.0.len() > 100 && EMERGENTES.lines().all(|l| sitio(&format!("https://{l}/")).as_deref() == Some(l)));
    }

    #[test]
    fn emergentes() {
        let anuncio = format!("https://x.{}/?a=1", EMERGENTES.lines().next().unwrap());
        poner_freno(false, vec![]);
        assert!(!frenar_emergente(1, &anuncio));
        poner_freno(true, vec![2]);
        assert!(frenar_emergente(1, &anuncio) && frenar_salto(1, &anuncio) && !frenar_emergente(2, &anuncio));
        assert!(frenar_emergente(1, "https://000491b06a.com/") && !frenar_salto(1, "https://000491b06a.com/"));
        assert!(!frenar_emergente(1, "https://example.com/") && !frenar_emergente(1, "about:blank"));
    }
}
