//! Lo que cada sistema hace a su manera: azar, cifrado con la cuenta, firmas, archivos entre ventanas y monitores.
use crate::pantallas::Monitor;
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce, aead::Aead};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSScreen, NSWorkspace};
use objc2_foundation::{NSArray, NSNumber, NSString, NSURL, ns_string};
use p256::ecdsa::{Signature, SigningKey, signature::hazmat::PrehashSigner};
use std::{
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};
use zeroize::Zeroizing;

/// Un programa descargado se ejecuta desde un sitio de solo lectura: los datos van en la carpeta del usuario.
pub fn carpeta_datos() -> Option<PathBuf> {
    std::env::home_dir().map(|d| d.join("Library/Application Support/Majin"))
}

pub fn azar(b: &mut [u8]) -> Option<()> {
    b.chunks_mut(256).all(|t| unsafe { libc::getentropy(t.as_mut_ptr() as _, t.len()) } == 0).then_some(())
}

/// Clave guardada en el llavero de macOS; se crea la primera vez que hace falta.
fn clave_de_cuenta(crear: bool) -> Option<Zeroizing<Vec<u8>>> {
    use security_framework::passwords::{get_generic_password, set_generic_password};
    const NO_ESTA: i32 = -25300;
    let servicio = if cfg!(test) { "Majin pruebas" } else { "Majin" };
    match get_generic_password(servicio, "pin") {
        Ok(k) => (k.len() == 32).then(|| Zeroizing::new(k)),
        // Con el acceso denegado no se crea otra: dejaría sin abrir lo ya cifrado.
        Err(e) if crear && e.code() == NO_ESTA => {
            let mut k = Zeroizing::new(vec![0; 32]);
            azar(&mut k)?;
            set_generic_password(servicio, "pin", &k).ok()?;
            Some(k)
        }
        Err(_) => None,
    }
}

/// Cifra o descifra con la cuenta de macOS: fuera de ella no se puede leer.
pub fn cuenta(d: &[u8], proteger: bool) -> Option<Vec<u8>> {
    let c = XChaCha20Poly1305::new_from_slice(&clave_de_cuenta(proteger)?).ok()?;
    if proteger {
        let mut nonce = [0; 24];
        azar(&mut nonce)?;
        Some([&nonce[..], &c.encrypt(XNonce::from_slice(&nonce), d).ok()?].concat())
    } else {
        let (nonce, d) = d.split_at_checked(24)?;
        c.decrypt(XNonce::from_slice(nonce), d).ok()
    }
}

/// Firma un resumen con X, Y y el número secreto; devuelve r y s.
pub fn firmar_p256(partes: &[u8; 96], resumen: &[u8]) -> Option<[u8; 64]> {
    let f: Signature = SigningKey::from_slice(&partes[64..]).ok()?.sign_prehash(resumen).ok()?;
    Some(f.to_bytes().into())
}

#[cfg(test)]
pub fn verificar_p256(publica: &[u8], resumen: &[u8], firma: &[u8]) -> bool {
    use p256::ecdsa::{VerifyingKey, signature::hazmat::PrehashVerifier};
    let clave = VerifyingKey::from_sec1_bytes(&[&[4], publica].concat());
    clave.is_ok_and(|c| Signature::from_slice(firma).is_ok_and(|f| c.verify_prehash(resumen, &f).is_ok()))
}

/// Lo que se baja para actualizar.
pub const ARCHIVO: &str = "Majin-macos.dmg";

pub fn orden(nombre: &str) -> Option<Command> {
    Some(Command::new(Path::new("/usr/bin").join(nombre)))
}

/// La carpeta Majin.app; nada si macOS la está abriendo desde una copia de solo lectura.
pub fn aplicacion() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let app = exe.ancestors().nth(3)?;
    (app.extension()? == "app" && !app.to_str()?.contains("/AppTranslocation/")).then(|| app.into())
}

/// Cambia Majin.app entera; lo que está en marcha sigue con la anterior hasta reiniciar.
pub fn poner_version(dmg: &Path, obra: &Path, _: &str) -> Option<()> {
    let app = aplicacion()?;
    let (nueva, vieja, disco) = (app.with_file_name(".Majin-nueva.app"), app.with_file_name(".Majin-vieja.app"), obra.join("disco"));
    let hacer = |c: &mut Command| c.stdout(Stdio::null()).status().ok().filter(|s| s.success()).map(|_| ());
    let _ = (fs::remove_dir_all(&nueva), fs::remove_dir_all(&vieja));
    hacer(orden("hdiutil")?.args(["attach", "-quiet", "-nobrowse", "-readonly", "-noautoopen", "-mountpoint"]).arg(&disco).arg(dmg))?;
    let copiada = hacer(orden("ditto")?.arg(disco.join("Majin.app")).arg(&nueva));
    let _ = hacer(orden("hdiutil")?.args(["detach", "-quiet", "-force"]).arg(&disco));
    let entera = copiada.and_then(|_| hacer(orden("codesign")?.args(["--verify", "--strict"]).arg(&nueva)));
    let puesta = entera.and_then(|_| fs::rename(&app, &vieja).and_then(|_| fs::rename(&nueva, &app).inspect_err(|_| _ = fs::rename(&vieja, &app))).ok());
    if puesta.is_none() {
        let _ = fs::remove_dir_all(&nueva);
    }
    puesta
}

/// La versión anterior, si se acaba de actualizar.
pub fn quitar_restos() {
    if let Some(app) = aplicacion() {
        let _ = fs::remove_dir_all(app.with_file_name(".Majin-vieja.app"));
    }
}

fn abrir(ruta: &Path) -> Option<File> {
    OpenOptions::new().read(true).write(true).create(true).truncate(false).open(ruta).ok()
}

