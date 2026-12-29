//! Lo que cada sistema hace a su manera: azar, cifrado con la cuenta, firmas, archivos entre ventanas y monitores.
use crate::pantallas::Monitor;
use std::{
    fs::{self, File, OpenOptions},
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, process::CommandExt},
    path::{Path, PathBuf},
    process::Command,
};
use windows::Win32::{
    Devices::Display::{
        DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO,
        DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME, DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
    },
    Foundation::{ERROR_SUCCESS, HLOCAL, LocalFree},
    Security::Cryptography::{
        BCRYPT_ECCPRIVATE_BLOB, BCRYPT_ECDSA_P256_ALG_HANDLE, BCRYPT_ECDSA_PRIVATE_P256_MAGIC, BCRYPT_FLAGS, BCRYPT_KEY_HANDLE, BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptDestroyKey,
        BCryptGenRandom, BCryptImportKeyPair, BCryptSignHash, CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    },
};
use windows::{
    Win32::UI::{
        Shell::{ILCreateFromPathW, ILFree, SHOpenFolderAndSelectItems, ShellExecuteW},
        WindowsAndMessaging::SW_SHOWNORMAL,
    },
    core::{HSTRING, w},
};
use zeroize::Zeroizing;

/// Junto al programa, para poder llevarlo todo en una carpeta.
pub fn carpeta_datos() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("datos")))
}

pub fn azar(b: &mut [u8]) -> Option<()> {
    unsafe { BCryptGenRandom(None, b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.is_ok().then_some(())
}

/// Cifra o descifra con la cuenta de Windows: fuera de ella no se puede leer.
pub fn cuenta(d: &[u8], proteger: bool) -> Option<Vec<u8>> {
    let e = CRYPT_INTEGER_BLOB { cbData: d.len() as u32, pbData: d.as_ptr() as *mut u8 };
    let mut s = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if proteger {
            CryptProtectData(&e, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut s).ok()?;
        } else {
            CryptUnprotectData(&e, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut s).ok()?;
        }
        let v = std::slice::from_raw_parts(s.pbData, s.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(s.pbData as _)));
        Some(v)
    }
}

/// Firma un resumen con X, Y y el número secreto; devuelve r y s.
pub fn firmar_p256(partes: &[u8; 96], resumen: &[u8]) -> Option<[u8; 64]> {
    let mut clave = Zeroizing::new(Vec::with_capacity(104));
    clave.extend(BCRYPT_ECDSA_PRIVATE_P256_MAGIC.to_le_bytes());
    clave.extend(32u32.to_le_bytes());
    clave.extend_from_slice(partes);
    let (mut k, mut firma, mut n) = (BCRYPT_KEY_HANDLE::default(), [0; 64], 0);
    let bien = unsafe {
        BCryptImportKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, None, BCRYPT_ECCPRIVATE_BLOB, &mut k, &clave, 0).ok().ok()?;
        let r = BCryptSignHash(k, None, resumen, Some(&mut firma), &mut n, BCRYPT_FLAGS(0));
        let _ = BCryptDestroyKey(k);
        r.is_ok() && n == 64
    };
    bien.then_some(firma)
}

/// Si hay un botón del ratón apretado ahora mismo.
pub fn boton_pulsado() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
    // Con los botones cambiados, el principal es el derecho.
    unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 || GetAsyncKeyState(VK_RBUTTON.0 as i32) < 0 }
}

#[cfg(test)]
pub fn verificar_p256(publica: &[u8], resumen: &[u8], firma: &[u8]) -> bool {
    use windows::Win32::Security::Cryptography::{BCRYPT_ECCPUBLIC_BLOB, BCRYPT_ECDSA_PUBLIC_P256_MAGIC, BCryptVerifySignature};
    let clave = [&BCRYPT_ECDSA_PUBLIC_P256_MAGIC.to_le_bytes()[..], &32u32.to_le_bytes(), publica].concat();
    let mut k = BCRYPT_KEY_HANDLE::default();
    unsafe {
        if BCryptImportKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, None, BCRYPT_ECCPUBLIC_BLOB, &mut k, &clave, 0).is_err() {
            return false;
        }
        let bien = BCryptVerifySignature(k, None, resumen, firma, BCRYPT_FLAGS(0)).is_ok();
        let _ = BCryptDestroyKey(k);
        bien
    }
}

/// Lo que se baja para actualizar.
pub const ARCHIVO: &str = "Majin-windows-x64.zip";

