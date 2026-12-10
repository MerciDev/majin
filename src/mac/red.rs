//! Peticiones con la red de macOS, que comprueba los certificados y respeta el proxy del equipo.
use block2::DynBlock;
use objc2::{AnyThread, DefinedClass, define_class, msg_send, rc::Retained, runtime::ProtocolObject};
use objc2_foundation::*;
use std::{
    sync::{Arc, Condvar, Mutex},
    time::Duration,
};

const TOPE: usize = 64 << 20;

#[derive(Default)]
struct Respuesta {
    codigo: u32,
    cuerpo: Vec<u8>,
    fin: Option<bool>,
}

struct Datos {
    r: Arc<(Mutex<Respuesta>, Condvar)>,
    sigue: bool,
}

define_class!(
    // La sesión lo llama desde su propia cola.
    #[unsafe(super(NSObject))]
    #[name = "MajinRed"]
    #[ivars = Datos]
    struct Red;

    unsafe impl NSObjectProtocol for Red {}

    unsafe impl NSURLSessionDelegate for Red {}

    unsafe impl NSURLSessionTaskDelegate for Red {
        #[unsafe(method(URLSession:task:willPerformHTTPRedirection:newRequest:completionHandler:))]
        fn redirige(&self, _: &NSURLSession, _: &NSURLSessionTask, _: &NSHTTPURLResponse, nueva: &NSURLRequest, sigue: &DynBlock<dyn Fn(*mut NSURLRequest)>) {
            sigue.call((if self.ivars().sigue { nueva as *const _ as *mut _ } else { std::ptr::null_mut() },));
        }

        #[unsafe(method(URLSession:task:didCompleteWithError:))]
        fn acaba(&self, _: &NSURLSession, _: &NSURLSessionTask, error: Option<&NSError>) {
            let (r, aviso) = &*self.ivars().r;
            r.lock().unwrap().fin = Some(error.is_none());
            aviso.notify_all();
        }
    }

    unsafe impl NSURLSessionDataDelegate for Red {
        #[unsafe(method(URLSession:dataTask:didReceiveData:))]
        fn llega(&self, _: &NSURLSession, tarea: &NSURLSessionDataTask, d: &NSData) {
            let mut r = self.ivars().r.0.lock().unwrap();
            if r.cuerpo.len() + d.len() > TOPE {
                return tarea.cancel();
            }
            r.cuerpo.extend_from_slice(&d.to_vec());
            r.codigo = tarea.response().and_then(|r| r.downcast::<NSHTTPURLResponse>().ok()).map_or(0, |r| r.statusCode() as u32);
        }
    }
);

/// Código y cuerpo de la respuesta. No sigue redirecciones: llevarían las credenciales a otro sitio.
pub fn pedir(metodo: &str, url: &str, cuerpo: Option<&[u8]>, cabeceras: &[(&str, &str)]) -> Option<(u32, Vec<u8>)> {
    hacer(metodo, url, cuerpo, cabeceras, false)
}

/// Para los iconos de las webs: sin cookies ni credenciales, puede seguir redirecciones.
pub fn bajar(url: &str) -> Option<Vec<u8>> {
    hacer("GET", url, None, &[], true).filter(|r| r.0 == 200).map(|r| r.1)
}

fn hacer(metodo: &str, url: &str, cuerpo: Option<&[u8]>, cabeceras: &[(&str, &str)], sigue: bool) -> Option<(u32, Vec<u8>)> {
    let r = Arc::new((Mutex::new(Respuesta::default()), Condvar::new()));
    let delegado = Red::alloc().set_ivars(Datos { r: r.clone(), sigue });
    let delegado: Retained<Red> = unsafe { msg_send![super(delegado), init] };
    let c = NSURLSessionConfiguration::ephemeralSessionConfiguration();
    c.setHTTPShouldSetCookies(false);
    c.setHTTPCookieAcceptPolicy(NSHTTPCookieAcceptPolicy::Never);
    c.setURLCredentialStorage(None);
    c.setURLCache(None);
    c.setTimeoutIntervalForRequest(30.0);
    c.setTimeoutIntervalForResource(300.0);
    let p = NSMutableURLRequest::requestWithURL(&*NSURL::URLWithString(&NSString::from_str(url))?);
    p.setHTTPMethod(&NSString::from_str(metodo));
    p.setHTTPBody(cuerpo.map(NSData::with_bytes).as_deref());
    p.setValue_forHTTPHeaderField(Some(ns_string!("Majin")), ns_string!("User-Agent"));
    for (k, v) in cabeceras.iter().filter(|c| !c.1.contains(['\r', '\n'])) {
        p.setValue_forHTTPHeaderField(Some(&NSString::from_str(v)), &NSString::from_str(k));
    }
    let sesion = unsafe { NSURLSession::sessionWithConfiguration_delegate_delegateQueue(&c, Some(ProtocolObject::from_ref(&*delegado)), None) };
    let tarea = sesion.dataTaskWithRequest(&p);
    tarea.resume();
    let (candado, aviso) = &*r;
    let (mut g, _) = aviso.wait_timeout_while(candado.lock().unwrap(), Duration::from_secs(310), |r| r.fin.is_none()).ok()?;
    let bien = g.fin == Some(true);
    // Una respuesta sin cuerpo no pasa por la llegada de datos.
    let codigo = tarea.response().and_then(|r| r.downcast::<NSHTTPURLResponse>().ok()).map_or(g.codigo, |r| r.statusCode() as u32);
    let cuerpo = std::mem::take(&mut g.cuerpo);
    drop(g);
    // La sesión sujeta a su delegado hasta que se cierra.
    sesion.invalidateAndCancel();
    (bien && codigo > 0).then_some((codigo, cuerpo))
}
