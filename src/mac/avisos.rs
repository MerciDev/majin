//! En macOS los permisos y los avisos los enseña el sistema.
use crate::Ev;
use tao::event_loop::EventLoopProxy;
use wry::WebView;

pub fn atender(_: &WebView, _: u32, _: &EventLoopProxy<Ev>) {}

pub fn responder(_: u32, _: bool, _: bool) {}

pub fn acabar(_: u32, _: bool) {}

pub fn guardados(_: &WebView, proxy: &EventLoopProxy<Ev>) {
    let _ = proxy.send_event(Ev::Permisos(vec![]));
}

pub fn cambiar(_: &WebView, _: &str, _: &str, _: Option<bool>, proxy: &EventLoopProxy<Ev>) {
    let _ = proxy.send_event(Ev::PermisosCambian);
}
