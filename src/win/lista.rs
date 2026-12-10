//! Procesos de WebView2 y páginas a las que pertenecen.
use crate::{Ev, procesos::Proceso};
use tao::event_loop::EventLoopProxy;
use webview2_com::{GetProcessExtendedInfosCompletedHandler, Microsoft::Web::WebView2::Win32::*, take_pwstr};
use windows::{
    Win32::{
        Foundation::{CloseHandle, FILETIME},
        System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    },
    core::{BOOL, Interface, PWSTR, Result},
};
use wry::{WebView, WebViewExtWindows};

pub fn marco_principal(v: &WebView) -> Option<u32> {
    let mut id = 0;
    unsafe { v.webview().cast::<ICoreWebView2_20>().ok()?.FrameId(&mut id).ok()? };
    Some(id)
}

unsafe fn leer(p: &ICoreWebView2ProcessExtendedInfo) -> Result<Proceso> {
    unsafe {
        let info = p.ProcessInfo()?;
        let (mut pid, mut tipo) = (0, COREWEBVIEW2_PROCESS_KIND::default());
        info.ProcessId(&mut pid)?;
        info.Kind(&mut tipo)?;
        let mut r = Proceso { pid: pid as u32, tipo: tipo.0, paginas: vec![], propias: vec![], extension: false };
        // El iterador no sujeta la colección: tiene que seguir viva mientras se recorre.
        let Ok(coleccion) = p.AssociatedFrameInfos() else { return Ok(r) };
        let marcos = coleccion.GetIterator()?;
        let mut hay = BOOL::default();
        marcos.HasCurrent(&mut hay)?;
        while hay.as_bool() {
            let mut marco = marcos.GetCurrent()?;
            let mut fuente = PWSTR::null();
            marco.Source(&mut fuente)?;
            r.extension |= take_pwstr(fuente).starts_with("chrome-extension://");
            let mut id = 0;
            for paso in 0..64 {
                let m = marco.cast::<ICoreWebView2FrameInfo2>()?;
                let mut clase = COREWEBVIEW2_FRAME_KIND::default();
                m.FrameId(&mut id)?;
                m.FrameKind(&mut clase)?;
                if clase == COREWEBVIEW2_FRAME_KIND_MAIN_FRAME {
                    if paso == 0 {
                        r.propias.push(id);
                    }
                    break;
                }
                let Ok(padre) = m.ParentFrameInfo() else { break };
                marco = padre;
            }
            if !r.paginas.contains(&id) {
                r.paginas.push(id);
            }
            marcos.MoveNext(&mut hay)?;
        }
        Ok(r)
    }
}

/// Pide la lista; llega con `Ev::Procesos`.
pub fn pedir(v: &WebView, _: &[crate::Pestana], proxy: &EventLoopProxy<Ev>) -> Result<()> {
    let proxy = proxy.clone();
    let fin = GetProcessExtendedInfosCompletedHandler::create(Box::new(move |_, lista| unsafe {
        let Some(lista) = lista else { return Ok(()) };
        let mut n = 0;
        lista.Count(&mut n)?;
        let _ = proxy.send_event(Ev::Procesos((0..n).filter_map(|i| leer(&lista.GetValueAtIndex(i).ok()?).ok()).collect()));
        Ok(())
    }));
    unsafe { v.environment().cast::<ICoreWebView2Environment13>()?.GetProcessExtendedInfos(&fin) }
}

/// Tiempo de procesador usado, en décimas de microsegundo.
pub fn tiempo(pid: u32) -> Option<u64> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let [mut a, mut b, mut nucleo, mut usuario] = [FILETIME::default(); 4];
        let bien = GetProcessTimes(h, &mut a, &mut b, &mut nucleo, &mut usuario).is_ok();
        let _ = CloseHandle(h);
        let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
        bien.then(|| n(nucleo) + n(usuario))
    }
}
