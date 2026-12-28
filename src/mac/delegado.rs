//! Lo que WebKit pregunta y cuenta de cada página: viajes, descargas, ventanas, diálogos y mensajes.
use super::{BLOQUEO, ruta_de};
use crate::{Ev, bajada, bloqueo};
use block2::{DynBlock, RcBlock};
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::{Retained, Weak},
    runtime::{AnyObject, Bool, NSObject, ProtocolObject},
    sel,
};
use objc2_app_kit::*;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::*;
use objc2_web_kit::*;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    time::{Duration, Instant},
};
use tao::event_loop::EventLoopProxy;

pub struct Datos {
    /// 0 en las ventanas que abre una web.
    id: u32,
    proxy: EventLoopProxy<Ev>,
    vista: Weak<WKWebView>,
    /// El de wry, que sigue guardando los guiones pendientes; sin sujetarlo, porque él sujeta a la vista.
    otro: Weak<NSObject>,
    viajes: RefCell<HashMap<usize, u64>>,
    ultimo: Cell<u64>,
    icono: RefCell<String>,
    /// Cuántas listas del bloqueador tiene puestas.
    listas: Cell<usize>,
    caida: Cell<Option<Instant>>,
}

thread_local! {
    /// Ventanas abiertas por las webs.
    static EMERGENTES: RefCell<Vec<(Retained<NSWindow>, Retained<Delegado>)>> = const { RefCell::new(vec![]) };
}

fn texto(u: Option<Retained<NSURL>>) -> String {
    u.and_then(|u| u.absoluteString()).map(|t| t.to_string()).unwrap_or_default()
}

/// Dirección de un marco según WebKit, no según la página.
fn origen(o: &WKSecurityOrigin) -> String {
    let (p, h, n) = unsafe { (o.protocol(), o.host(), o.port()) };
    if n > 0 { format!("{p}://{h}:{n}/") } else { format!("{p}://{h}/") }
}

fn adjunto(r: &NSURLResponse) -> bool {
    let h = r.downcast_ref::<NSHTTPURLResponse>().and_then(|r| r.valueForHTTPHeaderField(ns_string!("Content-Disposition")));
    h.is_some_and(|h| h.to_string().split(';').next().is_some_and(|t| t.trim().eq_ignore_ascii_case("attachment")))
}

