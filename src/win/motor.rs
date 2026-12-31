//! Acceso directo a WebView2 para lo que wry no expone.
use crate::{Atajo, Ev, cookies::Cookie};
use std::path::PathBuf;
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
use tao::{
    event_loop::EventLoopProxy,
    platform::windows::{IconExtWindows, WindowBuilderExtWindows, WindowExtWindows},
    window::{Icon, Window, WindowBuilder},
};
use webview2_com::{
    AcceleratorKeyPressedEventHandler, HistoryChangedEventHandler, NavigationStartingEventHandler, NavigationCompletedEventHandler, FindStartCompletedHandler, ShowSaveAsUICompletedHandler, CallDevToolsProtocolMethodCompletedHandler, DevToolsProtocolEventReceivedEventHandler, ContainsFullScreenElementChangedEventHandler, DownloadStartingEventHandler,
    IsDocumentPlayingAudioChangedEventHandler, ZoomFactorChangedEventHandler, BrowserExtensionEnableCompletedHandler, BrowserExtensionRemoveCompletedHandler, FocusChangedEventHandler,
    GetFaviconCompletedHandler, ProfileGetBrowserExtensionsCompletedHandler, WindowCloseRequestedEventHandler,
    Microsoft::Web::WebView2::Win32::*, ProfileAddBrowserExtensionCompletedHandler, take_pwstr,
};
use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE, HWND},
        Graphics::{
            Dwm::{
                DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
                DWMWINDOWATTRIBUTE, DwmFlush, DwmSetWindowAttribute,
            },
            Gdi::{CombineRgn, CreateRoundRectRgn, DeleteObject, RGN_DIFF, SetWindowRgn},
        },
        Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash},
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
        System::{
            DataExchange::{CloseClipboard, EmptyClipboard, GetClipboardSequenceNumber, OpenClipboard, RegisterClipboardFormatW, SetClipboardData},
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
            RemoteDesktop::{WTS_CURRENT_SESSION, WTS_SESSIONSTATE_LOCK, WTSFreeMemory, WTSINFOEXW, WTSQuerySessionInformationW, WTSSessionInfoEx},
            SystemInformation::GetTickCount,
            ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX2},
            Threading::{GetCurrentProcessId, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
        },
        UI::Input::KeyboardAndMouse::{GetKeyState, GetLastInputInfo, LASTINPUTINFO, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT},
        UI::Shell::{
            FOLDERID_Pictures, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, KF_FLAG_DEFAULT,
            SHGetKnownFolderPath, SIGDN_FILESYSPATH,
        },
        UI::WindowsAndMessaging::{
            GA_ROOT, GetAncestor, GetCursorPos, WindowFromPoint, HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SWP_NOSIZE, SetWindowPos,
        },
    },
    core::{BOOL, HSTRING, Interface, PWSTR, Result},
};
use wry::{MemoryUsageLevel, WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows, dpi::PhysicalSize};

/// Iguales para todas las vistas: WebView2 no admite argumentos distintos en la misma carpeta.
/// Sustituyen a los de wry, que desactivan SmartScreen. Las pestañas de un mismo sitio comparten proceso.
/// El sonido, en el propio motor: Windows solo deja capturar el de los hijos directos, y en un proceso aparte Majin sale mudo al compartirlo.
const ARGS: &str = "--process-per-site --disable-features=msWebOOUI,msPdfOOUI,AudioServiceOutOfProcess";

pub fn argumentos(comun: &serde_json::Value, _: &std::path::Path) -> String {
    let gpu = if comun["gpu"] == false { " --disable-gpu" } else { "" };
    // Con VPN, nada sale por fuera del proxy: ni los nombres ni WebRTC.
    let vpn = match comun["vpn"].as_u64() {
        Some(p) => format!(
            " --proxy-server=socks5://127.0.0.1:{p} --force-webrtc-ip-handling-policy=disable_non_proxied_udp"
        ),
        None => String::new(),
    };
    format!("{ARGS} --mse-video-buffer-size-limit-mb={}{gpu}{vpn}", comun["reserva_mb"])
}

pub fn para_ventana(b: WindowBuilder) -> WindowBuilder {
    b.with_window_icon(Icon::from_resource(1, None).ok()).with_decorations(false).with_undecorated_shadow(true)
}

pub fn para_barra<'a>(b: WebViewBuilder<'a>, args: &str) -> WebViewBuilder<'a> {
    b.with_additional_browser_args(args).with_browser_extensions_enabled(true).with_default_context_menus(false)
}

pub fn para_pagina<'a>(b: WebViewBuilder<'a>, args: &str, _: u32, _: &EventLoopProxy<Ev>) -> WebViewBuilder<'a> {
    b.with_additional_browser_args(args).with_browser_extensions_enabled(true)
}

/// En Windows cada pestaña se crea InPrivate (`with_incognito`): no hace falta nada más.
pub fn ventana_privada() {}

/// Una página oculta puede soltar memoria.
pub fn descansar(v: &WebView, si: bool) {
    let _ = v.set_memory_usage_level(if si { MemoryUsageLevel::Low } else { MemoryUsageLevel::Normal });
}

/// WebView2 no para las páginas tapadas.
pub fn mantener(_: &WebView, _: bool) {}

/// Lo propio de Windows en la barra: nada.
pub const BARRA_CSS: &str = "";
pub const BARRA_JS: &str = "";

pub fn colocar(v: &WebView, zona: wry::Rect) {
    let _ = v.set_bounds(zona);
}

/// Instala una extensión desde su carpeta; avisa al terminar con `Ev::Bloqueo`.
pub fn instalar(v: &WebView, dir: &std::path::Path, _: &[String], proxy: &EventLoopProxy<Ev>) -> bool {
    let proxy = proxy.clone();
    let fin = ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |r, _| {
        let _ = proxy.send_event(Ev::Bloqueo(r.is_ok()));
        Ok(())
    }));
    let ruta = HSTRING::from(dir.as_os_str());
    unsafe {
        let perfil = v.webview().cast::<ICoreWebView2_13>().and_then(|w| w.Profile());
        perfil.and_then(|p| p.cast::<ICoreWebView2Profile7>()).and_then(|p| p.AddBrowserExtension(&ruta, &fin)).is_ok()
    }
}

