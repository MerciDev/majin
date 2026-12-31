use serde_json::{Map, Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

pub struct Config {
    pub max_vivas: usize,
    pub minutos: u64,
    pub ram_mb: u64,
    pub ancho: f64,
    pub buscador: String,
    pub gpu: bool,
    pub cristal: bool,
    /// Duración de las animaciones; 0 las quita.
    pub animacion_ms: u64,
    /// Buscar y poner las versiones nuevas sin preguntar.
    pub actualizar: bool,
    /// Que una IA de este equipo pueda manejar el navegador.
    pub ia: bool,
    /// Dentro de lo anterior, el mando completo de las webs.
    pub ia_playwright: bool,
    pub rechazar: bool,
    pub limpiar: bool,
    /// Sitios cuyas cookies no se borran al cerrar.
    pub conservar: Vec<String>,
    pub derecha: bool,
    pub ocultar: bool,
    pub arriba: bool,
    /// Barra lateral solo con iconos; implica la barra superior.
    pub contraida: bool,
    /// Sin elegir, mandan los valores de estilo.css.
    pub opacidad: Option<u64>,
    pub acento: Option<String>,
    /// Menús con la opacidad de la ventana o con la suya.
    pub menus_iguales: bool,
    pub opacidad_menus: u64,
    /// Colores del editor: puntos, luz, armonía, textura y modo claro u oscuro.
    pub tema: Value,
    pub restaurar: bool,
    pub historial: bool,
    pub reciente: bool,
    pub saltar_dormidas: bool,
    pub nueva_abajo: bool,
    pub ver_ruta: bool,
    /// Contraseñas: minutos sin usar el equipo hasta bloquearse, llave en los campos y generador.
    pub claves_min: u64,
    pub claves_icono: bool,
    /// Cuentagotas en la barra, su atajo («ctrl+shift+KeyC») y los últimos colores.
    pub cuentagotas_barra: bool,
    /// La VPN se pone al arrancar; la salida («», «tor», «tor:de») cambia en marcha.
    pub vpn: bool,
    /// Servicio de música (`musica::SERVICIOS`).
    pub musica: String,
    pub musica_sin_anuncios: bool,
    pub musica_barra: bool,
    /// Ancho del panel: «movil» o «amplio».
    pub musica_ancho: String,
    pub vpn_salida: String,
    pub vpn_barra: bool,
    pub cuentagotas_atajo: String,
    pub colores: Vec<String>,
    pub clave_largo: u64,
    pub clave_simbolos: bool,
    /// Las cuentas nuevas van a Bitwarden si está conectado.
    pub bw_guardar: bool,
    /// Al cerrar una fijada: restablecer (se descarga y vuelve a su página), descargar o cerrar.
    pub cierre_fijadas: String,
    /// Descargas: carpeta («» la del sistema), preguntar dónde, una carpeta por tipo, enseñar la lista al empezar y abrir al acabar.
    pub bajadas_carpeta: String,
    pub bajadas_preguntar: bool,
    pub bajadas_tipos: bool,
    pub bajadas_asomar: bool,
    pub bajadas_abrir: bool,
    /// Cuántas a la vez (0, sin límite); las demás esperan en pausa.
    pub bajadas_simultaneas: u64,
    /// Lista guardada: días que se conserva (0, siempre), cuántas, qué se apunta y si se borra al salir.
    pub bajadas_dias: u64,
    /// Días sin abrir una pestaña hasta archivarla; 0 es nunca.
    pub archivar_dias: u64,
    pub bajadas_max: u64,
    pub bajadas_url: bool,
    pub bajadas_pagina: bool,
    pub bajadas_salir: bool,
    pub bloqueo: bool,
    /// Sitios donde no se bloquea nada.
    pub sin_bloqueo: Vec<String>,
    pub radio: f64,
    pub yt_ligero: bool,
    /// Apartarse mientras hay un juego a pantalla completa.
    pub modo_juego: bool,
    /// Su pantalla completa llena la ventana, no el monitor.
    pub yt_ventana: bool,
    pub yt_sin_anuncios: bool,
    /// De fondo, la imagen al mínimo.
    pub yt_audio: bool,
    /// Luz alrededor del vídeo y su intensidad, de 10 a 100.
    pub yt_luz: bool,
    pub yt_luz_fuerza: f64,
    pub yt_luz_blur: f64,
    /// Oscurece las webs claras, salvo en estos sitios.
    pub webs_oscuras: bool,
    pub sin_oscuro: Vec<String>,
    /// Lo propio de cada web (`webs.rs`).
    pub webs: Map<String, Value>,
    /// Letra, tamaño, ancho y fondo del modo lectura.
    pub lectura: Value,
    pub yt_descripcion: bool,
    pub yt_comentarios: bool,
    pub yt_sugerencias: bool,
    pub yt_chat: bool,
    /// Modo cine sin barras negras, con el título por debajo.
    pub yt_grande: bool,
    pub yt_pausa_s: u64,
    /// MB de vídeo que guarda el motor por adelantado.
    pub reserva_mb: u64,
    /// Disposición de las pantallas sin una propia. Los campos sueltos llevan la de la pantalla actual.
    comun: Value,
    /// Lo que cambia en cada pantalla, por su identificador.
    pantallas: Value,
    pub pantalla: String,
}

const DISPOSICION: [&str; 5] = ["derecha", "ocultar", "arriba", "contraida", "ancho"];

impl Config {
    pub fn leer(datos: &Path) -> Self {
        let ruta = datos.join("config.json");
        let c = Self::desde(&leer_json(&ruta));
        if !ruta.exists() {
            c.guardar(datos);
        }
        c
    }

    /// Interpreta los ajustes; lo que falte o no valga toma su valor por defecto.
    pub fn desde(v: &Value) -> Self {
        let mut c = Config {
            max_vivas: v["max_vivas"].as_u64().unwrap_or(5).max(1) as usize,
            minutos: v["minutos"].as_u64().unwrap_or(10).clamp(1, 100_000),
            ram_mb: v["ram_mb"].as_u64().unwrap_or(1000).max(100),
            ancho: 0.0,
            buscador: v["buscador"].as_str().filter(|b| b.starts_with("http")).unwrap_or("https://duckduckgo.com/?q=").into(),
            gpu: v["gpu"] != false,
            cristal: v["cristal"] != false,
            animacion_ms: v["animacion_ms"].as_u64().unwrap_or(220).min(5000),
            actualizar: v["actualizar"] != false,
            ia: v["ia"] == true,
            ia_playwright: v["ia_playwright"] == true,
            rechazar: v["rechazar"] != false,
            limpiar: v["limpiar"] != false,
            conservar: match v["conservar"].as_array() {
                Some(l) => l.iter().filter_map(|s| s.as_str()).map(crate::cookies::base).collect(),
                None => vec!["google.com".into(), "youtube.com".into()],
            },
            derecha: false,
            ocultar: false,
            arriba: false,
            contraida: false,
            opacidad: v["opacidad"].as_u64().map(|n| n.min(100)),
            acento: v["acento"].as_str().filter(|c| es_color(c)).map(Into::into),
            menus_iguales: v["menus_iguales"] != false,
            opacidad_menus: v["opacidad_menus"].as_u64().unwrap_or(85).min(100),
            tema: tema(&v["tema"]),
            restaurar: v["restaurar"] != false,
            historial: v["historial"] != false,
            reciente: v["reciente"] == true,
            saltar_dormidas: v["saltar_dormidas"] == true,
            nueva_abajo: v["nueva_abajo"] == true,
            ver_ruta: v["ver_ruta"] != false,
            claves_min: v["claves_min"].as_u64().unwrap_or(15).clamp(1, 1440),
            claves_icono: v["claves_icono"] != false,
            cuentagotas_barra: v["cuentagotas_barra"] == true,
            vpn: v["vpn"] == true,
            vpn_barra: v["vpn_barra"] == true,
            musica_sin_anuncios: v["musica_sin_anuncios"] != false,
            musica_barra: v["musica_barra"] == true,
            bajadas_carpeta: v["bajadas_carpeta"].as_str().unwrap_or("").trim().into(),
            bajadas_preguntar: v["bajadas_preguntar"] == true,
            bajadas_tipos: v["bajadas_tipos"] == true,
            bajadas_asomar: v["bajadas_asomar"] != false,
            bajadas_abrir: v["bajadas_abrir"] == true,
            bajadas_simultaneas: numero(&v["bajadas_simultaneas"]).unwrap_or(0).min(10),
            bajadas_dias: numero(&v["bajadas_dias"]).unwrap_or(0).min(3650),
            archivar_dias: numero(&v["archivar_dias"]).unwrap_or(30).min(3650),
            bajadas_max: numero(&v["bajadas_max"]).unwrap_or(200).clamp(10, 5000),
            bajadas_url: v["bajadas_url"] != false,
            bajadas_pagina: v["bajadas_pagina"] != false,
            bajadas_salir: v["bajadas_salir"] == true,
            musica_ancho: if v["musica_ancho"] == "amplio" { "amplio" } else { "movil" }.into(),
            musica: v["musica"].as_str().filter(|t| t.len() < 20).unwrap_or("spotify").into(),
            vpn_salida: v["vpn_salida"].as_str().filter(|t| t.len() < 20).unwrap_or("").into(),
            cuentagotas_atajo: v["cuentagotas_atajo"].as_str().filter(|t| t.len() < 40).unwrap_or("").into(),
            colores: v["colores"].as_array().into_iter().flatten().filter_map(|c| crate::cuentagotas::hexa(c.as_str()?)).take(8).collect(),
            clave_largo: v["clave_largo"].as_u64().unwrap_or(20).clamp(8, 64),
            clave_simbolos: v["clave_simbolos"] != false,
            bw_guardar: v["bw_guardar"] != false,
            cierre_fijadas: match v["cierre_fijadas"].as_str() {
                Some(q @ ("descargar" | "cerrar")) => q.into(),
                _ => "restablecer".into(),
            },
            bloqueo: v["bloqueo"] != false,
            sin_bloqueo: match v["sin_bloqueo"].as_array() {
                // Un dominio mal escrito invalidaría todas las excepciones.
                Some(l) => l.iter().filter_map(|s| crate::bloqueo::sitio(&format!("https://{}", s.as_str()?))).collect(),
                None => vec!["youtube.com".into()],
            },
            radio: v["radio"].as_f64().unwrap_or(12.0).clamp(0.0, 40.0),
            yt_ligero: v["yt_ligero"] != false,
            modo_juego: v["modo_juego"] != false,
            yt_ventana: v["yt_ventana"] != false,
            yt_sin_anuncios: v["yt_sin_anuncios"] != false,
            yt_audio: v["yt_audio"] != false,
            yt_luz: v["yt_luz"] == true,
            yt_luz_fuerza: v["yt_luz_fuerza"].as_f64().unwrap_or(70.0).clamp(10.0, 100.0),
            yt_luz_blur: v["yt_luz_blur"].as_f64().unwrap_or(50.0).clamp(0.0, 100.0),
            webs_oscuras: v["webs_oscuras"] == true,
            webs: crate::webs::limpiar(&v["webs"]),
            lectura: crate::lectura::limpiar(&v["lectura"]),
            sin_oscuro: v["sin_oscuro"].as_array().into_iter().flatten()
                .filter_map(|s| crate::bloqueo::sitio(&format!("https://{}", s.as_str()?))).collect(),
            yt_descripcion: v["yt_descripcion"] == true,
            yt_comentarios: v["yt_comentarios"] == true,
            yt_sugerencias: v["yt_sugerencias"] == true,
            yt_chat: v["yt_chat"] == true,
            yt_grande: v["yt_grande"] != false,
            yt_pausa_s: v["yt_pausa_s"].as_u64().unwrap_or(30).clamp(5, 100_000),
            reserva_mb: v["reserva_mb"].as_u64().unwrap_or(40).clamp(20, 1000),
            comun: json!({
                // Sin elegir: barra arriba y lateral a la derecha.
                "derecha": v["derecha"] != false, "ocultar": v["ocultar"] == true, "contraida": v["contraida"] == true,
                "arriba": v["arriba"] != false || v["contraida"] == true, "ancho": ancho(&v["ancho"]),
            }),
            pantallas: v["pantallas"].as_object().into_iter().flatten().filter_map(|(id, p)| {
                let propia: Map<String, Value> = DISPOSICION.into_iter().filter_map(|k| match &p[k] {
                    Value::Bool(b) if k != "ancho" => Some((k.into(), json!(b))),
                    n @ Value::Number(_) if k == "ancho" => Some((k.into(), json!(ancho(n)))),
                    _ => None,
                }).collect();
                (!propia.is_empty()).then(|| (id.clone(), Value::Object(propia)))
            }).collect::<Map<_, _>>().into(),
            pantalla: String::new(),
        };
        c.situar("");
        c
    }

    /// Toma la disposición de una pantalla.
    pub fn situar(&mut self, pantalla: &str) {
        self.pantalla = pantalla.into();
        let propia = &self.pantallas[pantalla];
        let d = |k| propia.get(k).unwrap_or(&self.comun[k]).clone();
        let [derecha, ocultar, arriba, contraida] = ["derecha", "ocultar", "arriba", "contraida"].map(|k| d(k) == true);
        self.ancho = ancho(&d("ancho"));
        (self.derecha, self.ocultar, self.arriba, self.contraida) = (derecha, ocultar, arriba || contraida, contraida);
    }

    pub fn disposicion(&self) -> Value {
        json!({"derecha": self.derecha, "ocultar": self.ocultar, "arriba": self.arriba, "contraida": self.contraida, "ancho": self.ancho})
    }

    /// Ajustes con unos valores cambiados. La disposición va a la pantalla indicada o, con "", a la común;
    /// sin indicarla, a donde salga cada valor en la pantalla actual. Sin valores, la pantalla vuelve a la común.
    pub fn con(&self, valores: &Value, pantalla: Option<&str>) -> Self {
        let mut v = self.json();
        if let (Value::Null, Some(id), Some(p)) = (valores, pantalla, v["pantallas"].as_object_mut()) {
            p.remove(id);
        }
        for (clave, valor) in valores.as_object().into_iter().flatten() {
            let id = match pantalla {
                _ if !DISPOSICION.contains(&clave.as_str()) => "",
                Some(id) => id,
                None if self.pantallas[&self.pantalla].get(clave).is_some() => &self.pantalla,
                None => "",
            };
            if !id.is_empty() {
                v["pantallas"][id][clave] = valor.clone();
            } else if v.get(clave).is_some() {
                v[clave] = valor.clone();
            }
        }
        let mut c = Self::desde(&v);
        c.situar(&self.pantalla);
        c
    }

    /// Lo que se ve en la pantalla actual, con la disposición común aparte.
    pub fn vista(&self) -> Value {
        let mut v = self.json();
        for k in DISPOSICION {
            v[k] = self.disposicion()[k].clone();
        }
        v["comun"] = self.comun.clone();
        v["webs"] = crate::webs::vista(&self.webs);
        v
    }

    pub fn json(&self) -> Value {
        json!({
            "max_vivas": self.max_vivas, "minutos": self.minutos, "ram_mb": self.ram_mb,
            "ancho": self.comun["ancho"], "pantallas": self.pantallas, "buscador": self.buscador, "gpu": self.gpu,
            "derecha": self.comun["derecha"], "ocultar": self.comun["ocultar"], "arriba": self.comun["arriba"],
            "actualizar": self.actualizar, "ia": self.ia, "ia_playwright": self.ia_playwright, "rechazar": self.rechazar, "limpiar": self.limpiar, "conservar": self.conservar,
            "animacion_ms": self.animacion_ms, "cristal": self.cristal, "bloqueo": self.bloqueo, "sin_bloqueo": self.sin_bloqueo, "radio": self.radio,
            "modo_juego": self.modo_juego, "yt_ligero": self.yt_ligero, "yt_ventana": self.yt_ventana, "yt_sin_anuncios": self.yt_sin_anuncios, "yt_audio": self.yt_audio, "yt_luz": self.yt_luz, "yt_luz_fuerza": self.yt_luz_fuerza, "yt_luz_blur": self.yt_luz_blur,
            "webs_oscuras": self.webs_oscuras, "webs": self.webs, "lectura": self.lectura, "sin_oscuro": self.sin_oscuro, "yt_descripcion": self.yt_descripcion,
            "yt_comentarios": self.yt_comentarios, "yt_sugerencias": self.yt_sugerencias, "yt_chat": self.yt_chat, "yt_grande": self.yt_grande, "yt_pausa_s": self.yt_pausa_s, "reserva_mb": self.reserva_mb,
            "contraida": self.comun["contraida"], "opacidad": self.opacidad, "acento": self.acento, "tema": self.tema,
            "menus_iguales": self.menus_iguales, "opacidad_menus": self.opacidad_menus, "restaurar": self.restaurar, "historial": self.historial,
            "reciente": self.reciente, "saltar_dormidas": self.saltar_dormidas, "nueva_abajo": self.nueva_abajo, "ver_ruta": self.ver_ruta,
            "claves_min": self.claves_min, "claves_icono": self.claves_icono, "cuentagotas_barra": self.cuentagotas_barra, "vpn": self.vpn, "vpn_barra": self.vpn_barra, "musica": self.musica, "musica_sin_anuncios": self.musica_sin_anuncios, "musica_barra": self.musica_barra, "musica_ancho": self.musica_ancho, "vpn_salida": self.vpn_salida, "cuentagotas_atajo": self.cuentagotas_atajo, "colores": self.colores, "clave_largo": self.clave_largo, "clave_simbolos": self.clave_simbolos, "bw_guardar": self.bw_guardar,
            "cierre_fijadas": self.cierre_fijadas,
            "bajadas_carpeta": self.bajadas_carpeta, "bajadas_preguntar": self.bajadas_preguntar, "bajadas_tipos": self.bajadas_tipos, "bajadas_asomar": self.bajadas_asomar,
            "bajadas_abrir": self.bajadas_abrir, "bajadas_simultaneas": self.bajadas_simultaneas, "bajadas_dias": self.bajadas_dias, "archivar_dias": self.archivar_dias, "bajadas_max": self.bajadas_max,
            "bajadas_url": self.bajadas_url, "bajadas_pagina": self.bajadas_pagina, "bajadas_salir": self.bajadas_salir,
        })
    }

    pub fn guardar(&self, datos: &Path) {
        escribir(&datos.join("config.json"), &self.json());
    }

    /// Ancho real de la barra lateral.
    pub fn lado(&self) -> f64 {
        if self.contraida { 56.0 } else { self.ancho }
    }
}

pub struct Opciones {
    pub datos: PathBuf,
    pub sin_limites: bool,
    /// Ventana de usar y tirar: no lee ni guarda la sesión.
    pub temporal: bool,
    /// Ventana privada: además de temporal, con sus propias cookies y datos, que se borran al cerrarla.
    pub privada: bool,
    /// En lugar del ajuste guardado.
    pub gpu: Option<bool>,
    pub urls: Vec<String>,
    /// Las da otro programa: van a la ventana de la sesión.
    pub de_fuera: bool,
    /// Dónde abrir la ventana: la de una pestaña arrastrada fuera de otra.
    pub en: Option<(f64, f64)>,
}

impl Opciones {
    /// majin --abrir DIRECCIÓN
    /// majin [--datos CARPETA] [--sin-limites] [--temporal | --privada] [--con-gpu | --sin-gpu] [--en X,Y] [URL...]
    pub fn leer() -> Self {
        let mut o = Opciones { datos: crate::sistema::carpeta_datos().unwrap_or_else(|| "datos".into()), sin_limites: false, temporal: false, privada: false, gpu: None, urls: vec![], de_fuera: false, en: None };
        let mut args = env::args().skip(1);
        while let Some(a) = args.next() {
            match a.as_str() {
                "--datos" => {
                    if let Some(d) = args.next() {
                        o.datos = d.into();
                    }
                }
                // Detrás solo va la dirección: lo que otro programa añada no puede cambiar nada más.
                "--abrir" => {
                    o.urls = args.next().as_deref().and_then(crate::fuera::direccion).into_iter().collect();
                    o.de_fuera = !o.urls.is_empty();
                    break;
                }
                "--sin-limites" => o.sin_limites = true,
                "--temporal" => o.temporal = true,
                "--privada" => (o.temporal, o.privada) = (true, true),
                "--con-gpu" => o.gpu = Some(true),
                "--sin-gpu" => o.gpu = Some(false),
                "--en" => o.en = args.next().as_deref().and_then(leer_punto),
                u if u.starts_with("http://") || u.starts_with("https://") => o.urls.push(a),
                _ => {}
            }
        }
        let _ = fs::create_dir_all(&o.datos);
        o
    }
}

/// «X,Y», con números normales.
fn leer_punto(t: &str) -> Option<(f64, f64)> {
    let (x, y) = t.split_once(',')?;
    let (x, y) = (x.trim().parse::<f64>().ok()?, y.trim().parse::<f64>().ok()?);
    (x.is_finite() && y.is_finite()).then_some((x, y))
}

fn ancho(v: &Value) -> f64 {
    v.as_f64().unwrap_or(240.0).clamp(160.0, 600.0)
}

pub fn tema(v: &Value) -> Value {
    let punto = |p: &Value| Some([p[0].as_f64()?.clamp(0.0, 1.0), p[1].as_f64()?.clamp(0.0, 1.0)]);
    let puntos: Vec<_> = v["puntos"].as_array().into_iter().flatten().filter_map(punto).take(3).collect();
    json!({
        "puntos": puntos,
        "luz": v["luz"].as_f64().unwrap_or(0.88).clamp(0.4, 0.95),
        "armonia": v["armonia"].as_u64().filter(|n| *n < 3),
        "grano": v["grano"].as_u64().unwrap_or(0).min(15),
        "modo": v["modo"].as_str().filter(|m| ["auto", "claro"].contains(m)).unwrap_or("oscuro"),
    })
}

fn es_color(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// Número escrito como número o como texto (las listas de opciones lo dan así).
fn numero(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_str()?.parse().ok())
}

pub fn leer_json(ruta: &Path) -> Value {
    fs::read_to_string(ruta).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)
}

