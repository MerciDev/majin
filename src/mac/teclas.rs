//! Teclado, ratón y menú de la aplicación.
use crate::{Atajo, Ev};
use block2::RcBlock;
use objc2::{
    AnyThread, ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::{Retained, Weak},
    runtime::{AnyObject, NSObject},
    sel,
};
use objc2_app_kit::*;
use objc2_foundation::*;
use objc2_web_kit::WKWebView;
use std::{
    cell::{Cell, RefCell},
    ptr::NonNull,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use tao::event_loop::EventLoopProxy;

/// Vigila el borde de arriba a pantalla completa mientras `sigue`.
struct Borde {
    sigue: Arc<AtomicBool>,
    visto: bool,
    /// Al entrar se enseña unos segundos.
    hasta: std::time::Instant,
}

struct Datos {
    barra: Weak<WKWebView>,
    proxy: EventLoopProxy<Ev>,
    /// Vista bajo el ratón, y zonas de seguimiento quitadas a las que están debajo.
    encima: Cell<usize>,
    apartadas: RefCell<Vec<(Weak<WKWebView>, Retained<NSTrackingArea>)>>,
    borde: RefCell<Option<Borde>>,
}

thread_local! {
    static RATON: RefCell<Option<Retained<Raton>>> = const { RefCell::new(None) };
}

define_class!(
    // La barra está debajo de las páginas y WebKit le contaría el ratón aunque no la toque.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "MajinRaton"]
    #[ivars = Datos]
    struct Raton;

    unsafe impl NSObjectProtocol for Raton {}

    impl Raton {
        #[unsafe(method(mouseMoved:))]
        fn se_mueve(&self, e: &NSEvent) {
            self.mirar(e);
        }

        #[unsafe(method(mouseEntered:))]
        fn entra(&self, e: &NSEvent) {
            self.mirar(e);
        }

        #[unsafe(method(mouseExited:))]
        fn sale(&self, _: &NSEvent) {}
    }
);

/// La página o la barra a la que pertenece una vista.
fn vista_de(v: Option<Retained<NSView>>) -> Option<Retained<WKWebView>> {
    let mut v = v;
    while let Some(a) = v {
        match a.downcast::<WKWebView>() {
            Ok(w) => return Some(w),
            Err(a) => v = unsafe { a.superview() },
        }
    }
    None
}

fn clave(v: &WKWebView) -> usize {
    v as *const WKWebView as usize
}

impl Raton {
    fn mirar(&self, e: &NSEvent) {
        let d = self.ivars();
        let (Some(barra), p) = (d.barra.load(), e.locationInWindow()) else { return };
        let Some(dentro) = barra.window().and_then(|w| w.contentView()) else { return };
        self.mirar_borde(dentro.frame().size.height - p.y);
        let Some(toca) = vista_de(dentro.hitTest(p)) else { return };
        if d.encima.replace(clave(&toca)) == clave(&toca) {
            return;
        }
        for (v, z) in d.apartadas.take() {
            if let Some(v) = v.load() {
                v.addTrackingArea(&z);
            }
        }
        let apartar = |v: &WKWebView| {
            for z in v.trackingAreas().iter() {
                v.removeTrackingArea(&z);
                d.apartadas.borrow_mut().push((Weak::from(v), z));
            }
        };
        if clave(&toca) != clave(&barra) {
            apartar(&barra);
            unsafe { barra.evaluateJavaScript_completionHandler(ns_string!("document.documentElement.dispatchEvent(new MouseEvent('mouseleave'))"), None) };
        } else {
            // La página que está detrás del hueco de un menú.
            super::VISTAS.with_borrow(|l| l.iter().filter_map(Weak::load).filter(|v| clave(v) != clave(&barra) && !v.isHidden()).for_each(|v| apartar(&v)));
        }
    }

    fn mirar_borde(&self, y: f64) {
        let mut g = self.ivars().borde.borrow_mut();
        let Some(b) = g.as_mut() else { return };
        if !b.sigue.load(Ordering::Relaxed) {
            *g = None;
            return;
        }
        let ahora = std::time::Instant::now() < b.hasta || y <= if b.visto { 80.0 } else { 3.0 };
        if ahora != b.visto {
            b.visto = ahora;
            let _ = self.ivars().proxy.send_event(Ev::Borde(ahora));
        }
    }
}

pub fn vigilar_borde(sigue: Arc<AtomicBool>, proxy: &EventLoopProxy<Ev>) {
    const RATO: std::time::Duration = std::time::Duration::from_secs(3);
    RATON.with_borrow(|r| {
        if let Some(r) = r {
            *r.ivars().borde.borrow_mut() = Some(Borde { sigue: sigue.clone(), visto: true, hasta: std::time::Instant::now() + RATO });
        }
    });
    let _ = proxy.send_event(Ev::Borde(true));
    let proxy = proxy.clone();
    std::thread::spawn(move || {
        std::thread::sleep(RATO);
        if sigue.load(Ordering::Relaxed) {
            let _ = proxy.send_event(Ev::Borde(false));
        }
    });
}

/// Con la barra ya creada: desde aquí se reparten las teclas y el ratón de toda la ventana.
pub fn empezar(barra: &WKWebView, proxy: &EventLoopProxy<Ev>, mtm: MainThreadMarker) {
    let (Some(ventana), p) = (barra.window(), proxy.clone()) else { return };
    let r = Raton::alloc(mtm).set_ivars(Datos {
        barra: Weak::from(barra),
        proxy: proxy.clone(),
        encima: Cell::new(0),
        apartadas: Default::default(),
        borde: Default::default(),
    });
    let r: Retained<Raton> = unsafe { msg_send![super(r), init] };
    if let Some(dentro) = ventana.contentView() {
        let que = NSTrackingAreaOptions::MouseMoved | NSTrackingAreaOptions::MouseEnteredAndExited | NSTrackingAreaOptions::ActiveInActiveApp | NSTrackingAreaOptions::InVisibleRect;
        let z = unsafe { NSTrackingArea::initWithRect_options_owner_userInfo(NSTrackingArea::alloc(), dentro.bounds(), que, Some(&r), None) };
        dentro.addTrackingArea(&z);
    }
    // Si no, la vista con el foco recibiría el ratón esté donde esté.
    ventana.setAcceptsMouseMovedEvents(false);
    RATON.with_borrow_mut(|g| *g = Some(r));

    let barra = Weak::from(barra);
    let teclas = RcBlock::new(move |e: NonNull<NSEvent>| -> *mut NSEvent {
        let usada = barra.load().is_some_and(|b| tecla(unsafe { e.as_ref() }, &b, &p));
        if usada { std::ptr::null_mut() } else { e.as_ptr() }
    });
    let vigia = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::KeyDown, &teclas) };
    // Dura lo que la aplicación.
    std::mem::forget(vigia);
    menu(mtm);
}