fn perfil(v: &WebView) -> Result<ICoreWebView2Profile7> {
    unsafe { v.webview().cast::<ICoreWebView2_13>()?.Profile()?.cast() }
}

/// Instala una extensión del usuario; avisa al terminar con `Ev::Instalada`.
pub fn anadir_extension(v: &WebView, dir: PathBuf, tienda: bool, proxy: &EventLoopProxy<Ev>) -> bool {
    let (proxy, ruta) = (proxy.clone(), HSTRING::from(dir.as_os_str()));
    let fin = ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |r, e| {
        let mut id = PWSTR::null();
        let bien = r.is_ok() && e.is_some_and(|e| unsafe { e.Id(&mut id) }.is_ok());
        let _ = proxy.send_event(Ev::Instalada(bien.then(|| take_pwstr(id)), dir, tienda));
        Ok(())
    }));
    perfil(v).and_then(|p| unsafe { p.AddBrowserExtension(&ruta, &fin) }).is_ok()
}

/// Activa o desactiva una extensión, por identificador o nombre; sin valor, la quita.
pub fn cambiar_extension(v: &WebView, cual: &str, activa: Option<bool>) {
    let cual = cual.to_string();
    let fin = ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |_, lista| unsafe {
        let Some(lista) = lista else { return Ok(()) };
        let mut n = 0;
        lista.Count(&mut n)?;
        for i in 0..n {
            let e = lista.GetValueAtIndex(i)?;
            let (mut id, mut nombre, mut si) = (PWSTR::null(), PWSTR::null(), BOOL::default());
            e.Id(&mut id)?;
            e.Name(&mut nombre)?;
            e.IsEnabled(&mut si)?;
            let (id, nombre) = (take_pwstr(id), take_pwstr(nombre));
            // Por nombre solo se busca el bloqueador propio.
            if id != cual && !(nombre == cual && cual == crate::bloqueo::NOMBRE) {
                continue;
            }
            match activa {
                Some(a) if a != si.as_bool() => e.Enable(a, &BrowserExtensionEnableCompletedHandler::create(Box::new(|_| Ok(()))))?,
                None => e.Remove(&BrowserExtensionRemoveCompletedHandler::create(Box::new(|_| Ok(()))))?,
                _ => {}
            }
        }
        Ok(())
    }));
    let _ = perfil(v).and_then(|p| unsafe { p.GetBrowserExtensions(&fin) });
}

/// Avisa al pulsar en esta vista, para cerrar la ventana de extensión abierta.
pub fn al_recibir_foco(v: &WebView, proxy: &EventLoopProxy<Ev>) {
    let proxy = proxy.clone();
    let h = FocusChangedEventHandler::create(Box::new(move |_, _| {
        let _ = proxy.send_event(Ev::Ventanita("foco".into()));
        Ok(())
    }));
    let _ = unsafe { v.controller().add_GotFocus(&h, &mut 0) };
}

/// Avisa con `Ev::Pulsada` si el teclado llega a la página por un clic, y no porque ella lo pida.
pub fn al_pulsar(v: &WebView, id: u32, proxy: &EventLoopProxy<Ev>) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON};
    let proxy = proxy.clone();
    let h = FocusChangedEventHandler::create(Box::new(move |_, _| {
        if [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].iter().any(|b| unsafe { GetAsyncKeyState(b.0 as i32) } != 0) {
            let _ = proxy.send_event(Ev::Pulsada(id));
        }
        Ok(())
    }));
    let _ = unsafe { v.controller().add_GotFocus(&h, &mut 0) };
}

pub fn sha256(d: &[u8]) -> Option<[u8; 32]> {
    let mut h = [0; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, d, &mut h) }.is_ok().then_some(h)
}

pub fn elegir_carpeta(ventana: &Window) -> Option<PathBuf> {
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetOptions(d.GetOptions().ok()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        d.Show(Some(HWND(ventana.hwnd() as _))).ok()?;
        Some(take_pwstr(d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?).into())
    }
}

pub fn imagenes() -> Option<PathBuf> {
    unsafe { SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None) }.ok().map(|p| take_pwstr(p).into())
}

/// Foto en base64 de una página oculta. Solo se dibuja si se enseña, así que se enseña fuera de la ventana.
pub fn retratar(v: &WebView, fin: impl FnOnce(String) + 'static) {
    mover(v, -20_000, 0);
    let _ = v.set_visible(true);
    pedir(&v.webview(), "Page.captureScreenshot", serde_json::json!({"format": "jpeg", "quality": 60}), move |r| fin(r["data"].as_str().unwrap_or("").into()));
}

/// Guarda en la carpeta una imagen de la parte visible de la página.
pub fn capturar(v: &WebView, dir: PathBuf) {
    pedir(&v.webview(), "Page.captureScreenshot", serde_json::json!({"format": "png"}), move |r| {
        let datos = desde_base64(r["data"].as_str().unwrap_or(""));
        let marca = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        if !datos.is_empty() && std::fs::create_dir_all(&dir).is_ok() {
            let _ = std::fs::write(dir.join(format!("Captura {marca}.png")), datos);
        }
    });
}

pub fn desde_base64(t: &str) -> Vec<u8> {
    let valor = |b: u8| match b {
        b'A'..=b'Z' => Some(b - b'A'),
        b'a'..=b'z' => Some(b - b'a' + 26),
        b'0'..=b'9' => Some(b - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    };
    let (mut s, mut n, mut bits) = (Vec::with_capacity(t.len() / 4 * 3), 0u32, 0);
    for v in t.bytes().filter_map(valor) {
        n = n << 6 | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            s.push((n >> bits) as u8);
        }
    }
    s
}