/// Una herramienta de Windows, sin su ventana negra.
pub fn orden(nombre: &str) -> Option<Command> {
    let mut c = Command::new(PathBuf::from(std::env::var_os("SystemRoot")?).join("System32").join(nombre).with_extension("exe"));
    c.creation_flags(0x0800_0000);
    Some(c)
}

/// Un programa en marcha no se puede borrar, pero sí cambiar de nombre.
pub fn poner_version(zip: &Path, obra: &Path, version: &str) -> Option<()> {
    orden("tar")?.arg("-xf").arg(zip).arg("-C").arg(obra).arg("majin.exe").status().ok()?.success().then_some(())?;
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let (nuevo, viejo) = (dir.join("majin.nuevo.exe"), dir.join(format!("majin.viejo-{}.exe", std::process::id())));
    fs::copy(obra.join("majin.exe"), &nuevo).ok()?;
    let _ = fs::remove_file(&viejo);
    let puesto = fs::rename(&exe, &viejo).and_then(|_| fs::rename(&nuevo, &exe).inspect_err(|_| _ = fs::rename(&viejo, &exe)));
    if puesto.is_err() {
        let _ = fs::remove_file(&nuevo);
        return None;
    }
    // Para que la lista de aplicaciones de Windows diga la versión buena.
    if dir.join("unins000.exe").exists() {
        let clave = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{7B0E3C52-5E0B-4C0E-9C86-3D1B6E5A4F21}_is1";
        let _ = orden("reg").map(|mut c| c.args(["add", clave, "/v", "DisplayVersion", "/d", version, "/f"]).status());
    }
    Some(())
}

/// Versiones anteriores que ya no usa ninguna ventana.
pub fn quitar_restos() {
    let dir = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
    for f in dir.and_then(|d| fs::read_dir(d).ok()).into_iter().flatten().flatten() {
        if f.file_name().to_str().is_some_and(|n| n.starts_with("majin.viejo-") && n.ends_with(".exe")) {
            let _ = fs::remove_file(f.path());
        }
    }
}

/// Con su programa; Windows avisa antes si no se fía.
pub fn abrir_archivo(ruta: &Path) {
    unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(ruta), None, None, SW_SHOWNORMAL) };
}

/// Su carpeta, con él elegido.
pub fn ensenar_archivo(ruta: &Path) {
    unsafe {
        let id = ILCreateFromPathW(&HSTRING::from(ruta));
        if !id.is_null() {
            let _ = SHOpenFolderAndSelectItems(id, None, 0);
            ILFree(Some(id));
        }
    }
}

/// Abre un archivo si nadie más lo tiene abierto.
pub fn abrir_solo(ruta: &Path) -> Option<File> {
    OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(ruta).ok()
}

/// Lo mantiene abierto a la vez que otras ventanas.
pub fn compartir(ruta: &Path) -> Option<File> {
    File::open(ruta).ok()
}

/// Windows lo borra al cerrarse el proceso, aunque sea de golpe.
pub fn abrir_aviso(ruta: &Path) -> Option<File> {
    const BORRAR_AL_CERRAR: u32 = 0x0400_0000;
    OpenOptions::new().write(true).create(true).truncate(true).access_mode(0x4001_0000).custom_flags(BORRAR_AL_CERRAR).open(ruta).ok()
}

pub fn aviso_vigente(_: &Path) -> bool {
    true
}

fn texto(t: &[u16]) -> String {
    String::from_utf16_lossy(&t[..t.iter().position(|c| *c == 0).unwrap_or(t.len())])
}

/// El número de la salida cambia al reconectar; la ruta del monitor, no.
fn identificar(ruta: &str, salida: &str) -> String {
    let partes: Vec<_> = ruta.split('#').collect();
    if partes.len() > 2 { partes[1..3].join("#") } else { salida.into() }
}