fn zona(y: f64, ancho: f64, alto: f64) -> CGRect {
    CGRect::new(CGPoint::new(0.0, y), CGSize::new(ancho, alto))
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "MajinDelegado"]
    #[ivars = Datos]
    pub struct Delegado;

    unsafe impl NSObjectProtocol for Delegado {}

    unsafe impl WKScriptMessageHandler for Delegado {
        #[unsafe(method(userContentController:didReceiveScriptMessage:))]
        fn mensaje(&self, _: &WKUserContentController, m: &WKScriptMessage) {
            let d = self.ivars();
            let (marco, de) = unsafe { (m.frameInfo(), m.webView()) };
            // Ni los marcos ni las ventanas que abre la página hablan por ella.
            let suya = de.zip(d.vista.load()).is_some_and(|(a, b)| std::ptr::eq(&*a, &*b));
            if !suya || !unsafe { marco.isMainFrame() } {
                return;
            }
            let Ok(t) = unsafe { m.body() }.downcast::<NSString>() else { return };
            let t = t.to_string();
            if let Some(u) = t.strip_prefix("icono:").filter(|u| u.len() < 1 << 19) {
                *d.icono.borrow_mut() = u.into();
            } else if let Some(si) = t.strip_prefix("completa:") {
                self.avisar(Ev::Completa(d.id, si == "1"));
            } else if let Some(e) = crate::aviso_web(d.id, &origen(&*unsafe { marco.securityOrigin() }), &t) {
                self.avisar(e);
            }
        }
    }

    unsafe impl WKNavigationDelegate for Delegado {
        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        fn va(&self, v: &WKWebView, a: &WKNavigationAction, decidir: &DynBlock<dyn Fn(WKNavigationActionPolicy)>) {
            decidir.call((self.politica(v, a),));
        }

        #[unsafe(method(webView:decidePolicyForNavigationResponse:decisionHandler:))]
        fn responde(&self, _: &WKWebView, r: &WKNavigationResponse, decidir: &DynBlock<dyn Fn(WKNavigationResponsePolicy)>) {
            let baja = unsafe { !r.canShowMIMEType() || adjunto(&r.response()) };
            decidir.call((if baja { WKNavigationResponsePolicy::Download } else { WKNavigationResponsePolicy::Allow },));
        }

        #[unsafe(method(webView:didStartProvisionalNavigation:))]
        fn empieza(&self, v: &WKWebView, n: Option<&WKNavigation>) {
            let d = self.ivars();
            let viaje = d.ultimo.get() + 1;
            d.ultimo.set(viaje);
            if let Some(n) = n {
                d.viajes.borrow_mut().insert(n as *const _ as usize, viaje);
            }
            self.avisar(Ev::Cargando(d.id, viaje, texto(unsafe { v.URL() })));
        }

        #[unsafe(method(webView:didCommitNavigation:))]
        fn llega(&self, v: &WKWebView, n: Option<&WKNavigation>) {
            self.ivars().icono.borrow_mut().clear();
            if let Some(o) = self.ivars().otro.load() {
                let _: () = unsafe { msg_send![&*o, webView: v, didCommitNavigation: n] };
            }
            self.titular(v);
            self.cerrar_huecos(v);
            self.recorrido(v);
        }

        #[unsafe(method(webView:didFinishNavigation:))]
        fn acaba(&self, v: &WKWebView, n: Option<&WKNavigation>) {
            if let Some(o) = self.ivars().otro.load() {
                let _: () = unsafe { msg_send![&*o, webView: v, didFinishNavigation: n] };
            }
            self.cargada(n);
            self.recorrido(v);
        }

        #[unsafe(method(webView:didFailNavigation:withError:))]
        fn falla(&self, _: &WKWebView, n: Option<&WKNavigation>, _: &NSError) {
            self.cargada(n);
        }

        #[unsafe(method(webView:didFailProvisionalNavigation:withError:))]
        fn no_llega(&self, v: &WKWebView, n: Option<&WKNavigation>, e: &NSError) {
            self.cargada(n);
            // Las canceladas, las que acaban en descarga (102) y las que abre un complemento (204) no son fallos.
            let de_webkit = &*e.domain() == ns_string!("WebKitErrorDomain");
            if e.code() != NSURLErrorCancelled && !(de_webkit && matches!(e.code(), 102 | 204)) {
                let u = e.userInfo().objectForKey(ns_string!("NSErrorFailingURLKey")).and_then(|u| u.downcast::<NSURL>().ok());
                self.ensenar_fallo(v, u, e.code());
            }
        }

        #[unsafe(method(webViewWebContentProcessDidTerminate:))]
        fn se_cae(&self, v: &WKWebView) {
            let d = self.ivars();
            let seguida = d.caida.replace(Some(Instant::now())).is_some_and(|c| c.elapsed() < Duration::from_secs(20));
            if seguida {
                self.ensenar_fallo(v, unsafe { v.URL() }, 0);
            } else {
                let _ = unsafe { v.reload() };
            }
        }

        #[unsafe(method(webView:navigationAction:didBecomeDownload:))]
        fn baja_enlace(&self, _: &WKWebView, _: &WKNavigationAction, b: &WKDownload) {
            bajada::empezar(b, self);
        }

        #[unsafe(method(webView:navigationResponse:didBecomeDownload:))]
        fn baja_respuesta(&self, _: &WKWebView, _: &WKNavigationResponse, b: &WKDownload) {
            bajada::empezar(b, self);
        }

        #[unsafe(method(webView:didReceiveAuthenticationChallenge:completionHandler:))]
        fn identifica(&self, v: &WKWebView, r: &NSURLAuthenticationChallenge, fin: &DynBlock<dyn Fn(NSURLSessionAuthChallengeDisposition, *mut NSURLCredential)>) {
            let espacio = r.protectionSpace();
            let metodo = espacio.authenticationMethod();
            let pide = unsafe { [NSURLAuthenticationMethodDefault, NSURLAuthenticationMethodHTTPBasic, NSURLAuthenticationMethodHTTPDigest] }.iter().any(|m| **m == *metodo);
            let Some(ventana) = v.window().filter(|_| pide && r.previousFailureCount() < 3) else {
                let que = if pide { NSURLSessionAuthChallengeDisposition::CancelAuthenticationChallenge } else { NSURLSessionAuthChallengeDisposition::PerformDefaultHandling };
                return fin.call((que, std::ptr::null_mut()));
            };
            let mtm = self.mtm();
            let usuario = NSTextField::initWithFrame(NSTextField::alloc(mtm), zona(32.0, 240.0, 24.0));
            let clave = NSSecureTextField::initWithFrame(NSSecureTextField::alloc(mtm), zona(0.0, 240.0, 24.0));
            usuario.setPlaceholderString(Some(ns_string!("Usuario")));
            clave.setPlaceholderString(Some(ns_string!("Contraseña")));
            let dentro = NSView::initWithFrame(NSView::alloc(mtm), zona(0.0, 240.0, 56.0));
            dentro.addSubview(&usuario);
            dentro.addSubview(&clave);
            let fin = fin.copy();
            dialogo(&ventana, &format!("Entrar en {}", espacio.host()), "", &["Entrar", "Cancelar"], Some(&dentro), move |si| {
                if si {
                    let c = NSURLCredential::credentialWithUser_password_persistence(&usuario.stringValue(), &clave.stringValue(), NSURLCredentialPersistence::ForSession);
                    fin.call((NSURLSessionAuthChallengeDisposition::UseCredential, Retained::as_ptr(&c) as *mut _));
                } else {
                    fin.call((NSURLSessionAuthChallengeDisposition::CancelAuthenticationChallenge, std::ptr::null_mut()));
                }
            });
        }
    }

    /// Avisos que WebKit da aunque no los documente.
    impl Delegado {
        #[unsafe(method(_webView:navigation:didSameDocumentNavigation:))]
        fn sin_salir(&self, v: &WKWebView, _: Option<&AnyObject>, _: isize) {
            self.recorrido(v);
        }

        #[unsafe(method(_webView:contextMenuDidCreateDownload:))]
        fn baja_menu(&self, _: &WKWebView, b: &WKDownload) {
            bajada::empezar(b, self);
        }

        // `window.print()` de una web: WebKit no imprime nada si no se atiende aquí.
        // Un PDF que pide imprimirse al abrirlo no: se imprime con el botón de la barra.
        #[unsafe(method(_webView:printFrame:))]
        fn imprime(&self, v: &WKWebView, _: Option<&AnyObject>) {
            if !ensena_pdf(v) {
                imprimir(v);
            }
        }

        #[unsafe(method(_webView:printFrame:pdfFirstPageSize:completionHandler:))]
        fn imprime_pdf(&self, v: &WKWebView, _: Option<&AnyObject>, _: CGSize, fin: &DynBlock<dyn Fn()>) {
            if !ensena_pdf(v) {
                imprimir(v);
            }
            fin.call(());
        }
    }

    unsafe impl WKDownloadDelegate for Delegado {
        #[unsafe(method(download:decideDestinationUsingResponse:suggestedFilename:completionHandler:))]
        fn destino(&self, b: &WKDownload, _: &NSURLResponse, nombre: &NSString, fin: &DynBlock<dyn Fn(*mut NSURL)>) {
            match bajada::destino(b, &nombre.to_string(), self.ivars().id) {
                Some(r) => {
                    let u = NSURL::fileURLWithPath(&NSString::from_str(&r.to_string_lossy()));
                    fin.call((Retained::as_ptr(&u) as *mut _,));
                }
                None => fin.call((std::ptr::null_mut(),)),
            }
        }

        #[unsafe(method(downloadDidFinish:))]
        fn bajada(&self, b: &WKDownload) {
            bajada::acaba(b, true, None);
        }

        #[unsafe(method(download:didFailWithError:resumeData:))]
        fn bajada_mal(&self, b: &WKDownload, _: &NSError, resto: Option<&NSData>) {
            bajada::acaba(b, false, resto);
        }
    }

    unsafe impl WKUIDelegate for Delegado {
        #[unsafe(method_id(webView:createWebViewWithConfiguration:forNavigationAction:windowFeatures:))]
        fn otra_ventana(&self, _: &WKWebView, c: &WKWebViewConfiguration, a: &WKNavigationAction, f: &WKWindowFeatures) -> Option<Retained<WKWebView>> {
            self.emergente(c, a, f)
        }

        #[unsafe(method(webViewDidClose:))]
        fn cerrada(&self, v: &WKWebView) {
            if crate::emergentes::es(self.ivars().id) {
                let _ = self.ivars().proxy.send_event(Ev::CerrarEmergente(self.ivars().id));
            } else if self.ivars().id == 0
                && let Some(w) = v.window()
            {
                w.close();
            }
        }

        #[unsafe(method(webView:runJavaScriptAlertPanelWithMessage:initiatedByFrame:completionHandler:))]
        fn avisa(&self, v: &WKWebView, t: &NSString, m: &WKFrameInfo, fin: &DynBlock<dyn Fn()>) {
            let fin2 = fin.copy();
            if !self.preguntar(v, t, m, &["Aceptar"], None, move |_| fin2.call(())) {
                fin.call(());
            }
        }

        #[unsafe(method(webView:runJavaScriptConfirmPanelWithMessage:initiatedByFrame:completionHandler:))]
        fn confirma(&self, v: &WKWebView, t: &NSString, m: &WKFrameInfo, fin: &DynBlock<dyn Fn(Bool)>) {
            let fin2 = fin.copy();
            if !self.preguntar(v, t, m, &["Aceptar", "Cancelar"], None, move |si| fin2.call((Bool::new(si),))) {
                fin.call((Bool::NO,));
            }
        }

        #[unsafe(method(webView:runJavaScriptTextInputPanelWithPrompt:defaultText:initiatedByFrame:completionHandler:))]
        fn pide_texto(&self, v: &WKWebView, t: &NSString, antes: Option<&NSString>, m: &WKFrameInfo, fin: &DynBlock<dyn Fn(*mut NSString)>) {
            let campo = NSTextField::initWithFrame(NSTextField::alloc(self.mtm()), zona(0.0, 260.0, 24.0));
            campo.setStringValue(antes.unwrap_or(ns_string!("")));
            let (fin2, c) = (fin.copy(), campo.clone());
            let responder = move |si: bool| {
                let t = c.stringValue();
                fin2.call((if si { Retained::as_ptr(&t) as *mut _ } else { std::ptr::null_mut() },));
            };
            if !self.preguntar(v, t, m, &["Aceptar", "Cancelar"], Some(&campo), responder) {
                fin.call((std::ptr::null_mut(),));
            }
        }

        #[unsafe(method(webView:runOpenPanelWithParameters:initiatedByFrame:completionHandler:))]
        fn elige_archivo(&self, v: &WKWebView, p: &WKOpenPanelParameters, _: &WKFrameInfo, fin: &DynBlock<dyn Fn(*mut NSArray<NSURL>)>) {
            let Some(ventana) = v.window() else { return fin.call((std::ptr::null_mut(),)) };
            let panel = NSOpenPanel::openPanel(self.mtm());
            panel.setCanChooseFiles(true);
            unsafe {
                panel.setAllowsMultipleSelection(p.allowsMultipleSelection());
                panel.setCanChooseDirectories(p.allowsDirectories());
            }
            let (fin, elegido) = (fin.copy(), panel.clone());
            let listo = RcBlock::new(move |r: NSModalResponse| {
                let l = elegido.URLs();
                fin.call((if r == NSModalResponseOK { Retained::as_ptr(&l) as *mut _ } else { std::ptr::null_mut() },));
            });
            panel.beginSheetModalForWindow_completionHandler(&ventana, &listo);
        }

        /// Cada web pide permiso: wry lo daría siempre.
        #[unsafe(method(webView:requestMediaCapturePermissionForOrigin:initiatedByFrame:type:decisionHandler:))]
        fn camara(&self, _: &WKWebView, _: &WKSecurityOrigin, _: &WKFrameInfo, _: WKMediaCaptureType, decidir: &DynBlock<dyn Fn(WKPermissionDecision)>) {
            decidir.call((WKPermissionDecision::Prompt,));
        }
    }

    unsafe impl NSWindowDelegate for Delegado {
        #[unsafe(method(windowWillClose:))]
        fn se_cierra(&self, _: &NSNotification) {
            // Después de que la ventana acabe de cerrarse.
            let _: () = unsafe { msg_send![self, performSelector: sel!(soltar), withObject: std::ptr::null::<AnyObject>(), afterDelay: 0.0f64] };
        }
    }

    impl Delegado {
        #[unsafe(method(soltar))]
        fn soltar(&self) {
            let mia = EMERGENTES.with_borrow_mut(|l| l.iter().position(|e| std::ptr::eq(&*e.1, self)).map(|i| l.remove(i)));
            drop(mia);
        }
    }
);

