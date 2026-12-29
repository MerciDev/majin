//! Lo que wry no expone de WebKit y de macOS.
use crate::{Ev, bloqueo, cookies::Cookie, red, reglas};
use block2::RcBlock;
use objc2::{
    AnyThread, MainThreadMarker, MainThreadOnly, msg_send,
    rc::{Retained, Weak},
    runtime::{AnyObject, Bool, NSObject, ProtocolObject, Sel},
    sel,
};
use objc2_app_kit::*;
use objc2_core_foundation::{CFBoolean, CFDictionary, CFRetained, CFString, CGPoint, CGRect, CGSize};
use objc2_foundation::*;
use objc2_web_kit::*;
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    ptr::NonNull,
    sync::{Arc, OnceLock, atomic::AtomicBool},
    time::Duration,
};
use tao::{
    event_loop::EventLoopProxy,
    platform::macos::{WindowBuilderExtMacOS, WindowExtMacOS},
    window::{Window, WindowBuilder},
};
use wry::{Rect, WebView, WebViewBuilder, WebViewBuilderExtMacos, WebViewExtMacOS, dpi::PhysicalSize};

mod delegado;
mod marco;
mod teclas;
pub use delegado::Delegado;
use marco::Marco;

/// WebKit suelta sus cachés él solo.
pub fn vaciar(_: &WebView, _: bool) {}

pub fn graficos(_: &WebView) -> Option<(u32, u64, std::time::Duration)> {
    None
}

pub fn reiniciar_graficos(_: u32) {}

pub const BARRA_CSS: &str = include_str!("../../ui/mac.css");
pub const BARRA_JS: &str = include_str!("../../ui/mac.js");

/// Estado del bloqueador, común a todas las páginas.
#[derive(Default)]
struct Bloqueo {
    activo: bool,
    permitidos: Vec<String>,
    listas: Vec<Retained<WKContentRuleList>>,
    dominios: Option<bloqueo::Dominios>,
}

thread_local! {
    static BLOQUEO: RefCell<Bloqueo> = RefCell::default();
    static VISTAS: RefCell<Vec<Weak<WKWebView>>> = const { RefCell::new(vec![]) };
    /// Páginas que no deben pararse aunque no se vean, y el aviso a macOS para que no duerma la aplicación.
    static DESPIERTAS: RefCell<Vec<Weak<WKWebView>>> = const { RefCell::new(vec![]) };
    static VELA: RefCell<Option<Retained<ProtocolObject<dyn NSObjectProtocol>>>> = const { RefCell::new(None) };
    static CRISTAL: RefCell<Option<Retained<NSVisualEffectView>>> = const { RefCell::new(None) };
    /// Ventana privada: un almacén en memoria, el mismo para todas sus pestañas.
    static PRIVADO: RefCell<Option<Retained<WKWebsiteDataStore>>> = const { RefCell::new(None) };
}

/// Almacén de cookies y datos; el de siempre, si no se ha pedido otra carpeta.
static ALMACEN: OnceLock<Option<[u8; 16]>> = OnceLock::new();

fn hilo() -> MainThreadMarker {
    MainThreadMarker::new().expect("hilo principal")
}

/// Desde aquí, las webs de esta ventana no guardan nada en el disco.
pub fn ventana_privada() {
    PRIVADO.with_borrow_mut(|p| *p = Some(unsafe { WKWebsiteDataStore::nonPersistentDataStore(hilo()) }));
}

fn almacen() -> Retained<WKWebsiteDataStore> {
    if let Some(p) = PRIVADO.with_borrow(|p| p.clone()) {
        return p;
    }
    unsafe {
        match ALMACEN.get().copied().flatten() {
            Some(id) => WKWebsiteDataStore::dataStoreForIdentifier(&NSUUID::from_bytes(id), hilo()),
            None => WKWebsiteDataStore::defaultDataStore(hilo()),
        }
    }
}

pub fn vista(v: &WebView) -> Retained<WKWebView> {
    Retained::into_super(v.webview())
}

fn responde(o: &AnyObject, s: Sel) -> bool {
    unsafe { msg_send![o, respondsToSelector: s] }
}

/// WebKit no admite argumentos; con otra carpeta de datos, también lleva aparte lo que guardan las webs.
pub fn argumentos(_: &Value, datos: &Path) -> String {
    let suya = std::path::absolute(datos).ok();
    let aparte = suya.filter(|d| crate::sistema::carpeta_datos().is_none_or(|c| c != *d));
    let _ = ALMACEN.set(aparte.map(|d| {
        use sha2::Digest;
        let h = sha2::Sha256::digest(d.as_os_str().as_encoded_bytes());
        std::array::from_fn(|i| h[i])
    }));
    String::new()
}