/// Recorre todas las cookies, borra las que cumplan la condición y devuelve el resto en `Ev::Cookies`.
/// Usa el protocolo interno porque el gestor de WebView2 no borra las cookies particionadas.
pub fn cookies(v: &WebView, proxy: &EventLoopProxy<Ev>, borrar: impl Fn(&Cookie) -> bool + 'static) {
    let (proxy, vista) = (proxy.clone(), v.webview());
    pedir(&v.webview(), "Network.getAllCookies", serde_json::json!({}), move |r| {
        let mut quedan = vec![];
        for c in r["cookies"].as_array().into_iter().flatten() {
            let texto = |k: &str| c[k].as_str().unwrap_or("").to_string();
            let datos = Cookie { nombre: texto("name"), dominio: texto("domain"), ruta: texto("path") };
            if !borrar(&datos) {
                quedan.push(datos);
                continue;
            }
            let mut cual = serde_json::json!({"name": datos.nombre, "domain": datos.dominio, "path": datos.ruta});
            if c["partitionKey"].is_object() {
                cual["partitionKey"] = c["partitionKey"].clone();
            }
            pedir(&vista, "Network.deleteCookies", cual, |_| ());
        }
        let _ = proxy.send_event(Ev::Cookies(quedan));
    });
}

/// Borra lo demás que guarda una web: almacenamiento local, bases de datos y caché propia.
pub fn borrar_datos(v: &WebView, url: &str) {
    let origen: Vec<&str> = url.splitn(4, '/').take(3).collect();
    protocolo(v, "Storage.clearDataForOrigin", serde_json::json!({"origin": origen.join("/"), "storageTypes": "all"}));
}

/// Tema oscuro, esquinas redondas y cristal; el desenfoque lo compone Windows.
pub fn vestir(ventana: &Window, cristal: bool) {
    let poner = |atributo: DWMWINDOWATTRIBUTE, valor: i32| unsafe {
        let _ = DwmSetWindowAttribute(HWND(ventana.hwnd() as _), atributo, &valor as *const i32 as *const _, 4);
    };
    poner(DWMWA_USE_IMMERSIVE_DARK_MODE, 1);
    poner(DWMWA_WINDOW_CORNER_PREFERENCE, 2);
    if cristal {
        poner(DWMWA_SYSTEMBACKDROP_TYPE, 3);
    }
}

/// Tono del cristal y del borde de la ventana.
pub fn oscuro(ventana: &Window, si: bool) {
    let valor = si as i32;
    let _ = unsafe { DwmSetWindowAttribute(HWND(ventana.hwnd() as _), DWMWA_USE_IMMERSIVE_DARK_MODE, &valor as *const i32 as *const _, 4) };
}

/// Espera al siguiente refresco del monitor.
pub fn esperar_fotograma() {
    if unsafe { DwmFlush() }.is_err() {
        std::thread::sleep(std::time::Duration::from_millis(8));
    }
}

