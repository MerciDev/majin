//! Disposición propia de cada pantalla: se aplica al llevar la ventana a ella.
use crate::App;
use serde_json::{Value, json};
use windows::Win32::{
    Devices::Display::{
        DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO,
        DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME, DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
    },
    Foundation::ERROR_SUCCESS,
};

/// Nombre que da Windows a la salida, identificador del monitor y nombre comercial.
struct Monitor {
    salida: String,
    id: String,
    nombre: String,
}

fn texto(t: &[u16]) -> String {
    String::from_utf16_lossy(&t[..t.iter().position(|c| *c == 0).unwrap_or(t.len())])
}

/// El número de la salida cambia al reconectar; la ruta del monitor, no.
fn identificar(ruta: &str, salida: &str) -> String {
    let partes: Vec<_> = ruta.split('#').collect();
    if partes.len() > 2 { partes[1..3].join("#") } else { salida.into() }
}

fn monitores() -> Vec<Monitor> {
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

impl App {
    /// Salida en la que está la ventana.
    fn salida(&self) -> Option<String> {
        self.ventana.current_monitor().and_then(|m| m.name())
    }

    /// Al mover la ventana: si cambia de pantalla, toma su disposición.
    pub fn mirar_pantalla(&mut self) -> bool {
        let salida = self.salida();
        let cambia = salida.is_some() && salida != self.salida;
        if cambia {
            self.leer_pantallas();
        }
        cambia
    }

    pub fn leer_pantallas(&mut self) {
        let Some(salida) = self.salida() else { return };
        let conocidos = monitores();
        let id = |s: &str| conocidos.iter().find(|m| m.salida == s).map_or(s.to_string(), |m| m.id.clone());
        let lista: Vec<Value> = self.ventana.available_monitors().enumerate().filter_map(|(i, m)| {
            let (s, p, t) = (m.name()?, m.position(), m.size());
            let nombre = conocidos.iter().find(|m| m.salida == s).map(|m| m.nombre.clone()).filter(|n| !n.is_empty());
            Some(json!({"id": id(&s), "nombre": nombre.unwrap_or_else(|| format!("Pantalla {}", i + 1)), "x": p.x, "y": p.y, "ancho": t.width, "alto": t.height}))
        }).collect();
        self.pantallas = json!(lista);
        let aqui = id(&salida);
        self.salida = Some(salida);
        if aqui != self.cfg.pantalla {
            let antes = self.cfg.disposicion();
            self.cfg.situar(&aqui);
            if antes != self.cfg.disposicion() {
                self.asomada = false;
                self.colocar();
            }
        }
    }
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
