//! Descargas de WebView2, sin su panel.
use crate::{Ev, descargas::{Baja, numero}};
use std::{cell::RefCell, collections::HashMap};
use tao::event_loop::EventLoopProxy;
use webview2_com::{Microsoft::Web::WebView2::Win32::*, StateChangedEventHandler, take_pwstr};
use windows::core::{BOOL, PWSTR, Result};
use wry::WebView;

thread_local!(static EN_MARCHA: RefCell<HashMap<u64, ICoreWebView2DownloadOperation>> = RefCell::default());

fn una(n: u64) -> Option<ICoreWebView2DownloadOperation> {
    EN_MARCHA.with_borrow(|l| l.get(&n).cloned())
}

fn estado(op: &ICoreWebView2DownloadOperation) -> Result<&'static str> {
    let (mut e, mut r) = (COREWEBVIEW2_DOWNLOAD_STATE::default(), COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON::default());
    unsafe {
        op.State(&mut e)?;
        op.InterruptReason(&mut r)?;
    }
    Ok(match (e, r) {
        (COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS, _) => "baja",
        (COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED, _) => "lista",
        (_, COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED) => "pausa",
        (_, COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_CANCELED) => "cancelada",
        (
            _,
            COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_MALICIOUS
            | COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_BLOCKED_BY_POLICY
            | COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_SECURITY_CHECK_FAILED,
        ) => "bloqueada",
        _ => "fallo",
    })
}

pub fn empezar(args: &ICoreWebView2DownloadStartingEventArgs, pestana: u32, proxy: &EventLoopProxy<Ev>) -> Result<()> {
    let n = numero();
    let (mut url, mut ruta) = (PWSTR::null(), PWSTR::null());
    unsafe {
        args.SetHandled(true)?;
        let op = args.DownloadOperation()?;
        op.Uri(&mut url)?;
        args.ResultFilePath(&mut ruta)?;
        let _ = proxy.send_event(Ev::Baja(n, Baja::Empieza { pestana, url: take_pwstr(url), ruta: take_pwstr(ruta).into() }));
        let p = proxy.clone();
        let cambia = StateChangedEventHandler::create(Box::new(move |op, _| {
            let Some(op) = op else { return Ok(()) };
            let _ = p.send_event(Ev::Baja(n, Baja::Estado(estado(&op)?)));
            Ok(())
        }));
        op.add_StateChanged(&cambia, &mut 0)?;
        EN_MARCHA.with_borrow_mut(|l| l.insert(n, op));
    }
    Ok(())
}

/// Bytes recibidos y totales, 0 si no se sabe.
pub fn medir(n: u64) -> Option<(u64, u64)> {
    let (op, mut hechos, mut total) = (una(n)?, 0i64, 0i64);
    unsafe {
        op.BytesReceived(&mut hechos).ok()?;
        op.TotalBytesToReceive(&mut total).ok()?;
    }
    Some((hechos.max(0) as u64, total.max(0) as u64))
}

pub fn pausar(n: u64) {
    let _ = una(n).map(|op| unsafe { op.Pause() });
}

/// Falso si hay que empezar de cero.
pub fn seguir(n: u64, _: &WebView) -> bool {
    let Some(op) = una(n) else { return false };
    let mut puede = BOOL::default();
    unsafe { op.CanResume(&mut puede).is_ok() && puede.as_bool() && op.Resume().is_ok() }
}

pub fn cancelar(n: u64) {
    let _ = una(n).map(|op| unsafe { op.Cancel() });
}

pub fn soltar(n: u64) {
    let op = EN_MARCHA.with_borrow_mut(|l| l.remove(&n));
    drop(op);
}