/// Redondea la página, le quita los trozos izquierdo y derecho y el hueco (x, y, ancho, alto, radio), y la pone sobre la barra.
/// Si está desplazada (`d`), lo visible no se mueve: la página pasa por detrás de su marco.
pub fn recortar(v: &WebView, t: PhysicalSize<i32>, radio: i32, (izq, der): (i32, i32), hueco: Option<[i32; 5]>, d: (i32, i32)) {
    let mut h = HWND::default();
    unsafe {
        if v.controller().ParentWindow(&mut h).is_ok() {
            // Windows se queda con la región y la libera.
            let region = (radio + izq + der > 0 || hueco.is_some() || d != (0, 0))
                .then(|| CreateRoundRectRgn(izq - d.0, -d.1, t.width - der + 1 - d.0, t.height + 1 - d.1, radio * 2, radio * 2));
            if let (Some(r), Some([x, y, ancho, alto, curva])) = (region, hueco) {
                let (x, y) = (x - d.0, y - d.1);
                let menu = CreateRoundRectRgn(x, y, x + ancho + 1, y + alto + 1, curva * 2, curva * 2);
                CombineRgn(Some(r), Some(r), Some(menu), RGN_DIFF);
                let _ = DeleteObject(menu.into());
            }
            SetWindowRgn(h, region, true);
            let _ = SetWindowPos(h, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
}

/// Deja la página en su sitio pero sin nada a la vista, para que se pinte sin enseñarse.
pub fn tapar(v: &WebView) {
    let mut h = HWND::default();
    unsafe {
        if v.controller().ParentWindow(&mut h).is_ok() {
            SetWindowRgn(h, Some(CreateRoundRectRgn(0, 0, 0, 0, 0, 0)), true);
        }
    }
}

/// Mueve la página sin cambiar su tamaño, así que la web no se entera.
pub fn mover(v: &WebView, x: i32, y: i32) {
    let mut h = HWND::default();
    unsafe {
        if v.controller().ParentWindow(&mut h).is_ok() {
            let _ = SetWindowPos(h, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
}

/// Con el lateral asomado, la página de al lado es otra ventana y la barra no siempre se entera de que el ratón se ha ido:
/// se mira desde aquí y se avisa con `Ev::FueraLateral` al salir de su franja (`ancho`, en píxeles).
pub fn vigilar_lateral(ventana: &Window, derecha: bool, ancho: i32, proxy: &EventLoopProxy<Ev>, sigue: Arc<AtomicBool>) {
    let proxy = proxy.clone();
    let ventana = ventana.hwnd();
    std::thread::spawn(move || {
        let mut antes = false;
        while sigue.load(Ordering::Relaxed) {
            let h = HWND(ventana as _);
            let mut p = windows::Win32::Foundation::POINT::default();
            let mut r = windows::Win32::Foundation::RECT::default();
            let fuera = unsafe {
                GetCursorPos(&mut p).is_ok()
                    && windows::Win32::Graphics::Gdi::ScreenToClient(h, &mut p).as_bool()
                    && windows::Win32::UI::WindowsAndMessaging::GetClientRect(h, &mut r).is_ok()
            } && if derecha { p.x < r.right - ancho } else { p.x > ancho };
            if fuera && !antes {
                let _ = proxy.send_event(Ev::FueraLateral);
            }
            antes = fuera;
            std::thread::sleep(std::time::Duration::from_millis(90));
        }
    });
}

/// A pantalla completa la página lo tapa todo: se mira si el ratón toca el borde de arriba y se avisa con `Ev::Borde`.
pub fn vigilar_borde(ventana: &Window, proxy: &EventLoopProxy<Ev>, sigue: Arc<AtomicBool>) {
    let proxy = proxy.clone();
    let ventana = ventana.hwnd();
    std::thread::spawn(move || {
        let espera = |ms| std::thread::sleep(std::time::Duration::from_millis(ms));
        // Al entrar se enseña unos segundos.
        espera(400);
        let (inicio, mut visto) = (std::time::Instant::now(), false);
        while sigue.load(Ordering::Relaxed) {
            let mut p = windows::Win32::Foundation::POINT::default();
            let h = HWND(ventana as _);
            let dentro = unsafe {
                GetCursorPos(&mut p).is_ok() && GetAncestor(WindowFromPoint(p), GA_ROOT) == h && windows::Win32::Graphics::Gdi::ScreenToClient(h, &mut p).as_bool()
            };
            let alto = if visto { 80 * unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(h) } as i32 / 96 } else { 3 };
            let ahora = inicio.elapsed().as_secs() < 3 || (dentro && p.y <= alto);
            if ahora != visto {
                visto = ahora;
                let _ = proxy.send_event(Ev::Borde(visto));
            }
            espera(80);
        }
    });
}

/// Acciones del menú que resuelve el propio motor.
pub fn accion(v: &WebView, que: &str) -> Result<()> {
    let w = v.webview();
    unsafe {
        match que {
            "imprimir" => w.cast::<ICoreWebView2_16>()?.ShowPrintUI(COREWEBVIEW2_PRINT_DIALOG_KIND_BROWSER),
            "guardar" => {
                let fin = ShowSaveAsUICompletedHandler::create(Box::new(|_, _| Ok(())));
                w.cast::<ICoreWebView2_25>()?.ShowSaveAsUI(&fin)
            }
            "buscar" => {
                let opciones = v.environment().cast::<ICoreWebView2Environment15>()?.CreateFindOptions()?;
                let fin = FindStartCompletedHandler::create(Box::new(|_| Ok(())));
                w.cast::<ICoreWebView2_28>()?.Find()?.Start(&opciones, &fin)
            }
            "inspeccionar" => w.OpenDevToolsWindow(),
            "tareas" => w.cast::<ICoreWebView2_6>()?.OpenTaskManagerWindow(),
            _ => Ok(()),
        }
    }
}

pub fn zoom(v: &WebView) -> f64 {
    let mut z = 1.0;
    let _ = unsafe { v.controller().ZoomFactor(&mut z) };
    z
}

/// En las páginas, buscar e imprimir se dejan al motor: muchas webs tienen los suyos.
pub fn atajos(v: &WebView, proxy: &EventLoopProxy<Ev>, barra: bool) {
    let proxy = proxy.clone();
    let w = v.webview();
    let h = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| unsafe {
        let Some(args) = args else { return Ok(()) };
        let (mut tipo, mut tecla) = (COREWEBVIEW2_KEY_EVENT_KIND::default(), 0u32);
        args.KeyEventKind(&mut tipo)?;
        args.VirtualKey(&mut tecla)?;
        let pulsada = |k: u16| GetKeyState(k as i32) < 0;
        if tipo == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN && tecla == 0x7A {
            args.SetHandled(true)?;
            let _ = proxy.send_event(Ev::Atajo(Atajo::Completa));
            return Ok(());
        }
        if tipo == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN && tecla == 0x78 {
            args.SetHandled(true)?;
            let _ = proxy.send_event(Ev::Atajo(Atajo::Pagina("leer")));
            return Ok(());
        }
        // La web también la recibe.
        if tipo == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN && tecla == 0x1B && !barra {
            let _ = proxy.send_event(Ev::Atajo(Atajo::Escape));
            return Ok(());
        }
        // El atajo del cuentagotas lo elige el usuario y puede llevar Alt.
        if tipo == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN || tipo == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN {
            let mods = crate::cuentagotas::Mods { ctrl: pulsada(VK_CONTROL.0), alt: pulsada(VK_MENU.0), shift: pulsada(VK_SHIFT.0), meta: pulsada(VK_LWIN.0) || pulsada(VK_RWIN.0) };
            if crate::cuentagotas::es_windows(mods, tecla) {
                args.SetHandled(true)?;
                let _ = proxy.send_event(Ev::Atajo(Atajo::Cuentagotas));
                return Ok(());
            }
        }
        // Alt y las flechas las lleva el motor mientras tenga recorrido.
        if tipo == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN && !barra && !pulsada(VK_CONTROL.0) && (tecla == 0x25 || tecla == 0x27) {
            let (adelante, mut puede) = (tecla == 0x27, BOOL(0));
            let _ = if adelante { w.CanGoForward(&mut puede) } else { w.CanGoBack(&mut puede) };
            if !puede.as_bool() {
                args.SetHandled(true)?;
                let _ = proxy.send_event(Ev::Atajo(Atajo::Paso(adelante)));
            }
            return Ok(());
        }
        // Alt Gr llega como Ctrl+Alt.
        if tipo != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN || !pulsada(VK_CONTROL.0) || pulsada(VK_MENU.0) {
            return Ok(());
        }
        let mayus = pulsada(VK_SHIFT.0);
        let a = match (tecla, mayus) {
            (0x54, false) => Atajo::Nueva,
            (0x57, false) => Atajo::Cerrar,
            (0x4C, false) => Atajo::Direccion,
            (0x42, false) => Atajo::Barra,
            (0xBC, false) => Atajo::Ajustes,
            (0x54, true) => Atajo::Reabrir,
            (0x51, true) => Atajo::Salir,
            (0x4C, true) => Atajo::Claves,
            (0x4E, true) => Atajo::Ventana,
            (0x50, true) => Atajo::Privada,
            (0x48, false) => Atajo::Historial,
            (0x44, false) => Atajo::Marcar,
            (0x4F, true) => Atajo::Marcadores,
            (0x4A, false) => Atajo::Pagina("descargas"),
            (0x50, false) if barra => Atajo::Pagina("imprimir"),
            (0x46, true) => Atajo::EnPestanas,
            (0x46, false) if barra => Atajo::Pagina("buscar"),
            (0x09, _) => Atajo::Rotar(mayus),
            _ => return Ok(()),
        };
        args.SetHandled(true)?;
        let _ = proxy.send_event(Ev::Atajo(a));
        Ok(())
    }));
    let _ = unsafe { v.controller().add_AcceleratorKeyPressed(&h, &mut 0) };
}

/// Descargas en curso y pantalla completa.
pub fn vigilar(v: &WebView, id: u32, proxy: &EventLoopProxy<Ev>) {
    let (p1, p2) = (proxy.clone(), proxy.clone());
    let descarga = DownloadStartingEventHandler::create(Box::new(move |_, args| {
        args.map_or(Ok(()), |a| crate::bajada::empezar(&a, id, &p1))
    }));
    let completa = ContainsFullScreenElementChangedEventHandler::create(Box::new(move |w, _| unsafe {
        let mut si = BOOL::default();
        if let Some(w) = w {
            w.ContainsFullScreenElement(&mut si)?;
        }
        let _ = p2.send_event(Ev::Completa(id, si.as_bool()));
        Ok(())
    }));
    let p4 = proxy.clone();
    let empieza = NavigationStartingEventHandler::create(Box::new(move |_, args| unsafe {
        let Some(args) = args else { return Ok(()) };
        let (mut viaje, mut url, mut pulsado) = (0, PWSTR::null(), BOOL::default());
        args.NavigationId(&mut viaje)?;
        args.Uri(&mut url)?;
        args.IsUserInitiated(&mut pulsado)?;
        let url = take_pwstr(url);
        // La propia página se va a un anuncio sin que nadie lo pulse.
        if !pulsado.as_bool() && crate::bloqueo::frenar_salto(id, &url) {
            return args.SetCancel(true);
        }
        let _ = p4.send_event(Ev::Cargando(id, viaje, url));
        Ok(())
    }));
    let p6 = proxy.clone();
    let acaba = NavigationCompletedEventHandler::create(Box::new(move |_, args| unsafe {
        let mut viaje = 0;
        if let Some(args) = args {
            args.NavigationId(&mut viaje)?;
        }
        let _ = p6.send_event(Ev::Cargada(id, viaje));
        Ok(())
    }));
    let p5 = proxy.clone();
    let historia = HistoryChangedEventHandler::create(Box::new(move |w, _| {
        if let Some(w) = w {
            ruta_de(&w, id, &p5);
        }
        Ok(())
    }));
    let p3 = proxy.clone();
    let sonido = IsDocumentPlayingAudioChangedEventHandler::create(Box::new(move |_, _| {
        let _ = p3.send_event(Ev::Sonido(id));
        Ok(())
    }));
    let p4 = proxy.clone();
    let zoom = ZoomFactorChangedEventHandler::create(Box::new(move |_, _| {
        let _ = p4.send_event(Ev::Zoom(id));
        Ok(())
    }));
    unsafe {
        let _ = v.controller().add_ZoomFactorChanged(&zoom, &mut 0);
        let w = v.webview();
        if let Ok(w8) = w.cast::<ICoreWebView2_8>() {
            let _ = w8.add_IsDocumentPlayingAudioChanged(&sonido, &mut 0);
        }
        if let Ok(w4) = w.cast::<ICoreWebView2_4>() {
            let _ = w4.add_DownloadStarting(&descarga, &mut 0);
        }
        let _ = w.add_HistoryChanged(&historia, &mut 0);
        let _ = w.add_NavigationStarting(&empieza, &mut 0);
        let _ = w.add_NavigationCompleted(&acaba, &mut 0);
        let _ = w.add_ContainsFullScreenElementChanged(&completa, &mut 0);
    }
}

/// Pide a la web su versión oscura y, si no la tiene, la oscurece el propio motor.
pub fn oscurecer(v: &WebView, si: bool) {
    let tema = if si { "dark" } else { "" };
    protocolo(v, "Emulation.setEmulatedMedia", serde_json::json!({"features": [{"name": "prefers-color-scheme", "value": tema}]}));
    let forzar = if si { serde_json::json!({"enabled": true}) } else { serde_json::json!({}) };
    protocolo(v, "Emulation.setAutoDarkModeOverride", forzar);
}

/// Pulsa reproducir como lo haría el usuario, sin permitir el sonido automático a las demás webs.
pub fn reproducir(v: &WebView) {
    let guion = "document.getElementById('movie_player')?.playVideo?.()";
    protocolo(v, "Runtime.evaluate", serde_json::json!({"expression": guion, "userGesture": true}));
}

/// La web de una ventana de inicio de sesión pide cerrarla, o la cierra la página que la abrió.
pub fn al_cerrar(v: &WebView, id: u32, proxy: &EventLoopProxy<Ev>) {
    let proxy = proxy.clone();
    let h = WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
        let _ = proxy.send_event(Ev::CerrarEmergente(id));
        Ok(())
    }));
    let _ = unsafe { v.webview().add_WindowCloseRequested(&h, &mut 0) };
}