/// Con marco de macOS, para que se pueda estirar por los bordes, pero sin que se vea: los botones son los de Majin.
pub fn para_ventana(b: WindowBuilder) -> WindowBuilder {
    b.with_titlebar_transparent(true).with_fullsize_content_view(true).with_title_hidden(true).with_titlebar_buttons_hidden(true)
}

pub fn para_barra<'a>(b: WebViewBuilder<'a>, _: &str) -> WebViewBuilder<'a> {
    b.with_accept_first_mouse(true).with_devtools(false)
}

#[link(name = "Network", kind = "framework")]
unsafe extern "C" {
    fn nw_endpoint_create_host(host: *const std::ffi::c_char, port: *const std::ffi::c_char) -> *mut NSObject;
    fn nw_proxy_config_create_socksv5(endpoint: *mut NSObject) -> *mut NSObject;
}

/// Con VPN, las webs salen por el proxy de Majin (macOS 14 o posterior).
fn con_vpn(almacen: &WKWebsiteDataStore) {
    let Some(p) = crate::vpn::puerto() else { return };
    let (Ok(host), Ok(puerto)) = (std::ffi::CString::new("127.0.0.1"), std::ffi::CString::new(p.to_string())) else { return };
    unsafe {
        let Some(punto) = Retained::from_raw(nw_endpoint_create_host(host.as_ptr(), puerto.as_ptr())) else { return };
        let Some(proxy) = Retained::from_raw(nw_proxy_config_create_socksv5(Retained::as_ptr(&punto).cast_mut())) else { return };
        let lista = NSArray::from_retained_slice(&[proxy]);
        let _: () = msg_send![almacen, setProxyConfigurations: &*lista];
    }
}

pub fn para_pagina<'a>(b: WebViewBuilder<'a>, _: &str, _: u32, _: &EventLoopProxy<Ev>) -> WebViewBuilder<'a> {
    let c = unsafe {
        let c = WKWebViewConfiguration::new(hilo());
        let a = almacen();
        con_vpn(&a);
        c.setWebsiteDataStore(&a);
        // Sin esto muchas webs, y los inicios de sesión de Google, no lo tratan como un navegador.
        c.setApplicationNameForUserAgent(Some(&NSString::from_str(&format!("Version/{} Safari/605.1.15", version_safari()))));
        // Como en Safari: con sonido hace falta que alguien pulse.
        c.setMediaTypesRequiringUserActionForPlayback(WKAudiovisualMediaTypes::Audio);
        c.preferences().setJavaScriptCanOpenWindowsAutomatically(false);
        c
    };
    b.with_webview_configuration(c)
        .with_autoplay(false)
        .with_devtools(true)
        .with_back_forward_navigation_gestures(true)
        .with_initialization_script(include_str!("../../ui/mac-pagina.js"))
}

fn version_safari() -> String {
    let b = NSBundle::bundleWithPath(ns_string!("/Applications/Safari.app"));
    let v = b.and_then(|b| b.objectForInfoDictionaryKey(ns_string!("CFBundleShortVersionString"))).and_then(|v| v.downcast::<NSString>().ok());
    v.map_or_else(|| "18.0".into(), |v| v.to_string())
}

/// WebKit ya frena solo las páginas ocultas.
pub fn descansar(_: &WebView, _: bool) {}

/// Que la página siga igual en otro escritorio, tapada o con otra pestaña delante.
pub fn mantener(v: &WebView, si: bool) {
    let w = vista(v);
    let p = unsafe { w.configuration().preferences() };
    unsafe { p.setInactiveSchedulingPolicy(if si { WKInactiveSchedulingPolicy::None } else { WKInactiveSchedulingPolicy::Suspend }) };
    // Al cambiar de escritorio WebKit da la ventana por tapada y para sus páginas.
    let poner = |o: &AnyObject, s: Sel, valor: bool| {
        if responde(o, s) {
            let _: () = unsafe { objc2::runtime::MessageReceiver::send_message(o, s, (Bool::new(valor),)) };
        }
    };
    poner(&w, sel!(_setWindowOcclusionDetectionEnabled:), !si);
    poner(&p, sel!(_setHiddenPageDOMTimerThrottlingEnabled:), !si);
    poner(&p, sel!(_setPageVisibilityBasedProcessSuppressionEnabled:), !si);
    DESPIERTAS.with_borrow_mut(|l| {
        l.retain(|o| o.load().is_some_and(|o| !std::ptr::eq(&*o, &*w)));
        if si {
            l.push(Weak::from(&*w));
        }
    });
    velar();
}

