//! Lo que WebView2 enseñaría por su cuenta y enseña Majin: permisos, avisos de las webs y el clic derecho en un enlace.
use crate::Ev;
use std::{
    cell::RefCell,
    collections::HashMap,
    sync::atomic::{AtomicU32, Ordering},
};
use tao::event_loop::EventLoopProxy;
use webview2_com::{
    ContextMenuRequestedEventHandler, CustomItemSelectedEventHandler, GetNonDefaultPermissionSettingsCompletedHandler,
    Microsoft::Web::WebView2::Win32::*, NotificationReceivedEventHandler, PermissionRequestedEventHandler, SetPermissionStateCompletedHandler, take_pwstr,
};
use windows::{
    Win32::{Foundation::HWND, UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, GetForegroundWindow}},
    core::{BOOL, HSTRING, Interface, PWSTR, Result},
};
use wry::{WebView, WebViewExtWindows};

/// En el orden de los números de WebView2.
const NOMBRES: [&str; 13] = ["", "microfono", "camara", "ubicacion", "avisos", "sensores", "portapapeles", "descargas", "archivos", "autoplay", "fuentes", "midi", "ventanas"];
/// Los que pregunta Majin; de los demás se encarga el motor.
const PREGUNTA: [&str; 5] = ["microfono", "camara", "ubicacion", "avisos", "portapapeles"];

static SIGUIENTE: AtomicU32 = AtomicU32::new(1);

thread_local! {
    static PEDIDOS: RefCell<HashMap<u32, (ICoreWebView2PermissionRequestedEventArgs, ICoreWebView2Deferral)>> = RefCell::default();
    static AVISOS: RefCell<HashMap<u32, ICoreWebView2Notification>> = RefCell::default();
}

fn nuevo() -> u32 {
    SIGUIENTE.fetch_add(1, Ordering::Relaxed)
}

fn texto(leer: impl FnOnce(*mut PWSTR) -> Result<()>) -> String {
    let mut t = PWSTR::null();
    if leer(&mut t).is_ok() && !t.is_null() { take_pwstr(t) } else { String::new() }
}

pub fn atender(v: &WebView, id: u32, proxy: &EventLoopProxy<Ev>) {
    let w = v.webview();
    let p = proxy.clone();
    let permiso = PermissionRequestedEventHandler::create(Box::new(move |_, args| unsafe {
        let Some(args) = args else { return Ok(()) };
        let mut tipo = COREWEBVIEW2_PERMISSION_KIND::default();
        args.PermissionKind(&mut tipo)?;
        let Some(que) = NOMBRES.get(tipo.0 as usize).filter(|n| PREGUNTA.contains(n)) else { return Ok(()) };
        let origen = texto(|t| args.Uri(t));
        let (n, espera) = (nuevo(), args.GetDeferral()?);
        PEDIDOS.with_borrow_mut(|l| l.insert(n, (args, espera)));
        let _ = p.send_event(Ev::Permiso(n, id, origen, que));
        Ok(())
    }));
    let mut h = HWND::default();
    let raiz = unsafe {
        let _ = v.controller().ParentWindow(&mut h);
        GetAncestor(h, GA_ROOT).0 as isize
    };
    let p = proxy.clone();
    let aviso = NotificationReceivedEventHandler::create(Box::new(move |_, args| unsafe {
        let Some(args) = args else { return Ok(()) };
        let (origen, a) = (texto(|t| args.SenderOrigin(t)), args.Notification()?);
        // Con Majin delante lo enseña él; si no, Windows, que respeta «No molestar» y lo guarda.
        let n = if GetForegroundWindow().0 as isize == raiz {
            args.SetHandled(true)?;
            let n = nuevo();
            let _ = a.ReportShown();
            AVISOS.with_borrow_mut(|l| l.insert(n, a.clone()));
            n
        } else {
            0
        };
        let _ = p.send_event(Ev::Aviso(n, id, origen, [texto(|t| a.Title(t)), texto(|t| a.Body(t))]));
        Ok(())
    }));
    let p = proxy.clone();
    let menu = ContextMenuRequestedEventHandler::create(Box::new(move |w, args| unsafe {
        let Some((w, args)) = w.zip(args) else { return Ok(()) };
        let (destino, l, mut hay, mut cuantos) = (args.ContextMenuTarget()?, args.MenuItems()?, BOOL::default(), 0);
        destino.HasLinkUri(&mut hay)?;
        let url = if hay.as_bool() { texto(|t| destino.LinkUri(t)) } else { String::new() };
        if !url.starts_with("http") {
            return Ok(());
        }
        l.Count(&mut cuantos)?;
        // Detrás de «Abrir en una ventana nueva», que en Majin es una pestaña.
        let sitio = (0..cuantos).find(|i| l.GetValueAtIndex(*i).is_ok_and(|x| texto(|t| x.Name(t)) == "openLinkInNewWindow")).map_or(0, |i| i + 1);
        let nombre = HSTRING::from("Abrir en segundo plano");
        let x = w.cast::<ICoreWebView2_2>()?.Environment()?.cast::<ICoreWebView2Environment9>()?.CreateContextMenuItem(&nombre, None, COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND)?;
        let p = p.clone();
        let pulsado = CustomItemSelectedEventHandler::create(Box::new(move |_, _| {
            let _ = p.send_event(Ev::AbrirFondo(url.clone()));
            Ok(())
        }));
        x.add_CustomItemSelected(&pulsado, &mut 0)?;
        l.InsertValueAtIndex(sitio, &x)
    }));
    unsafe {
        let _ = w.add_PermissionRequested(&permiso, &mut 0);
        if let Ok(w) = w.cast::<ICoreWebView2_24>() {
            let _ = w.add_NotificationReceived(&aviso, &mut 0);
        }
        if let Ok(w) = w.cast::<ICoreWebView2_11>() {
            let _ = w.add_ContextMenuRequested(&menu, &mut 0);
        }
    }
}