/// Ya la sube `recortar`.
pub fn subir(_: &WebView) {}

/// Como si lo hubiera pulsado el usuario: el cuentagotas de Chromium lo exige.
pub fn con_gesto(v: &WebView, guion: &str) {
    protocolo(v, "Runtime.evaluate", serde_json::json!({"expression": guion, "userGesture": true}));
}

pub use crate::gotero::muestrear;

fn protocolo(v: &WebView, metodo: &str, params: serde_json::Value) {
    pedir(&v.webview(), metodo, params, |_| ());
}

fn pedir(w: &ICoreWebView2, metodo: &str, params: serde_json::Value, fin: impl FnOnce(serde_json::Value) + 'static) {
    let fin = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |r, json| {
        if r.is_ok() {
            fin(serde_json::from_str(&json).unwrap_or_default());
        }
        Ok(())
    }));
    let (metodo, params) = (HSTRING::from(metodo), HSTRING::from(params.to_string()));
    let _ = unsafe { w.CallDevToolsProtocolMethod(&metodo, &params, &fin) };
}

/// El mando de Chromium de una página, para pedirle algo desde una respuesta.
pub fn mando(v: &WebView) -> ICoreWebView2 {
    v.webview()
}

/// Una orden en una sesión concreta (vacía, la de siempre). La respuesta y el fallo llegan como los da Chromium.
pub fn pedir_por(w: &ICoreWebView2, sesion: &str, metodo: &str, params: &str, fin: impl FnOnce(std::result::Result<String, String>) + 'static) {
    let fallo = |t: &str| if t.starts_with('{') { t.to_string() } else { r#"{"code":-32000,"message":"Failed"}"#.into() };
    let Ok(w) = w.cast::<ICoreWebView2_11>() else { return fin(Err(fallo(""))) };
    let listo = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |r, json| {
        fin(if r.is_ok() { Ok(json) } else { Err(fallo(&json)) });
        Ok(())
    }));
    let _ = unsafe { w.CallDevToolsProtocolMethodForSession(&HSTRING::from(sesion), &HSTRING::from(metodo), &HSTRING::from(params), &listo) };
}

