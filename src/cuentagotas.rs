//! Cuentagotas: coge un color de cualquier sitio de la pantalla, con un atajo que elige el usuario.
use crate::{App, motor};
use std::sync::Mutex;

/// Teclas que se pueden usar, como las nombra la barra (`KeyboardEvent.code`), con su código en Windows y en macOS.
const TECLAS: &[(&str, u32, u16)] = &[
    ("KeyA", 0x41, 0), ("KeyB", 0x42, 11), ("KeyC", 0x43, 8), ("KeyD", 0x44, 2), ("KeyE", 0x45, 14), ("KeyF", 0x46, 3), ("KeyG", 0x47, 5),
    ("KeyH", 0x48, 4), ("KeyI", 0x49, 34), ("KeyJ", 0x4A, 38), ("KeyK", 0x4B, 40), ("KeyL", 0x4C, 37), ("KeyM", 0x4D, 46), ("KeyN", 0x4E, 45),
    ("KeyO", 0x4F, 31), ("KeyP", 0x50, 35), ("KeyQ", 0x51, 12), ("KeyR", 0x52, 15), ("KeyS", 0x53, 1), ("KeyT", 0x54, 17), ("KeyU", 0x55, 32),
    ("KeyV", 0x56, 9), ("KeyW", 0x57, 13), ("KeyX", 0x58, 7), ("KeyY", 0x59, 16), ("KeyZ", 0x5A, 6),
    ("Digit0", 0x30, 29), ("Digit1", 0x31, 18), ("Digit2", 0x32, 19), ("Digit3", 0x33, 20), ("Digit4", 0x34, 21), ("Digit5", 0x35, 23),
    ("Digit6", 0x36, 22), ("Digit7", 0x37, 26), ("Digit8", 0x38, 28), ("Digit9", 0x39, 25),
    ("F1", 0x70, 122), ("F2", 0x71, 120), ("F3", 0x72, 99), ("F4", 0x73, 118), ("F5", 0x74, 96), ("F6", 0x75, 97), ("F7", 0x76, 98),
    ("F8", 0x77, 100), ("F9", 0x78, 101), ("F10", 0x79, 109), ("F11", 0x7A, 103), ("F12", 0x7B, 111),
    ("Comma", 0xBC, 43), ("Period", 0xBE, 47), ("Minus", 0xBD, 27), ("Equal", 0xBB, 24), ("Slash", 0xBF, 44), ("Semicolon", 0xBA, 41),
    ("Quote", 0xDE, 39), ("BracketLeft", 0xDB, 33), ("BracketRight", 0xDD, 30), ("Backslash", 0xDC, 42), ("Backquote", 0xC0, 50), ("Space", 0x20, 49),
];

/// Teclas modificadoras pulsadas.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Mods {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}

#[derive(PartialEq, Debug)]
struct Combo {
    mods: Mods,
    tecla: usize,
}

static ATAJO: Mutex<(String, Option<Combo>)> = Mutex::new((String::new(), None));

/// «ctrl+shift+KeyC»; hace falta Ctrl, Alt o ⌘, para no quitarle teclas a lo que se escribe.
fn leer(t: &str) -> Option<Combo> {
    let mut mods = Mods::default();
    let mut partes: Vec<&str> = t.split('+').collect();
    let ultima = partes.pop()?;
    let tecla = TECLAS.iter().position(|k| k.0 == ultima)?;
    for p in partes {
        *match p {
            "ctrl" => &mut mods.ctrl,
            "alt" => &mut mods.alt,
            "shift" => &mut mods.shift,
            "meta" => &mut mods.meta,
            _ => return None,
        } = true;
    }
    (mods.ctrl || mods.alt || mods.meta).then_some(Combo { mods, tecla })
}

/// Lo llama cada pintado: solo cambia si el ajuste cambió.
pub fn poner(t: &str) {
    let mut a = ATAJO.lock().unwrap_or_else(|e| e.into_inner());
    if a.0 != t {
        *a = (t.into(), leer(t));
    }
}

fn es(mods: Mods, tecla: impl Fn(&(&str, u32, u16)) -> bool) -> bool {
    let a = ATAJO.lock().unwrap_or_else(|e| e.into_inner());
    a.1.as_ref().is_some_and(|c| c.mods == mods && tecla(&TECLAS[c.tecla]))
}

#[cfg(windows)]
pub fn es_windows(mods: Mods, vk: u32) -> bool {
    es(mods, |k| k.1 == vk)
}

#[cfg(target_os = "macos")]
pub fn es_mac(mods: Mods, codigo: u16) -> bool {
    es(mods, |k| k.2 == codigo)
}

/// Solo colores de seis cifras.
pub fn hexa(t: &str) -> Option<String> {
    let h = t.strip_prefix('#')?;
    (h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit())).then(|| format!("#{}", h.to_ascii_lowercase()))
}

impl App {
    /// Abre el cuentagotas desde la barra, que lo enseña en su panel.
    pub fn cuentagotas(&self) {
        if let Some(b) = &self.barra {
            let _ = b.focus();
            motor::con_gesto(b, "window.cogerColor && cogerColor('panel')");
        }
    }

    /// Donde la barra no tiene cuentagotas propio, lo pone el sistema.
    pub fn muestrear(&self) {
        motor::muestrear(&self.proxy);
    }

    pub fn llega_color(&self, c: Option<String>) {
        if let Some(b) = &self.barra {
            let c = c.and_then(|c| hexa(&c));
            let _ = b.evaluate_script(&format!("window.colorCogido && colorCogido({})", serde_json::json!(c)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atajos() {
        let m = |ctrl, alt, shift, meta| Mods { ctrl, alt, shift, meta };
        // Sin tocar el atajo de verdad, que comparten las demás pruebas.
        let c = leer("ctrl+shift+KeyC").unwrap();
        assert_eq!((c.mods, TECLAS[c.tecla].1, TECLAS[c.tecla].2), (m(true, false, true, false), 0x43, 8));
        let c = leer("meta+alt+Digit5").unwrap();
        assert_eq!((c.mods, TECLAS[c.tecla].2), (m(false, true, false, true), 23));
        for malo in ["shift+KeyC", "KeyC", "ctrl+Enter", "super+KeyC", "", "ctrl+"] {
            assert_eq!(leer(malo), None, "{malo}");
        }
        assert_eq!(hexa("#A0b1C2").as_deref(), Some("#a0b1c2"));
        assert_eq!(hexa("#a0b1c"), None);
        assert_eq!(hexa("red"), None);
    }
}
