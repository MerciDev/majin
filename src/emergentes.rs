//! Ventanas de inicio de sesión: las que una web abre con tamaño. Las crea Majin, encima de la página
//! que las pidió y con sus guiones (contraseñas y llaves), para que la web siga unida a ellas.
use crate::{App, Ev, aviso_web, bloqueo, claves, config::Config, motor};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    sync::{OnceLock, atomic::{AtomicU32, Ordering}},
};
use tao::event_loop::EventLoopProxy;
use wry::{
    NewWindowFeatures, NewWindowResponse, Rect, WebView, WebViewBuilder,
    dpi::{LogicalPosition, LogicalSize},
    raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, WindowHandle},
};

/// Sus números van aparte de los de las pestañas (y del 0 de las ventanas sueltas).
const PRIMERA: u32 = 1 << 30;
static SIGUIENTE: AtomicU32 = AtomicU32::new(PRIMERA);

pub struct Emergente {
    pub id: u32,
    /// La pestaña, u otra emergente, que la abrió.
    pub de: u32,
    pub vista: WebView,
    pub titulo: String,
}

/// Lo que hace falta para crearlas desde el aviso del motor, que no llega a `App`.
#[derive(Clone)]
pub struct Fabrica {
    pub proxy: EventLoopProxy<Ev>,
    pub padre: RawWindowHandle,
    pub con_llave: bool,
}

thread_local! {
    static FABRICA: RefCell<Option<Fabrica>> = const { RefCell::new(None) };
    static NUEVAS: RefCell<Vec<Emergente>> = const { RefCell::new(vec![]) };
}

/// Cuántas se recuerdan de cada página.
const FRENADAS: usize = 4;

/// Con qué nombre se guarda el freno en las páginas: distinto cada vez, para que no lo busquen.
fn clave() -> &'static str {
    static CLAVE: OnceLock<String> = OnceLock::new();
    CLAVE.get_or_init(|| format!("_{}", claves::hex(&claves::azar::<8>())))
}

fn sitios_libres(cfg: &Config) -> Vec<&str> {
    cfg.sin_bloqueo.iter().map(String::as_str).chain(cfg.webs.iter().filter(|(_, w)| w["emergentes"] == true).map(|(s, _)| s.as_str())).collect()
}

/// El guion que frena las ventanas que nadie ha pedido.
pub fn freno(cfg: &Config) -> String {
    include_str!("../ui/freno.js").replace("\"AJUSTES\"", &json!({"activo": cfg.bloqueo, "sitios": sitios_libres(cfg), "clave": clave()}).to_string())
}

struct Padre(RawWindowHandle);

impl HasWindowHandle for Padre {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // La ventana principal vive lo que la aplicación.
        Ok(unsafe { WindowHandle::borrow_raw(self.0) })
    }
}

pub fn es(id: u32) -> bool {
    id >= PRIMERA
}

pub fn preparar(f: Fabrica) {
    FABRICA.set(Some(f));
}

/// Lo que responde una página cuando pide otra ventana.
pub fn pedida(u: String, f: NewWindowFeatures, de: u32, proxy: &EventLoopProxy<Ev>) -> NewWindowResponse {
    if bloqueo::frenar_emergente(de, &u) {
        let _ = proxy.send_event(Ev::Frenada(de, u));
        return NewWindowResponse::Deny;
    }
    // Las que piden tamaño suelen ser inicios de sesión y necesitan a su página de origen.
    #[cfg(windows)]
    if f.size.is_some() {
        use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_2;
        use windows::core::Interface;
        use wry::{WebViewBuilderExtWindows, WebViewExtWindows};
        let Some(entorno) = f.opener.webview.cast::<ICoreWebView2_2>().ok().and_then(|w| unsafe { w.Environment() }.ok()) else {
            return NewWindowResponse::Deny;
        };
        return crear(de, |b| b.with_environment(entorno), |v| v.webview()).map_or(NewWindowResponse::Deny, |webview| NewWindowResponse::Create { webview });
    }
    #[cfg(not(windows))]
    let _ = (f, de);
    if u.starts_with("http://") || u.starts_with("https://") {
        let _ = proxy.send_event(Ev::Abrir(u));
    }
    NewWindowResponse::Deny
}

/// Crea la vista sin dirección (el motor la carga) y se la da a `App` con `Ev::Emergente`.
pub fn crear<'a, T>(de: u32, ajustar: impl FnOnce(WebViewBuilder<'a>) -> WebViewBuilder<'a>, sacar: impl FnOnce(&WebView) -> T) -> Option<T> {
    // Se copia: crear la vista atiende otros avisos mientras tanto.
    let f = FABRICA.with_borrow(|f| f.clone())?;
    let id = SIGUIENTE.fetch_add(1, Ordering::Relaxed);
    let (p1, p2, p3) = (f.proxy.clone(), f.proxy.clone(), f.proxy.clone());
    let v = ajustar(WebViewBuilder::new())
        .with_bounds(Rect { position: LogicalPosition::new(-20_000.0, 0.0).into(), size: LogicalSize::new(400.0, 500.0).into() })
        .with_focused(true)
        .with_initialization_script(include_str!("../ui/enlaces.js"))
        .with_initialization_script(include_str!("../ui/campos.js").replace("\"ACTIVA\"", if f.con_llave { "true" } else { "false" }))
        .with_initialization_script(include_str!("../ui/acceso.js"))
        .with_ipc_handler(move |m| {
            if let Some(e) = aviso_web(id, &m.uri().to_string(), m.body()) {
                let _ = p1.send_event(e);
            }
        })
        .with_document_title_changed_handler(move |t| {
            let _ = p2.send_event(Ev::Titulo(id, t));
        })
        .with_new_window_req_handler(move |u, f| pedida(u, f, id, &p3))
        .build_as_child(&Padre(f.padre))
        .ok()?;
    motor::atajos(&v, &f.proxy, false);
    motor::al_cerrar(&v, id, &f.proxy);
    motor::vigilar(&v, id, &f.proxy);
    crate::avisos::atender(&v, id, &f.proxy);
    let r = sacar(&v);
    NUEVAS.with_borrow_mut(|l| l.push(Emergente { id, de, vista: v, titulo: String::new() }));
    let _ = f.proxy.send_event(Ev::Emergente(id));
    Some(r)
}

