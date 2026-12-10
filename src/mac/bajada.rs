//! Descargas de WebKit. No tiene pausa: se corta guardando por dónde iba y luego se sigue con otra.
use crate::{
    Ev,
    descargas::{Baja, numero},
    motor::{self, Delegado},
};
use block2::RcBlock;
use objc2::{rc::Retained, runtime::ProtocolObject};
use objc2_foundation::{NSData, NSProgressReporting};
use objc2_web_kit::WKDownload;
use std::{
    cell::RefCell,
    ffi::CString,
    fs,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    ptr::NonNull,
    time::{SystemTime, UNIX_EPOCH},
};
use wry::WebView;

struct Una {
    n: u64,
    op: Option<Retained<WKDownload>>,
    /// Quien la atiende: puede durar más que su pestaña.
    quien: Retained<Delegado>,
    ruta: Option<PathBuf>,
    /// Por dónde iba al pararse.
    resto: Option<Retained<NSData>>,
    hechos: u64,
    total: u64,
}

thread_local!(static EN_MARCHA: RefCell<Vec<Una>> = const { RefCell::new(vec![]) });

fn con<T>(sirve: impl Fn(&Una) -> bool, hacer: impl FnOnce(&mut Una) -> T) -> Option<T> {
    EN_MARCHA.with_borrow_mut(|l| l.iter_mut().find(|u| sirve(u)).map(hacer))
}

fn es(b: &WKDownload) -> impl Fn(&Una) -> bool {
    move |u| u.op.as_ref().is_some_and(|o| std::ptr::eq(&**o, b))
}

fn avisar(quien: &Delegado, n: u64, b: Baja) {
    quien.avisar(Ev::Baja(n, b));
}

pub fn empezar(b: &WKDownload, quien: &Delegado) {
    unsafe { b.setDelegate(Some(ProtocolObject::from_ref(quien))) };
    EN_MARCHA.with_borrow_mut(|l| l.push(Una { n: numero(), op: Some(b.into()), quien: quien.into(), ruta: None, resto: None, hechos: 0, total: 0 }));
}

/// Si otra descarga ya tiene ese sitio.
pub fn ocupada(ruta: &Path) -> bool {
    EN_MARCHA.with_borrow(|l| l.iter().any(|u| u.ruta.as_deref() == Some(ruta)))
}

pub fn destino(b: &WKDownload, nombre: &str, pestana: u32) -> Option<PathBuf> {
    let ruta = motor::libre(nombre)?;
    let url = unsafe { b.originalRequest() }.and_then(|r| r.URL()).and_then(|u| u.absoluteString()).map(|u| u.to_string()).unwrap_or_default();
    let (n, quien) = con(es(b), |u| {
        // Al seguir puede pedir sitio otra vez.
        if let Some(vieja) = u.ruta.replace(ruta.clone()) {
            let _ = fs::remove_file(vieja);
        }
        (u.n, u.quien.clone())
    })?;
    avisar(&quien, n, Baja::Empieza { pestana, url, ruta: ruta.clone() });
    Some(ruta)
}

pub fn acaba(b: &WKDownload, bien: bool, resto: Option<&NSData>) {
    medir_op(b);
    let Some((n, quien, ruta, op)) = con(es(b), |u| -> (u64, Retained<Delegado>, Option<PathBuf>, Option<Retained<WKDownload>>) {
        u.resto = resto.map(|r| r.into());
        (u.n, u.quien.clone(), u.ruta.clone(), u.op.take())
    }) else {
        return;
    };
    match ruta {
        Some(r) if bien => de_internet(&r),
        // Sin nada que aprovechar, no se deja un archivo a medias.
        Some(r) if resto.is_none() => _ = fs::remove_file(r),
        _ => {}
    }
    avisar(&quien, n, Baja::Estado(if bien { "lista" } else { "fallo" }));
    drop(op);
}

/// La marca con la que macOS revisa lo descargado antes de abrirlo, si WebKit no la ha puesto.
fn de_internet(ruta: &Path) {
    let Ok(r) = CString::new(ruta.as_os_str().as_bytes()) else { return };
    let marca = format!("0081;{:08x};Majin;", SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()));
    unsafe { libc::setxattr(r.as_ptr(), c"com.apple.quarantine".as_ptr(), marca.as_ptr() as _, marca.len(), 0, libc::XATTR_CREATE) };
}

fn medir_op(b: &WKDownload) {
    let p = b.progress();
    let (hechos, total) = (p.completedUnitCount().max(0) as u64, p.totalUnitCount().max(0) as u64);
    con(es(b), |u| (u.hechos, u.total) = (hechos.max(u.hechos), total.max(u.total)));
}

/// Bytes recibidos y totales, 0 si no se sabe.
pub fn medir(n: u64) -> Option<(u64, u64)> {
    if let Some(op) = con(|u| u.n == n, |u| u.op.clone()).flatten() {
        medir_op(&op);
    }
    con(|u| u.n == n, |u| (u.hechos, u.total))
}

pub fn pausar(n: u64) {
    let Some((Some(op), quien)) = con(|u| u.n == n, |u| (u.op.take(), u.quien.clone())) else { return };
    let fin = RcBlock::new(move |resto: *mut NSData| {
        let resto = unsafe { Retained::retain(resto) };
        let perdida = con(|u| u.n == n, |u| {
            u.resto = resto;
            if u.resto.is_some() { None } else { u.ruta.take() }
        });
        // Si ya no está, se canceló mientras tanto.
        let Some(perdida) = perdida else { return };
        if let Some(r) = perdida {
            let _ = fs::remove_file(r);
        }
        avisar(&quien, n, Baja::Estado("pausa"));
    });
    unsafe { op.cancel(Some(&fin)) };
}

/// Falso si hay que empezar de cero.
pub fn seguir(n: u64, v: &WebView) -> bool {
    let Some(resto) = con(|u| u.n == n, |u| u.resto.take()).flatten() else { return false };
    let fin = RcBlock::new(move |b: NonNull<WKDownload>| {
        let b = unsafe { b.as_ref() };
        match con(|u| u.n == n, |u| u.quien.clone()) {
            Some(quien) => {
                unsafe { b.setDelegate(Some(ProtocolObject::from_ref(&*quien))) };
                con(|u| u.n == n, |u| u.op = Some(b.into()));
            }
            // Se canceló mientras tanto.
            None => unsafe { b.cancel(None) },
        }
    });
    unsafe { motor::vista(v).resumeDownloadFromResumeData_completionHandler(&resto, &fin) };
    true
}

pub fn cancelar(n: u64) {
    let Some(u) = EN_MARCHA.with_borrow_mut(|l| l.iter().position(|u| u.n == n).map(|i| l.remove(i))) else { return };
    if let Some(op) = &u.op {
        unsafe { op.cancel(None) };
    }
    if let Some(r) = &u.ruta {
        let _ = fs::remove_file(r);
    }
    avisar(&u.quien, n, Baja::Estado("cancelada"));
}

pub fn soltar(n: u64) {
    let u = EN_MARCHA.with_borrow_mut(|l| l.iter().position(|u| u.n == n).map(|i| l.remove(i)));
    // De una que falló y ya no se va a seguir.
    if let Some(Una { resto: Some(_), ruta: Some(r), .. }) = &u {
        let _ = fs::remove_file(r);
    }
}