pub fn pedir_en(v: &WebView, sesion: &str, metodo: &str, params: &str, fin: impl FnOnce(std::result::Result<String, String>) + 'static) {
    pedir_por(&v.webview(), sesion, metodo, params, fin);
}

pub type Oyentes = Vec<(ICoreWebView2DevToolsProtocolEventReceiver, i64)>;

/// Lo que cuenta Chromium de una página: nombre, datos y sesión. Hay que pedir cada cosa por su nombre.
pub fn oir(v: &WebView, f: impl Fn(&str, &str, &str) + 'static) -> Oyentes {
    let (w, f) = (v.webview(), std::rc::Rc::new(f));
    include_str!("eventos.txt").lines().filter_map(|n| unsafe {
        let r = w.GetDevToolsProtocolEventReceiver(&HSTRING::from(n)).ok()?;
        let (f, mut marca) = (f.clone(), 0);
        r.add_DevToolsProtocolEventReceived(&DevToolsProtocolEventReceivedEventHandler::create(Box::new(move |_, a| {
            let Some(a) = a else { return Ok(()) };
            let (mut datos, mut sesion) = (PWSTR::null(), PWSTR::null());
            a.ParameterObjectAsJson(&mut datos)?;
            let datos = take_pwstr(datos);
            a.cast::<ICoreWebView2DevToolsProtocolEventReceivedEventArgs2>()?.SessionId(&mut sesion)?;
            f(n, &datos, &take_pwstr(sesion));
            Ok(())
        })), &mut marca).ok()?;
        Some((r, marca))
    }).collect()
}

pub fn no_oir(l: &Oyentes) {
    for (r, marca) in l {
        let _ = unsafe { r.remove_DevToolsProtocolEventReceived(*marca) };
    }
}

/// Una orden de Chromium. Si falla, `fin` se tira sin llamarlo.
pub fn pedir_a(v: &WebView, metodo: &str, params: serde_json::Value, fin: impl FnOnce(serde_json::Value) + 'static) {
    pedir(&v.webview(), metodo, params, fin);
}

/// Ejecuta algo en la página sin que ella lo vea ni pueda cambiarlo.
pub fn guion_aparte(v: &WebView, guion: String, fin: impl FnOnce(serde_json::Value) + 'static) {
    let w = v.webview();
    let (w2, w3) = (w.clone(), w.clone());
    pedir(&w, "Page.getFrameTree", serde_json::json!({}), move |r| {
        pedir(&w2, "Page.createIsolatedWorld", serde_json::json!({"frameId": r["frameTree"]["frame"]["id"], "worldName": "majin-ia"}), move |r| {
            pedir(&w3, "Runtime.evaluate", serde_json::json!({"expression": guion, "contextId": r["executionContextId"], "returnByValue": true, "awaitPromise": true, "silent": true}), fin);
        });
    });
}

/// Escribe una cuenta en los campos de la página, sin que la web pueda meterse por medio.
pub fn rellenar(v: &WebView, origen: String, datos: serde_json::Value) {
    let w = v.webview();
    let w2 = w.clone();
    pedir(&w, "Page.getFrameTree", serde_json::json!({}), move |r| {
        let marco = &r["frameTree"]["frame"];
        // La página ha podido cambiar desde que se eligió la cuenta.
        if marco["securityOrigin"] != origen.as_str() {
            return;
        }
        let w3 = w2.clone();
        // El mundo aislado desaparece con la página: si navega, esto ya no llega a ninguna otra.
        pedir(&w2, "Page.createIsolatedWorld", serde_json::json!({"frameId": marco["id"], "worldName": "majin-claves"}), move |r| {
            let guion = format!("{}({datos}, {})", include_str!("../../ui/rellenar.js").trim_end(), serde_json::json!(origen));
            if r["executionContextId"].is_number() {
                pedir(&w3, "Runtime.evaluate", serde_json::json!({"expression": guion, "contextId": r["executionContextId"], "silent": true}), |_| ());
            }
        });
    });
}

/// Cuánto hace que nadie toca el teclado ni el ratón.
pub fn quieto() -> std::time::Duration {
    let mut u = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    let ms = unsafe { if GetLastInputInfo(&mut u).as_bool() { GetTickCount().wrapping_sub(u.dwTime) } else { 0 } };
    std::time::Duration::from_millis(ms as u64)
}