pub fn monitores() -> Vec<Monitor> {
    let (mut n, mut m) = (0, 0);
    let mut lista: Vec<Monitor> = vec![];
    unsafe {
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut n, &mut m) != ERROR_SUCCESS {
            return lista;
        }
        let mut rutas = vec![DISPLAYCONFIG_PATH_INFO::default(); n as usize];
        let mut modos = vec![DISPLAYCONFIG_MODE_INFO::default(); m as usize];
        if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut n, rutas.as_mut_ptr(), &mut m, modos.as_mut_ptr(), None) != ERROR_SUCCESS {
            return lista;
        }
        for r in &rutas[..n as usize] {
            let mut o = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                    size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                    adapterId: r.sourceInfo.adapterId,
                    id: r.sourceInfo.id,
                },
                ..Default::default()
            };
            let mut d = DISPLAYCONFIG_TARGET_DEVICE_NAME {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                    size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32,
                    adapterId: r.targetInfo.adapterId,
                    id: r.targetInfo.id,
                },
                ..Default::default()
            };
            if DisplayConfigGetDeviceInfo((&raw mut o).cast()) != 0 || DisplayConfigGetDeviceInfo((&raw mut d).cast()) != 0 {
                continue;
            }
            let salida = texto(&o.viewGdiDeviceName);
            // Las duplicadas comparten salida: cuentan como una.
            if !lista.iter().any(|m| m.salida == salida) {
                lista.push(Monitor { id: identificar(&texto(&d.monitorDevicePath), &salida), nombre: texto(&d.monitorFriendlyDeviceName), salida });
            }
        }
    }
    lista
}

#[cfg(test)]
mod tests {
    #[test]
    fn identificador_estable() {
        let r = r"\\?\DISPLAY#GSM5B7F#5&2a1&0&UID4353#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}";
        assert_eq!(super::identificar(r, r"\\.\DISPLAY1"), "GSM5B7F#5&2a1&0&UID4353");
        assert_eq!(super::identificar("", r"\\.\DISPLAY1"), r"\\.\DISPLAY1");
    }
}

/// Carpeta elegida en el cuadro de Windows, empezando en `desde`.
pub fn elegir_carpeta(desde: Option<&Path>) -> Option<PathBuf> {
    use windows::Win32::UI::Shell::{FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog};
    unsafe {
        let d: IFileOpenDialog = windows::Win32::System::Com::CoCreateInstance(&FileOpenDialog, None, windows::Win32::System::Com::CLSCTX_INPROC_SERVER).ok()?;
        d.SetOptions(d.GetOptions().ok()? | FOS_PICKFOLDERS).ok()?;
        empezar_en(&d, desde);
        d.Show(Some(dueno())).ok()?;
        ruta_de(&d.GetResult().ok()?)
    }
}

/// Un archivo de esa extensión elegido en el cuadro de Windows.
pub fn elegir_archivo(extension: &str) -> Option<PathBuf> {
    use windows::Win32::UI::Shell::{Common::COMDLG_FILTERSPEC, FileOpenDialog, IFileOpenDialog};
    let filtro = HSTRING::from(format!("*.{extension}"));
    unsafe {
        let d: IFileOpenDialog = windows::Win32::System::Com::CoCreateInstance(&FileOpenDialog, None, windows::Win32::System::Com::CLSCTX_INPROC_SERVER).ok()?;
        d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: windows::core::PCWSTR(filtro.as_ptr()), pszSpec: windows::core::PCWSTR(filtro.as_ptr()) }]).ok()?;
        d.Show(Some(dueno())).ok()?;
        ruta_de(&d.GetResult().ok()?)
    }
}

/// Dónde guardar un archivo, propuesto en `ruta`.
pub fn elegir_destino(ruta: &Path) -> Option<PathBuf> {
    use windows::Win32::UI::Shell::{FOS_OVERWRITEPROMPT, FileSaveDialog, IFileSaveDialog};
    unsafe {
        let d: IFileSaveDialog = windows::Win32::System::Com::CoCreateInstance(&FileSaveDialog, None, windows::Win32::System::Com::CLSCTX_INPROC_SERVER).ok()?;
        d.SetOptions(d.GetOptions().ok()? | FOS_OVERWRITEPROMPT).ok()?;
        empezar_en(&d, ruta.parent());
        if let Some(n) = ruta.file_name() {
            d.SetFileName(&HSTRING::from(n)).ok()?;
        }
        d.Show(Some(dueno())).ok()?;
        ruta_de(&d.GetResult().ok()?)
    }
}

fn dueno() -> windows::Win32::Foundation::HWND {
    unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow() }
}

unsafe fn empezar_en(d: &windows::Win32::UI::Shell::IFileDialog, desde: Option<&Path>) {
    use windows::Win32::UI::Shell::{IShellItem, SHCreateItemFromParsingName};
    if let Some(c) = desde.filter(|c| c.is_dir())
        && let Ok(i) = unsafe { SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(c), None) }
    {
        let _ = unsafe { d.SetFolder(&i) };
    }
}

