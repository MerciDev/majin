//! Bloqueador: una extensión con reglas que aplica el propio motor y un guion que cierra los huecos.
#[cfg(not(target_os = "macos"))]
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
};

pub const REGLAS: &str = include_str!("../bloqueo/reglas.json");
pub const OCULTAR: &str = include_str!("../bloqueo/ocultar.css");
pub const NOMBRE: &str = "Bloqueador";
pub const VERSION: &str = include_str!("../bloqueo/version.txt");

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
}
