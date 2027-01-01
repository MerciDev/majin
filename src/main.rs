#![windows_subsystem = "windows"]
#![recursion_limit = "256"]

#[cfg_attr(windows, path = "win/avisos.rs")]
#[cfg_attr(target_os = "macos", path = "mac/avisos.rs")]
mod avisos;
mod acceso;
mod actualizar;
mod archivo;
#[cfg_attr(windows, path = "win/bajada.rs")]
#[cfg_attr(target_os = "macos", path = "mac/bajada.rs")]
mod bajada;
mod bitwarden;
mod bloqueo;
mod claves;
mod config;
mod cookies;
mod cuentagotas;
mod dormir;
mod emergentes;
mod musica;
mod notas;
#[cfg(windows)]
mod ia;
#[cfg(windows)]
mod playwright;
mod nube;
mod servidor;
mod descargas;
mod dividir;
mod espacios;
#[cfg(windows)]
#[path = "win/gotero.rs"]
mod gotero;
mod fuera;
mod hallar;
#[cfg_attr(target_os = "macos", path = "mac/extensiones.rs")]
mod extensiones;
mod historial;
mod importar;
mod juego;
mod lectura;
mod llavero;
mod marcadores;
mod medios;
#[cfg_attr(windows, path = "win/motor.rs")]
#[cfg_attr(target_os = "macos", path = "mac/motor.rs")]
mod motor;
mod pantallas;
mod pdf;
mod permisos;
mod packs;
mod paso;
#[cfg_attr(windows, path = "win/predeterminado.rs")]
#[cfg_attr(target_os = "macos", path = "mac/predeterminado.rs")]
mod predeterminado;
mod procesos;
#[cfg_attr(windows, path = "win/red.rs")]
#[cfg_attr(target_os = "macos", path = "mac/red.rs")]
mod red;
#[cfg(any(test, target_os = "macos"))]
#[path = "mac/reglas.rs"]
mod reglas;
mod reposo;
mod ruta;
mod sesion;
#[cfg_attr(windows, path = "win/sistema.rs")]
#[cfg_attr(target_os = "macos", path = "mac/sistema.rs")]
mod sistema;
mod ventanas;
mod webs;
mod vpn;
mod youtube;

use config::Config;
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::{Arc, atomic::{AtomicBool, Ordering}},
    time::{Duration, Instant},
};
use tao::{
    dpi::LogicalSize,
    event::{Event, StartCause, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::{Fullscreen, ResizeDirection, Window, WindowBuilder},
};
use youtube::Video;
use wry::{
    NewWindowResponse, PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder,
    dpi::{LogicalPosition, LogicalSize as Size},
};

/// Cristal que queda a la vista alrededor de la página.
const MARGEN: f64 = 8.0;
/// Alto de la barra superior.
const CABECERA: f64 = 48.0;
/// Página interna que dibuja la propia barra.
const AJUSTES: &str = "majin:ajustes";
const PROCESOS: &str = "majin:procesos";
const HISTORIAL: &str = "majin:historial";
const MARCADORES: &str = "majin:marcadores";
const DESCARGAS: &str = "majin:descargas";

/// Título de una página propia, de las que pinta la barra.
pub fn interna(url: &str) -> Option<&'static str> {
    match url {
        AJUSTES => Some("Ajustes"),
        PROCESOS => Some("Procesos"),
        HISTORIAL => Some("Historial"),
        MARCADORES => Some("Marcadores"),
        DESCARGAS => Some("Descargas"),
        _ => None,
    }
}
const PULSO: Duration = Duration::from_secs(3);
/// Un vídeo avisa cada dos segundos mientras se reproduce.
const REPRODUCIENDO: Duration = Duration::from_secs(8);
/// Avisa de formularios a medias y de uso de cámara o micrófono.
const VIGIA: &str = r#"(() => {
  if (window === top) new PerformanceObserver((l, o) => {
    if (!l.getEntriesByName('first-contentful-paint').length) return;
    o.disconnect();
    window.ipc && window.ipc.postMessage('pintada');
  }).observe({ type: 'paint', buffered: true });
  const avisar = () => window.ipc && window.ipc.postMessage('proteger');
  addEventListener('input', e => { if (e.isTrusted) avisar(); }, { capture: true });
  const toque = e => {
    if (!e.isTrusted) return;
    for (const t of ['pointerdown', 'keydown']) removeEventListener(t, toque, true);
    window.ipc && window.ipc.postMessage('tocada');
  };
  for (const t of ['pointerdown', 'keydown']) addEventListener(t, toque, { capture: true, passive: true });
  // Una pestaña de otra ventana de Majin pasa por encima: se avisa para que salga el lateral.
  let arrastre = 0;
  addEventListener('dragover', e => {
    if (!e.isTrusted || e.timeStamp - arrastre < 200 || !e.dataTransfer || !e.dataTransfer.types.includes('application/x-majin-pestana')) return;
    arrastre = e.timeStamp;
    window.ipc && window.ipc.postMessage('arrastre');
  }, { capture: true, passive: true });
  const m = navigator.mediaDevices;
  if (m && m.getUserMedia) {
    const original = m.getUserMedia.bind(m);
    m.getUserMedia = c => { avisar(); return original(c); };
  }
})();"#;