/// Pregunta en una hoja de la ventana; el primer botón es el que acepta.
fn dialogo(ventana: &NSWindow, titulo: &str, detalle: &str, botones: &[&str], dentro: Option<&NSView>, fin: impl Fn(bool) + 'static) {
    let a = NSAlert::new(ventana.mtm());
    a.setMessageText(&NSString::from_str(titulo));
    a.setInformativeText(&NSString::from_str(detalle));
    for b in botones {
        a.addButtonWithTitle(&NSString::from_str(b));
    }
    a.setAccessoryView(dentro);
    a.layout();
    if let Some(d) = dentro {
        let primero = d.subviews().firstObject().filter(|p| p.acceptsFirstResponder());
        a.window().setInitialFirstResponder(Some(primero.as_deref().unwrap_or(d)));
    }
    let listo = RcBlock::new(move |r: NSModalResponse| fin(r == NSAlertFirstButtonReturn));
    a.beginSheetModalForWindow_completionHandler(ventana, Some(&listo));
}

/// La página es un PDF que WebKit enseña con su visor.
fn ensena_pdf(v: &WKWebView) -> bool {
    unsafe {
        let si: bool = msg_send![v, respondsToSelector: objc2::sel!(_isDisplayingPDF)];
        si && msg_send![v, _isDisplayingPDF]
    }
}