unsafe fn ruta_de(i: &windows::Win32::UI::Shell::IShellItem) -> Option<PathBuf> {
    let p = unsafe { i.GetDisplayName(windows::Win32::UI::Shell::SIGDN_FILESYSPATH) }.ok()?;
    let r = unsafe { p.to_string() }.ok().map(PathBuf::from);
    unsafe { windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _)) };
    r
}

/// A la papelera, para poder recuperarlo.
pub fn a_la_papelera(ruta: &Path) -> bool {
    use windows::Win32::UI::Shell::{FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, SHFILEOPSTRUCTW, SHFileOperationW};
    let mut desde: Vec<u16> = ruta.as_os_str().encode_wide().collect();
    desde.extend([0, 0]);
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: windows::core::PCWSTR(desde.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI).0 as u16,
        ..Default::default()
    };
    unsafe { SHFileOperationW(&mut op) == 0 && !op.fAnyOperationsAborted.as_bool() }
}

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQueryInformationProcess(proceso: windows::Win32::Foundation::HANDLE, clase: u32, datos: *mut std::ffi::c_void, largo: u32, devuelto: *mut u32) -> i32;
}

/// Con qué se arrancó un proceso del mismo usuario.
pub fn orden_de(pid: u32) -> Option<String> {
    use windows::Win32::{Foundation::CloseHandle, System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION}};
    // ProcessCommandLineInformation: un UNICODE_STRING que apunta dentro del mismo búfer.
    #[repr(C)]
    struct Texto {
        largo: u16,
        _maximo: u16,
        datos: *const u16,
    }
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u64; 8192];
        let mut n = 0;
        let r = NtQueryInformationProcess(h, 60, buf.as_mut_ptr().cast(), (buf.len() * 8) as u32, &mut n);
        let _ = CloseHandle(h);
        if r < 0 {
            return None;
        }
        let t = &*(buf.as_ptr() as *const Texto);
        (!t.datos.is_null()).then(|| String::from_utf16_lossy(std::slice::from_raw_parts(t.datos, t.largo as usize / 2)))
    }
}

/// Ruta completa del ejecutable de un proceso, en minúsculas.
fn ejecutable_de(pid: u32) -> Option<String> {
    use windows::Win32::{
        Foundation::CloseHandle,
        System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW},
    };
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut n = buf.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut n);
        let _ = CloseHandle(h);
        r.ok()?;
        Some(String::from_utf16_lossy(&buf[..n as usize]).to_lowercase())
    }
}

/// Todos los procesos: número, padre y ejecutable.
fn procesos() -> Vec<(u32, u32, String)> {
    use windows::Win32::{
        Foundation::CloseHandle,
        System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS},
    };
    let mut l = vec![];
    unsafe {
        let Ok(foto) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return l };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut hay = Process32FirstW(foto, &mut e).is_ok();
        while hay {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            l.push((e.th32ProcessID, e.th32ParentProcessID, String::from_utf16_lossy(&e.szExeFile[..n])));
            hay = Process32NextW(foto, &mut e).is_ok();
        }
        let _ = CloseHandle(foto);
    }
    l
}

/// Las demás ventanas del mismo programa; otro Majin instalado aparte no cuenta.
/// Al actualizar, el archivo de las que ya estaban abiertas cambia de nombre, pero no de carpeta.
fn otras_ventanas(l: &[(u32, u32, String)]) -> Vec<u32> {
    let yo = std::process::id();
    let carpeta = |pid| ejecutable_de(pid).and_then(|r| r.rsplit_once('\\').map(|(d, _)| d.to_string()));
    let (Some(mia), Ok(exe)) = (carpeta(yo), std::env::current_exe()) else { return vec![] };
    let nombre = exe.file_name().unwrap_or_default().to_string_lossy().into_owned();
    l.iter().filter(|p| p.0 != yo && p.2.eq_ignore_ascii_case(&nombre) && carpeta(p.0).as_ref() == Some(&mia)).map(|p| p.0).collect()
}

