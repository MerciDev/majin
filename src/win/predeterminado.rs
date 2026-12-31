//! Majin como navegador de Windows: lo que hay que apuntar para que se pueda elegir, y el timbre por el que llegan los enlaces.
use crate::Ev;
use sha2::{Digest, Sha256};
use std::{path::Path, sync::OnceLock};
use tao::event_loop::EventLoopProxy;
use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0},
        System::{
            Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree},
            Registry::{HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegGetValueW, RegSetKeyValueW},
            Threading::{CreateEventW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent, WaitForMultipleObjects},
        },
        UI::{
            Shell::{AL_EFFECTIVE, AT_URLPROTOCOL, ApplicationAssociationRegistration, IApplicationAssociationRegistration, SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify, ShellExecuteW},
            WindowsAndMessaging::{AllowSetForegroundWindow, SW_SHOWNORMAL},
        },
    },
    core::{HSTRING, w},
};

const ENLACE: &str = "MajinURL";
const PAGINA: &str = "MajinHTML";
const CLIENTE: &str = r"Software\Clients\StartMenuInternet\Majin";

fn leer(clave: &str) -> Option<String> {
    let mut b = [0u16; 1024];
    let mut n = size_of_val(&b) as u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(clave), None, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)) }.is_ok().then(|| String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]))
}

/// Clave, nombre del valor y valor, todo en la cuenta actual.
fn apuntes(exe: &str) -> Vec<(String, &'static str, String)> {
    let (abrir, icono) = (format!("\"{exe}\" --abrir \"%1\""), format!("{exe},0"));
    let capaz = format!(r"{CLIENTE}\Capabilities");
    let mut l = vec![
        (CLIENTE.into(), "", "Majin".into()),
        (format!(r"{CLIENTE}\DefaultIcon"), "", icono.clone()),
        (format!(r"{CLIENTE}\shell\open\command"), "", format!("\"{exe}\"")),
        (capaz.clone(), "ApplicationName", "Majin".into()),
        (capaz.clone(), "ApplicationDescription", "Navegador ligero".into()),
        (capaz.clone(), "ApplicationIcon", icono.clone()),
        (format!(r"{capaz}\StartMenu"), "StartMenuInternet", "Majin".into()),
        (format!(r"{capaz}\URLAssociations"), "http", ENLACE.into()),
        (format!(r"{capaz}\URLAssociations"), "https", ENLACE.into()),
    ];
    for (id, nombre) in [(ENLACE, "Enlace de Majin"), (PAGINA, "Página de Majin")] {
        let c = format!(r"Software\Classes\{id}");
        l.extend([
            (c.clone(), "", nombre.into()),
            (format!(r"{c}\DefaultIcon"), "", icono.clone()),
            (format!(r"{c}\Application"), "ApplicationName", "Majin".into()),
            (format!(r"{c}\Application"), "ApplicationIcon", icono.clone()),
            (format!(r"{c}\shell\open\command"), "", abrir.clone()),
        ]);
    }
    l.push((format!(r"Software\Classes\{ENLACE}"), "URL Protocol", String::new()));
    for t in [".htm", ".html", ".shtml", ".xht", ".xhtml"] {
        l.push((format!(r"{capaz}\FileAssociations"), t, PAGINA.into()));
        l.push((format!(r"Software\Classes\{t}\OpenWithProgids"), PAGINA, String::new()));
    }
    // Lo último: es lo que hace que Windows mire todo lo anterior.
    l.push((r"Software\RegisteredApplications".into(), "Majin", capaz));
    l
}

fn registrar() {
    let Some(exe) = std::env::current_exe().ok().and_then(|e| e.to_str().map(String::from)) else { return };
    let antes = leer(&format!(r"Software\Classes\{ENLACE}\shell\open\command"));
    let l = apuntes(&exe);
    for (clave, nombre, valor) in &l {
        let v: Vec<u16> = valor.encode_utf16().chain([0]).collect();
        let _ = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(clave.as_str()), &HSTRING::from(*nombre), REG_SZ.0, Some(v.as_ptr() as _), (v.len() * 2) as u32) };
    }
    if antes.is_none_or(|a| !l.iter().any(|x| x.2 == a)) {
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    }
}

/// El instalado se apunta solo, también tras actualizarse; el portable no deja nada en Windows si no se le pide.
pub fn preparar() {
    if std::env::current_exe().is_ok_and(|e| e.with_file_name("unins000.exe").exists()) {
        std::thread::spawn(registrar);
    }
}

/// Windows solo deja elegirlo a la persona, en sus ajustes.
pub fn elegir(_: &EventLoopProxy<Ev>) {
    registrar();
    unsafe { ShellExecuteW(None, w!("open"), w!("ms-settings:defaultapps?registeredAppUser=Majin"), None, None, SW_SHOWNORMAL) };
}

pub fn es() -> bool {
    unsafe {
        let Ok(r) = CoCreateInstance::<_, IApplicationAssociationRegistration>(&ApplicationAssociationRegistration, None, CLSCTX_INPROC_SERVER) else { return false };
        let Ok(p) = r.QueryCurrentDefault(w!("https"), AT_URLPROTOCOL, AL_EFFECTIVE) else { return false };
        let suyo = p.to_string().is_ok_and(|t| t == ENLACE);
        CoTaskMemFree(Some(p.0 as _));
        suyo
    }
}

/// Uno por carpeta de datos: otro Majin aparte tiene el suyo.
fn timbre(datos: &Path) -> HSTRING {
    let d = std::fs::canonicalize(datos).unwrap_or_else(|_| datos.into()).to_string_lossy().to_lowercase();
    let h: String = Sha256::digest(d.as_bytes())[..12].iter().map(|b| format!("{b:02x}")).collect();
    HSTRING::from(format!(r"Local\MajinEnlaces-{h}"))
}

fn tocar(datos: &Path, avisar: bool) -> bool {
    unsafe {
        let Ok(h) = OpenEventW(EVENT_MODIFY_STATE, false, &timbre(datos)) else { return false };
        // Para que la otra pueda ponerse delante: quien ha pulsado el enlace ha abierto esta.
        let bien = !avisar || {
            let _ = AllowSetForegroundWindow(u32::MAX);
            SetEvent(h).is_ok()
        };
        let _ = CloseHandle(h);
        bien
    }
}

pub fn hay_ventana(datos: &Path) -> bool {
    tocar(datos, false)
}

pub fn avisar(datos: &Path) -> bool {
    tocar(datos, true)
}

static FIN: OnceLock<isize> = OnceLock::new();

/// La ventana de la sesión espera enlaces hasta que se cierra.
pub fn escuchar(datos: &Path, proxy: EventLoopProxy<Ev>) {
    let (Ok(h), Ok(fin)) = (unsafe { CreateEventW(None, false, false, &timbre(datos)) }, unsafe { CreateEventW(None, true, false, None) }) else { return };
    let (h, f) = (h.0 as isize, fin.0 as isize);
    let _ = FIN.set(f);
    std::thread::spawn(move || {
        let los = [HANDLE(h as _), HANDLE(f as _)];
        while unsafe { WaitForMultipleObjects(&los, false, INFINITE) } == WAIT_OBJECT_0 && proxy.send_event(Ev::Enlaces).is_ok() {}
        let _ = unsafe { CloseHandle(los[0]) };
    });
}

/// Cerrada pero viva por otras ventanas, ya no puede abrir nada.
pub fn callar() {
    if let Some(f) = FIN.get() {
        let _ = unsafe { SetEvent(HANDLE(*f as _)) };
    }
}
