//! YouTube sin lo que sobra: la página normal, con las partes pesadas ocultas hasta que se piden.
use crate::config::Config;
use serde_json::json;

pub const SIN_ANUNCIOS: &str = include_str!("../ui/anuncios.js");

/// Guion para las páginas de YouTube. `quieto` es el vídeo que debe volver en pausa.
pub fn guion(cfg: &Config, quieto: Option<Video>, fondo: bool) -> String {
    let v = json!({
        "ligero": cfg.yt_ligero, "audio": cfg.yt_audio, "luz": cfg.yt_luz, "fuerza": cfg.yt_luz_fuerza, "blur": cfg.yt_luz_blur, "descripcion": cfg.yt_descripcion, "comentarios": cfg.yt_comentarios,
        "sugerencias": cfg.yt_sugerencias, "chat": cfg.yt_chat, "grande": cfg.yt_grande, "quieto": quieto.map(|v| v.id), "fondo": fondo,
    });
    include_str!("../ui/youtube.js").replace("\"AJUSTES\"", &v.to_string())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Video {
    pub id: String,
    pub lista: Option<String>,
    pub segundo: u32,
    /// Los cortos tienen su propia página.
    pub corto: bool,
}

pub fn es_id(t: &str) -> bool {
    t.len() == 11 && es_clave(t)
}

fn es_clave(t: &str) -> bool {
    !t.is_empty() && t.len() < 80 && t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Admite «90», «90s» y «1h2m3s».
fn segundos(t: &str) -> u32 {
    let (mut total, mut n) = (0u32, 0u32);
    for c in t.chars() {
        let factor = match c {
            '0'..='9' => {
                n = n.saturating_mul(10).saturating_add(c as u32 - '0' as u32);
                continue;
            }
            'h' => 3600,
            'm' => 60,
            's' => 1,
            _ => return 0,
        };
        total = total.saturating_add(n.saturating_mul(factor));
        n = 0;
    }
    total.saturating_add(n)
}

impl Video {
    pub fn leer(url: &str) -> Option<Video> {
        let resto = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
        let resto = resto.split('#').next()?;
        let (ruta, consulta) = resto.split_once('?').unwrap_or((resto, ""));
        let (host, ruta) = ruta.split_once('/')?;
        let param = |k: &str| consulta.split('&').filter_map(|p| p.split_once('=')).find(|p| p.0 == k).map(|p| p.1);
        let id = match host {
            "youtu.be" => ruta,
            "www.youtube.com" | "youtube.com" | "m.youtube.com" => match ruta.split_once('/') {
                None if ruta == "watch" => param("v")?,
                Some(("shorts" | "live", id)) => id,
                _ => return None,
            },
            _ => return None,
        };
        es_id(id).then(|| Video {
            id: id.into(),
            lista: param("list").filter(|l| es_clave(l)).map(Into::into),
            segundo: param("t").or(param("start")).map_or(0, segundos),
            corto: ruta.starts_with("shorts/"),
        })
    }

    /// Dirección normal, la que se muestra y se guarda.
    pub fn normal(&self) -> String {
        if self.corto {
            return format!("https://www.youtube.com/shorts/{}", self.id);
        }
        let mut u = format!("https://www.youtube.com/watch?v={}", self.id);
        if let Some(l) = &self.lista {
            u += &format!("&list={l}");
        }
        if self.segundo > 0 {
            u += &format!("&t={}s", self.segundo);
        }
        u
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconoce_videos() {
        let v = |u| Video::leer(u).map(|v| v.normal());
        let base = "https://www.youtube.com/watch?v=aqz-KE-bpKQ";
        assert_eq!(v(base).unwrap(), base);
        assert_eq!(v("https://youtu.be/aqz-KE-bpKQ?t=1m5s").unwrap(), format!("{base}&t=65s"));
        assert_eq!(v("https://www.youtube.com/shorts/aqz-KE-bpKQ").unwrap(), "https://www.youtube.com/shorts/aqz-KE-bpKQ");
        assert_eq!(v("https://www.youtube.com/watch?v=aqz-KE-bpKQ&list=PL_1&t=90").unwrap(), format!("{base}&list=PL_1&t=90s"));
        for malo in ["https://www.youtube.com/", "https://www.youtube.com/watch?v=corto", "https://otra.com/watch?v=aqz-KE-bpKQ",
            "https://www.youtube.com/watch?v=aqz-KE-bpK%22", "https://www.youtube.com/@canal/videos"] {
            assert_eq!(v(malo), None, "{malo}");
        }
    }
}