pub fn fecha(ruta: &Path) -> Option<std::time::SystemTime> {
    fs::metadata(ruta).and_then(|m| m.modified()).ok()
}

/// Escribe en un temporal y renombra, para no dejar el archivo a medias.
pub fn escribir(ruta: &Path, v: &Value) -> bool {
    // Puede haber otra ventana guardando a la vez.
    let tmp = ruta.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, format!("{v:#}")).is_ok() && fs::rename(tmp, ruta).is_ok()
}

/// CSS propio del usuario para la barra.
pub fn estilo(datos: &Path) -> String {
    let ruta = datos.join("estilo.css");
    if !ruta.exists() {
        let base = ":root {\n  --tinte: rgb(10 11 16 / .5);\n  --texto: #eceef4;\n  --acento: #9cc9ff;\n  --radio: 11px;\n}\n";
        let _ = fs::write(&ruta, base);
    }
    fs::read_to_string(ruta).unwrap_or_default()
}

/// Convierte lo escrito en una dirección o en una búsqueda.
pub fn destino(texto: &str, buscador: &str) -> Option<String> {
    let t = texto.trim();
    if t.is_empty() {
        return None;
    }
    let min = t.to_ascii_lowercase();
    if crate::interna(&min).is_some() {
        return Some(min);
    }
    if ["http://", "https://", "file:///"].iter().any(|e| min.starts_with(e)) {
        return Some(t.into());
    }
    let host = min.split(['/', '?', '#']).next().unwrap_or("");
    let (nombre, puerto) = host.split_once(':').unwrap_or((host, ""));
    let valido = !t.contains(char::is_whitespace) && !host.contains('@') && puerto.chars().all(|c| c.is_ascii_digit());
    if valido && (nombre == "localhost" || nombre == "127.0.0.1") {
        return Some(format!("http://{t}"));
    }
    if valido && nombre.contains('.') && !nombre.starts_with('.') && !nombre.ends_with('.') {
        return Some(format!("https://{t}"));
    }
    Some(format!("{buscador}{}", codificar(t)))
}

