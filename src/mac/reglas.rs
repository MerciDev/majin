//! Pasa las reglas del bloqueador al formato de WebKit.
use serde_json::{Value, json};
use std::hash::{DefaultHasher, Hash, Hasher};

/// WebKit admite 150.000 reglas por lista.
const TOPE: usize = 120_000;
/// Cuántos selectores van juntos.
const SELECTORES: usize = 200;
/// Todo menos los documentos: los de los marcos van en una regla aparte, y los de las pestañas no se bloquean.
const TIPOS: [(&str, &str); 10] = [
    ("script", "script"), ("image", "image"), ("stylesheet", "style-sheet"), ("font", "font"), ("media", "media"),
    ("xmlhttprequest", "fetch"), ("ping", "ping"), ("websocket", "websocket"), ("other", "other"), ("svg", "svg-document"),
];
const DOMINIO: &str = "^[^:]+://+([^:/]+\\.)?";

fn escapar(t: &str) -> String {
    t.chars().flat_map(|c| if ".+?()[]{}$\\|".contains(c) { vec!['\\', c] } else { vec![c] }).collect()
}

/// «||» es el principio de un dominio, «|» el de la dirección o su final, «^» un separador y «*» cualquier cosa.
fn patron(f: &str) -> String {
    let (inicio, f) = if let Some(f) = f.strip_prefix("||") { (DOMINIO, f) } else if let Some(f) = f.strip_prefix('|') { ("^", f) } else { ("", f) };
    let (f, fin) = f.strip_suffix('|').map_or((f, ""), |f| (f, "$"));
    let f = if inicio.is_empty() { f.trim_start_matches('*') } else { f };
    let f = if fin.is_empty() { f.trim_end_matches('*') } else { f };
    // Tras un dominio solo, el separador es la barra o el puerto.
    if let Some(d) = f.strip_suffix('^').filter(|d| !inicio.is_empty() && !d.contains(['^', '*', '?']) && !d.trim_start_matches("https://").trim_start_matches("http://").contains('/')) {
        return format!("{inicio}{}[:/]", escapar(d));
    }
    let cuerpo: String = f
        .chars()
        .map(|c| match c {
            '*' => ".*".into(),
            '^' => "[^a-zA-Z0-9_.%-]".into(),
            c => escapar(&c.to_string()),
        })
        .collect();
    if inicio.is_empty() && cuerpo.is_empty() { ".*".into() } else { format!("{inicio}{cuerpo}{fin}") }
}

fn textos<'a>(v: &'a Value) -> impl Iterator<Item = &'a str> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str)
}

fn regla(r: &Value) -> Vec<Value> {
    let c = &r["condition"];
    let sirve = |t: &str| if c["resourceTypes"].is_array() { textos(&c["resourceTypes"]).any(|x| x == t) } else { !textos(&c["excludedResourceTypes"]).any(|x| x == t) };
    let tipos: Vec<&str> = TIPOS.iter().filter(|t| sirve(t.0)).map(|t| t.1).collect();
    let direcciones: Vec<String> = match c["urlFilter"].as_str() {
        Some(f) => vec![patron(f)],
        None => textos(&c["requestDomains"]).map(|d| format!("{DOMINIO}{}[:/]", escapar(d))).collect(),
    };
    let accion = if r["action"]["type"] == "allow" { "ignore-previous-rules" } else { "block" };
    let mut salen = vec![];
    for d in direcciones.iter().filter(|d| d.is_ascii()) {
        let mut base = json!({"url-filter": d});
        match c["domainType"].as_str() {
            Some("thirdParty") => base["load-type"] = json!(["third-party"]),
            Some("firstParty") => base["load-type"] = json!(["first-party"]),
            _ => {}
        }
        let sitios = |k: &str| textos(&c[k]).filter(|d| d.is_ascii()).map(|d| format!("*{}", d.to_ascii_lowercase())).collect::<Vec<_>>();
        // No se admiten las dos a la vez.
        let (solo, menos) = (sitios("initiatorDomains"), sitios("excludedInitiatorDomains"));
        if !solo.is_empty() {
            base["if-domain"] = json!(solo);
        } else if !menos.is_empty() {
            base["unless-domain"] = json!(menos);
        }
        let mut poner = |mas: &[(&str, Value)]| {
            let mut t = base.clone();
            for (k, v) in mas {
                t[*k] = v.clone();
            }
            salen.push(json!({"trigger": t, "action": {"type": accion}}));
        };
        if !tipos.is_empty() {
            poner(&[("resource-type", json!(tipos))]);
        }
        if sirve("sub_frame") {
            poner(&[("resource-type", json!(["document"])), ("load-context", json!(["child-frame"]))]);
        }
    }
    salen
}