pub enum Ev {
    Ui(String),
    /// Descarga que espera a que se elija dónde guardarla.
    #[cfg(windows)]
    PreguntarBajada(u64),
    /// Color cogido con el cuentagotas del sistema, o nada si se canceló.
    Color(Option<String>),
    /// Cómo va la VPN: conectando, lista, fallo o apagada.
    Vpn(String),
    Musica(u32, String),
    /// Ventana de inicio de sesión ya creada, o que su web cierra.
    Emergente(u32),
    CerrarEmergente(u32),
    Titulo(u32, String),
    Carga(u32, bool, String),
    /// Empieza a ir a otra página.
    Cargando(u32, u64, String),
    /// Primer clic o tecla en la página.
    Tocada(u32),
    /// Ha terminado ese viaje, bien o mal.
    Cargada(u32, u64),
    /// La animación de carga ya se ha visto lo suficiente.
    Destapar(u32, u32),
    /// La web ya tiene algo que enseñar.
    Pintada(u32),
    /// Una página que vuelve ya se ha redibujado.
    Fotograma(u32),
    /// Hay una pestaña arrastrándose por encima de una página.
    Arrastre,
    /// Si una página dibuja por su cuenta.
    Lienzo(u32, bool),
    /// Lo elegido en el modo lectura, y una página en la que no hay nada que leer.
    Lectura(u32, String),
    SinArticulo(u32),
    /// Otra ventana, de Majin o no, ha pasado delante.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    Delante,
    /// Otro programa ha abierto un enlace.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    Enlaces,
    /// Se ha contestado si Majin es el navegador predeterminado.
    #[cfg_attr(windows, allow(dead_code))]
    Predeterminado,
    /// Otra ventana se ha quedado con esta pestaña.
    Entregada(u32),
    /// Una navegación (por su número) lleva un rato sin pintar nada.
    Vacia(u32, u32),
    /// Cambia el recorrido de una pestaña.
    Ruta(u32, Value),
    Abrir(String),
    Proteger(u32),
    Sonido(u32),
    /// El ratón toca el borde de arriba a pantalla completa.
    Borde(bool),
    /// El ratón ha salido del lateral asomado.
    FueraLateral,
    /// Lo que la web dice de su reproducción.
    Medio(u32, String),
    Baja(u64, descargas::Baja),
    Completa(u32, bool),
    Video(u32, String),
    Bloqueo(bool),
    /// Extensión descargada: identificador, carpeta y si fue bien.
    Bajada(String, PathBuf, bool),
    Instalada(Option<String>, PathBuf, bool),
    Ventanita(String),
    /// Una web pide un permiso: su número, la pestaña, el sitio y cuál.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    Permiso(u32, u32, String, &'static str),
    /// Los que ya se han decidido: sitio, cuál y si se le deja.
    Permisos(Vec<(String, &'static str, bool)>),
    PermisosCambian,
    /// Aviso de una web: su número (cero si lo enseña el sistema), la pestaña, el sitio, el título y el texto.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    Aviso(u32, u32, String, [String; 2]),
    AvisoPulsado(u32),
    /// Ha cambiado el zoom de una página.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    Zoom(u32),
    /// De la página que se va a dormir: por dónde iba y su foto.
    Sitio(u64, f64, String),
    Foto(u64, String),
    /// Lo escrito en una página, para buscar en ella.
    Texto(u32, String),
    /// Una página despierta ya está donde se dejó.
    Colocada(u32),
    /// Lo leído de un perfil de otro navegador.
    Importado(String, Box<importar::Traido>),
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    AbrirFondo(String),
    /// Se ha pulsado dentro de una página.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    Pulsada(u32),
    Icono(u32, String),
    Cookies(Vec<cookies::Cookie>),
    /// Resultado de abrir la caja fuerte, y qué se pidió.
    Caja(&'static str, Result<claves::Llave, claves::Fallo>),
    /// Han pedido cuentas desde un campo: pestaña, dirección de quien lo pide y sitio del campo.
    Campo(u32, String, [f64; 4]),
    /// Petición de una clave de acceso: pestaña, dirección y datos.
    Acceso(u32, String, String),
    Bw(llavero::Bw),
    /// El enlace que se acaba de pulsar va en segundo plano.
    Fondo,
    Procesos(Vec<procesos::Proceso>),
    /// Versión que se acaba de poner, si había alguna.
    Version(Result<Option<actualizar::Nueva>, ()>),
    VersionAvance(f64),
    VersionPuesta(bool),
    EsPdf(u32, bool),
    /// Archivos leídos de un pack de enlaces.
    Pack(serde_json::Value),
    Nube(nube::Recado),
    /// Una página ha intentado abrir una ventana que nadie ha pedido.
    Frenada(u32, String),
    #[cfg(windows)]
    Ia(ia::Pide, ia::Fin),
    #[cfg(windows)]
    Playwright(playwright::Pw),
    /// Una pestaña ya tiene sesión para Playwright: de qué conexión, cuál, sus datos y la sesión.
    #[cfg(windows)]
    Unida(u32, u32, Value, String),
    /// Enlace de verdad sacado de la página de un archivo.
    PackDirecto(String),
    PdfTraido(u32, Option<(String, Vec<u8>)>),
    /// Ya hace rato que se copió una contraseña.
    Copiada(u32),
    Atajo(Atajo),
    Salir,
}

#[derive(Clone, Copy)]
pub enum Atajo {
    Nueva,
    Cerrar,
    Direccion,
    Barra,
    Ajustes,
    Reabrir,
    Completa,
    Escape,
    Salir,
    Claves,
    Ventana,
    Privada,
    Historial,
    Marcar,
    Marcadores,
    EnPestanas,
    Pagina(&'static str),
    Rotar(bool),
    /// Atrás (`false`) o adelante cuando el motor ya no puede.
    Paso(bool),
    Cuentagotas,
}

/// Lo que una web puede decir a Majin; la dirección de quien lo dice la pone el motor.
pub fn aviso_web(id: u32, url: &str, t: &str) -> Option<Ev> {
    let resto = |p: &str| t.strip_prefix(p).map(String::from);
    Some(match t {
        "proteger" => Ev::Proteger(id),
        "tocada" => Ev::Tocada(id),
        "fondo" => Ev::Fondo,
        "pintada" => Ev::Pintada(id),
        "fotograma" => Ev::Fotograma(id),
        "arrastre" => Ev::Arrastre,
        "aviso" => Ev::AvisoPulsado(id),
        "colocada" => Ev::Colocada(id),
        _ => {
            if let Some(t) = t.strip_prefix("clave:") {
                let n: Vec<f64> = t.split(',').filter_map(|n| n.parse().ok()).filter(|n: &f64| n.is_finite()).collect();
                Ev::Campo(id, url.into(), n.try_into().ok()?)
            } else if let Some(t) = resto("acceso:").filter(|t| t.len() < 1 << 18) {
                Ev::Acceso(id, url.into(), t)
            } else if let Some(t) = resto("musica:").filter(|t| t.len() < 1 << 19) {
                Ev::Musica(id, t)
            } else if let Some(t) = resto("lectura:").filter(|t| t.len() < 60) {
                Ev::Lectura(id, t)
            } else if let Some(t) = resto("frenada:").filter(|t| t.len() < 1 << 14) {
                Ev::Frenada(id, t)
            } else if let Some(t) = resto("yt:") {
                Ev::Video(id, t)
            } else {
                Ev::Medio(id, resto("medio:")?)
            }
        }
    })
}

struct Pestana {
    id: u32,
    /// La misma en todas las ventanas y al reabrir.
    clave: u64,
    url: String,
    titulo: String,
    icono: String,
    /// Icono en base64 y si la barra ya lo tiene.
    png: String,
    png_enviado: bool,
    /// Sitio al que pertenece el icono e intentos de leerlo.
    png_sitio: Option<String>,
    png_intentos: u8,
    /// Al cerrarla se descarga, pero sigue en la barra como un marcador.
    fija: bool,
    /// Página y título a los que vuelve una fijada.
    origen: (String, String),
    espacio: u32,
    carpeta: Option<u32>,
    /// No se duerme nunca.
    despierta: bool,
    protegida: bool,
    uso: Instant,
    /// Cuándo se vio por última vez, en segundos; dura entre sesiones.
    usada: u64,
    /// Último aviso de un vídeo en marcha.
    avance: Option<Instant>,
    /// El motor está oscureciendo su web.
    oscura: bool,
    sonido: medios::Sonido,
    ruta: ruta::Ruta,
    cargando: bool,
    /// Cuántas páginas ha abierto.
    visitas: u32,
    /// El último viaje, y si ya ha llegado su página: hasta entonces sigue la anterior.
    viaje: u64,
    llegada: bool,
    /// Cuándo se tapó con la animación de carga.
    tapada: Option<Instant>,
    /// Web de la última.
    visitada: Option<String>,
    /// Ya ha pintado algo, y ya se enseña.
    pintada: bool,
    lista: bool,
    /// Empezar el vídeo al terminar de cargar.
    empezar: bool,
    /// Foto y sitio con los que se durmió.
    recuerdo: Option<dormir::Recuerdo>,
    /// Hasta dónde tiene que volver al pintarse, y si está en ello.
    vuelve: Option<f64>,
    volviendo: bool,
    /// Texto al que ir cuando se enseñe.
    hallar: Option<String>,
    /// Web cuyos ajustes lleva puestos y cuáles hay que quitar al salir de ella.
    sitio_web: Option<String>,
    mudo_web: bool,
    con_estilo: bool,
    con_calidad: bool,
    /// El último zoom puesto por Majin, o con el que se durmió.
    zoom: f64,
    /// Enseña un PDF.
    pdf: bool,
    /// De qué pestaña salió, para volver a ella con «Atrás».
    madre: Option<u32>,
    vista: Option<WebView>,
}

impl Pestana {
    fn reproduce(&self) -> bool {
        self.avance.is_some_and(|a| a.elapsed() < REPRODUCIENDO)
    }
}

// En macOS no hay extensiones.
#[cfg_attr(target_os = "macos", allow(dead_code))]
struct App {
    // Las vistas deben destruirse antes que el contexto y la ventana.
    pestanas: Vec<Pestana>,
    descargas: descargas::Descargas,
    packs: packs::Packs,
    reposo: reposo::Reposo,
    juego: juego::Juego,
    nube: nube::Nube,
    #[cfg(windows)]
    ia: ia::Ia,
    #[cfg(windows)]
    playwright: playwright::Playwright,
    ventanita: Option<extensiones::Ventanita>,
    emergentes: Vec<emergentes::Emergente>,
    /// Ventanas que no se han dejado abrir a la página de cada pestaña.
    frenadas: std::collections::HashMap<u32, Vec<String>>,
    /// La pestaña de la música y si se está viendo.
    musica: Option<u32>,
    musica_abierta: bool,
    /// Cuánto se ve el panel de la música (0 a 1) y su animación.
    musica_apertura: f64,
    /// Colores del tema, para las páginas propias que no son la barra.
    paleta: String,
    musica_animacion: (Instant, f64, f64),
    barra: Option<WebView>,
    ctx: WebContext,
    ventana: Window,
    proxy: EventLoopProxy<Ev>,
    cfg: Config,
    args: String,
    datos: PathBuf,
    activa: u32,
    siguiente: u32,
    /// Pestaña que manejan los controles de reproducción.
    medio: u32,
    espacios: Vec<espacios::Espacio>,
    espacio: u32,
    /// Último espacio de los que se guardan.
    espacio_fijo: u32,
    carpetas: Vec<espacios::Carpeta>,
    historial: historial::Historial,
    marcadores: marcadores::Marcadores,
    extensiones: Vec<extensiones::Extension>,
    /// Extensiones tal como las ve la barra, y la instalación en curso.
    fichas: Vec<Value>,
    instalando: Value,
    fichas_enviadas: bool,
    /// Barra a la vista sobre la página mientras la ocultación automática está activa.
    asomada: bool,
    llavero: llavero::Llavero,
    /// Cuánto se ve la barra, de 0 a 1, y la animación en curso: inicio, origen y meta.
    apertura: f64,
    animacion: (Instant, f64, f64),
    /// Menú principal sobre la página (x, y, ancho, alto), cuánto se ve y su animación.
    menu: [f64; 4],
    menu_apertura: f64,
    menu_animacion: (Instant, f64, f64),
    /// Últimas pestañas cerradas.
    cerradas: Vec<String>,
    completa: bool,
    /// Vigila el ratón mientras dura la pantalla completa.
    borde: Option<Arc<AtomicBool>>,
    /// Vigía del ratón mientras el lateral está asomado.
    lateral: Option<Arc<AtomicBool>>,
    paso: Option<paso::Paso>,
    parejas: Vec<dividir::Pareja>,
    permisos: permisos::Permisos,
    importando: bool,
    sueno: dormir::Dormir,
    zooms: webs::Zooms,
    hallar: hallar::Hallar,
    notas: notas::Notas,
    archivo: archivo::Archivo,
    /// Se está arrastrando una pestaña hacia un lado de la página.
    soltando: bool,
    guardar: bool,
    sesion: bool,
    /// Si es el navegador del sistema.
    predeterminado: bool,
    /// Ventana privada.
    privada: bool,
    version: actualizar::Version,
    /// Webs recién cerradas, pendientes de olvidar.
    olvidar: Vec<String>,
    limpiar: bool,
    /// Direcciones por abrir cuando termine de instalarse el bloqueador.
    espera: Option<Vec<String>>,
    /// Sitios permitidos del bloqueador que se está instalando, y fallos seguidos.
    bloqueo_en_marcha: Option<Vec<String>>,
    bloqueo_fallos: u8,
    /// Última lectura del procesador de cada proceso.
    medidas: std::collections::HashMap<u32, (Instant, u64)>,
    /// Cuándo se pulsó un enlace para abrirlo en segundo plano.
    fondo: Option<Instant>,
    otras: ventanas::Otras,
    sincronia: sesion::Sincronia,
    ram: u64,
    enviado: String,
    /// Pantallas conectadas y salida en la que está la ventana.
    pantallas: Value,
    salida: Option<String>,
    /// Ajustes al arrancar, para saber cuáles esperan a reiniciar.
    inicial: Value,
}

impl App {
    /// Con la ocultación automática, la barra solo reserva sitio en una pestaña vacía que la necesite para escribir la dirección.
    fn barra_fija(&self) -> bool {
        !self.cfg.ocultar || (!self.cfg.arriba && self.pos(self.activa).is_none_or(|i| self.pestanas[i].url.is_empty()))
    }

    fn zonas(&self) -> (Rect, Rect) {
        let t = self.ventana.inner_size().to_logical::<f64>(self.ventana.scale_factor());
        let rect = |x: f64, y: f64, w: f64, h: f64| Rect {
            position: LogicalPosition::new(x, y).into(),
            size: Size::new(w.max(0.0), h.max(0.0)).into(),
        };
        // La barra ocupa toda la ventana, bajo la página, para que el cristal sea una sola pieza.
        let barra = rect(0.0, 0.0, t.width, t.height);
        if self.completa {
            return (barra, barra);
        }
        // La web solo se recoloca una vez, cuando la barra ya ha terminado de abrirse.
        let lado = if self.barra_fija() && self.apertura >= 1.0 { self.cfg.lado().min(t.width) } else { MARGEN };
        let x = if self.cfg.derecha { MARGEN } else { lado };
        let y = if self.cfg.arriba { CABECERA } else { MARGEN };
        (barra, rect(x, y, t.width - lado - MARGEN, t.height - y - MARGEN))
    }

    fn colocar(&self) {
        let b = self.zonas().0;
        if let Some(v) = &self.barra {
            let _ = v.set_bounds(b);
        }
        // Las ocultas se ajustan al activarse.
        if let Some(v) = self.vista_activa() {
            if self.vista_de(self.activa).is_none() {
                motor::tapar(v);
            }
            motor::colocar(v, self.trozo(self.activa));
        }
        if let Some(id) = self.companera_de(self.activa)
            && let Some(v) = self.pos(id).and_then(|i| self.pestanas[i].vista.as_ref())
        {
            if self.completa || self.vista_de(id).is_none() {
                motor::tapar(v);
            }
            motor::colocar(v, self.trozo(id));
        }
        self.colocar_musica();
        self.colocar_emergentes();
        self.recortar();
    }

    /// Redondea la página y descubre la barra que tiene debajo.
    fn recortar(&self) {
        self.recortar_pagina();
        // La música, en su panel, y la ventana de inicio de sesión, encima y con la misma forma.
        let musica = self.musica.filter(|_| self.musica_apertura > 0.0 && !self.completa).and_then(|id| self.vista_de(id));
        let emergente = self.delante().map(|e| &e.vista);
        if musica.is_none() && emergente.is_none() {
            return;
        }
        let escala = self.ventana.scale_factor();
        let radio = (self.cfg.radio * escala) as i32;
        let tapa = !(self.barra_fija() && self.apertura >= 1.0);
        let corte = if tapa { self.apertura * (self.cfg.lado() - MARGEN) } else { 0.0 };
        let [x, y, ancho, alto] = self.menu;
        let poner = |v: &WebView, w: Rect, aire: f64, lejos: i32| {
            let origen = w.position.to_logical::<f64>(escala);
            let c = ((corte - aire).max(0.0) * escala) as i32;
            let hueco = (self.menu_apertura > 0.0).then(|| [x - origen.x, y - origen.y, ancho, alto * self.menu_apertura, 12.0].map(|n| (n * escala).round() as i32));
            motor::recortar(v, w.size.to_physical::<i32>(escala), radio, if self.cfg.derecha { (lejos, c) } else { (c, lejos) }, hueco, (0, 0));
            motor::subir(v);
        };
        if let Some(v) = musica {
            let r = self.rect_musica();
            let z = self.zonas().1;
            let (zp, zs) = (z.position.to_logical::<f64>(escala), z.size.to_logical::<f64>(escala));
            let rp = r.position.to_logical::<f64>(escala);
            let rs = r.size.to_logical::<f64>(escala);
            // Lo que separa el panel del borde por el que entra el lateral.
            let aire = if self.cfg.derecha { zp.x + zs.width - rp.x - rs.width } else { rp.x - zp.x };
            // Al abrirse se descubre desde el lateral, y al cerrarse se recoge hacia él.
            let t = self.musica_apertura;
            let lejos = ((1.0 - t) * rs.width * escala).round() as i32;
            poner(v, r, aire, lejos);
        }
        if let Some(v) = emergente {
            // Con la pantalla dividida, solo lo que el lateral le pise a su lado.
            let w = self.trozo(self.activa);
            let c = self.cortes(w, if self.cfg.derecha { (0.0, corte) } else { (corte, 0.0) });
            let propio = if self.cfg.derecha { c.1 } else { c.0 } as f64 / escala;
            poner(v, w, corte - propio, 0);
        }
    }

    fn recortar_pagina(&self) {
        let w = self.zonas().1;
        let sale = self.paso.as_ref().map(|p| p.sale);
        // Cada una con la que tenga al lado.
        let grupo = |id: u32| [self.companera_de(id).filter(|_| !self.completa), Some(id)].into_iter().flatten().filter_map(|id| self.vista_de(id).map(|v| (v, self.trozo(id))));
        if grupo(self.activa).chain(sale.into_iter().flat_map(grupo)).next().is_some() {
            let escala = self.ventana.scale_factor();
            let radio = if self.completa { 0.0 } else { self.cfg.radio * escala };
            // Al asomarse, la barra tapa la página: se recorta ese trozo en vez de recolocar la web.
            let tapa = !self.completa && !(self.barra_fija() && self.apertura >= 1.0);
            let corte = if tapa { self.apertura * (self.cfg.lado() - MARGEN) } else { 0.0 };
            let lados = if self.cfg.derecha { (0.0, corte) } else { (corte, 0.0) };
            let [x, y, ancho, alto] = self.menu;
            self.colocar_ventanita();
            let recortar = |v: &WebView, w: Rect, d: (i32, i32)| {
                let origen = w.position.to_logical::<f64>(escala);
                let hueco = (self.menu_apertura > 0.0)
                    .then(|| [x - origen.x, y - origen.y, ancho, alto * self.menu_apertura, 12.0].map(|n| (n * escala).round() as i32));
                motor::recortar(v, w.size.to_physical(escala), radio as i32, self.cortes(w, lados), hueco, d);
            };
            let talla = w.size.to_physical::<i32>(escala);
            let Some((sale, d1, d2)) = self.desplazadas(talla.width as f64, talla.height as f64, escala) else {
                return grupo(self.activa).for_each(|(v, w)| recortar(v, w, (0, 0)));
            };
            for ((v, w), d) in grupo(sale).map(|x| (x, d1)).chain(grupo(self.activa).map(|x| (x, d2))) {
                recortar(v, w, d);
                let o = w.position.to_physical::<i32>(escala);
                paso::poner(v, (o.x, o.y), d);
            }
        }
    }

    /// Avanza un fotograma la apertura de la barra; devuelve si queda animación.
    fn animar(&mut self) -> bool {
        let meta = if self.asomada || self.barra_fija() { 1.0 } else { 0.0 };
        if self.animacion.2 != meta {
            self.animacion = (Instant::now(), self.apertura, meta);
        }
        let meta_menu = self.menu_animacion.2;
        let meta_musica = if self.musica_abierta && !self.completa && self.musica.is_some() { 1.0 } else { 0.0 };
        if self.musica_animacion.2 != meta_musica {
            self.musica_animacion = (Instant::now(), self.musica_apertura, meta_musica);
        }
        if self.apertura == meta && self.menu_apertura == meta_menu && self.musica_apertura == meta_musica && self.paso.is_none() {
            return false;
        }
        self.avanzar_paso();
        // Misma curva que en la barra.
        let ms = self.cfg.animacion_ms as f64;
        let valor = |(inicio, origen, meta): (Instant, f64, f64)| {
            let t = inicio.elapsed().as_secs_f64() * 1000.0 / ms.max(1.0);
            if t >= 1.0 || ms == 0.0 { meta } else { origen + (meta - origen) * (1.0 - (1.0 - t).powi(3)) }
        };
        let (antes, antes_musica) = (self.apertura, self.musica_apertura);
        self.apertura = valor(self.animacion);
        self.menu_apertura = valor(self.menu_animacion);
        self.musica_apertura = valor((self.musica_animacion.0, self.musica_animacion.1, meta_musica));
        if (self.apertura == meta && antes != meta) || (self.musica_apertura == 0.0) != (antes_musica == 0.0) {
            self.colocar();
        } else {
            self.recortar();
        }
        if self.apertura == meta && self.menu_apertura == meta_menu && self.musica_apertura == meta_musica && self.paso.is_none() {
            return false;
        }
        motor::esperar_fotograma();
        true
    }

    fn crear_barra(&mut self) -> wry::Result<()> {
        let proxy = self.proxy.clone();
        let zona = self.zonas().0;
        let html = include_str!("../ui/barra.html")
            .replace("/*AJUSTES_CSS*/", include_str!("../ui/ajustes.css"))
            .replace("/*AJUSTES_JS*/", include_str!("../ui/ajustes.js"))
            .replace("/*DESCARGAS_CSS*/", include_str!("../ui/descargas.css"))
            .replace("/*DESCARGAS_JS*/", include_str!("../ui/descargas.js"))
            .replace("/*VPN_CSS*/", include_str!("../ui/vpn.css"))
            .replace("/*VPN_JS*/", include_str!("../ui/vpn.js"))
            .replace("/*MUSICA_CSS*/", include_str!("../ui/musica.css"))
            .replace("/*MUSICA_JS*/", include_str!("../ui/musica.js"))
            .replace("/*VERSION_CSS*/", include_str!("../ui/version.css"))
            .replace("/*VERSION_JS*/", include_str!("../ui/version.js"))
            .replace("/*NUBE_JS*/", include_str!("../ui/nube.js"))
            .replace("/*IA_JS*/", include_str!("../ui/ia.js"))
            .replace("/*PERMISOS_CSS*/", include_str!("../ui/permisos.css"))
            .replace("/*NOTAS_CSS*/", include_str!("../ui/notas.css"))
            .replace("/*NOTAS_JS*/", include_str!("../ui/notas.js"))
            .replace("/*HALLAR_JS*/", include_str!("../ui/hallar.js"))
            .replace("/*WEBS_JS*/", include_str!("../ui/webs.js"))
            .replace("/*IMPORTAR_JS*/", include_str!("../ui/importar.js"))
            .replace("/*PERMISOS_JS*/", include_str!("../ui/permisos.js"))
            .replace("/*DIVIDIR_CSS*/", include_str!("../ui/dividir.css"))
            .replace("/*DIVIDIR_JS*/", include_str!("../ui/dividir.js"))
            .replace("/*GOTERO_CSS*/", include_str!("../ui/gotero.css"))
            .replace("/*GOTERO_JS*/", include_str!("../ui/gotero.js"))
            .replace("/*COLOR_CSS*/", include_str!("../ui/color.css"))
            .replace("/*ESPACIOS_CSS*/", include_str!("../ui/espacios.css"))
            .replace("/*ESPACIOS_JS*/", include_str!("../ui/espacios.js"))
            .replace("/*COLOR_JS*/", include_str!("../ui/color.js"))
            .replace("/*BUSCADOR_CSS*/", include_str!("../ui/buscador.css"))
            .replace("/*EXTENSIONES_CSS*/", include_str!("../ui/extensiones.css"))
            .replace("/*RUTA_CSS*/", include_str!("../ui/ruta.css"))
            .replace("/*CLAVES_CSS*/", include_str!("../ui/claves.css"))
            .replace("/*PROCESOS_CSS*/", include_str!("../ui/procesos.css"))
            .replace("/*PROCESOS_JS*/", include_str!("../ui/procesos.js"))
            .replace("/*HISTORIAL_CSS*/", include_str!("../ui/historial.css"))
            .replace("/*DESCARGAS_PAGINA_CSS*/", include_str!("../ui/descargas-pagina.css"))
            .replace("/*HISTORIAL_JS*/", include_str!("../ui/historial.js"))
            .replace("/*DESCARGAS_PAGINA_JS*/", include_str!("../ui/descargas-pagina.js"))
            .replace("/*MARCADORES_CSS*/", include_str!("../ui/marcadores.css"))
            .replace("/*MARCADORES_JS*/", include_str!("../ui/marcadores.js"))
            .replace("/*CLAVES_JS*/", include_str!("../ui/claves.js"))
            .replace("/*RUTA_JS*/", include_str!("../ui/ruta.js"))
            .replace("/*GLOBO_JS*/", include_str!("../ui/globo.js"))
            .replace("/*EXTENSIONES_JS*/", include_str!("../ui/extensiones.js"))
            .replace("/*BUSCADOR_JS*/", include_str!("../ui/buscador.js"))
            .replace("/*MENU_CSS*/", include_str!("../ui/menu.css"))
            .replace("/*MENU_JS*/", include_str!("../ui/menu.js"))
            .replace("/*SISTEMA_CSS*/", motor::BARRA_CSS)
            .replace("/*SISTEMA_JS*/", motor::BARRA_JS)
            .replace("/*ESTILO*/", &config::estilo(&self.datos));
        let v = motor::para_barra(WebViewBuilder::new_with_web_context(&mut self.ctx), &self.args)
            .with_bounds(zona)
            .with_transparent(self.cfg.cristal)
            .with_background_color((24, 24, 27, if self.cfg.cristal { 0 } else { 255 }))
            .with_navigation_handler(|u| !u.starts_with("http") && !u.starts_with("file"))
            .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
            .with_ipc_handler(move |m| {
                let _ = proxy.send_event(Ev::Ui(m.into_body()));
            })
            .with_html(html)
            .build_as_child(&self.ventana)?;
        motor::atajos(&v, &self.proxy, true);
        motor::al_recibir_foco(&v, &self.proxy);
        self.barra = Some(v);
        Ok(())
    }

    fn crear_vista(&mut self, id: u32, url: &str, quieto: bool, fondo: bool) -> Option<WebView> {
        let con_llave = self.con_llave();
        let mut zona = self.trozo(id);
        // Se crea fuera: no se enseña hasta que tenga algo pintado.
        zona.position = LogicalPosition::new(-20_000.0, 0.0).into();
        let (p1, p2, p3, p4) = (self.proxy.clone(), self.proxy.clone(), self.proxy.clone(), self.proxy.clone());
        let mut b = motor::para_pagina(WebViewBuilder::new_with_web_context(&mut self.ctx), &self.args, id, &self.proxy)
            .with_bounds(zona)
            .with_focused(!fondo)
            .with_hotkeys_zoom(true)
            .with_incognito(self.privada)
            .with_initialization_script(VIGIA)
            .with_initialization_script(include_str!("../ui/enlaces.js"))
            .with_initialization_script(emergentes::freno(&self.cfg))
            .with_initialization_script(include_str!("../ui/avisos.js"))
            .with_initialization_script(medios::GUION)
            .with_initialization_script(include_str!("../ui/campos.js").replace("\"ACTIVA\"", if con_llave { "true" } else { "false" }))
            .with_initialization_script(include_str!("../ui/acceso.js"))
            // Las webs solo pueden pedir que no se las duerma y decir por dónde va un vídeo.
            .with_ipc_handler(move |m| {
                if let Some(e) = aviso_web(id, &m.uri().to_string(), m.body()) {
                    let _ = p1.send_event(e);
                }
            })
            .with_document_title_changed_handler(move |t| {
                let _ = p2.send_event(Ev::Titulo(id, t));
            })
            .with_on_page_load_handler(move |e, u| {
                let _ = p3.send_event(Ev::Carga(id, matches!(e, PageLoadEvent::Started), u));
            })
            .with_new_window_req_handler(move |u, f| emergentes::pedida(u, f, id, &p4))
            .with_initialization_script(youtube::guion(&self.cfg, Video::leer(url).filter(|_| quieto), fondo));
        if self.cfg.yt_sin_anuncios {
            b = b.with_initialization_script(youtube::SIN_ANUNCIOS);
        }
        b = b.with_initialization_script(musica::guion(self.cfg.musica_sin_anuncios)).with_custom_protocol(pdf::ESQUEMA.into(), pdf::servir);
        if self.cfg.rechazar {
            b = b.with_initialization_script(cookies::RECHAZAR);
        }
        let v = b.with_url(url).build_as_child(&self.ventana).ok()?;
        motor::atajos(&v, &self.proxy, false);
        motor::al_recibir_foco(&v, &self.proxy);
        motor::al_pulsar(&v, id, &self.proxy);
        motor::vigilar(&v, id, &self.proxy);
        avisos::atender(&v, id, &self.proxy);
        if self.pos(id).is_some_and(|i| self.pestanas[i].despierta) {
            motor::mantener(&v, true);
        }
        Some(v)
    }

    /// Devuelve si ha empezado una instalación; al acabar llega `Ev::Bloqueo`.
    fn instalar_bloqueo(&mut self) -> bool {
        if !self.cfg.bloqueo {
            return false;
        }
        // De una en una: al acabar se mira si los ajustes han vuelto a cambiar.
        if self.bloqueo_en_marcha.is_some() {
            return true;
        }
        let empieza = bloqueo::preparar(&self.datos, &self.cfg.sin_bloqueo)
            .zip(self.barra.as_ref())
            .is_some_and(|(dir, b)| motor::instalar(b, &dir, &self.cfg.sin_bloqueo, &self.proxy));
        if empieza {
            self.bloqueo_en_marcha = Some(self.cfg.sin_bloqueo.clone());
        }
        empieza
    }

    fn sitios_abiertos(&self) -> Vec<String> {
        self.pestanas.iter().filter_map(|p| bloqueo::sitio(&p.url)).map(|h| cookies::base(&h)).collect()
    }

    /// Borra las cookies que cumplan la condición y envía a la barra las que quedan.
    fn cookies(&self, borrar: impl Fn(&cookies::Cookie) -> bool + 'static) {
        if let Some(b) = &self.barra {
            motor::cookies(b, &self.proxy, borrar);
        }
    }

    /// Olvida los sitios que ya no están abiertos ni guardados.
    fn limpiar_cookies(&mut self) {
        let cerradas = std::mem::take(&mut self.olvidar);
        // Con direcciones por argumentos no se conocen las pestañas de la sesión.
        if !std::mem::take(&mut self.limpiar) || !self.cfg.limpiar || !self.sesion || self.espera.is_some() {
            return;
        }
        let mut quedan = self.sitios_abiertos();
        quedan.extend(ventanas::sitios(&self.datos));
        quedan.extend(self.sitios_prestados());
        quedan.extend(self.cfg.conservar.iter().cloned());
        for url in cerradas {
            if let Some(b) = &self.barra
                && bloqueo::sitio(&url).is_some_and(|h| !quedan.contains(&cookies::base(&h)))
            {
                motor::borrar_datos(b, &url);
            }
        }
        self.cookies(move |c| !quedan.contains(&cookies::base(&c.dominio)));
    }

    fn enviar_cookies(&self, lista: Vec<cookies::Cookie>) {
        let lista: Vec<Value> = lista
            .iter()
            .map(|c| json!({"sitio": cookies::base(&c.dominio), "nombre": c.nombre, "dominio": c.dominio, "ruta": c.ruta}))
            .collect();
        let datos = json!({"lista": lista, "conservar": self.cfg.conservar});
        if let Some(b) = &self.barra {
            let _ = b.evaluate_script(&format!("window.pintarCookies && pintarCookies({datos})"));
        }
    }

    fn orden_cookies(&mut self, m: &Value) {
        let texto = |k: &str| m[k].as_str().unwrap_or("").to_string();
        let (sitio, nombre, dominio, ruta) = (texto("sitio"), texto("nombre"), texto("dominio"), texto("ruta"));
        match m["que"].as_str().unwrap_or("") {
            "una" => self.cookies(move |c| c.nombre == nombre && c.dominio == dominio && c.ruta == ruta),
            "sitio" => self.cookies(move |c| cookies::base(&c.dominio) == sitio),
            "resto" => {
                let guardados = self.cfg.conservar.clone();
                self.cookies(move |c| !guardados.contains(&cookies::base(&c.dominio)));
            }
            "todas" => self.cookies(|_| true),
            "conservar" => {
                self.cfg.conservar.retain(|s| *s != sitio);
                if m["si"] == true && !sitio.is_empty() {
                    self.cfg.conservar.push(sitio);
                }
                self.cfg.guardar(&self.datos);
                self.cookies(|_| false);
            }
            _ => self.cookies(|_| false),
        }
    }

    /// Añade una pestaña guardada, sin cargarla.
    fn recuperar(&mut self, p: &Value, espacio: u32, carpeta: Option<u32>) -> u32 {
        let texto = |c: &str| p[c].as_str().unwrap_or("").to_string();
        let fija = p["fija"] == true;
        let id = self.anadir(texto("url"), texto("titulo"), fija);
        if let Some(i) = self.pos(id) {
            let q = &mut self.pestanas[i];
            (q.espacio, q.carpeta, q.despierta, q.png) = (espacio, carpeta.filter(|_| fija), p["despierta"] == true, texto("icono"));
            q.clave = p["clave"].as_u64().unwrap_or(q.clave);
            q.usada = p["usada"].as_u64().unwrap_or(q.usada);
            q.ruta = ruta::Ruta::leer(&p["ruta"]);
            if p["origen"].is_string() {
                q.origen = (texto("origen"), texto("origen_titulo"));
            }
        }
        if p["ultima"] == true
            && let Some(e) = self.espacios.iter_mut().find(|e| e.id == espacio)
        {
            e.activa = id;
        }
        id
    }

    fn arrancar(&mut self, urls: Vec<String>) {
        self.limpiar = true;
        let v = self.leer_sesion();
        self.leer_espacios(&v);
        if !self.sesion {
            for p in v["pestanas"].as_array().into_iter().flatten() {
                let espacio = p["espacio"].as_u64().map_or(self.espacio_fijo, |e| e as u32);
                // Sin espacios guardados no hay dónde ponerlas.
                if self.hay_espacio(espacio) {
                    self.recuperar(p, espacio, self.carpeta_en(&p["carpeta"], espacio));
                }
            }
            self.ordenar();
            self.leer_parejas(&v);
            self.partir_de(v);
            if urls.is_empty() {
                self.nueva(String::new());
            }
            for u in urls {
                self.nueva(u);
            }
            return;
        }
        let mut activa = None;
        for p in v["pestanas"].as_array().into_iter().flatten() {
            let fija = p["fija"] == true;
            if !self.cfg.restaurar && !fija {
                continue;
            }
            let espacio = p["espacio"].as_u64().map(|e| e as u32).filter(|e| self.hay_espacio(*e)).unwrap_or(self.espacio);
            let id = self.recuperar(p, espacio, self.carpeta_en(&p["carpeta"], espacio));
            if self.cfg.restaurar && (p["activa"] == true || (activa.is_none() && !fija && espacio == self.espacio)) {
                activa = Some(id);
            }
        }
        self.ordenar();
        self.leer_parejas(&v);
        self.partir_de(v);
        match activa {
            _ if !urls.is_empty() => urls.into_iter().for_each(|u| self.nueva(u)),
            Some(id) => self.activar(id),
            None => self.nueva(String::new()),
        }
    }

    fn va_oscura(&self, url: &str) -> bool {
        let Some(s) = bloqueo::sitio(url) else { return false };
        self.web(url)["oscuro"].as_bool().unwrap_or(self.cfg.webs_oscuras && !bloqueo::permitido(&s, &self.cfg.sin_oscuro))
    }

    fn oscurecer(&mut self, i: usize, url: &str) {
        let si = self.va_oscura(url);
        let p = &mut self.pestanas[i];
        if let Some(v) = p.vista.as_ref().filter(|_| p.oscura != si) {
            motor::oscurecer(v, si);
            p.oscura = si;
        }
        if let Some(v) = p.vista.as_ref().filter(|_| si) {
            let _ = v.evaluate_script(include_str!("../ui/oscuro.js"));
        }
    }

    /// Oscurece o deja como es la web de la pestaña activa. En privado no se apunta la web: cambia para todas.
    fn alternar_oscuro(&mut self) {
        let Some(url) = self.pos(self.activa).map(|i| self.pestanas[i].url.clone()) else { return };
        let Some(sitio) = bloqueo::sitio(&url) else { return };
        if self.json_web().is_null() {
            return self.ajustar(&json!({"webs_oscuras": !self.cfg.webs_oscuras}), None);
        }
        let (si, normal) = (!self.va_oscura(&url), self.cfg.webs_oscuras && !bloqueo::permitido(&sitio, &self.cfg.sin_oscuro));
        self.ajustar_web(&sitio, &json!({"oscuro": if si == normal { Value::Null } else { json!(si) }}));
    }

    fn enviar_luz(&self, i: usize) {
        let p = &self.pestanas[i];
        if let Some(v) = p.vista.as_ref().filter(|_| p.url.starts_with("https://www.youtube.com/")) {
            let detalle = json!({"detail": {"si": self.cfg.yt_luz, "fuerza": self.cfg.yt_luz_fuerza, "blur": self.cfg.yt_luz_blur, "reserva": self.cfg.reserva_mb, "usada": self.inicial["reserva_mb"]}});
            let _ = v.evaluate_script(&format!("document.dispatchEvent(new CustomEvent('majin-luz', {detalle}))"));
        }
    }

    /// Activa o desactiva el bloqueador en el sitio de la pestaña activa.
    fn alternar_bloqueo(&mut self) {
        let Some(sitio) = self.pos(self.activa).and_then(|i| bloqueo::sitio(&self.pestanas[i].url)) else { return };
        if bloqueo::permitido(&sitio, &self.cfg.sin_bloqueo) {
            self.cfg.sin_bloqueo.retain(|s| !bloqueo::permitido(&sitio, std::slice::from_ref(s)));
        } else {
            self.cfg.sin_bloqueo.push(sitio.clone());
        }
        self.cfg.guardar(&self.datos);
        self.instalar_bloqueo();
        self.poner_frenos();
        // YouTube quita sus anuncios desde la propia página: se le dice y se recarga para que valga ya.
        let si = bloqueo::permitido(&sitio, &self.cfg.sin_bloqueo);
        if let Some(v) = self.pos(self.activa).filter(|i| self.pestanas[*i].url.contains("youtube")).and_then(|i| self.pestanas[i].vista.as_ref()) {
            let _ = v.evaluate_script(&format!("if (/(^|\\.)youtube(-nocookie)?\\.com$/.test(location.hostname)) {{ try {{ localStorage.setItem('majin-anuncios', '{}'); }} catch {{}} location.reload(); }}", if si { 1 } else { 0 }));
        }
    }

    fn pos(&self, id: u32) -> Option<usize> {
        self.pestanas.iter().position(|p| p.id == id)
    }

    fn anadir(&mut self, url: String, titulo: String, fija: bool) -> u32 {
        let id = self.siguiente;
        self.siguiente += 1;
        self.pestanas.push(Pestana {
            id,
            clave: sesion::azar(),
            origen: (url.clone(), titulo.clone()),
            url,
            titulo,
            fija,
            png: String::new(),
            png_enviado: false,
            png_sitio: None,
            png_intentos: 0,
            ruta: Default::default(),
            cargando: false,
            visitas: 0,
            viaje: 0,
            llegada: false,
            tapada: None,
            visitada: None,
            pintada: false,
            lista: false,
            espacio: self.espacio,
            carpeta: None,
            despierta: false,
            icono: String::new(),
            protegida: false,
            uso: Instant::now(),
            usada: archivo::hora(),
            avance: None,
            oscura: false,
            sonido: Default::default(),
            empezar: false,
            recuerdo: None,
            vuelve: None,
            volviendo: false,
            hallar: None,
            sitio_web: None,
            mudo_web: false,
            con_estilo: false,
            con_calidad: false,
            zoom: 1.0,
            pdf: false,
            madre: None,
            vista: None,
        });
        self.guardar = true;
        id
    }

    fn activar(&mut self, id: u32) {
        if self.es_musica(id) {
            return self.ensenar_musica(true);
        }
        let Some(i) = self.pos(id) else { return };
        self.desvelar(id);
        self.musica_abierta = false;
        if self.activa != id
            && let Some(a) = self.pos(self.activa)
        {
            (self.pestanas[a].uso, self.pestanas[a].usada) = (Instant::now(), archivo::hora());
            // Entre las dos de una pantalla dividida solo cambia cuál manda.
            if !self.a_la_vista(id) {
                self.empezar_paso(a, i);
            }
        }
        self.activa = id;
        let espacio = self.pestanas[i].espacio;
        self.entrar(espacio);
        if let Some(e) = self.espacios.iter_mut().find(|e| e.id == espacio) {
            e.activa = id;
        }
        if self.completa {
            self.pantalla_completa(false, false);
        }
        (self.pestanas[i].uso, self.pestanas[i].usada) = (Instant::now(), archivo::hora());
        let url = self.pestanas[i].url.clone();
        if interna(&url).is_some() {
            if let Some(b) = &self.barra {
                let _ = b.focus();
            }
        } else if url.is_empty() {
            self.abrir_buscador();
        } else if self.pestanas[i].vista.is_none() {
            self.cargar(i, false);
        } else if let Some(v) = &self.pestanas[i].vista {
            motor::descansar(v, false);
            // Antes de mostrarla, que esté en su punto de partida.
            self.colocar();
            let _ = v.set_visible(true);
            let _ = v.focus();
            if self.pestanas[i].lista {
                let _ = v.evaluate_script(paso::FOTOGRAMA);
                if let Some(p) = &mut self.paso {
                    p.esperar();
                }
            }
        }
        self.acompanar();
        self.colocar();
        self.guardar = true;
    }

    fn cargar(&mut self, i: usize, fondo: bool) {
        let p = &mut self.pestanas[i];
        let (id, url, quieto) = (p.id, p.url.clone(), !std::mem::take(&mut p.empezar));
        (p.cargando, p.pintada, p.lista, p.tapada, p.viaje) = (true, false, false, None, 0);
        p.ruta.rehacer();
        self.recordar(i);
        // Crear la página tarda: la barra responde antes.
        self.pintar();
        self.pestanas[i].vista = self.crear_vista(id, &url, quieto, fondo);
        self.pestanas[i].oscura = false;
        if let Some(v) = self.pestanas[i].vista.as_ref().filter(|_| self.pestanas[i].sonido.mudo) {
            motor::silenciar(v, true);
        }
        self.aplicar_web(i, &url);
        let p = &self.pestanas[i];
        if let Some(v) = p.vista.as_ref().filter(|_| p.zoom != 1.0) {
            let _ = v.zoom(p.zoom);
        }
    }

    /// Carga una página sin dejar de ver la actual.
    fn nueva_de_fondo(&mut self, url: String) {
        let id = self.anadir(url, String::new(), false);
        self.ordenar();
        let Some(i) = self.pos(id) else { return };
        self.pestanas[i].empezar = true;
        self.cargar(i, true);
        if let Some(v) = &self.pestanas[i].vista {
            let _ = v.set_visible(false);
        }
    }

    /// La herramienta de PDF: la pestaña que ya hubiera o una nueva.
    fn abrir_pdf(&mut self) {
        match self.pestanas.iter().find(|p| pdf::es_pdf(&p.url)).map(|p| p.id) {
            Some(id) => {
                self.mover_pestana(&json!({"espacio": self.espacio}), id);
                self.ordenar();
                self.activar(id);
            }
            None => self.nueva(pdf::URL.into()),
        }
    }

    /// El PDF de la pestaña, en la herramienta: se vuelve a leer, porque el motor no da el suyo.
    fn editar_pdf(&mut self) {
        let Some(url) = self.pos(self.activa).map(|i| self.pestanas[i].url.clone()).filter(|u| !pdf::es_pdf(u)) else { return };
        let (de, proxy) = (self.activa, self.proxy.clone());
        std::thread::spawn(move || {
            let _ = proxy.send_event(Ev::PdfTraido(de, pdf::traer(&url)));
        });
    }

    /// La herramienta de PDF con los colores del tema.
    fn tenir(&self, i: usize) {
        let p = &self.pestanas[i];
        if let Some(v) = p.vista.as_ref().filter(|_| pdf::es_pdf(&p.url) && !self.paleta.is_empty()) {
            let _ = v.evaluate_script(&format!("window.temaMajin && temaMajin({})", self.paleta));
        }
    }

    /// Si la página es un PDF, para ofrecer imprimirlo y editarlo.
    fn mirar_pdf(&self, i: usize) {
        let p = &self.pestanas[i];
        let Some(v) = &p.vista else { return };
        let (id, proxy) = (p.id, self.proxy.clone());
        let _ = v.evaluate_script_with_callback("document.contentType", move |t| {
            let _ = proxy.send_event(Ev::EsPdf(id, t.contains("application/pdf")));
        });
    }

    fn nueva(&mut self, url: String) {
        let id = self.anadir(url, String::new(), false);
        self.ordenar();
        if let Some(i) = self.pos(id) {
            self.pestanas[i].empezar = true;
        }
        self.activar(id);
    }

    fn abrir_interna(&mut self, url: &str) {
        let id = match self.pestanas.iter().find(|p| p.url == url) {
            Some(p) => {
                let id = p.id;
                self.mover_pestana(&json!({"espacio": self.espacio}), id);
                id
            }
            None => self.anadir(url.into(), interna(url).unwrap_or_default().into(), false),
        };
        self.ordenar();
        self.activar(id);
    }

    /// Cambia los ajustes recibidos y aplica al momento los que lo permiten.
    fn ajustar(&mut self, valores: &Value, pantalla: Option<&str>) {
        let nueva = self.cfg.con(valores, pantalla);
        let antes = std::mem::replace(&mut self.cfg, nueva);
        self.cfg.guardar(&self.datos);
        descargas::fijar_reglas(&self.cfg);
        if antes.tema != self.cfg.tema
            && let Some(e) = self.espacios.iter_mut().find(|e| e.id == self.espacio)
        {
            e.tema = self.cfg.tema.clone();
            self.guardar = true;
        }
        if (antes.bloqueo, &antes.sin_bloqueo) != (self.cfg.bloqueo, &self.cfg.sin_bloqueo)
            && !self.instalar_bloqueo()
            && let Some(b) = &self.barra
        {
            motor::cambiar_extension(b, bloqueo::NOMBRE, Some(self.cfg.bloqueo));
        }
        if antes.musica_ancho != self.cfg.musica_ancho {
            self.colocar();
        }
        if antes.musica != self.cfg.musica {
            self.cambiar_musica();
        }
        if antes.claves_icono != self.cfg.claves_icono {
            self.avisar_campos();
        }
        if (antes.bloqueo, &antes.sin_bloqueo, &antes.webs) != (self.cfg.bloqueo, &self.cfg.sin_bloqueo, &self.cfg.webs) {
            self.poner_frenos();
        }
        let de = |c: &Config| (c.yt_luz, c.yt_luz_fuerza, c.yt_luz_blur, c.reserva_mb);
        let luz = de(&antes) != de(&self.cfg);
        for i in 0..self.pestanas.len() {
            let url = self.pestanas[i].url.clone();
            self.aplicar_web(i, &url);
            if luz {
                self.enviar_luz(i);
            }
        }
        self.colocar();
        #[cfg(windows)]
        self.mirar_ia();
    }

    fn cerrar(&mut self, id: u32) {
        let Some(i) = self.pos(id) else { return };
        let relevo = self.separar(id).or_else(|| self.relevo(id));
        let mut cerrada = self.pestanas.remove(i);
        if cerrada.vista.is_some() {
            self.vaciar_luego();
        }
        self.soltar_pagina(&mut cerrada);
        self.frenadas.remove(&id);
        if !cerrada.url.is_empty() && interna(&cerrada.url).is_none() {
            self.cerradas.push(cerrada.url.clone());
            if self.cerradas.len() > 20 {
                self.cerradas.remove(0);
            }
        }
        self.olvidar.push(cerrada.url);
        self.limpiar = true;
        self.guardar = true;
        if self.activa == id {
            match relevo {
                Some(otra) => self.activar(otra),
                None => self.nueva(String::new()),
            }
        }
        self.colocar();
    }

    fn vista_activa(&self) -> Option<&WebView> {
        self.pos(self.activa).and_then(|i| self.pestanas[i].vista.as_ref())
    }

    fn reabrir(&mut self) {
        if let Some(url) = self.cerradas.pop() {
            self.nueva(url);
        }
    }

    fn accion(&self, que: &str) {
        if let Some(v) = self.vista_activa() {
            let _ = v.focus();
            // La herramienta de PDF imprime lo editado, no su pantalla.
            if que == "imprimir" && self.pos(self.activa).is_some_and(|i| pdf::es_pdf(&self.pestanas[i].url)) {
                let _ = v.evaluate_script("document.getElementById('imprimir').click()");
                return;
            }
            let _ = motor::accion(v, que);
        }
    }

    /// Salta al siguiente nivel de zoom; con 0 vuelve al 100 %.
    fn zoom(&mut self, paso: i64) {
        const NIVELES: [f64; 15] = [0.25, 0.33, 0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 3.0, 4.0];
        let Some(v) = self.vista_activa() else { return };
        let z = motor::zoom(v);
        let nuevo = match paso {
            0 => Some(1.0),
            1.. => NIVELES.into_iter().find(|n| *n > z + 0.01),
            _ => NIVELES.into_iter().rev().find(|n| *n < z - 0.01),
        };
        if let Some(n) = nuevo {
            let _ = v.zoom(n);
            self.cambia_zoom(self.activa);
        }
    }

    /// Mientras el lateral está asomado se vigila el ratón por si se va a la página.
    fn vigilar_lateral(&mut self) {
        if let Some(b) = self.lateral.take() {
            b.store(false, Ordering::Relaxed);
        }
        if self.asomada && !self.barra_fija() {
            let sigue = Arc::new(AtomicBool::new(true));
            let ancho = ((self.cfg.lado() + 4.0) * self.ventana.scale_factor()) as i32;
            motor::vigilar_lateral(&self.ventana, self.cfg.derecha, ancho, &self.proxy, sigue.clone());
            self.lateral = Some(sigue);
        }
    }

    /// La página ocupa toda la ventana y, si se pide, la ventana todo el monitor.
    fn pantalla_completa(&mut self, si: bool, monitor: bool) {
        self.completa = si;
        if (si && monitor) != self.ventana.fullscreen().is_some() {
            self.ventana.set_fullscreen((si && monitor).then_some(Fullscreen::Borderless(None)));
        }
        if si && self.borde.is_none() {
            let sigue = Arc::new(AtomicBool::new(true));
            motor::vigilar_borde(&self.ventana, &self.proxy, sigue.clone());
            self.borde = Some(sigue);
        } else if !si && let Some(b) = self.borde.take() {
            b.store(false, Ordering::Relaxed);
            self.ensenar_salida(false);
        }
        self.colocar();
        if si && let Some(v) = self.vista_activa() {
            let _ = v.focus();
        }
    }

    fn ensenar_salida(&self, si: bool) {
        if let Some(b) = &self.barra {
            let _ = b.evaluate_script(&format!("window.ensenarSalida && ensenarSalida({si})"));
        }
    }

    /// Sale tanto si la pidió el usuario como la web.
    fn salir_completa(&mut self) {
        if !self.completa {
            return;
        }
        if let Some(v) = self.vista_activa() {
            let _ = v.evaluate_script("document.fullscreenElement && document.exitFullscreen()");
        }
        self.pantalla_completa(false, false);
    }

    /// «listo» para empezar, «1:90:ID» en marcha o «0:90:ID» en pausa.
    fn estado_video(&mut self, id: u32, texto: &str) {
        let Some(i) = self.pos(id) else { return };
        let Some(mut video) = Video::leer(&self.pestanas[i].url) else { return };
        if let Some(si) = texto.strip_prefix("luz:") {
            return self.ajustar(&json!({"yt_luz": si == "1"}), None);
        }
        if let Some(mb) = texto.strip_prefix("reserva:").and_then(|t| t.parse::<u64>().ok()) {
            return self.ajustar(&json!({"reserva_mb": mb}), None);
        }
        if texto == "mover" {
            if self.completa && id == self.activa && self.ventana.fullscreen().is_none() {
                let _ = self.ventana.drag_window();
            }
            return;
        }
        if texto == "listo" {
            if let Some(v) = self.pestanas[i].vista.as_ref().filter(|_| id == self.activa) {
                motor::reproducir(v);
            }
            return;
        }
        let mut partes = texto.splitn(3, ':');
        let (Some(marcha), Some(Ok(segundo)), Some(vid)) =
            (partes.next(), partes.next().map(str::parse), partes.next())
        else {
            return;
        };
        if !youtube::es_id(vid) {
            return;
        }
        video.segundo = segundo;
        video.id = vid.into();
        let p = &mut self.pestanas[i];
        p.avance = (marcha == "1").then(Instant::now);
        p.url = video.normal();
        self.guardar = true;
    }

    fn ir(&mut self, texto: &str) {
        let Some(url) = config::destino(texto, &self.cfg.buscador) else { return };
        self.quitar_emergentes();
        let Some(i) = self.pos(self.activa) else { return };
        self.pestanas[i].url = url.clone();
        self.pestanas[i].empezar = true;
        self.pestanas[i].ruta.cortar();
        if let Some(titulo) = interna(&url) {
            self.pestanas[i].vista = None;
            self.pestanas[i].titulo = titulo.into();
        }
        match &self.pestanas[i].vista {
            Some(v) => {
                let _ = v.load_url(&url);
                let _ = v.focus();
            }
            None => self.activar(self.activa),
        }
        self.guardar = true;
    }

    fn abrir_buscador(&self) {
        if let Some(b) = &self.barra {
            let _ = b.focus();
            let _ = b.evaluate_script("window.abrirBuscador && abrirBuscador()");
        }
    }

    fn enfocar_direccion(&mut self) {
        self.asomada = !self.cfg.arriba;
        self.colocar();
        if let Some(b) = &self.barra {
            let _ = b.focus();
            let _ = b.evaluate_script("window.direccion && direccion()");
        }
    }

    fn leer_estado(&mut self, i: usize) {
        let p = &mut self.pestanas[i];
        let Some(v) = &p.vista else { return };
        if let Ok(u) = v.url()
            && !u.is_empty()
            && u != "about:blank"
            && u != p.url
            // Del mismo vídeo ya se conoce el segundo exacto.
            && Video::leer(&u).is_none_or(|n| Video::leer(&p.url).is_none_or(|a| a.id != n.id))
        {
            p.url = u;
            self.guardar = true;
        }
        let icono = motor::icono(v);
        // Otra web: el icono de la anterior ya no vale.
        let sitio = bloqueo::sitio(&p.url);
        if sitio != p.png_sitio {
            if p.png_sitio.is_some() {
                (p.png, p.png_enviado) = (String::new(), false);
            }
            (p.png_sitio, p.png_intentos, p.icono) = (sitio, 0, String::new());
        }
        if !icono.is_empty() && icono != p.icono {
            p.icono = icono;
            motor::leer_icono(v, p.id, &self.proxy);
        }
    }

    /// La está usando Playwright.
    fn con_ia(&self, _id: u32) -> bool {
        #[cfg(windows)]
        return self.con_playwright(_id);
        #[cfg(not(windows))]
        false
    }

    /// Pestañas que se pueden dormir sin perder nada, de la menos a la más reciente.
    fn dormibles(&self) -> Vec<(Instant, u32)> {
        let mut candidatas: Vec<(Instant, u32)> = self
            .pestanas
            .iter()
            .filter(|p| !self.a_la_vista(p.id) && !self.con_ia(p.id) && !self.durmiendo(p.id) && !self.es_musica(p.id) && !p.despierta && self.web(&p.url)["despierta"] != true && !p.protegida && !self.bajando(p.id) && !p.reproduce())
            .filter(|p| p.vista.as_ref().is_some_and(|v| !motor::suena(v)))
            .map(|p| (p.uso, p.id))
            .collect();
        candidatas.sort();
        candidatas
    }

    /// Por exceso de RAM duerme una pestaña en cada pulso, para dar tiempo a que se libere.
    fn ahorrar(&mut self) {
        let limite = Duration::from_secs(self.cfg.minutos * 60);
        let candidatas = self.dormibles();
        // Un vídeo en pausa vuelve en su segundo exacto, así que se duerme antes.
        let pausa = Duration::from_secs(self.cfg.yt_pausa_s);
        let limite_de = |id: u32| match self.pos(id).and_then(|i| Video::leer(&self.pestanas[i].url)) {
            Some(_) if id != self.medio => pausa.min(limite),
            _ => limite,
        };
        let limites: Vec<Duration> = candidatas.iter().map(|c| limite_de(c.1)).collect();
        let vivas = self.pestanas.iter().filter(|p| p.vista.is_some() && !self.durmiendo(p.id)).count();
        let mut sobran = vivas.saturating_sub(self.cfg.max_vivas);
        if sobran == 0 && self.ram > self.cfg.ram_mb {
            sobran = 1;
        }
        for (n, (uso, id)) in candidatas.into_iter().enumerate() {
            if n < sobran || uso.elapsed() >= limites[n] {
                self.dormir(id);
            }
        }
    }

    fn pulso(&mut self) {
        self.ajustes_al_dia();
        self.guardar_zooms();
        self.actualizar_si_toca();
        self.mirar_predeterminado();
        self.leer_pantallas();
        self.contar_ventanas();
        if self.hay_pack() {
            self.seguir_pack();
        }
        for i in 0..self.pestanas.len() {
            self.leer_estado(i);
            // WebKit no avisa de cuándo suena una página.
            if cfg!(target_os = "macos") {
                self.cambia_sonido(self.pestanas[i].id);
            }
        }
        self.ram = self.barra.as_ref().map_or(0, motor::ram_mb);
        self.anotar_visita();
        self.mirar_juego(true);
        self.ahorrar();
        self.vigilar_caja();
        // Antes de borrar cookies, que se sepa qué ha dejado abierto otra ventana.
        self.archivar_viejas();
        self.guardar_sesion(false);
        self.limpiar_cookies();
        self.reposar();
        self.mirar_ejecutable();
        self.mirar_nube();
        #[cfg(windows)]
        self.mirar_ia();
    }

    fn pintar(&mut self) {
        self.decir_sitios();
        self.podar_emergentes();
        self.podar_parejas();
        self.podar_permisos();
        if let Ok(h) = wry::raw_window_handle::HasWindowHandle::window_handle(&self.ventana) {
            emergentes::preparar(emergentes::Fabrica { proxy: self.proxy.clone(), padre: h.as_raw(), con_llave: self.con_llave() });
        }
        cuentagotas::poner(&self.cfg.cuentagotas_atajo);
        vpn::elegir(&self.cfg.vpn_salida);
        let sin_bloqueo = self.pestanas.iter().filter(|p| self.web(&p.url)["emergentes"] == true || bloqueo::sitio(&p.url).is_some_and(|s| bloqueo::permitido(&s, &self.cfg.sin_bloqueo))).map(|p| p.id).collect();
        bloqueo::poner_freno(self.cfg.bloqueo, sin_bloqueo);
        let lista: Vec<Value> = self
            .pestanas
            .iter()
            .filter(|p| !self.es_musica(p.id))
            .map(|p| {
                json!({
                    "id": p.id, "url": p.url, "titulo": p.titulo,
                    "espacio": p.espacio, "carpeta": p.carpeta, "despierta": p.despierta, "movida": p.fija && p.url != p.origen.0,
                    "fija": p.fija, "viva": p.vista.is_some() || p.id == self.activa, "cargando": p.cargando && (p.vista.is_some() || p.id == self.activa), "lista": p.lista, "activa": p.id == self.activa,
                    "suena": p.sonido.desde.is_some(), "mudo": p.sonido.mudo, "pdf": p.pdf,
                    "oscura": bloqueo::sitio(&p.url).map(|_| self.va_oscura(&p.url)),
                    "bloqueo": bloqueo::sitio(&p.url).filter(|_| self.cfg.bloqueo).map(|s| !bloqueo::permitido(&s, &self.cfg.sin_bloqueo)),
                })
            })
            .collect();
        let (espacios, carpetas) = self.json_espacios();
        #[cfg(windows)]
        let ia = self.json_ia();
        #[cfg(not(windows))]
        let ia = "";
        let medio = self.json_medio();
        let estado = json!({
            "medio": medio,
            "emergente": self.json_emergente(),
            "musica": self.json_musica(),
            "claves": self.json_claves(),
            "ruta": self.pos(self.activa).map(|i| self.pestanas[i].ruta.json()),
            "espacios": espacios, "espacio": self.espacio, "hay_nota": self.hay_nota(), "carpetas": carpetas,
            "zoom": self.vista_activa().map(|v| (motor::zoom(v) * 100.0).round()), "reabrir": !self.cerradas.is_empty(),
            "pestanas": lista, "ram": self.ram, "limite": self.cfg.ram_mb,
            "ancho": self.cfg.lado(), "visible": self.asomada || self.barra_fija(),
            "derecha": self.cfg.derecha, "ocultar": self.cfg.ocultar, "arriba": self.cfg.arriba,
            "pantallas": self.pantallas, "pantalla": self.cfg.pantalla,
            "privada": self.privada, "marcada": self.pos(self.activa).is_some_and(|i| self.marcadores.tiene(&self.pestanas[i].url)), "version": self.version(), "predeterminado": self.predeterminado, "nube": self.json_nube(), "frenadas": self.json_frenadas(), "ia": ia, "dividida": self.json_dividir(), "permiso": self.json_permiso(), "web": self.json_web(), "cfg": self.cfg.vista(), "inicial": self.inicial, "ritmo": self.cfg.animacion_ms, "rechazar": self.cfg.rechazar, "limpiar": self.cfg.limpiar,
        }).to_string();
        if estado != self.enviado
            && let Some(b) = &self.barra
        {
            let _ = b.evaluate_script(&format!("window.pintar && pintar({estado})"));
            self.enviado = estado;
        }
        self.enviar_iconos();
        self.enviar_extensiones();
    }

    fn orden(&mut self, texto: &str) {
        self.ajustes_al_dia();
        let Ok(m) = serde_json::from_str::<Value>(texto) else { return };
        let id = m["id"].as_u64().unwrap_or(0) as u32;
        match m["op"].as_str().unwrap_or("") {
            "lista" => {
                self.enviado.clear();
                self.pestanas.iter_mut().for_each(|p| p.png_enviado = false);
                self.fichas_enviadas = false;
            }
            "ir" => self.ir(m["texto"].as_str().unwrap_or("")),
            "activar" => self.activar(id),
            "cerrar" => self.cerrar_o_descargar(id),
            "eliminar" => self.cerrar(id),
            "ofrecer_pestana" => self.ofrecer_pestana(id, m["pase"].as_str().unwrap_or("")),
            "soltar_pestana" => self.soltar_pestana(id, m["como"].as_str().unwrap_or("")),
            "recibir_pestana" => self.recibir_pestana(&m),
            "dormir" => self.dormir(id),
            "nueva" => self.abrir_buscador(),
            "abrir" => {
                let url = config::destino(m["texto"].as_str().unwrap_or(""), &self.cfg.buscador);
                match url.as_deref() {
                    Some(u) if interna(u).is_some() => self.abrir_interna(u),
                    Some(u) => self.nueva(u.into()),
                    None => {}
                }
            }
            "sugerir" => self.sugerir(m["texto"].as_str().unwrap_or(""), m["n"].as_u64().unwrap_or(0)),
            "paso" => {
                self.quitar_emergentes();
                self.ir_a_paso(m["n"].as_u64().unwrap_or(0) as usize);
            }
            "olvidar_visita" => {
                self.olvidar_visitas(m["url"].as_str());
                self.pestanas.iter_mut().for_each(|p| p.ruta.olvidar(m["url"].as_str()));
                self.guardar = true;
            }
            "fijar" => {
                let si = self.pos(id).is_some_and(|i| !self.pestanas[i].fija);
                self.fijar(id, si);
            }
            "despertar" => {
                if let Some(i) = self.pos(id) {
                    self.pestanas[i].despierta ^= true;
                    if let Some(v) = &self.pestanas[i].vista {
                        motor::mantener(v, self.pestanas[i].despierta || self.web(&self.pestanas[i].url)["despierta"] == true);
                    }
                    self.guardar = true;
                }
            }
            "origen" => self.renovar_origen(id),
            "mover_pestana" => self.mover_pestana(&m, id),
            "carpeta" => self.orden_carpeta(&m, id),
            "espacio" => self.orden_espacio(&m, id),
            "bloqueo" => self.alternar_bloqueo(),
            "oscuro" => self.alternar_oscuro(),
            "silenciar" => self.silenciar(id),
            "web" => self.orden_web(&m),
            "en_pestanas" => self.orden_en_pestanas(&m, id),
            "medio" => self.orden_medio(&m),
            "cookies" => self.orden_cookies(&m),
            "clave" => self.orden_claves(&m),
            "destruir_claves" => self.orden_claves(&json!({"que": "destruir"})),
            "limite" => {
                if let Some(n) = m["mb"].as_u64().filter(|n| (100..=256_000).contains(n)) {
                    self.cfg.ram_mb = n;
                    self.cfg.guardar(&self.datos);
                }
            }
            "asomar" => {
                self.asomada = m["si"] == true;
                self.vigilar_lateral();
                self.colocar();
            }
            "lateral" => self.atajo(Atajo::Barra),
            "cuentagotas" => self.muestrear(),
            "gotero" => self.cuentagotas(),
            "emergente_cerrar" => self.cerrar_emergente(id),
            "musica" => self.alternar_musica(),
            "pdf" => self.abrir_pdf(),
            "pdf_editar" => self.editar_pdf(),
            "musica_orden" => self.orden_musica(&m),
            "musica_cerrar" => self.cerrar_musica(),
            "ajuste" => self.ajustar(&m["valores"], m["pantalla"].as_str()),
            "ajustes" => self.abrir_interna(AJUSTES),
            "nube" => self.orden_nube(&m),
            #[cfg(windows)]
            "ia" => self.orden_ia(&m),
            "dividir" => self.orden_dividir(&m, id),
            "permiso" => self.orden_permiso(&m),
            "importar" => self.orden_importar(&m),
            "aviso" => self.orden_aviso(&m, id),
            "procesos" if m["que"] == "ver" => self.pedir_procesos(),
            "procesos" => self.abrir_interna(PROCESOS),
            "historial" => match m["que"].as_str().unwrap_or("") {
                "ver" => self.ver_historial(m["busca"].as_str().unwrap_or(""), m["n"].as_u64().unwrap_or(300).min(5000) as usize),
                "borrar" => self.borrar_historial(&m),
                _ => self.abrir_interna(HISTORIAL),
            },
            "privada" => self.nueva_ventana(true),
            "marcadores" if m["que"].is_string() => self.orden_marcadores(&m),
            "marcadores" => self.abrir_interna(MARCADORES),
            "liberar" => {
                for (_, id) in self.dormibles() {
                    self.dormir(id);
                }
                // Las que no se pueden dormir (suenan, están protegidas…) gastan lo mínimo hasta que se vuelvan a ver.
                for p in self.pestanas.iter().filter(|p| !self.a_la_vista(p.id)) {
                    if let Some(v) = &p.vista {
                        motor::descansar(v, true);
                    }
                }
                self.liberar_motor();
            }
            "hueco" => {
                let abre = m["alto"].is_number();
                if abre {
                    self.menu = ["x", "y", "ancho", "alto"].map(|k| m[k].as_f64().unwrap_or(0.0));
                }
                self.menu_animacion = (Instant::now(), self.menu_apertura, if abre { 1.0 } else { 0.0 });
                // Si ya estaba abierto, puede haber cambiado de tamaño.
                self.recortar();
            }
            "claro" => motor::oscuro(&self.ventana, m["si"] != true),
            "paleta" => {
                self.paleta = m.to_string();
                for i in 0..self.pestanas.len() {
                    self.tenir(i);
                }
            }
            "foco" => {
                if let Some(b) = &self.barra {
                    let _ = b.focus();
                }
            }
            "reabrir" => self.reabrir(),
            "ventana" => self.nueva_ventana(false),
            "predeterminado" => predeterminado::elegir(&self.proxy),
            "version" => self.orden_version(m["que"].as_str().unwrap_or("")),
            "extension" => self.orden_extension(&m),
            "capturar" => self.capturar(),
            "zoom" => self.zoom(m["paso"].as_i64().unwrap_or(0)),
            "salir_completa" => self.salir_completa(),
            "completa" => self.pantalla_completa(self.ventana.fullscreen().is_none(), true),
            "leer" => self.leer_pagina(),
            "nota" => self.orden_nota(&m, id),
            "archivo" => self.orden_archivo(&m, id),
            "traducir" => {
                let url = self.pos(self.activa).map(|i| self.pestanas[i].url.clone()).unwrap_or_default();
                if url.starts_with("http") {
                    self.nueva(format!("https://translate.google.com/translate?sl=auto&tl=es&u={}", config::codificar(&url)));
                }
            }
            "descargas" => self.abrir_descargas(),
            "bajada" => self.orden_descarga(&m),
            "pack" => self.orden_pack(&m),
            "flotar" => {
                if let Some(v) = self.vista_activa() {
                    motor::mandar_medio(v, json!("flotar"));
                }
            }
            que @ ("imprimir" | "guardar" | "buscar" | "inspeccionar" | "tareas") => self.accion(que),
            "estilo" => {
                let _ = std::fs::write(self.datos.join("estilo.css"), m["css"].as_str().unwrap_or(""));
            }
            "estirar" => {
                if !self.ventana.is_maximized() {
                    let _ = self.ventana.drag_resize_window(ResizeDirection::North);
                }
            }
            "mover" => {
                let _ = self.ventana.drag_window();
            }
            "minimizar" => self.ventana.set_minimized(true),
            "maximizar" => self.ventana.set_maximized(!self.ventana.is_maximized()),
            "salir" => self.salir(),
            "atras" => self.dar_paso(false),
            "adelante" => self.dar_paso(true),
            "recargar" => {
                self.quitar_emergentes();
                if let Some(v) = self.vista_de(self.activa) {
                    let _ = v.evaluate_script("location.reload()");
                }
            }
            _ => {}
        }
    }

    /// Como el botón de cerrar de la ventana, para que se guarde la sesión.
    fn salir(&self) {
        let _ = self.proxy.send_event(Ev::Salir);
    }

    /// Guarda en Imágenes lo que se ve de la página.
    fn capturar(&self) {
        if let (Some(v), Some(dir)) = (self.vista_activa(), motor::imagenes()) {
            motor::capturar(v, dir.join("Majin"));
        }
    }

    /// Deja todo guardado y suelta las vistas antes que la ventana.
    fn despedir(&mut self) {
        predeterminado::callar();
        self.cortar_descargas();
        self.guardar_zooms();
        self.guardar_sesion(true);
        self.guardar_historial();
        self.olvidar_copia(None);
        self.pestanas.clear();
        self.ventanita = None;
        self.barra = None;
        // Puede quedarse escondida mientras otra use su motor.
        sistema::decir_calma(&self.ventana, true);
        sistema::decir_apartada(&self.ventana, true);
    }

    fn atajo(&mut self, a: Atajo) {
        self.ajustes_al_dia();
        match a {
            Atajo::Nueva => self.abrir_buscador(),
            Atajo::Cerrar => match self.delante().map(|e| e.id) {
                Some(e) => self.cerrar_emergente(e),
                // La música se cierra pero sigue sonando.
                None if self.musica_abierta => self.ensenar_musica(false),
                None => self.cerrar_o_descargar(self.activa),
            },
            Atajo::Ajustes => self.abrir_interna(AJUSTES),
            Atajo::Reabrir => self.reabrir(),
            Atajo::Paso(adelante) => self.dar_paso(adelante),
            Atajo::Completa => self.pantalla_completa(self.ventana.fullscreen().is_none(), true),
            Atajo::Escape => self.salir_completa(),
            Atajo::Salir => self.salir(),
            Atajo::Pagina("descargas") => self.abrir_descargas(),
            Atajo::Pagina("leer") => self.leer_pagina(),
            Atajo::Pagina(que) => self.accion(que),
            Atajo::Direccion => self.enfocar_direccion(),
            Atajo::Ventana => self.nueva_ventana(false),
            Atajo::Privada => self.nueva_ventana(true),
            Atajo::EnPestanas => self.abrir_en_pestanas(),
            Atajo::Historial => self.abrir_interna(HISTORIAL),
            Atajo::Marcar => self.alternar_marcador(),
            Atajo::Marcadores => self.abrir_interna(MARCADORES),
            Atajo::Claves => _ = self.mostrar_claves(self.activa, None, None),
            Atajo::Barra => {
                self.asomada = false;
                self.ajustar(&json!({"ocultar": !self.cfg.ocultar}), None);
            }
            Atajo::Rotar(atras) => self.rotar(atras),
            Atajo::Cuentagotas => self.cuentagotas(),
        }
    }

    fn evento(&mut self, e: Ev) {
        match e {
            Ev::Ui(t) => self.orden(&t),
            Ev::Color(c) => self.llega_color(c),
            Ev::Emergente(id) => self.llega_emergente(id),
            Ev::CerrarEmergente(id) => self.cerrar_emergente(id),
            Ev::Vpn(e) => {
                if let Some(b) = &self.barra {
                    let _ = b.evaluate_script(&format!("window.estadoVpn && estadoVpn({})", json!(e)));
                }
            }
            Ev::Musica(id, t) => self.llega_musica(id, &t),
            Ev::Fondo => self.fondo = Some(Instant::now()),
            Ev::Abrir(u) => match self.fondo.take().filter(|f| f.elapsed() < Duration::from_secs(1)) {
                Some(_) => self.nueva_de_fondo(u),
                None => self.nueva(u),
            },
            Ev::Atajo(a) => self.atajo(a),
            // Lo atiende el bucle.
            Ev::Salir => {}
            Ev::Caja(que, r) => self.caja_lista(que, r),
            Ev::Campo(id, url, campo) => _ = self.mostrar_claves(id, Some(&url), Some(campo)),
            Ev::Acceso(id, url, t) => self.pedir_acceso(id, &url, &t),
            Ev::Procesos(l) => self.enviar_procesos(l),
            Ev::Version(r) => self.llega_version(r),
            Ev::VersionAvance(p) => self.avanza_version(p),
            Ev::VersionPuesta(bien) => self.version_puesta(bien),
            Ev::Pack(l) => self.llega_pack(l),
            Ev::Nube(r) => self.llega_nube(r),
            Ev::Frenada(id, u) => self.llega_frenada(id, u),
            #[cfg(windows)]
            Ev::Ia(p, fin) => self.atender_ia(p, fin),
            #[cfg(windows)]
            Ev::Unida(n, id, info, sesion) => self.unida(n, id, info, sesion),
            // Se atiende antes, sin repintar.
            #[cfg(windows)]
            Ev::Playwright(_) => {}
            Ev::PackDirecto(u) => self.llega_directo(u),
            Ev::EsPdf(id, si) => {
                if let Some(i) = self.pos(id).filter(|i| self.pestanas[*i].pdf != si) {
                    self.pestanas[i].pdf = si;
                    self.pintar();
                }
            }
            Ev::PdfTraido(de, t) => {
                self.nueva(t.map_or(pdf::URL.into(), |(n, b)| pdf::dejar(n, b)));
                if let Some(i) = self.pos(self.activa) {
                    self.pestanas[i].madre = Some(de);
                }
            }
            Ev::Bw(b) => self.llega_bw(b),
            Ev::Copiada(t) => self.olvidar_copia(Some(t)),
            Ev::Video(id, t) => self.estado_video(id, &t),
            Ev::Icono(id, datos) => {
                if let Some(i) = self.pos(id) {
                    let p = &mut self.pestanas[i];
                    if datos.is_empty() {
                        // Aún se está descargando: se vuelve a pedir en el próximo pulso.
                        p.png_intentos += 1;
                        if p.png_intentos < 15 {
                            p.icono.clear();
                        }
                        return;
                    }
                    (p.png, p.png_enviado) = (datos, false);
                    self.guardar = true;
                }
            }
            Ev::Cookies(l) => self.enviar_cookies(l),
            Ev::Bloqueo(bien) => {
                let puesto = self.bloqueo_en_marcha.take().unwrap_or_default();
                if bien {
                    bloqueo::instalado(&self.datos, &puesto);
                    self.bloqueo_fallos = 0;
                } else {
                    self.bloqueo_fallos += 1;
                }
                if (if bien { puesto != self.cfg.sin_bloqueo } else { self.bloqueo_fallos < 3 }) && self.instalar_bloqueo() {
                    return;
                }
                if let Some(b) = &self.barra {
                    motor::cambiar_extension(b, bloqueo::NOMBRE, Some(self.cfg.bloqueo));
                }
                if let Some(urls) = self.espera.take() {
                    self.arrancar(urls);
                } else if let Some(v) = self.pos(self.activa).and_then(|i| self.pestanas[i].vista.as_ref()) {
                    let _ = v.reload();
                }
            }
            Ev::Bajada(id, dir, bien) => self.bajada(id, dir, bien),
            Ev::Instalada(id, dir, tienda) => self.instalada(id, dir, tienda),
            Ev::Ventanita(t) => self.aviso_ventanita(&t),
            Ev::Permiso(n, id, origen, que) => self.llega_permiso(n, id, origen, que),
            Ev::Permisos(l) => self.llegan_permisos(l),
            Ev::PermisosCambian => self.ver_permisos(),
            Ev::Aviso(n, id, origen, t) => self.llega_aviso(n, id, origen, t),
            Ev::Zoom(id) => self.cambia_zoom(id),
            Ev::Sitio(n, y, t) => self.llega_sitio(n, y, t),
            Ev::Texto(id, t) => self.llega_texto(id, t),
            Ev::Foto(n, f) => self.llega_foto(n, f),
            Ev::Colocada(id) => self.colocada(id),
            Ev::Importado(id, t) => self.llega_importado(id, *t),
            Ev::AvisoPulsado(id) => self.pulsa_aviso(id),
            Ev::AbrirFondo(u) => self.abrir_fondo(u),
            Ev::Pulsada(id) => {
                if self.companera_de(self.activa) == Some(id) {
                    self.activar(id);
                }
            }
            Ev::Completa(id, si) => {
                if id == self.activa {
                    let youtube = self.pos(id).and_then(|i| bloqueo::sitio(&self.pestanas[i].url)).is_some_and(|s| bloqueo::permitido(&s, &["youtube.com".into()]));
                    self.pantalla_completa(si, !(youtube && self.cfg.yt_ventana));
                }
            }
            Ev::Titulo(id, t) => {
                if emergentes::es(id) {
                    self.titulo_emergente(id, t);
                } else if let Some(i) = self.pos(id) {
                    self.pestanas[i].titulo = t;
                    self.guardar = true;
                    if let Some(v) = &self.pestanas[i].vista {
                        motor::leer_ruta(v, id, &self.proxy);
                    }
                }
            }
            Ev::Lienzo(id, hay) => self.llega_lienzo(id, hay),
            Ev::Lectura(id, t) => self.gusto_lectura(id, &t),
            Ev::SinArticulo(id) => self.sin_articulo(id),
            Ev::Delante => {
                self.mirar_juego(false);
                self.mirar_predeterminado();
            }
            Ev::Enlaces => self.llegan_enlaces(),
            Ev::Predeterminado => self.mirar_predeterminado(),
            Ev::Entregada(id) => self.pestana_entregada(id),
            Ev::Arrastre => {
                if let Some(b) = &self.barra {
                    let _ = b.evaluate_script("window.llegaVisita && llegaVisita()");
                }
            }
            Ev::FueraLateral => {
                if let Some(b) = &self.barra {
                    let _ = b.evaluate_script("window.salirLateral && salirLateral()");
                }
            }
            Ev::Borde(si) => self.ensenar_salida(si && self.completa),
            Ev::Sonido(id) => {
                #[cfg(windows)]
                if let Some(v) = self.vista_de(id).filter(|v| motor::suena(v)) {
                    motor::nombrar_audio(v);
                }
                self.cambia_sonido(id);
            }
            Ev::Medio(id, t) => {
                self.estado_medio(id, &t);
                self.cambia_sonido(id);
            }
            Ev::Proteger(id) => {
                if let Some(i) = self.pos(id) {
                    self.pestanas[i].protegida = true;
                }
            }
            Ev::Baja(n, b) => self.llega_descarga(n, b),
            #[cfg(windows)]
            Ev::PreguntarBajada(n) => bajada::preguntar(n, &self.proxy),
            Ev::Cargando(id, viaje, url) => {
                self.soltar_permisos(|_, x| x == id);
                // En un PDF los clics no se ven.
                if let Some(i) = self.pos(id).filter(|i| !self.pestanas[*i].pdf) {
                    self.pestanas[i].ruta.sale();
                }
                // Un correo o una llamada abren otra aplicación y la página se queda.
                if let Some(i) = self.pos(id).filter(|_| url.starts_with("http") || url.starts_with("file:")) {
                    self.vigilar_vacia(i, viaje, &url);
                }
            }
            Ev::Cargada(id, viaje) => {
                // Si ya va camino de otra, la anterior no cuenta.
                if let Some(i) = self.pos(id).filter(|i| [0, viaje].contains(&self.pestanas[*i].viaje)) {
                    self.pestanas[i].cargando = false;
                    // También las que no pintan nada, como un error o un PDF.
                    self.pintada(id);
                }
            }
            Ev::Destapar(id, visita) => self.destapar(id, visita),
            Ev::Vacia(id, visita) => self.tapar_vacia(id, visita),
            Ev::Ruta(id, v) => self.cambia_ruta(id, &v),
            Ev::Tocada(id) => {
                if let Some(i) = self.pos(id) {
                    self.pestanas[i].ruta.tocar();
                }
            }
            Ev::Pintada(id) => {
                if self.pos(id).is_some_and(|i| self.pestanas[i].llegada) {
                    self.pintada(id);
                }
            }
            Ev::Fotograma(id) => {
                if let Some(p) = self.paso.as_mut().filter(|_| id == self.activa) {
                    p.seguir();
                }
            }
            Ev::Carga(id, inicio, url) => {
                let Some(i) = self.pos(id) else { return };
                if inicio {
                    self.pestanas[i].llegada = true;
                    self.frenadas.remove(&id);
                    if let Some(v) = &self.pestanas[i].vista {
                        self.poner_freno(v);
                    }
                    self.pestanas[i].protegida = false;
                    self.pestanas[i].avance = None;
                    self.pestanas[i].sonido.olvidar();
                    self.aplicar_web(i, &url);
                } else if !url.is_empty() && url != "about:blank" {
                    self.leer_estado(i);
                    self.mirar_pdf(i);
                    self.tenir(i);
                    self.aplicar_web(i, &url);
                    self.enviar_luz(i);
                    self.avisar_campos();
                }
                self.guardar = true;
            }
        }
    }
}

fn main() {
    sistema::quitar_restos();
    let op = config::Opciones::leer();
    if op.de_fuera && fuera::entregar(&op.datos, &op.urls) {
        return;
    }
    let mut cfg = Config::leer(&op.datos);
    if op.sin_limites {
        (cfg.max_vivas, cfg.ram_mb, cfg.minutos) = (usize::MAX, 1 << 40, 1 << 30);
    }
    descargas::fijar_reglas(&cfg);
    // El puerto de la VPN es del motor: en Windows, todas las ventanas usan el de la primera.
    let escucha = cfg.vpn.then(|| std::net::TcpListener::bind("127.0.0.1:0").ok()).flatten();
    let mio = escucha.as_ref().and_then(|l| l.local_addr().ok()).map(|a| a.port());
    let (comun, _abierto) = ventanas::motor_comun(&op.datos, json!({"gpu": op.gpu.unwrap_or(cfg.gpu), "reserva_mb": cfg.reserva_mb, "vpn": mio}));
    let bucle_vpn = comun["vpn"].as_u64().and_then(|p| u16::try_from(p).ok());
    let mut inicial = cfg.json();
    inicial["gpu"] = comun["gpu"].clone();
    inicial["reserva_mb"] = comun["reserva_mb"].clone();
    inicial["vpn"] = json!(bucle_vpn.is_some());
    let args = motor::argumentos(&comun, &op.datos);
    if op.privada {
        motor::ventana_privada();
    }
    let bucle = EventLoopBuilder::<Ev>::with_user_event().build();
    if !op.temporal && (op.de_fuera || op.urls.is_empty()) {
        predeterminado::escuchar(&op.datos, bucle.create_proxy());
        predeterminado::preparar();
    }
    if let Some(p) = bucle_vpn {
        vpn::empezar(escucha.filter(|_| mio == Some(p)), p, op.datos.clone(), bucle.create_proxy());
    }
    let mut constructor = motor::para_ventana(WindowBuilder::new())
        .with_title("Majin")
        .with_inner_size(LogicalSize::new(1280.0, 800.0))
        .with_min_inner_size(LogicalSize::new(480.0, 320.0))
        .with_transparent(cfg.cristal)
        .with_background_color((24, 24, 27, if cfg.cristal { 0 } else { 255 }));
    if let Some(en) = op.en {
        constructor = constructor.with_position(ventanas::punto(en));
    }
    let ventana = constructor.build(&bucle).expect("ventana");
    motor::vestir(&ventana, cfg.cristal);
    let mut app = App {
        llavero: Default::default(),
        version: Default::default(),
        descargas: Default::default(),
        packs: Default::default(),
        reposo: Default::default(),
        juego: Default::default(),
        nube: Default::default(),
        #[cfg(windows)]
        ia: Default::default(),
        #[cfg(windows)]
        playwright: Default::default(),
        pestanas: vec![],
        ventanita: None,
        emergentes: vec![],
        frenadas: Default::default(),
        musica: None,
        musica_abierta: false,
        musica_apertura: 0.0,
        paleta: String::new(),
        musica_animacion: (Instant::now(), 0.0, 0.0),
        barra: None,
        ctx: WebContext::new(Some(op.datos.join("perfil"))),
        ventana,
        proxy: {
            sistema::avisar_delante(bucle.create_proxy());
            bucle.create_proxy()
        },
        cfg,
        args,
        datos: op.datos.clone(),
        activa: 0,
        siguiente: 1,
        medio: 0,
        espacios: vec![],
        espacio: 1,
        espacio_fijo: 1,
        carpetas: vec![],
        historial: historial::Historial::leer(&op.datos),
        marcadores: marcadores::Marcadores::leer(&op.datos),
        extensiones: vec![],
        fichas: vec![],
        instalando: Value::Null,
        fichas_enviadas: false,
        asomada: false,
        lateral: None,
        apertura: 1.0,
        animacion: (Instant::now(), 1.0, 1.0),
        menu: [0.0; 4],
        menu_apertura: 0.0,
        menu_animacion: (Instant::now(), 0.0, 0.0),
        cerradas: vec![],
        completa: false,
        borde: None,
        paso: None,
        parejas: vec![],
        permisos: Default::default(),
        importando: false,
        sueno: Default::default(),
        zooms: Default::default(),
        hallar: Default::default(),
        notas: Default::default(),
        archivo: Default::default(),
        soltando: false,
        guardar: false,
        sesion: (op.de_fuera || op.urls.is_empty()) && !op.temporal,
        predeterminado: predeterminado::es(),
        privada: op.privada,
        espera: None,
        olvidar: vec![],
        limpiar: false,
        bloqueo_en_marcha: None,
        bloqueo_fallos: 0,
        medidas: Default::default(),
        fondo: None,
        otras: ventanas::Otras::new(&op.datos),
        sincronia: Default::default(),
        ram: 0,
        enviado: String::new(),
        pantallas: json!([]),
        salida: None,
        inicial,
    };
    app.leer_pantallas();
    if app.crear_barra().is_err() {
        motor::avisar_sin_motor(&app.ventana);
        return;
    }
    app.leer_extensiones();
    app.mirar_caja();
    app.abrir_nube();
    #[cfg(windows)]
    app.mirar_ia();
    if let Some(b) = &app.barra {
        motor::cambiar_extension(b, bloqueo::NOMBRE, Some(app.cfg.bloqueo));
    }
    // La primera vez se espera al bloqueador, para que ninguna web cargue sin él.
    if !app.instalar_bloqueo() {
        app.arrancar(op.urls);
    } else {
        app.espera = Some(op.urls);
    }

    let mut siguiente = Instant::now();
    bucle.run(move |evento, _, flujo| {
        match evento {
            // Solo tocaba medir las descargas.
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) if Instant::now() < siguiente => return,
            Event::NewEvents(StartCause::Init | StartCause::ResumeTimeReached { .. }) => {
                app.pulso();
                siguiente = Instant::now() + PULSO;
            }
            Event::MainEventsCleared => {
                let medir = app.medir_descargas().unwrap_or(siguiente);
                *flujo = if app.animar() { ControlFlow::Poll } else { ControlFlow::WaitUntil(siguiente.min(medir)) };
                return;
            }
            Event::UserEvent(Ev::Salir) => {
                app.despedir();
                app.volver_a_abrir();
                app.ventana.set_visible(false);
                // Al reiniciar, la nueva tiene que arrancar el motor otra vez.
                if !app.version.reabrir {
                    sistema::esperar_otras_ventanas();
                }
                *flujo = ControlFlow::Exit;
                return;
            }
            // Son muchas y casi ninguna cambia lo que se ve.
            #[cfg(windows)]
            Event::UserEvent(Ev::Playwright(m)) => {
                if !app.llega_playwright(m) {
                    return;
                }
            }
            Event::UserEvent(e) => app.evento(e),
            Event::Opened { urls } => app.abrir_enlaces(urls.iter().filter_map(|u| fuera::direccion(u.as_str())).collect()),
            Event::WindowEvent { event: WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }, .. } => {
                app.mirar_pantalla();
                app.colocar()
            }
            Event::WindowEvent { event: WindowEvent::Moved(_), .. } => {
                if !app.mirar_pantalla() {
                    return;
                }
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, window_id, .. } if window_id == app.ventana.id() => {
                app.despedir();
                app.ventana.set_visible(false);
                sistema::esperar_otras_ventanas();
                *flujo = ControlFlow::Exit;
                return;
            }
            // También al salir desde el Dock o al apagar el equipo.
            Event::LoopDestroyed if app.barra.is_some() => {
                app.despedir();
                return;
            }
            _ => return,
        }
        #[cfg(windows)]
        app.mirar_playwright();
        app.pintar();
    });
}