pub fn sesion_bloqueada() -> bool {
    let (mut p, mut n) = (PWSTR::null(), 0);
    unsafe {
        if WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut p, &mut n).is_err() {
            return false;
        }
        let info = &*(p.0 as *const WTSINFOEXW);
        let si = n as usize >= size_of::<WTSINFOEXW>() && info.Level == 1 && info.Data.WTSInfoExLevel1.SessionFlags == WTS_SESSIONSTATE_LOCK as i32;
        WTSFreeMemory(p.0 as _);
        si
    }
}

/// Copia sin que quede en el historial del portapapeles ni se sincronice. Devuelve el turno que le toca.
pub fn copiar_secreto(ventana: &Window, t: &str) -> Option<u32> {
    let poner = |formato: u32, d: &[u8]| unsafe {
        let g = GlobalAlloc(GMEM_MOVEABLE, d.len())?;
        std::ptr::copy_nonoverlapping(d.as_ptr(), GlobalLock(g) as *mut u8, d.len());
        let _ = GlobalUnlock(g);
        SetClipboardData(formato, Some(HANDLE(g.0)))
    };
    unsafe {
        OpenClipboard(Some(HWND(ventana.hwnd() as _))).ok()?;
        let r = EmptyClipboard().and_then(|_| {
            for n in ["ExcludeClipboardContentFromMonitorProcessing", "CanIncludeInClipboardHistory", "CanUploadToCloudClipboard"] {
                poner(RegisterClipboardFormatW(&HSTRING::from(n)), &[0; 4])?;
            }
            let texto: Vec<u8> = t.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
            poner(13, &texto)
        });
        let _ = CloseClipboard();
        r.is_ok().then(|| GetClipboardSequenceNumber())
    }
}

/// Solo si nadie ha copiado otra cosa después.
pub fn vaciar_portapapeles(ventana: &Window, turno: Option<u32>) {
    unsafe {
        if turno == Some(GetClipboardSequenceNumber()) && OpenClipboard(Some(HWND(ventana.hwnd() as _))).is_ok() {
            let _ = EmptyClipboard();
            let _ = CloseClipboard();
        }
    }
}

/// Páginas por las que ha pasado; llegan en `Ev::Ruta`.
pub fn leer_ruta(v: &WebView, id: u32, proxy: &EventLoopProxy<Ev>) {
    ruta_de(&v.webview(), id, proxy);
}

fn ruta_de(w: &ICoreWebView2, id: u32, proxy: &EventLoopProxy<Ev>) {
    let proxy = proxy.clone();
    pedir(w, "Page.getNavigationHistory", serde_json::json!({}), move |v| {
        let _ = proxy.send_event(Ev::Ruta(id, v));
    });
}

/// Atrás o adelante, si el motor tiene a dónde.
pub fn volver(v: &WebView, adelante: bool) -> bool {
    let (w, mut puede) = (v.webview(), BOOL(0));
    unsafe {
        let _ = if adelante { w.CanGoForward(&mut puede) } else { w.CanGoBack(&mut puede) };
        puede.as_bool() && if adelante { w.GoForward() } else { w.GoBack() }.is_ok()
    }
}

pub fn ir_a_entrada(v: &WebView, entrada: i64) {
    protocolo(v, "Page.navigateToHistoryEntry", serde_json::json!({"entryId": entrada}));
}

pub fn silenciar(v: &WebView, si: bool) {
    let _ = v.webview().cast::<ICoreWebView2_8>().and_then(|w| unsafe { w.SetIsMuted(si) });
}

/// Con gesto de usuario, para que la web pueda reanudar el sonido.
pub fn mandar_medio(v: &WebView, que: serde_json::Value) {
    let guion = format!("document.dispatchEvent(new CustomEvent('majin-medio', {}))", serde_json::json!({"detail": que}));
    protocolo(v, "Runtime.evaluate", serde_json::json!({"expression": guion, "userGesture": true}));
}

pub fn suena(v: &WebView) -> bool {
    let mut si = BOOL::default();
    let r = v.webview().cast::<ICoreWebView2_8>().and_then(|w| unsafe { w.IsDocumentPlayingAudio(&mut si) });
    r.is_ok() && si.as_bool()
}

pub fn icono(v: &WebView) -> String {
    let mut s = PWSTR::null();
    match v.webview().cast::<ICoreWebView2_15>().and_then(|w| unsafe { w.FaviconUri(&mut s) }) {
        Ok(()) => take_pwstr(s),
        Err(_) => String::new(),
    }
}

/// Pide al motor el icono que ya tiene, para que la barra no se conecte a las webs; llega en `Ev::Icono`, vacío si aún no está.
pub fn leer_icono(v: &WebView, id: u32, proxy: &EventLoopProxy<Ev>) {
    let proxy = proxy.clone();
    let fin = GetFaviconCompletedHandler::create(Box::new(move |_, flujo| {
        let (mut png, mut trozo) = (vec![], [0u8; 4096]);
        while let Some(flujo) = flujo.as_ref().filter(|_| png.len() < 1 << 18) {
            let mut n = 0;
            let r = unsafe { flujo.Read(trozo.as_mut_ptr() as *mut _, trozo.len() as u32, Some(&mut n)) };
            if r.is_err() || n == 0 {
                break;
            }
            png.extend_from_slice(&trozo[..n as usize]);
        }
        let _ = proxy.send_event(Ev::Icono(id, base64(&png)));
        Ok(())
    }));
    if let Ok(w) = v.webview().cast::<ICoreWebView2_15>() {
        let _ = unsafe { w.GetFavicon(COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG, &fin) };
    }
}

