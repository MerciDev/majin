//! Procesos de WebKit y páginas a las que pertenecen.
use crate::{Ev, motor, procesos::Proceso};
use tao::event_loop::EventLoopProxy;
use wry::WebView;

/// Aquí una página se reconoce por su proceso.
pub fn marco_principal(v: &WebView) -> Option<u32> {
    motor::proceso(v)
}

/// Pide la lista; llega con `Ev::Procesos`.
pub fn pedir(_: &WebView, _: &[crate::Pestana], proxy: &EventLoopProxy<Ev>) {
    let uno = |(pid, tipo): (u32, i32)| {
        let suyas = if tipo == 1 { vec![pid] } else { vec![] };
        Proceso { pid, tipo, paginas: suyas.clone(), propias: suyas, extension: false }
    };
    let _ = proxy.send_event(Ev::Procesos(motor::procesos().into_iter().map(uno).collect()));
}

/// Tiempo de procesador usado, en décimas de microsegundo.
#[allow(deprecated)]
pub fn tiempo(pid: u32) -> Option<u64> {
    let mut base = libc::mach_timebase_info { numer: 0, denom: 0 };
    unsafe { libc::mach_timebase_info(&mut base) };
    let u = motor::uso(pid)?;
    Some(((u.ri_user_time + u.ri_system_time) as u128 * base.numer as u128 / base.denom.max(1) as u128 / 100) as u64)
}