/// Prepara un texto para ir dentro de una dirección.
pub fn codificar(t: &str) -> String {
    t.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Config, destino, leer_punto};
    use serde_json::{Value, json};

    #[test]
    fn disposicion_por_pantalla() {
        let mut c = Config::desde(&json!({"arriba": true, "derecha": false, "ancho": 300, "pantallas": {"B": {"derecha": true, "ancho": "x", "gpu": false}, "C": {"nada": 1}, "D": 3}}));
        assert_eq!(c.json()["pantallas"], json!({"B": {"derecha": true}}));
        assert!(!c.derecha && c.arriba);
        c.situar("B");
        assert!(c.derecha && c.arriba && c.ancho == 300.0 && c.json()["derecha"] == false && c.vista()["derecha"] == true);
        // Sin decir dónde: lo propio se queda en la pantalla y lo demás es común.
        c = c.con(&json!({"derecha": false, "ocultar": true, "radio": 5}), None);
        assert!(!c.derecha && c.ocultar && c.radio == 5.0);
        assert_eq!(c.json()["pantallas"], json!({"B": {"derecha": false}}));
        assert_eq!(c.json()["ocultar"], true);
        // En otra pantalla no cambia la actual.
        c = c.con(&json!({"contraida": true, "arriba": true}), Some("A"));
        assert!(!c.contraida && c.pantalla == "B");
        c.situar("A");
        assert!(c.contraida && c.lado() == 56.0);
        // Lo común no pisa lo propio.
        c = c.con(&json!({"contraida": false, "derecha": true}), Some(""));
        assert!(c.contraida && c.derecha);
        c = c.con(&Value::Null, Some("A"));
        assert!(!c.contraida && c.json()["pantallas"] == json!({"B": {"derecha": false}}));
        assert_eq!(Config::desde(&c.json()).json(), c.json());
    }

    #[test]
    fn direcciones_y_busquedas() {
        let d = |t| destino(t, "b?q=").unwrap_or_default();
        assert_eq!(d("example.com/a b"), "b?q=example.com%2Fa%20b");
        assert_eq!(d("example.com/a"), "https://example.com/a");
        assert_eq!(d("localhost:3000"), "http://localhost:3000");
        assert_eq!(d("HTTPS://x.es"), "HTTPS://x.es");
        assert_eq!(d("año & más"), "b?q=a%C3%B1o%20%26%20m%C3%A1s");
        assert_eq!(d("javascript:alert(1)"), "b?q=javascript%3Aalert%281%29");
        assert_eq!(d("  "), "");
    }

    #[test]
    fn punto_de_la_ventana() {
        assert_eq!(leer_punto("120,-40.5"), Some((120.0, -40.5)));
        for malo in ["", "1", "1,", "a,2", "NaN,1", "1,inf"] {
            assert_eq!(leer_punto(malo), None, "{malo}");
        }
    }
}