/// El diálogo de imprimir del sistema, con la página entera.
fn imprimir(v: &WKWebView) {
    let Some(ventana) = v.window() else { return };
    unsafe {
        let op = v.printOperationWithPrintInfo(&NSPrintInfo::sharedPrintInfo());
        if let Some(vista) = op.view() {
            vista.setFrame(v.bounds());
        }
        op.setCanSpawnSeparateThread(true);
        op.runOperationModalForWindow_delegate_didRunSelector_contextInfo(&ventana, None, None, std::ptr::null_mut());
    }
}

impl Delegado {
    /// Se pone en lugar de los de wry. Lo sujeta el controlador de guiones o, en las ventanas sueltas, su lista.
    pub fn new(v: &WKWebView, id: u32, proxy: &EventLoopProxy<Ev>, mtm: MainThreadMarker) -> Retained<Self> {
        let otro: Option<Retained<NSObject>> = unsafe { msg_send![v, navigationDelegate] };
        let d = Self::alloc(mtm).set_ivars(Datos {
            id,
            proxy: proxy.clone(),
            vista: Weak::from(v),
            otro: otro.as_deref().map_or_else(Weak::default, Weak::from),
            viajes: Default::default(),
            ultimo: Cell::new(0),
            icono: Default::default(),
            listas: Cell::new(0),
            caida: Cell::new(None),
        });
        let d: Retained<Self> = unsafe { msg_send![super(d), init] };
        unsafe {
            v.setNavigationDelegate(Some(ProtocolObject::from_ref(&*d)));
            v.setUIDelegate(Some(ProtocolObject::from_ref(&*d)));
        }
        d
    }