/// Devuelve si la tecla ya está atendida.
fn tecla(e: &NSEvent, barra: &WKWebView, proxy: &EventLoopProxy<Ev>) -> bool {
    let mtm = barra.mtm();
    let (Some(ventana), m) = (e.window(mtm), e.modifierFlags()) else { return false };
    let con = |f: NSEventModifierFlags| m.contains(f);
    let (orden, control, opcion, mayus) =
        (con(NSEventModifierFlags::Command), con(NSEventModifierFlags::Control), con(NSEventModifierFlags::Option), con(NSEventModifierFlags::Shift));
    let letra = e.charactersIgnoringModifiers().map(|t| t.to_string().to_lowercase()).unwrap_or_default();
    let codigo = e.keyCode();
    // Las ventanas de las webs solo se cierran.
    if barra.window().is_none_or(|w| !std::ptr::eq(&*w, &*ventana)) {
        let cierra = orden && letra == "w";
        if cierra {
            ventana.performClose(None);
        }
        return cierra;
    }
    let foco = ventana.firstResponder().and_then(|r| r.downcast::<WKWebView>().ok());
    let en_barra = foco.as_ref().is_some_and(|f| std::ptr::eq(&**f, barra));
    let mandar = |a: Atajo| proxy.send_event(Ev::Atajo(a)).is_ok();
    if codigo == 53 && !orden && !en_barra {
        // La web también la recibe.
        mandar(Atajo::Escape);
        return false;
    }
    if codigo == 48 && control && !orden && !opcion {
        return mandar(Atajo::Rotar(mayus));
    }
    if !orden {
        return false;
    }
    if control {
        return letra == "f" && mandar(Atajo::Completa);
    }
    let propio = match (letra.as_str(), mayus) {
        _ if opcion => None,
        ("t", false) => Some(Atajo::Nueva),
        ("w", false) => Some(Atajo::Cerrar),
        ("l", false) => Some(Atajo::Direccion),
        ("b", false) => Some(Atajo::Barra),
        (",", _) => Some(Atajo::Ajustes),
        ("t", true) => Some(Atajo::Reabrir),
        ("q", false) => Some(Atajo::Salir),
        ("l", true) => Some(Atajo::Claves),
        ("n", _) => Some(Atajo::Ventana),
        ("j", false) => Some(Atajo::Pagina("descargas")),
        _ => None,
    };
    if let Some(a) = propio {
        return mandar(a);
    }
    // En las vistas hijas wry no deja que estas teclas lleguen a la página: se le dan aquí.
    // Si la página no las quiere, WebKit las devuelve y vuelven a pasar.
    if let Some(f) = &foco {
        let usada: bool = unsafe { msg_send![super(&**f, WKWebView::class()), performKeyEquivalent: e] };
        if usada {
            return true;
        }
    }
    let pedir = |t: &str| proxy.send_event(Ev::Ui(t.into())).is_ok();
    match (letra.as_str(), opcion) {
        ("i", true) => mandar(Atajo::Pagina("inspeccionar")),
        (_, true) => false,
        ("r", _) => pedir(r#"{"op":"recargar"}"#),
        ("[", _) => pedir(r#"{"op":"atras"}"#),
        ("]", _) => pedir(r#"{"op":"adelante"}"#),
        ("+" | "=", _) => pedir(r#"{"op":"zoom","paso":1}"#),
        ("-", _) => pedir(r#"{"op":"zoom","paso":-1}"#),
        ("0", _) => pedir(r#"{"op":"zoom","paso":0}"#),
        ("f", _) => mandar(Atajo::Pagina("buscar")),
        ("p", _) => mandar(Atajo::Pagina("imprimir")),
        ("s", _) => mandar(Atajo::Pagina("guardar")),
        _ => false,
    }
}

/// Copiar, pegar y demás solo funcionan en macOS si están en el menú.
fn menu(mtm: MainThreadMarker) {
    let app = NSApplication::sharedApplication(mtm);
    let principal = NSMenu::new(mtm);
    let grupo = |titulo: &str, filas: &[(&str, objc2::runtime::Sel, &str)]| {
        let m = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(titulo));
        for (nombre, accion, tecla) in filas {
            if nombre.is_empty() {
                m.addItem(&NSMenuItem::separatorItem(mtm));
            } else {
                unsafe { m.addItemWithTitle_action_keyEquivalent(&NSString::from_str(nombre), Some(*accion), &NSString::from_str(tecla)) };
            }
        }
        let i = NSMenuItem::new(mtm);
        i.setSubmenu(Some(&m));
        principal.addItem(&i);
        m
    };
    let nada = sel!(self);
    grupo("Majin", &[
        ("Acerca de Majin", sel!(orderFrontStandardAboutPanel:), ""), ("", nada, ""),
        ("Ocultar Majin", sel!(hide:), "h"), ("Mostrar todo", sel!(unhideAllApplications:), ""), ("", nada, ""),
        ("Salir de Majin", sel!(terminate:), "q"),
    ]);
    // Una tecla en mayúscula lleva también Mayús.
    grupo("Edición", &[
        ("Deshacer", sel!(undo:), "z"), ("Rehacer", sel!(redo:), "Z"), ("", nada, ""),
        ("Cortar", sel!(cut:), "x"), ("Copiar", sel!(copy:), "c"), ("Pegar", sel!(paste:), "v"),
        ("Pegar sin formato", sel!(pasteAsPlainText:), "V"), ("Seleccionar todo", sel!(selectAll:), "a"),
    ]);
    let ventana = grupo("Ventana", &[("Minimizar", sel!(performMiniaturize:), "m"), ("Zoom", sel!(performZoom:), "")]);
    app.setWindowsMenu(Some(&ventana));
    app.setMainMenu(Some(&principal));
}

/// Abre la barra de búsqueda de la página.
pub fn buscar(v: &WKWebView) {
    let i = NSMenuItem::new(v.mtm());
    i.setTag(NSTextFinderAction::ShowFindInterface.0);
    let o: &AnyObject = v;
    let puede: bool = unsafe { msg_send![o, respondsToSelector: sel!(performTextFinderAction:)] };
    if puede {
        let _: () = unsafe { msg_send![o, performTextFinderAction: &*i] };
    }
}