impl App {
    /// Dice a una página abierta cómo está ahora el bloqueador.
    pub fn poner_freno(&self, v: &WebView) {
        let _ = v.evaluate_script(&format!("window.{}?.poner({}, {})", clave(), self.cfg.bloqueo, json!(sitios_libres(&self.cfg))));
    }

    pub fn poner_frenos(&self) {
        self.pestanas.iter().filter_map(|p| p.vista.as_ref()).for_each(|v| self.poner_freno(v));
    }

    pub fn llega_frenada(&mut self, id: u32, url: String) {
        if es(id) || bloqueo::sitio(&url).is_none() {
            return;
        }
        let l = self.frenadas.entry(id).or_default();
        l.retain(|u| bloqueo::sitio(u) != bloqueo::sitio(&url));
        l.insert(0, url);
        l.truncate(FRENADAS);
    }

    pub fn json_frenadas(&self) -> Vec<Value> {
        self.frenadas.get(&self.activa).into_iter().flatten().map(|u| json!({"url": u, "sitio": bloqueo::sitio(u)})).collect()
    }

    pub fn llega_emergente(&mut self, id: u32) {
        if let Some(e) = NUEVAS.with_borrow_mut(|l| l.iter().position(|e| e.id == id).map(|i| l.remove(i))) {
            let _ = e.vista.focus();
            self.emergentes.push(e);
        }
        self.colocar();
        self.pintar();
    }

    /// La que se ve: la última abierta desde la pestaña que se está viendo.
    pub fn delante(&self) -> Option<&Emergente> {
        if self.completa || self.paso.is_some() {
            return None;
        }
        let mut de = self.frente();
        let mut arriba = None;
        while let Some(e) = self.emergentes.iter().rev().find(|e| e.de == de) {
            de = e.id;
            arriba = Some(e);
        }
        arriba
    }

    /// Si la página `id` es la que se está viendo.
    pub fn de_frente(&self, id: u32) -> bool {
        match self.delante() {
            Some(e) => e.id == id,
            None => id == self.frente(),
        }
    }

    /// La página que se está viendo debajo: la música si está abierta, o la pestaña activa.
    pub fn frente(&self) -> u32 {
        match self.musica.filter(|_| self.musica_abierta) {
            Some(m) => m,
            None => self.activa,
        }
    }

    pub fn emergente(&self, id: u32) -> Option<&WebView> {
        self.emergentes.iter().find(|e| e.id == id).map(|e| &e.vista)
    }

    pub fn cerrar_emergente(&mut self, id: u32) {
        let Some(i) = self.emergentes.iter().position(|e| e.id == id) else { return };
        self.emergentes.remove(i);
        self.soltar_emergentes(id);
        self.colocar();
        self.pintar();
        if let Some(v) = self.delante().map(|e| &e.vista).or_else(|| self.vista_de(self.activa)) {
            let _ = v.focus();
        }
    }

    /// Las de la pestaña activa: recargar, volver o ir a otra dirección es cosa de la página que tapan.
    pub fn quitar_emergentes(&mut self) -> bool {
        let suyas: Vec<u32> = self.emergentes.iter().filter(|e| e.de == self.activa).map(|e| e.id).collect();
        suyas.iter().for_each(|id| self.cerrar_emergente(*id));
        !suyas.is_empty()
    }

    /// Se van con quien las abrió, y lo que esperaban de las claves también.
    fn soltar_emergentes(&mut self, id: u32) {
        self.olvidar_claves(id);
        let hijas: Vec<u32> = self.emergentes.iter().filter(|e| e.de == id).map(|e| e.id).collect();
        self.emergentes.retain(|e| e.de != id);
        for h in hijas {
            self.soltar_emergentes(h);
        }
    }

    /// Quita las de pestañas que ya no están.
    pub fn podar_emergentes(&mut self) {
        let sueltas: Vec<u32> = self.emergentes.iter().filter(|e| self.pos(e.de).is_none() && !self.emergentes.iter().any(|o| o.id == e.de)).map(|e| e.id).collect();
        for id in sueltas {
            if let Some(i) = self.emergentes.iter().position(|e| e.id == id) {
                self.emergentes.remove(i);
                self.soltar_emergentes(id);
            }
        }
    }

    /// Ocupa el sitio de la página; las demás quedan escondidas hasta que vuelva su pestaña.
    pub fn colocar_emergentes(&self) {
        let zona = self.trozo(self.activa);
        let frente = self.delante().map(|e| e.id);
        for e in &self.emergentes {
            if Some(e.id) == frente {
                motor::colocar(&e.vista, zona);
            } else {
                motor::tapar(&e.vista);
            }
        }
    }

    pub fn titulo_emergente(&mut self, id: u32, t: String) -> bool {
        let Some(e) = self.emergentes.iter_mut().find(|e| e.id == id) else { return false };
        e.titulo = t;
        self.pintar();
        true
    }

    pub fn json_emergente(&self) -> serde_json::Value {
        self.delante().map_or(serde_json::Value::Null, |e| {
            let url = e.vista.url().unwrap_or_default();
            json!({"id": e.id, "titulo": e.titulo, "sitio": crate::bloqueo::sitio(&url).unwrap_or(url)})
        })
    }
}