/// Mientras quede alguna despierta, macOS no frena a Majin; el equipo sí puede dormirse.
fn velar() {
    let hay = DESPIERTAS.with_borrow_mut(|l| {
        l.retain(|v| v.load().is_some());
        !l.is_empty()
    });
    VELA.with_borrow_mut(|g| {
        let i = NSProcessInfo::processInfo();
        if hay && g.is_none() {
            *g = Some(i.beginActivityWithOptions_reason(NSActivityOptions::UserInitiatedAllowingIdleSystemSleep, ns_string!("Pestañas despiertas")));
        } else if !hay && let Some(a) = g.take() {
            unsafe { i.endActivity(&a) };
        }
    });
}

fn medidas(v: &WKWebView, zona: Rect) -> [f64; 4] {
    let escala = v.window().map_or(1.0, |w| w.backingScaleFactor());
    let (p, t) = (zona.position.to_logical::<f64>(escala), zona.size.to_logical::<f64>(escala));
    [p.x, p.y, t.width, t.height]
}

pub fn colocar(v: &WebView, zona: Rect) {
    let w = vista(v);
    if let Some(m) = Marco::de(&w) {
        m.subir();
        m.cambiar(|f| f.zona = medidas(&w, zona));
    }
}

/// Prepara las listas del bloqueador; avisa con `Ev::Bloqueo` en cuanto la principal está lista.
pub fn instalar(_: &WebView, _: &Path, permitidos: &[String], proxy: &EventLoopProxy<Ev>) -> bool {
    let lista = BLOQUEO.with_borrow_mut(|b| {
        b.permitidos = permitidos.to_vec();
        b.activo = true;
        !b.listas.is_empty()
    });
    let proxy = proxy.clone();
    if lista {
        return proxy.send_event(Ev::Bloqueo(true)).is_ok();
    }
    let Some(almacen) = (unsafe { WKContentRuleListStore::defaultStore(hilo()) }) else { return false };
    BLOQUEO.with_borrow_mut(|b| b.dominios = Some(bloqueo::Dominios::leer(bloqueo::REGLAS)));
    // Compilarlas tarda, pero solo la primera vez: WebKit las guarda.
    let nombres: [String; 3] = std::array::from_fn(|n| format!("majin-{n}-{}", marca_reglas()));
    let a2 = almacen.clone();
    let n2 = nombres.clone();
    let vistos = RcBlock::new(move |l: *mut NSArray<NSString>| {
        let Some(l) = (unsafe { l.as_ref() }) else { return };
        for viejo in l.iter().filter(|v| v.to_string().starts_with("majin-") && !n2.contains(&v.to_string())) {
            let fin = RcBlock::new(|_: *mut NSError| {});
            unsafe { a2.removeContentRuleListForIdentifier_completionHandler(Some(&viejo), Some(&fin)) };
        }
    });
    unsafe { almacen.getAvailableContentRuleListIdentifiers(Some(&vistos)) };
    anadir_lista(almacen, nombres, 0, proxy, None);
    true
}

fn marca_reglas() -> String {
    bloqueo::VERSION.chars().filter(|c| c.is_ascii_alphanumeric()).chain("f1".chars()).collect()
}

/// Una detrás de otra; las de dominios llegan con las páginas ya abiertas y entran en el siguiente viaje.
fn anadir_lista(almacen: Retained<WKContentRuleListStore>, nombres: [String; 3], n: usize, proxy: EventLoopProxy<Ev>, textos: Option<Arc<(String, Vec<String>)>>) {
    if n == nombres.len() {
        return;
    }
    let nombre = NSString::from_str(&nombres[n]);
    let seguir = {
        let (almacen, nombres, proxy) = (almacen.clone(), nombres.clone(), proxy.clone());
        move |l: Option<&WKContentRuleList>, textos: Option<Arc<(String, Vec<String>)>>| {
            if let Some(l) = l {
                BLOQUEO.with_borrow_mut(|b| b.listas.push(l.into()));
            }
            if n == 0 {
                let _ = proxy.send_event(Ev::Bloqueo(l.is_some()));
            }
            if n > 0 || l.is_some() {
                anadir_lista(almacen.clone(), nombres.clone(), n + 1, proxy.clone(), textos);
            }
        }
    };
    let (a2, n2) = (almacen.clone(), nombre.clone());
    let buscada = RcBlock::new(move |l: *mut WKContentRuleList, _: *mut NSError| {
        if let Some(l) = unsafe { l.as_ref() } {
            return seguir(Some(l), textos.clone());
        }
        let t = textos.clone().unwrap_or_else(|| Arc::new(reglas::convertir(bloqueo::REGLAS, bloqueo::OCULTAR)));
        let Some(json) = (if n == 0 { Some(&t.0) } else { t.1.get(n - 1) }).map(|t| NSString::from_str(t)) else { return };
        let (seguir, inicio) = (seguir.clone(), std::time::Instant::now());
        let hecha = RcBlock::new(move |l: *mut WKContentRuleList, e: *mut NSError| {
            if let Some(e) = unsafe { e.as_ref() } {
                eprintln!("bloqueador {n}: {:?}", e.userInfo());
            } else {
                eprintln!("bloqueador {n}: {} ms", inicio.elapsed().as_millis());
            }
            seguir(unsafe { l.as_ref() }, Some(t.clone()));
        });
        unsafe { a2.compileContentRuleListForIdentifier_encodedContentRuleList_completionHandler(Some(&n2), Some(&json), Some(&hecha)) };
    });
    unsafe { almacen.lookUpContentRuleListForIdentifier_completionHandler(Some(&nombre), Some(&buscada)) };
}