/// Si esta ventana es la madre del motor y queda otra abierta que lo usa, sigue viva escondida hasta que se cierre:
/// así los procesos de WebView2 nunca se quedan sin un Majin del que colgar en el Administrador de tareas.
pub fn esperar_otras_ventanas() {
    let yo = std::process::id();
    loop {
        let l = procesos();
        let madre = l.iter().any(|p| p.1 == yo && p.2.eq_ignore_ascii_case("msedgewebview2.exe"));
        if !madre || otras_ventanas(&l).is_empty() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

const CALMA: windows::core::PCWSTR = w!("MajinCalma");

/// Deja dicho en la propia ventana si está en calma; se va con ella.
pub fn decir_calma(ventana: &tao::window::Window, si: bool) {
    decir(ventana, CALMA, si);
}

fn decir(ventana: &tao::window::Window, que: windows::core::PCWSTR, si: bool) {
    use tao::platform::windows::WindowExtWindows;
    use windows::Win32::{Foundation::{HANDLE, HWND}, UI::WindowsAndMessaging::{RemovePropW, SetPropW}};
    let h = HWND(ventana.hwnd() as _);
    unsafe {
        if si {
            let _ = SetPropW(h, que, Some(HANDLE(1 as _)));
        } else {
            let _ = RemovePropW(h, que);
        }
    }
}

/// Si las demás ventanas del mismo programa están en calma. Una con una versión anterior no lo dice: cuenta como en uso.
pub fn demas_en_calma() -> bool {
    demas_dicen(CALMA)
}

fn demas_dicen(que: windows::core::PCWSTR) -> bool {
    use windows::{Win32::{Foundation::{HWND, LPARAM}, UI::WindowsAndMessaging::{EnumWindows, GetPropW, GetWindowThreadProcessId}}, core::BOOL};
    unsafe extern "system" fn mirar(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let (que, dicen) = &mut *(l.0 as *mut (windows::core::PCWSTR, Vec<u32>));
            if !GetPropW(h, *que).is_invalid() {
                let mut pid = 0;
                GetWindowThreadProcessId(h, Some(&mut pid));
                dicen.push(pid);
            }
        }
        true.into()
    }
    let mut dicen: (windows::core::PCWSTR, Vec<u32>) = (que, vec![]);
    let _ = unsafe { EnumWindows(Some(mirar), LPARAM(&mut dicen as *mut _ as isize)) };
    otras_ventanas(&procesos()).iter().all(|p| dicen.1.contains(p))
}

const APARTADA: windows::core::PCWSTR = w!("MajinApartada");

/// Deja dicho en la ventana si está tapada por un juego y sin nada en marcha.
pub fn decir_apartada(ventana: &tao::window::Window, si: bool) {
    decir(ventana, APARTADA, si);
}

pub fn demas_apartadas() -> bool {
    demas_dicen(APARTADA)
}

/// El juego a pantalla completa que se está usando.
pub fn juego_delante() -> Option<isize> {
    use windows::Win32::UI::{
        Shell::{QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState},
        WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
    };
    let h = unsafe { GetForegroundWindow() };
    if h.is_invalid() || !llena_la_pantalla(h.0 as isize) {
        return None;
    }
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    let exclusiva = unsafe { SHQueryUserNotificationState() }.is_ok_and(|e| e == QUNS_RUNNING_D3D_FULL_SCREEN);
    let si = pid != std::process::id() && (exclusiva || ejecutable_de(pid).is_some_and(|r| de_juegos(&r) || juegos_de_windows().contains(&r)));
    si.then_some(h.0 as isize)
}

/// Carpetas donde solo hay juegos.
fn de_juegos(ruta: &str) -> bool {
    [r"\steamapps\common\", r"\epic games\", r"\riot games\", r"\xboxgames\", r"\gog galaxy\games\", r"\fivem\", r"\redm\"].iter().any(|c| ruta.contains(c)) && !ruta.contains(r"\epic games\launcher\")
}

/// Los que Windows ha reconocido como juegos, para su propio modo de juego.
fn juegos_de_windows() -> Vec<String> {
    use windows::{
        Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, KEY_READ, RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyW, RegGetValueW, RegOpenKeyExW},
        core::PCWSTR,
    };
    let mut l = vec![];
    unsafe {
        let mut raiz = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, w!(r"System\GameConfigStore\Children"), None, KEY_READ, &mut raiz).is_err() {
            return l;
        }
        let mut nombre = [0u16; 256];
        for i in 0.. {
            if RegEnumKeyW(raiz, i, Some(&mut nombre)).is_err() {
                break;
            }
            let mut ruta = [0u16; 1024];
            let mut n = size_of_val(&ruta) as u32;
            if RegGetValueW(raiz, PCWSTR(nombre.as_ptr()), w!("MatchedExeFullPath"), RRF_RT_REG_SZ, None, Some(ruta.as_mut_ptr() as _), Some(&mut n)).is_ok() {
                l.push(String::from_utf16_lossy(&ruta[..(n as usize / 2).saturating_sub(1)]).to_lowercase());
            }
        }
        let _ = RegCloseKey(raiz);
    }
    l
}