    pub fn de(v: &WKWebView) -> Option<Retained<Self>> {
        let d: Option<Retained<NSObject>> = unsafe { msg_send![v, navigationDelegate] };
        d?.downcast().ok()
    }

    pub fn icono(&self) -> String {
        self.ivars().icono.borrow().clone()
    }

    pub fn avisar(&self, e: Ev) {
        if self.ivars().id != 0 {
            let _ = self.ivars().proxy.send_event(e);
        }
    }

    fn emergente(&self, c: &WKWebViewConfiguration, a: &WKNavigationAction, f: &WKWindowFeatures) -> Option<Retained<WKWebView>> {
        let d = self.ivars();
        if d.id != 0 && crate::bloqueo::frenar_emergente(d.id, &texto(unsafe { a.request() }.URL())) {
            return None;
        }
        // Las ventanas con tamaño suelen ser inicios de sesión y necesitan a su página de origen.
        let Some((ancho, alto)) = (unsafe { f.width().zip(f.height()) }) else {
            let u = texto(unsafe { a.request() }.URL());
            if u.starts_with("http://") || u.starts_with("https://") {
                let _ = d.proxy.send_event(Ev::Abrir(u));
            }
            return None;
        };
        let mtm = self.mtm();
        // Desde una pestaña, encima de ella y con los guiones de Majin; su mensajería es aparte.
        if d.id != 0 {
            use objc2::Message;
            use wry::WebViewBuilderExtMacos;
            let c = c.retain();
            unsafe { c.setUserContentController(&WKUserContentController::new(mtm)) };
            return crate::emergentes::crear(d.id, |b| b.with_webview_configuration(c), |v| super::vista(v));
        }
        let zona = zona(0.0, ancho.doubleValue().clamp(320.0, 1600.0), alto.doubleValue().clamp(240.0, 1200.0));
        let estilo = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Miniaturizable | NSWindowStyleMask::Resizable;
        let (ventana, v) = unsafe {
            let w = NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(mtm), zona, estilo, NSBackingStoreType::Buffered, false);
            w.setReleasedWhenClosed(false);
            (w, WKWebView::initWithFrame_configuration(WKWebView::alloc(mtm), zona, c))
        };
        let nuevo = Delegado::new(&v, 0, &d.proxy, mtm);
        ventana.setDelegate(Some(ProtocolObject::from_ref(&*nuevo)));
        ventana.setContentView(Some(&v));
        ventana.center();
        ventana.makeKeyAndOrderFront(None);
        EMERGENTES.with_borrow_mut(|l| l.push((ventana, nuevo)));
        Some(v)
    }

    fn cargada(&self, n: Option<&WKNavigation>) {
        let d = self.ivars();
        let viaje = n.and_then(|n| d.viajes.borrow_mut().remove(&(n as *const _ as usize))).unwrap_or(d.ultimo.get());
        self.avisar(Ev::Cargada(d.id, viaje));
    }

    fn recorrido(&self, v: &WKWebView) {
        if self.ivars().id != 0 {
            ruta_de(v, self.ivars().id, &self.ivars().proxy);
        }
    }

    /// En una ventana suelta el título dice en qué web está.
    fn titular(&self, v: &WKWebView) {
        if self.ivars().id == 0
            && let (Some(w), Some(h)) = (v.window(), unsafe { v.URL() }.and_then(|u| u.host()))
        {
            w.setTitle(&h);
        }
    }

    fn politica(&self, v: &WKWebView, a: &WKNavigationAction) -> WKNavigationActionPolicy {
        use WKNavigationActionPolicy as P;
        let d = self.ivars();
        let Some(u) = unsafe { a.request() }.URL() else { return P::Cancel };
        let pulsado = unsafe { a.navigationType() } == WKNavigationType::LinkActivated;
        let url = texto(Some(u.clone()));
        let esquema = url.split(':').next().unwrap_or("").to_ascii_lowercase();
        if !["http", "https", "file", "about", "data", "blob", "javascript"].contains(&esquema.as_str()) {
            // Correo, llamadas y otras aplicaciones: solo si se ha pulsado.
            if pulsado {
                NSWorkspace::sharedWorkspace().openURL(&u);
            }
            return P::Cancel;
        }
        if unsafe { a.shouldPerformDownload() } {
            return P::Download;
        }
        let aparte = unsafe { a.modifierFlags().contains(NSEventModifierFlags::Command) || a.buttonNumber() == 4 };
        if pulsado && aparte && d.id != 0 && url.starts_with("http") {
            self.avisar(Ev::Fondo);
            self.avisar(Ev::Abrir(url));
            return P::Cancel;
        }
        let Some(marco) = (unsafe { a.targetFrame() }) else { return P::Allow };
        if unsafe { marco.isMainFrame() } {
            // La propia página se va a un anuncio sin que nadie lo pulse.
            if !pulsado && d.id != 0 && crate::bloqueo::frenar_salto(d.id, &url) {
                return P::Cancel;
            }
            self.poner_listas(v, &url);
        } else if d.listas.get() > 0 && BLOQUEO.with_borrow(|b| bloqueo::sitio(&url).is_some_and(|h| b.dominios.as_ref().is_some_and(|l| l.contiene(&h)))) {
            return P::Cancel;
        }
        P::Allow
    }

    /// En los sitios permitidos se quitan todas las listas.
    fn poner_listas(&self, v: &WKWebView, url: &str) {
        BLOQUEO.with_borrow(|b| {
            let quiere = b.activo && bloqueo::sitio(url).is_none_or(|h| !bloqueo::permitido(&h, &b.permitidos));
            let n = if quiere { b.listas.len() } else { 0 };
            if self.ivars().listas.replace(n) == n {
                return;
            }
            unsafe {
                let c = v.configuration().userContentController();
                c.removeAllContentRuleLists();
                for l in &b.listas[..n] {
                    c.addContentRuleList(l);
                }
            }
        });
    }

    fn cerrar_huecos(&self, v: &WKWebView) {
        if self.ivars().listas.get() == 0 || !texto(unsafe { v.URL() }).starts_with("http") {
            return;
        }
        let g = format!("{{const f=()=>{{{}}};document.readyState==='loading'?addEventListener('DOMContentLoaded',f,{{once:true}}):f()}}", include_str!("../../bloqueo/huecos.js"));
        super::en_mundo(v, "majin-bloqueo", &g);
    }

    fn ensenar_fallo(&self, v: &WKWebView, u: Option<Retained<NSURL>>, codigo: isize) {
        let Some(u) = u else { return };
        let que = match codigo {
            -1009 => "Sin conexión",
            -1206..=-1200 => "La conexión no es segura",
            0 => "La página se ha cerrado",
            _ => "No se pudo abrir la página",
        };
        let host = u.host().map(|h| h.to_string()).unwrap_or_default().replace('&', "&amp;").replace('<', "&lt;");
        let html = include_str!("../../ui/fallo.html").replace("QUE", que).replace("DONDE", &host);
        let _ = unsafe { v.loadSimulatedRequest_responseHTMLString(&NSURLRequest::requestWithURL(&u), &NSString::from_str(&html)) };
    }

    fn preguntar(&self, v: &WKWebView, t: &NSString, m: &WKFrameInfo, botones: &[&str], dentro: Option<&NSView>, fin: impl Fn(bool) + 'static) -> bool {
        // Una página escondida no puede taparlo todo con su aviso.
        let Some(w) = v.window().filter(|_| !v.isHiddenOrHasHiddenAncestor()) else { return false };
        let host = unsafe { m.securityOrigin().host() }.to_string();
        let t: String = t.to_string().chars().take(2000).collect();
        dialogo(&w, &host, &t, botones, dentro, fin);
        true
    }
}