/// Aquí solo existe el bloqueador.
pub fn cambiar_extension(_: &WebView, _: &str, activa: Option<bool>) {
    BLOQUEO.with_borrow_mut(|b| b.activo = activa == Some(true));
}

pub fn al_recibir_foco(_: &WebView, _: &EventLoopProxy<Ev>) {}

pub fn al_pulsar(_: &WebView, _: u32, _: &EventLoopProxy<Ev>) {}

pub fn imagenes() -> Option<PathBuf> {
    std::env::home_dir().map(|d| d.join("Pictures"))
}

fn descargas() -> Option<PathBuf> {
    std::env::home_dir().map(|d| d.join("Downloads"))
}

/// Dónde dejar una descarga sin pisar otra.
pub fn libre(nombre: &str) -> Option<PathBuf> {
    let dir = crate::descargas::carpeta(descargas()?, nombre);
    let nombre = Path::new(nombre).file_name()?.to_str()?;
    let (base, resto) = match nombre.split_once('.') {
        Some((b, r)) if !b.is_empty() => (b, format!(".{r}")),
        _ => (nombre, String::new()),
    };
    std::iter::once(nombre.to_string()).chain((1..1000).map(|n| format!("{base} ({n}){resto}"))).map(|n| dir.join(n)).find(|r| !r.exists() && !crate::bajada::ocupada(r))
}

fn png(i: &NSImage, lado: Option<f64>) -> Option<Vec<u8>> {
    let r = match lado {
        None => NSBitmapImageRep::imageRepWithData(&*i.TIFFRepresentation()?)?,
        Some(l) => unsafe {
            let n = l as isize;
            let r = NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(), std::ptr::null_mut(), n, n, 8, 4, true, false, NSDeviceRGBColorSpace, 0, 0)?;
            NSGraphicsContext::saveGraphicsState_class();
            NSGraphicsContext::setCurrentContext(Some(&*NSGraphicsContext::graphicsContextWithBitmapImageRep(&r)?));
            i.drawInRect(CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(l, l)));
            NSGraphicsContext::restoreGraphicsState_class();
            r
        },
    };
    unsafe { r.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }.map(|d| d.to_vec())
}

/// En macOS, de momento, sin foto.
pub fn retratar(_: &WebView, fin: impl FnOnce(String) + 'static) {
    fin(String::new());
}

/// Guarda en la carpeta una imagen de la parte visible de la página.
pub fn capturar(v: &WebView, dir: PathBuf) {
    let fin = RcBlock::new(move |i: *mut NSImage, _: *mut NSError| {
        let marca = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        if let Some(d) = unsafe { i.as_ref() }.and_then(|i| png(i, None))
            && std::fs::create_dir_all(&dir).is_ok()
        {
            let _ = std::fs::write(dir.join(format!("Captura {marca}.png")), d);
        }
    });
    unsafe { vista(v).takeSnapshotWithConfiguration_completionHandler(None, &fin) };
}

/// Recorre todas las cookies, borra las que cumplan la condición y devuelve el resto en `Ev::Cookies`.
pub fn cookies(_: &WebView, proxy: &EventLoopProxy<Ev>, borrar: impl Fn(&Cookie) -> bool + 'static) {
    let a = unsafe { almacen().httpCookieStore() };
    let (a2, proxy) = (a.clone(), proxy.clone());
    let fin = RcBlock::new(move |l: NonNull<NSArray<NSHTTPCookie>>| {
        let mut quedan = vec![];
        for c in unsafe { l.as_ref() }.iter() {
            let d = Cookie { nombre: c.name().to_string(), dominio: c.domain().to_string(), ruta: c.path().to_string() };
            if borrar(&d) {
                unsafe { a2.deleteCookie_completionHandler(&c, None) };
            } else {
                quedan.push(d);
            }
        }
        let _ = proxy.send_event(Ev::Cookies(quedan));
    });
    unsafe { a.getAllCookies(&fin) };
}