/// Contesta a una web. Lo que no se `recuerda` vale solo hasta que se recargue.
pub fn responder(n: u32, si: bool, recuerda: bool) {
    let Some((args, espera)) = PEDIDOS.with_borrow_mut(|l| l.remove(&n)) else { return };
    unsafe {
        let guarda = args.cast::<ICoreWebView2PermissionRequestedEventArgs3>().and_then(|a| a.SetSavesInProfile(recuerda));
        // Sin poder decir que no se guarde, no se concede para siempre.
        let si = si && (recuerda || guarda.is_ok());
        let _ = args.SetState(if si { COREWEBVIEW2_PERMISSION_STATE_ALLOW } else { COREWEBVIEW2_PERMISSION_STATE_DENY });
        let _ = espera.Complete();
    }
}

/// Un aviso enseñado por Majin se ha pulsado o se ha ido.
pub fn acabar(n: u32, pulsado: bool) {
    if let Some(a) = AVISOS.with_borrow_mut(|l| l.remove(&n)) {
        let _ = unsafe { if pulsado { a.ReportClicked() } else { a.ReportClosed() } };
    }
}

fn perfil(v: &WebView) -> Result<ICoreWebView2Profile4> {
    unsafe { v.webview().cast::<ICoreWebView2_13>()?.Profile()?.cast() }
}

/// Lo que se ha decidido para cada web; llega con `Ev::Permisos`.
pub fn guardados(v: &WebView, proxy: &EventLoopProxy<Ev>) {
    let proxy = proxy.clone();
    let fin = GetNonDefaultPermissionSettingsCompletedHandler::create(Box::new(move |r, l| unsafe {
        let mut lista = vec![];
        if let Some(l) = l.filter(|_| r.is_ok()) {
            let mut cuantos = 0;
            l.Count(&mut cuantos)?;
            for i in 0..cuantos {
                let x = l.GetValueAtIndex(i)?;
                let (mut tipo, mut estado) = (COREWEBVIEW2_PERMISSION_KIND::default(), COREWEBVIEW2_PERMISSION_STATE::default());
                x.PermissionKind(&mut tipo)?;
                x.PermissionState(&mut estado)?;
                let que = NOMBRES.get(tipo.0 as usize).copied().unwrap_or("");
                if !que.is_empty() {
                    lista.push((texto(|t| x.PermissionOrigin(t)), que, estado == COREWEBVIEW2_PERMISSION_STATE_ALLOW));
                }
            }
        }
        let _ = proxy.send_event(Ev::Permisos(lista));
        Ok(())
    }));
    let _ = unsafe { perfil(v).and_then(|p| p.GetNonDefaultPermissionSettings(&fin)) };
}

/// Cambia una decisión; sin valor, la web tendrá que volver a preguntar.
pub fn cambiar(v: &WebView, origen: &str, que: &str, si: Option<bool>, proxy: &EventLoopProxy<Ev>) {
    let Some(tipo) = NOMBRES.iter().position(|n| !n.is_empty() && *n == que) else { return };
    let estado = match si {
        Some(true) => COREWEBVIEW2_PERMISSION_STATE_ALLOW,
        Some(false) => COREWEBVIEW2_PERMISSION_STATE_DENY,
        None => COREWEBVIEW2_PERMISSION_STATE_DEFAULT,
    };
    let proxy = proxy.clone();
    let fin = SetPermissionStateCompletedHandler::create(Box::new(move |_| {
        let _ = proxy.send_event(Ev::PermisosCambian);
        Ok(())
    }));
    let _ = unsafe { perfil(v).and_then(|p| p.SetPermissionState(COREWEBVIEW2_PERMISSION_KIND(tipo as i32), &HSTRING::from(origen), estado, &fin)) };
}