/// Si la ventana sigue abierta y ocupa su monitor entero.
pub fn llena_la_pantalla(h: isize) -> bool {
    use windows::Win32::{
        Foundation::{HWND, RECT},
        Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow},
        UI::WindowsAndMessaging::{GetWindowRect, IsIconic, IsWindowVisible},
    };
    let h = HWND(h as _);
    let mut r = RECT::default();
    let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe {
        if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || GetWindowRect(h, &mut r).is_err() || !GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m).as_bool() {
            return false;
        }
    }
    let m = m.rcMonitor;
    r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
}

/// Si el juego no deja ver nada de la ventana, o está minimizada.
pub fn tapada_por(ventana: &tao::window::Window, juego: isize) -> bool {
    use tao::platform::windows::WindowExtWindows;
    use windows::Win32::{
        Foundation::{HWND, RECT},
        UI::WindowsAndMessaging::{GW_HWNDPREV, GetWindow, GetWindowRect, IsIconic},
    };
    /// Una ventana maximizada se sale un poco del monitor.
    const BORDE: i32 = 16;
    let yo = HWND(ventana.hwnd() as _);
    if unsafe { IsIconic(yo) }.as_bool() {
        return true;
    }
    let (mut a, mut b) = (RECT::default(), RECT::default());
    if delante(ventana) || unsafe { GetWindowRect(yo, &mut a).and(GetWindowRect(HWND(juego as _), &mut b)) }.is_err() {
        return false;
    }
    let dentro = a.left >= b.left - BORDE && a.top >= b.top - BORDE && a.right <= b.right + BORDE && a.bottom <= b.bottom + BORDE;
    // Hacia arriba, desde esta ventana hasta la que está delante de todas.
    dentro && std::iter::successors(Some(yo), |h| unsafe { GetWindow(*h, GW_HWNDPREV) }.ok()).take(5000).any(|h| h.0 as isize == juego)
}

/// Avisa cada vez que otra ventana pasa delante.
pub fn avisar_delante(proxy: tao::event_loop::EventLoopProxy<crate::Ev>) {
    use windows::Win32::{
        Foundation::HWND,
        UI::{
            Accessibility::{HWINEVENTHOOK, SetWinEventHook},
            WindowsAndMessaging::{EVENT_SYSTEM_FOREGROUND, WINEVENT_OUTOFCONTEXT},
        },
    };
    thread_local!(static AVISO: std::cell::OnceCell<tao::event_loop::EventLoopProxy<crate::Ev>> = const { std::cell::OnceCell::new() });
    unsafe extern "system" fn pasa(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
        AVISO.with(|a| a.get().map(|p| p.send_event(crate::Ev::Delante)));
    }
    AVISO.with(|a| _ = a.set(proxy));
    unsafe { SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(pasa), 0, 0, WINEVENT_OUTOFCONTEXT) };
}

/// La ventana con la que se está trabajando, aunque el teclado lo tenga la página de dentro.
pub fn delante(ventana: &tao::window::Window) -> bool {
    use tao::platform::windows::WindowExtWindows;
    unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow().0 as isize == ventana.hwnd() as isize }
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn reconoce_juegos() {
        assert!(super::de_juegos(r"c:\users\x\appdata\local\fivem\fivem.app\data\cache\subprocess\fivem_b3258_gtaprocess.exe"));
        assert!(super::de_juegos(r"e:\steamlibrary\steamapps\common\mtga\mtga.exe"));
        for no in [r"c:\program files\google\chrome\application\chrome.exe", r"c:\program files (x86)\steam\steam.exe", r"c:\program files (x86)\epic games\launcher\portal\epicgameslauncher.exe"] {
            assert!(!super::de_juegos(no));
        }
        assert!(super::juegos_de_windows().iter().all(|r| !r.is_empty() && !r.contains('\0') && *r == r.to_lowercase()));
        assert!(!super::llena_la_pantalla(0));
    }

    #[test]
    fn lee_la_orden_y_los_procesos() {
        let yo = std::process::id();
        let o = super::orden_de(yo).unwrap();
        assert!(o.to_lowercase().contains(".exe"), "{o}");
        assert!(super::procesos().iter().any(|p| p.0 == yo));
        assert!(super::ejecutable_de(yo).unwrap().ends_with(".exe"));
    }
}