/// Borra lo demás que guarda una web: almacenamiento local, bases de datos y caché propia.
pub fn borrar_datos(_: &WebView, url: &str) {
    let Some(sitio) = bloqueo::sitio(url).map(|h| crate::cookies::base(&h)) else { return };
    let a = almacen();
    let tipos = unsafe { WKWebsiteDataStore::allWebsiteDataTypes(hilo()) };
    // De las cookies se encarga la otra función, que respeta las guardadas.
    let tipos = NSSet::from_retained_slice(&tipos.iter().filter(|t| **t != *unsafe { WKWebsiteDataTypeCookies }).collect::<Vec<_>>());
    let (a2, t2) = (a.clone(), tipos.clone());
    let fin = RcBlock::new(move |l: NonNull<NSArray<WKWebsiteDataRecord>>| {
        let suyos: Vec<_> = unsafe { l.as_ref() }.iter().filter(|r| unsafe { r.displayName() }.to_string() == sitio).collect();
        if !suyos.is_empty() {
            unsafe { a2.removeDataOfTypes_forDataRecords_completionHandler(&t2, &NSArray::from_retained_slice(&suyos), &RcBlock::new(|| {})) };
        }
    });
    unsafe { a.fetchDataRecordsOfTypes_completionHandler(&tipos, &fin) };
}

fn ventana_de(w: &Window) -> Option<Retained<NSWindow>> {
    unsafe { Retained::retain(w.ns_window() as *mut NSWindow) }
}

/// Cristal de macOS bajo toda la ventana.
pub fn vestir(ventana: &Window, cristal: bool) {
    let Some(dentro) = ventana_de(ventana).and_then(|w| w.contentView()).filter(|_| cristal) else { return };
    let c = NSVisualEffectView::initWithFrame(NSVisualEffectView::alloc(hilo()), dentro.bounds());
    c.setMaterial(NSVisualEffectMaterial::UnderWindowBackground);
    c.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
    c.setState(NSVisualEffectState::Active);
    c.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable);
    dentro.addSubview(&c);
    CRISTAL.with_borrow_mut(|g| *g = Some(c));
    oscuro(ventana, true);
}

fn apariencia(oscura: bool) -> Option<Retained<NSAppearance>> {
    NSAppearance::appearanceNamed(unsafe { if oscura { NSAppearanceNameDarkAqua } else { NSAppearanceNameAqua } })
}

/// Tono del cristal; las webs siguen con el del sistema.
pub fn oscuro(_: &Window, si: bool) {
    CRISTAL.with_borrow(|c| {
        if let Some(c) = c {
            c.setAppearance(apariencia(si).as_deref());
        }
    });
}

/// Deja pasar un momento entre fotogramas; de mostrarlos a tiempo se encarga macOS.
pub fn esperar_fotograma() {
    std::thread::sleep(Duration::from_millis(7));
}

/// Redondea la página, le quita los trozos izquierdo y derecho y el hueco (x, y, ancho, alto, radio).
/// Si está desplazada (`d`), lo visible no se mueve: la página pasa por detrás de su marco.
pub fn recortar(v: &WebView, _: PhysicalSize<i32>, radio: i32, (izq, der): (i32, i32), hueco: Option<[i32; 5]>, d: (i32, i32)) {
    let w = vista(v);
    let escala = w.window().map_or(1.0, |w| w.backingScaleFactor());
    let p = |n: i32| n as f64 / escala;
    if let Some(m) = Marco::de(&w) {
        m.cambiar(|f| {
            (f.radio, f.cortes, f.hueco, f.desplazo, f.tapada) = (p(radio), (p(izq), p(der)), hueco.map(|h| h.map(p)), (p(d.0), p(d.1)), false);
        });
    }
}

/// Lo avisa el delegado (`webViewDidClose:`).
pub fn al_cerrar(_: &WebView, _: u32, _: &EventLoopProxy<Ev>) {}

/// Encima de las páginas.
pub fn subir(v: &WebView) {
    if let Some(m) = Marco::de(&vista(v)) {
        m.subir();
    }
}

/// Deja la página en su sitio pero sin nada a la vista, para que se pinte sin enseñarse.
pub fn tapar(v: &WebView) {
    if let Some(m) = Marco::de(&vista(v)) {
        m.cambiar(|f| f.tapada = true);
    }
}

/// Ya la mueve su marco.
pub fn mover(_: &WebView, _: i32, _: i32) {}

