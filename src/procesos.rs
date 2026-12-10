//! Monitor de procesos: qué gasta cada pestaña y cada parte del navegador.
use crate::{App, Ev, motor};
use serde_json::{Value, json};
use std::time::Instant;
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

pub struct Proceso {
    pid: u32,
    tipo: i32,
    /// Páginas a las que pertenecen sus marcos.
    paginas: Vec<u32>,
    /// De ellas, las que tienen aquí su marco principal.
    propias: Vec<u32>,
    extension: bool,
}

fn marco_principal(v: &WebView) -> Option<u32> {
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
fn pedir(v: &WebView, proxy: &EventLoopProxy<Ev>) -> Result<()> {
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
fn tiempo(pid: u32) -> Option<u64> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let [mut a, mut b, mut nucleo, mut usuario] = [FILETIME::default(); 4];
        let bien = GetProcessTimes(h, &mut a, &mut b, &mut nucleo, &mut usuario).is_ok();
        let _ = CloseHandle(h);
        let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
        bien.then(|| n(nucleo) + n(usuario))
    }
}

impl App {
    pub fn pedir_procesos(&self) {
        if let Some(b) = &self.barra {
            let _ = pedir(b, &self.proxy);
        }
    }

    pub fn enviar_procesos(&mut self, mut lista: Vec<Proceso>) {
        lista.push(Proceso { pid: std::process::id(), tipo: -1, paginas: vec![], propias: vec![], extension: false });
        let barra = self.barra.as_ref().and_then(marco_principal);
        let pestanas: Vec<(u32, u32)> = self.pestanas.iter().filter_map(|p| Some((marco_principal(p.vista.as_ref()?)?, p.id))).collect();
        let nucleos = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
        let antes = std::mem::take(&mut self.medidas);
        let mut filas: Vec<Value> = vec![];
        for p in &lista {
            let (ahora, t) = (Instant::now(), tiempo(p.pid).unwrap_or(0));
            self.medidas.insert(p.pid, (ahora, t));
            let cpu = antes.get(&p.pid).map(|(i, a)| t.saturating_sub(*a) as f64 / 1e5 / (ahora - *i).as_secs_f64().max(0.01) / nucleos);
            let de = |marcos: &[u32]| -> Vec<u32> { pestanas.iter().filter(|(m, _)| marcos.contains(m)).map(|(_, id)| *id).collect() };
            // Un proceso de marcos incrustados puede servir a varias webs sin relación.
            let (propias, todas) = (de(&p.propias), de(&p.paginas));
            let compartido = propias.is_empty() && todas.len() > 1;
            let suyas = if compartido { vec![] } else if propias.is_empty() { todas } else { propias };
            let tipo = match p.tipo {
                -1 | 0 => "nucleo",
                4 => "graficos",
                1 if compartido => "marcos",
                1 if !suyas.is_empty() => "pestana",
                1 if barra.is_some_and(|b| p.paginas.contains(&b)) => "interfaz",
                1 if p.extension => "extensiones",
                1 if !p.propias.is_empty() => "ventanas",
                1 => "fondo",
                _ => "servicios",
            };
            filas.push(json!({"tipo": tipo, "pestanas": suyas, "ram": motor::privada(p.pid) as f64 / 1048576.0, "cpu": cpu}));
        }
        if let Some(b) = &self.barra {
            let _ = b.evaluate_script(&format!("pintarProcesos({})", Value::from(filas)));
        }
    }
}
