//! Majin como navegador del Mac: lo que sabe abrir está en Info.plist y los enlaces los trae el propio sistema.
use super::sistema::aplicacion;
use crate::Ev;
use block2::RcBlock;
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSError, NSString, NSURL, ns_string};
use std::path::Path;
use tao::event_loop::EventLoopProxy;

pub fn preparar() {}

/// macOS pregunta antes de cambiarlo.
pub fn elegir(proxy: &EventLoopProxy<Ev>) {
    let Some(app) = aplicacion() else { return };
    let u = NSURL::fileURLWithPath(&NSString::from_str(&app.to_string_lossy()));
    let proxy = proxy.clone();
    let hecho = RcBlock::new(move |_: *mut NSError| _ = proxy.send_event(Ev::Predeterminado));
    NSWorkspace::sharedWorkspace().setDefaultApplicationAtURL_toOpenURLsWithScheme_completionHandler(&u, ns_string!("http"), Some(&hecho));
}

pub fn es() -> bool {
    let suya = NSURL::URLWithString(ns_string!("http://example.com/")).and_then(|u| NSWorkspace::sharedWorkspace().URLForApplicationToOpenURL(&u)).and_then(|u| u.path());
    aplicacion().zip(suya).is_some_and(|(a, s)| Path::new(&s.to_string()) == a)
}

pub fn hay_ventana(_: &Path) -> bool {
    false
}

pub fn avisar(_: &Path) -> bool {
    false
}

pub fn escuchar(_: &Path, _: EventLoopProxy<Ev>) {}

pub fn callar() {}