/// En Mac no hace falta: `teclas` sigue al ratón por toda la ventana y avisa a la barra al entrar en una página.
pub fn vigilar_lateral(_: &Window, _: bool, _: i32, _: &EventLoopProxy<Ev>, _: Arc<AtomicBool>) {}

/// A pantalla completa la página lo tapa todo: se mira si el ratón toca el borde de arriba y se avisa con `Ev::Borde`.
pub fn vigilar_borde(_: &Window, proxy: &EventLoopProxy<Ev>, sigue: Arc<AtomicBool>) {
    teclas::vigilar_borde(sigue, proxy);
}

/// Acciones del menú que resuelve el propio motor.
pub fn accion(v: &WebView, que: &str) -> wry::Result<()> {
    let w = vista(v);
    match que {
        "imprimir" => return v.print(),
        "buscar" => {
            if let Some(m) = Marco::de(&w) {
                m.buscar(NSTextFinderAction::ShowFindInterface);
            }
        }
        "inspeccionar" => v.open_devtools(),
        "guardar" => guardar(&w),
        _ => {}
    }
    Ok(())
}

fn guardar(w: &WKWebView) {
    let Some(ventana) = w.window() else { return };
    let panel = NSSavePanel::savePanel(hilo());
    let titulo = unsafe { w.title() }.map(|t| t.to_string()).filter(|t| !t.is_empty()).unwrap_or_else(|| "Página".into());
    panel.setNameFieldStringValue(&NSString::from_str(&format!("{}.webarchive", titulo.replace(['/', ':'], "-"))));
    let (w, p) = (Weak::from(w), panel.clone());
    let elegido = RcBlock::new(move |r: NSModalResponse| {
        let (Some(u), Some(w)) = (p.URL().filter(|_| r == NSModalResponseOK), w.load()) else { return };
        let fin = RcBlock::new(move |d: *mut NSData, _: *mut NSError| {
            if let Some(d) = unsafe { d.as_ref() } {
                d.writeToURL_atomically(&u, true);
            }
        });
        unsafe { w.createWebArchiveDataWithCompletionHandler(&fin) };
    });
    panel.beginSheetModalForWindow_completionHandler(&ventana, &elegido);
}

pub fn zoom(v: &WebView) -> f64 {
    unsafe { vista(v).pageZoom() }
}

/// Las teclas y el ratón se reparten para toda la ventana al crear la barra.
pub fn atajos(v: &WebView, proxy: &EventLoopProxy<Ev>, barra: bool) {
    let w = vista(v);
    VISTAS.with_borrow_mut(|l| {
        l.retain(|v| v.load().is_some());
        l.push(Weak::from(&*w));
    });
    if barra {
        teclas::empezar(&w, proxy, hilo());
    }
}

/// Pone el marco y los delegados propios.
pub fn vigilar(v: &WebView, id: u32, proxy: &EventLoopProxy<Ev>) {
    let (w, c) = (vista(v), v.manager());
    let d = Delegado::new(&w, id, proxy, hilo());
    unsafe {
        // El de wry lee la dirección del marco sin comprobar que la tenga.
        c.removeScriptMessageHandlerForName(ns_string!("ipc"));
        c.addScriptMessageHandler_name(ProtocolObject::from_ref(&*d), ns_string!("ipc"));
        w.setAllowsMagnification(true);
    }
    Marco::poner(&w, hilo());
}

/// Pide a la web su versión oscura y, si no la tiene, le da la vuelta a sus colores `ui/oscuro.js`.
pub fn oscurecer(v: &WebView, si: bool) {
    vista(v).setAppearance(if si { apariencia(true) } else { None }.as_deref());
    if !si {
        let _ = v.evaluate_script("document.adoptedStyleSheets = document.adoptedStyleSheets.filter(h => !h.majin)");
    }
}

/// Lo que se ejecuta desde aquí cuenta como pulsado por el usuario.
pub fn reproducir(v: &WebView) {
    let _ = v.evaluate_script("document.getElementById('movie_player')?.playVideo?.()");
}

/// Ejecuta un guion donde la página no puede verlo ni cambiarlo.
fn en_mundo(w: &WKWebView, mundo: &str, guion: &str) {
    unsafe {
        let m = WKContentWorld::worldWithName(&NSString::from_str(mundo), hilo());
        w.evaluateJavaScript_inFrame_inContentWorld_completionHandler(&NSString::from_str(guion), None, &m, None);
    }
}