pub fn base64(datos: &[u8]) -> String {
    const LETRAS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(datos.len().div_ceil(3) * 4);
    for t in datos.chunks(3) {
        let n = (t[0] as u32) << 16 | (*t.get(1).unwrap_or(&0) as u32) << 8 | *t.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= t.len() { LETRAS[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    s
}

pub fn avisar_sin_motor(ventana: &Window) {
    use windows::{Win32::{Foundation::HWND, UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW}}, core::w};
    unsafe { MessageBoxW(Some(HWND(ventana.hwnd() as _)), w!("No se pudo abrir WebView2"), w!("Majin"), MB_ICONERROR) };
}

/// Pide a todos los procesos del motor que suelten cachés y memoria sin usar.
pub fn vaciar(v: &WebView, suave: bool) {
    protocolo(v, "Memory.simulatePressureNotification", serde_json::json!({"level": if suave { "moderate" } else { "critical" }}));
}

/// El proceso de los gráficos: su número, lo que ocupa y cuánto lleva en marcha.
pub fn graficos(v: &WebView) -> Option<(u32, u64, std::time::Duration)> {
    use windows::Win32::{Foundation::FILETIME, System::{SystemInformation::GetSystemTimeAsFileTime, Threading::GetProcessTimes}};
    let n100 = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    unsafe {
        let lista = v.environment().cast::<ICoreWebView2Environment8>().ok()?.GetProcessInfos().ok()?;
        let mut n = 0;
        lista.Count(&mut n).ok()?;
        let pid = (0..n).find_map(|i| {
            let (p, mut pid, mut tipo) = (lista.GetValueAtIndex(i).ok()?, 0, COREWEBVIEW2_PROCESS_KIND::default());
            p.Kind(&mut tipo).ok()?;
            p.ProcessId(&mut pid).ok()?;
            (tipo == COREWEBVIEW2_PROCESS_KIND_GPU).then_some(pid as u32)
        })?;
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut nace, mut x, mut y, mut z) = Default::default();
        let bien = GetProcessTimes(h, &mut nace, &mut x, &mut y, &mut z).is_ok();
        let _ = CloseHandle(h);
        let edad = n100(GetSystemTimeAsFileTime()).saturating_sub(n100(nace)) / 10_000;
        bien.then(|| (pid, privada(pid) >> 20, std::time::Duration::from_millis(edad)))
    }
}

/// Cierra el proceso de los gráficos; el motor abre otro al momento. Con salida normal no lo cuenta como un fallo.
pub fn reiniciar_graficos(pid: u32) {
    use windows::Win32::System::Threading::{PROCESS_TERMINATE, TerminateProcess};
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, pid) {
            let _ = TerminateProcess(h, 0);
            let _ = CloseHandle(h);
        }
    }
}

/// Majin y el motor ceden el procesador a los demás programas, o vuelven a lo normal.
pub fn frenar(v: &WebView, si: bool) {
    use windows::Win32::System::Threading::{
        PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE, PROCESS_SET_INFORMATION, ProcessPowerThrottling, SetProcessInformation,
    };
    let e = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        // Sin nada marcado decide Windows, como siempre.
        ControlMask: if si { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
        StateMask: if si { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
    };
    for pid in procesos_motor(v).unwrap_or_default().into_iter().chain([std::process::id()]) {
        unsafe {
            if let Ok(h) = OpenProcess(PROCESS_SET_INFORMATION, false, pid) {
                let _ = SetProcessInformation(h, ProcessPowerThrottling, &e as *const _ as _, size_of_val(&e) as u32);
                let _ = CloseHandle(h);
            }
        }
    }
}

fn procesos_motor(v: &WebView) -> Result<Vec<u32>> {
    unsafe {
        let l = v.environment().cast::<ICoreWebView2Environment8>()?.GetProcessInfos()?;
        let (mut n, mut r) = (0, vec![]);
        l.Count(&mut n)?;
        for i in 0..n {
            let mut pid = 0;
            l.GetValueAtIndex(i)?.ProcessId(&mut pid)?;
            r.push(pid as u32);
        }
        Ok(r)
    }
}

/// Memoria privada en uso de la aplicación y de todos los procesos del motor.
pub fn ram_mb(v: &WebView) -> u64 {
    let motor: u64 = procesos_motor(v).unwrap_or_default().into_iter().map(privada).sum();
    (motor + privada(unsafe { GetCurrentProcessId() })) >> 20
}

pub fn privada(pid: u32) -> u64 {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return 0 };
        let mut m = PROCESS_MEMORY_COUNTERS_EX2::default();
        let t = size_of_val(&m) as u32;
        let ok = K32GetProcessMemoryInfo(h, &mut m as *mut _ as *mut _, t).as_bool();
        let _ = CloseHandle(h);
        if ok { m.PrivateWorkingSetSize as u64 } else { 0 }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn base64() {
        for (a, b) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg==")] {
            assert_eq!(super::base64(a.as_bytes()), b);
        }
    }
}

/// El sonido de las páginas sale en el mezclador de Windows como Majin, con su icono, y no como WebView2.
pub fn nombrar_audio(v: &WebView) {
    let Some(pids) = procesos_motor(v).ok().filter(|p| !p.is_empty()) else { return };
    std::thread::spawn(move || unsafe {
        use windows::Win32::{Media::Audio::*, System::Com::*};
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let icono = std::env::current_exe().map(|e| windows::core::HSTRING::from(format!("{},0", e.display()))).unwrap_or_default();
        let nombre = windows::core::HSTRING::from("Majin");
        // La sesión de audio aparece un poco después de empezar a sonar.
        for espera in [300, 1500] {
            std::thread::sleep(std::time::Duration::from_millis(espera));
            let Ok(e) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { break };
            let Ok(salidas) = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else { break };
            for i in 0..salidas.GetCount().unwrap_or(0) {
                let Ok(m) = salidas.Item(i).and_then(|d| d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)) else { continue };
                let Ok(sesiones) = m.GetSessionEnumerator() else { continue };
                for j in 0..sesiones.GetCount().unwrap_or(0) {
                    let Ok(s) = sesiones.GetSession(j) else { continue };
                    if s.cast::<IAudioSessionControl2>().and_then(|s| s.GetProcessId()).is_ok_and(|p| pids.contains(&p)) {
                        let _ = s.SetDisplayName(&nombre, std::ptr::null());
                        let _ = s.SetIconPath(&icono, std::ptr::null());
                    }
                }
            }
        }
        CoUninitialize();
    });
}