/// Con su programa; macOS avisa antes si viene de internet.
pub fn abrir_archivo(ruta: &Path) {
    NSWorkspace::sharedWorkspace().openURL(&NSURL::fileURLWithPath(&NSString::from_str(&ruta.to_string_lossy())));
}

/// Su carpeta, con él elegido.
pub fn ensenar_archivo(ruta: &Path) {
    let u = NSURL::fileURLWithPath(&NSString::from_str(&ruta.to_string_lossy()));
    NSWorkspace::sharedWorkspace().activateFileViewerSelectingURLs(&NSArray::from_retained_slice(&[u]));
}

/// Abre un archivo si nadie más lo tiene abierto.
pub fn abrir_solo(ruta: &Path) -> Option<File> {
    abrir(ruta).filter(|f| f.try_lock().is_ok())
}

/// Lo mantiene abierto a la vez que otras ventanas.
pub fn compartir(ruta: &Path) -> Option<File> {
    File::open(ruta).ok().filter(|f| f.lock_shared().is_ok())
}

/// Queda sujeto mientras viva el proceso; así se sabe si su ventana sigue abierta.
pub fn abrir_aviso(ruta: &Path) -> Option<File> {
    abrir_solo(ruta).filter(|f| f.set_len(0).is_ok())
}

pub fn aviso_vigente(ruta: &Path) -> bool {
    let Ok(f) = File::open(ruta) else { return false };
    // Recién creado puede no estar sujeto todavía.
    let reciente = f.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|t| t < Duration::from_secs(5)));
    if f.try_lock_shared().is_err() || reciente {
        return true;
    }
    let _ = fs::remove_file(ruta);
    false
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGDisplayModelNumber(d: u32) -> u32;
    fn CGDisplayVendorNumber(d: u32) -> u32;
    fn CGDisplaySerialNumber(d: u32) -> u32;
}

pub fn monitores() -> Vec<Monitor> {
    let Some(mtm) = MainThreadMarker::new() else { return vec![] };
    NSScreen::screens(mtm)
        .iter()
        .filter_map(|s| {
            let n = s.deviceDescription().objectForKey(ns_string!("NSScreenNumber"))?.downcast::<NSNumber>().ok()?.unsignedIntValue();
            let (marca, modelo, serie) = unsafe { (CGDisplayVendorNumber(n), CGDisplayModelNumber(n), CGDisplaySerialNumber(n)) };
            Some(Monitor { salida: format!("Monitor #{modelo}"), id: format!("{marca}-{modelo}-{serie}"), nombre: s.localizedName().to_string() })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn llavero() {
        let c = super::cuenta(b"hola", true).unwrap();
        assert!(!c.windows(4).any(|v| v == b"hola"));
        assert_eq!(super::cuenta(&c, false).unwrap(), b"hola");
        let mut mala = c.clone();
        *mala.last_mut().unwrap() ^= 1;
        assert!(super::cuenta(&mala, false).is_none());
    }
}

/// AppleScript con sus argumentos; lo que escriba, sin el salto final.
fn applescript(guion: &str, args: &[&str]) -> Option<String> {
    let s = orden("osascript")?.arg("-e").arg(guion).args(args).stderr(Stdio::null()).output().ok()?;
    s.status.success().then(|| String::from_utf8_lossy(&s.stdout).trim_end().to_string())
}

/// Carpeta elegida en el cuadro de macOS, empezando en `desde`.
pub fn elegir_carpeta(desde: Option<&Path>) -> Option<PathBuf> {
    let d = desde.filter(|d| d.is_dir()).map(|d| d.to_string_lossy().to_string()).unwrap_or_default();
    let g = "on run a\nif item 1 of a is \"\" then\nreturn POSIX path of (choose folder)\nend if\nreturn POSIX path of (choose folder default location (POSIX file (item 1 of a)))\nend run";
    applescript(g, &[&d]).filter(|r| !r.is_empty()).map(PathBuf::from)
}

/// Un archivo de esa extensión elegido en el cuadro de macOS.
pub fn elegir_archivo(extension: &str) -> Option<PathBuf> {
    applescript("on run a\nreturn POSIX path of (choose file of type {item 1 of a})\nend run", &[extension]).filter(|r| !r.is_empty()).map(PathBuf::from)
}

/// A la papelera, para poder recuperarlo.
pub fn a_la_papelera(ruta: &Path) -> bool {
    let g = "on run a\ntell application \"Finder\" to delete (POSIX file (item 1 of a))\nend run";
    applescript(g, &[&ruta.to_string_lossy()]).is_some()
}

/// En macOS los procesos de WebKit ya salen con el nombre de la aplicación.
pub fn orden_de(_: u32) -> Option<String> {
    None
}

pub fn esperar_otras_ventanas() {}

/// Sin mirar: en el Mac, cancelar un arrastre fuera de la ventana cuenta como soltarlo.
pub fn boton_pulsado() -> bool {
    false
}

/// En el Mac el motor es del sistema y se cuida solo.
pub fn decir_calma(_: &tao::window::Window, _: bool) {}

pub fn demas_en_calma() -> bool {
    false
}

/// macOS ya tiene su modo juego: aquí no se busca ninguno.
pub fn juego_delante() -> Option<isize> {
    None
}

pub fn llena_la_pantalla(_: isize) -> bool {
    false
}

pub fn tapada_por(_: &tao::window::Window, _: isize) -> bool {
    false
}

pub fn decir_apartada(_: &tao::window::Window, _: bool) {}

pub fn demas_apartadas() -> bool {
    false
}

pub fn avisar_delante(_: tao::event_loop::EventLoopProxy<crate::Ev>) {}

pub fn delante(ventana: &tao::window::Window) -> bool {
    ventana.is_focused()
}