/// Escribe una cuenta en los campos de la página, sin que la web pueda meterse por medio.
pub fn rellenar(v: &WebView, origen: String, datos: Value) {
    // La página ha podido cambiar desde que se eligió la cuenta; el guion vuelve a mirarlo ya dentro.
    if v.url().ok().and_then(|u| crate::claves::origen(&u)).as_ref() == Some(&origen) {
        en_mundo(&vista(v), "majin-claves", &format!("{}({datos}, {})", include_str!("../../ui/rellenar.js").trim_end(), json!(origen)));
    }
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventSourceSecondsSinceLastEventType(estado: i32, tipo: u32) -> f64;
    fn CGSessionCopyCurrentDictionary() -> *mut CFDictionary;
}

/// Cuánto hace que nadie toca el teclado ni el ratón.
pub fn quieto() -> Duration {
    Duration::try_from_secs_f64(unsafe { CGEventSourceSecondsSinceLastEventType(0, u32::MAX) }).unwrap_or_default()
}

pub fn sesion_bloqueada() -> bool {
    let Some(d) = NonNull::new(unsafe { CGSessionCopyCurrentDictionary() }) else { return false };
    let d = unsafe { CFRetained::from_raw(d) };
    let clave = CFString::from_static_str("CGSSessionScreenIsLocked");
    let v = unsafe { d.value(&*clave as *const CFString as *const _) } as *const CFBoolean;
    unsafe { v.as_ref() }.is_some_and(|b| b.as_bool())
}

/// Copia sin que lo guarden los historiales del portapapeles ni pase a otros aparatos. Devuelve el turno que le toca.
pub fn copiar_secreto(_: &Window, t: &str) -> Option<u32> {
    let p = NSPasteboard::generalPasteboard();
    p.prepareForNewContentsWithOptions(NSPasteboardContentsOptions::CurrentHostOnly);
    let bien = p.setString_forType(&NSString::from_str(t), unsafe { NSPasteboardTypeString });
    for tipo in [ns_string!("org.nspasteboard.ConcealedType"), ns_string!("org.nspasteboard.TransientType")] {
        p.setString_forType(ns_string!(""), tipo);
    }
    bien.then(|| p.changeCount() as u32)
}

/// Solo si nadie ha copiado otra cosa después.
pub fn vaciar_portapapeles(_: &Window, turno: Option<u32>) {
    let p = NSPasteboard::generalPasteboard();
    if turno == Some(p.changeCount() as u32) {
        p.clearContents();
    }
}

/// Páginas por las que ha pasado; llegan en `Ev::Ruta`.
pub fn leer_ruta(v: &WebView, id: u32, proxy: &EventLoopProxy<Ev>) {
    ruta_de(&vista(v), id, proxy);
}

fn recorrido(w: &WKWebView) -> (Vec<Retained<WKBackForwardListItem>>, usize) {
    unsafe {
        let l = w.backForwardList();
        let atras = l.backList();
        let n = atras.len();
        (atras.iter().chain(l.currentItem()).chain(l.forwardList().iter()).collect(), n)
    }
}

/// Cada página se reconoce por su sitio en el recorrido.
fn ruta_de(w: &WKWebView, id: u32, proxy: &EventLoopProxy<Ev>) {
    let (l, actual) = recorrido(w);
    let entradas: Vec<Value> = l
        .iter()
        .enumerate()
        .map(|(n, e)| {
            let (u, t) = unsafe { (e.URL().absoluteString(), e.title()) };
            json!({"id": n, "url": u.map(|u| u.to_string()), "title": t.map(|t| t.to_string())})
        })
        .collect();
    let _ = proxy.send_event(Ev::Ruta(id, json!({"currentIndex": actual, "entries": entradas})));
}

pub fn volver(v: &WebView, adelante: bool) -> bool {
    let w = vista(v);
    unsafe {
        let puede = if adelante { w.canGoForward() } else { w.canGoBack() };
        if puede {
            let _ = if adelante { w.goForward() } else { w.goBack() };
        }
        puede
    }
}

pub fn ir_a_entrada(v: &WebView, entrada: i64) {
    let w = vista(v);
    if let Some(e) = recorrido(&w).0.get(entrada as usize) {
        let _ = unsafe { w.goToBackForwardListItem(e) };
    }
}

/// WebKit ejecuta los guiones de Majin como si los hubiera pulsado el usuario.
pub fn con_gesto(v: &WebView, guion: &str) {
    let _ = v.evaluate_script(guion);
}