/// Dominios de la primera regla, la de la lista grande, sin leer lo demás.
fn grandes(reglas: &str) -> impl Iterator<Item = &str> {
    let lista = reglas.split_once("\"requestDomains\":[").map_or("", |t| t.1);
    lista.split_once(']').map_or("", |t| t.0).split(',').map(|d| d.trim_matches('"')).filter(|d| !d.is_empty())
}

/// Filtros, permisos y cajas que se ocultan; y, por separado, las listas de dominios.
pub fn convertir(reglas: &str, ocultar: &str) -> (String, Vec<String>) {
    let todas: Vec<Value> = serde_json::from_str(reglas).unwrap_or_default();
    let de = |tipo: &str| todas.iter().skip(1).filter(|r| r["action"]["type"] == tipo).flat_map(regla).collect::<Vec<_>>();
    // Un permiso solo vale para lo que tiene delante en su misma lista.
    let (mut filtros, permisos) = (de("block"), de("allow"));
    filtros.extend(permisos.iter().cloned());
    let selectores: Vec<&str> = ocultar.split('{').next().unwrap_or("").split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
    for s in selectores.chunks(SELECTORES) {
        filtros.push(json!({"trigger": {"url-filter": ".*"}, "action": {"type": "css-display-none", "selector": s.join(",")}}));
    }
    let tipos: Vec<&str> = TIPOS.iter().map(|t| t.1).collect();
    let dominios: Vec<&str> = grandes(reglas).collect();
    let listas = dominios
        .chunks(TOPE - permisos.len())
        .map(|l| {
            let una = |d: &&str| json!({"trigger": {"url-filter": format!("{DOMINIO}{}[:/]", escapar(d)), "resource-type": tipos}, "action": {"type": "block"}});
            Value::from(l.iter().map(una).chain(permisos.iter().cloned()).collect::<Vec<_>>()).to_string()
        })
        .collect();
    (Value::from(filtros).to_string(), listas)
}

fn huella(d: &str) -> u64 {
    let mut h = DefaultHasher::new();
    d.hash(&mut h);
    h.finish()
}

/// Los mismos dominios, para los marcos: ahí los mira Majin.
pub struct Dominios(Vec<u64>);

impl Dominios {
    pub fn leer(reglas: &str) -> Self {
        let mut l: Vec<u64> = grandes(reglas).map(huella).collect();
        l.sort_unstable();
        Self(l)
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    const REGLAS: &str = include_str!("../../bloqueo/reglas.json");

    #[test]
    fn patrones() {
        assert_eq!(patron("||a.com^"), format!("{DOMINIO}a\\.com[:/]"));
        assert_eq!(patron("-ads/x.js"), "-ads/x\\.js");
        assert_eq!(patron("|https://a.com^"), "^https://a\\.com[:/]");
        assert_eq!(patron("||a.com^*/b?c="), format!("{DOMINIO}a\\.com[^a-zA-Z0-9_.%-].*/b\\?c="));
        assert_eq!(patron("*"), ".*");
    }

    #[test]
    fn todo_se_convierte() {
        let (filtros, dominios) = convertir(REGLAS, include_str!("../../bloqueo/ocultar.css"));
        let l: Vec<Value> = serde_json::from_str(&filtros).unwrap();
        assert!(l.len() > 20_000 && l.len() < TOPE && filtros.is_ascii(), "{}", l.len());
        assert!(l.iter().all(|r| r["trigger"]["url-filter"].as_str().is_some_and(|u| !u.is_empty())));
        assert!(dominios.len() == 2 && dominios.iter().all(|d| d.is_ascii()));
        let d = Dominios::leer(REGLAS);
        assert!(d.0.len() > 100_000 && d.contiene("x.y.000491b06a.com") && !d.contiene("example.com") && !d.contiene("net"));
    }
}