/// El cuentagotas de macOS, que coge el color de cualquier sitio de la pantalla.
pub fn muestrear(proxy: &EventLoopProxy<Ev>) {
    let proxy = proxy.clone();
    let fin = block2::RcBlock::new(move |c: *mut NSColor| {
        let c = unsafe { c.as_ref() }.and_then(|c| c.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace()));
        let cifra = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        let hexa = c.map(|c| format!("#{:02x}{:02x}{:02x}", cifra(c.redComponent()), cifra(c.greenComponent()), cifra(c.blueComponent())));
        let _ = proxy.send_event(Ev::Color(hexa));
    });
    unsafe { NSColorSampler::new().showSamplerWithSelectionHandler(&fin) };
}

pub fn silenciar(v: &WebView, si: bool) {
    let w = vista(v);
    if responde(&w, sel!(_setPageMuted:)) {
        let _: () = unsafe { msg_send![&*w, _setPageMuted: si as usize] };
    }
}

pub fn mandar_medio(v: &WebView, que: Value) {
    let _ = v.evaluate_script(&format!("document.dispatchEvent(new CustomEvent('majin-medio', {}))", json!({"detail": que})));
}

pub fn suena(v: &WebView) -> bool {
    let w = vista(v);
    responde(&w, sel!(_isPlayingAudio)) && unsafe { msg_send![&*w, _isPlayingAudio] }
}

/// Lo dice la propia página con `ui/mac-pagina.js`.
pub fn icono(v: &WebView) -> String {
    Delegado::de(&vista(v)).map(|d| d.icono()).unwrap_or_default()
}

/// Baja el icono sin cookies y lo deja pequeño; llega en `Ev::Icono`.
pub fn leer_icono(v: &WebView, id: u32, proxy: &EventLoopProxy<Ev>) {
    let (u, proxy) = (icono(v), proxy.clone());
    std::thread::spawn(move || {
        let d = if u.starts_with("data:image/") {
            NSURL::URLWithString(&NSString::from_str(&u)).and_then(|u| NSData::dataWithContentsOfURL(&u)).map(|d| d.to_vec())
        } else if u.starts_with("http://") || u.starts_with("https://") {
            red::bajar(&u)
        } else {
            None
        };
        let imagen = d.filter(|d| d.len() < 1 << 20).and_then(|d| NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(&d)));
        // Si no se puede leer, se queda la inicial de la web.
        if let Some(p) = imagen.and_then(|i| png(&i, Some(64.0))) {
            use base64ct::Encoding;
            let _ = proxy.send_event(Ev::Icono(id, base64ct::Base64::encode_string(&p)));
        }
    });
}

pub fn avisar_sin_motor(_: &Window) {
    let a = NSAlert::new(hilo());
    a.setMessageText(ns_string!("No se pudo abrir WebKit"));
    a.runModal();
}

fn numero(o: &NSObject, s: Sel) -> Option<u32> {
    if !responde(o, s) {
        return None;
    }
    let n: i32 = unsafe { objc2::runtime::MessageReceiver::send_message(o, s, ()) };
    (n > 0).then_some(n as u32)
}

/// Proceso en el que está una página.
pub fn proceso(v: &WebView) -> Option<u32> {
    numero(&vista(v), sel!(_webProcessIdentifier))
}

/// Procesos de WebKit, con el tipo que les da WebView2: 1 páginas, 4 gráficos, 6 servicios.
pub fn procesos() -> Vec<(u32, i32)> {
    let vistas: Vec<_> = VISTAS.with_borrow(|l| l.iter().filter_map(Weak::load).collect());
    let mut l: Vec<(u32, i32)> = vistas.iter().filter_map(|v| numero(v, sel!(_webProcessIdentifier))).map(|p| (p, 1)).collect();
    l.extend(vistas.iter().filter_map(|v| numero(v, sel!(_gpuProcessIdentifier))).map(|p| (p, 4)));
    l.extend(numero(&almacen(), sel!(_networkProcessIdentifier)).map(|p| (p, 6)));
    l.sort_unstable();
    l.dedup_by_key(|p| p.0);
    l
}

/// Memoria en uso de la aplicación y de todos los procesos del motor.
pub fn frenar(_: &WebView, _: bool) {}

pub fn ram_mb(_: &WebView) -> u64 {
    velar();
    (procesos().iter().map(|p| privada(p.0)).sum::<u64>() + privada(std::process::id())) >> 20
}

pub fn uso(pid: u32) -> Option<libc::rusage_info_v2> {
    let mut u = std::mem::MaybeUninit::<libc::rusage_info_v2>::zeroed();
    unsafe { (libc::proc_pid_rusage(pid as i32, libc::RUSAGE_INFO_V2, u.as_mut_ptr() as _) == 0).then(|| u.assume_init()) }
}

/// Lo mismo que enseña el Monitor de Actividad.
pub fn privada(pid: u32) -> u64 {
    uso(pid).map_or(0, |u| u.ri_phys_footprint)
}
