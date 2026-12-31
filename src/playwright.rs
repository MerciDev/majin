//! Playwright por el mismo puerto y con la misma contraseña que la IA: habla con Chromium por un WebSocket.
//! Solo ve las webs, cada una con una sesión suya que desaparece al soltarla; nunca la interfaz de Majin.
use crate::{App, Ev, motor};
use base64ct::{Base64, Encoding};
use serde_json::{Value, json};
use sha1::{Digest, Sha1};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    io::{Read, Write},
    net::TcpStream,
    rc::Rc,
    sync::{atomic::{AtomicU32, Ordering::SeqCst}, mpsc::{Receiver, Sender, channel}},
    time::{Duration, Instant},
};
use tao::event_loop::EventLoopProxy;

const MENSAJE: usize = 64 << 20;
/// Si se une mientras carga un marco de otro sitio, Chromium puede dejarlo parado para siempre: se espera, pero no a una página que no acaba.
const CARGA: Duration = Duration::from_secs(10);
/// Lo que solo funciona, o solo se entiende, con la pestaña delante.
const A_LA_VISTA: [&str; 3] = ["Page.captureScreenshot", "Page.bringToFront", "Page.navigate"];

pub enum Pw {
    Entra(u32, Sender<Vec<u8>>),
    Dice(u32, String),
    Sale(u32),
}

/// Sesiones de Chromium que son de Playwright, con su pestaña: las suyas y las de sus marcos y procesos.
pub type Sesiones = Rc<RefCell<HashMap<String, u32>>>;

struct Unida {
    id: u32,
    sesion: String,
    destino: String,
    oyentes: motor::Oyentes,
}

#[derive(Default)]
pub struct Playwright {
    cliente: Option<(u32, Sender<Vec<u8>>)>,
    unidas: Vec<Unida>,
    sesiones: Sesiones,
    /// Pestañas que están en ello, y desde cuándo se espera a las que cargan.
    uniendo: HashSet<u32>,
    cargando: HashMap<u32, Instant>,
    /// Ha pedido que se le den las pestañas, y la respuesta que espera a que las tenga.
    todas: bool,
    empieza: Option<Value>,
    /// Las que ha abierto él, aunque estén en blanco, y las que aún no se le han confirmado.
    suyas: HashSet<u32>,
    pedidas: Vec<(Value, u32)>,
}

fn marco(tipo: u8, d: &[u8]) -> Vec<u8> {
    let mut m = vec![0x80 | tipo];
    match d.len() {
        n if n < 126 => m.push(n as u8),
        n if n < 65536 => {
            m.push(126);
            m.extend((n as u16).to_be_bytes());
        }
        n => {
            m.push(127);
            m.extend((n as u64).to_be_bytes());
        }
    }
    m.extend_from_slice(d);
    m
}

fn mensaje(a: &Sender<Vec<u8>>, v: &str) {
    let _ = a.send(marco(1, v.as_bytes()));
}

/// Un trozo: si es el último, su tipo y lo que trae.
fn leer_marco(c: &mut impl Read) -> Option<(bool, u8, Vec<u8>)> {
    let mut b = [0; 2];
    c.read_exact(&mut b).ok()?;
    let largo = match b[1] & 127 {
        126 => {
            let mut n = [0; 2];
            c.read_exact(&mut n).ok()?;
            u16::from_be_bytes(n) as u64
        }
        127 => {
            let mut n = [0; 8];
            c.read_exact(&mut n).ok()?;
            u64::from_be_bytes(n)
        }
        n => n as u64,
    };
    // Quien se conecta siempre enmascara lo que manda.
    if b[1] & 128 == 0 || largo > MENSAJE as u64 {
        return None;
    }
    let mut mascara = [0; 4];
    c.read_exact(&mut mascara).ok()?;
    let mut d = vec![0; largo as usize];
    c.read_exact(&mut d).ok()?;
    d.iter_mut().zip(mascara.iter().cycle()).for_each(|(b, m)| *b ^= m);
    Some((b[0] & 128 != 0, b[0] & 15, d))
}

/// Lleva la conversación hasta que uno de los dos se va. La contraseña ya se ha mirado.
pub fn atender(mut c: TcpStream, clave_ws: &str, proxy: &EventLoopProxy<Ev>) {
    static CUAL: AtomicU32 = AtomicU32::new(1);
    let firma = Base64::encode_string(&Sha1::digest(format!("{clave_ws}258EAFA5-E914-47DA-95CA-C5AB0DC85B11")));
    let saludo = format!("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {firma}\r\n\r\n");
    let _ = (c.set_read_timeout(None), c.set_write_timeout(Some(Duration::from_secs(30))), c.set_nodelay(true));
    let (Ok(()), Ok(salida)) = (c.write_all(saludo.as_bytes()), c.try_clone()) else { return };
    let (n, (envia, sale)) = (CUAL.fetch_add(1, SeqCst), channel());
    std::thread::spawn(move || escribir(salida, sale));
    if proxy.send_event(Ev::Playwright(Pw::Entra(n, envia.clone()))).is_err() {
        return;
    }
    let (mut c, mut junto) = (std::io::BufReader::new(c), vec![]);
    while let Some((ultimo, tipo, d)) = leer_marco(&mut c) {
        match tipo {
            0..=2 if junto.len() + d.len() <= MENSAJE => {
                junto.extend(d);
                if ultimo && let Ok(t) = String::from_utf8(std::mem::take(&mut junto)) {
                    let _ = proxy.send_event(Ev::Playwright(Pw::Dice(n, t)));
                }
            }
            9 => _ = envia.send(marco(10, &d)),
            10 => {}
            _ => break,
        }
    }
    let _ = envia.send(marco(8, &[]));
    let _ = proxy.send_event(Ev::Playwright(Pw::Sale(n)));
}

fn escribir(mut c: TcpStream, sale: Receiver<Vec<u8>>) {
    for m in sale {
        if c.write_all(&m).is_err() || m[0] == 0x88 {
            break;
        }
    }
    let _ = c.shutdown(std::net::Shutdown::Both);
}

/// Desde la sesión de una pestaña se llega a las demás, y a la interfaz de Majin con las contraseñas: eso no.
fn vetado(metodo: &str, params: &Value) -> bool {
    match metodo.split('.').next().unwrap_or("") {
        "Target" => !["Target.setAutoAttach", "Target.getTargetInfo"].contains(&metodo) || !params["targetId"].is_null(),
        "Browser" => !["Browser.getVersion", "Browser.getWindowForTarget"].contains(&metodo),
        "Page" if metodo == "Page.navigate" => !abrible(params["url"].as_str().unwrap_or("")),
        _ => false,
    }
}

fn abrible(u: &str) -> bool {
    ["http://", "https://", "about:blank", "data:", "blob:"].iter().any(|e| u.get(..e.len()).is_some_and(|i| i.eq_ignore_ascii_case(e)))
}

fn respuesta(id: &Value, sesion: Option<&str>, r: Result<&str, &str>) -> String {
    let (que, valor) = r.map_or_else(|e| ("error", e), |v| ("result", v));
    let valor = if valor.is_empty() { "{}" } else { valor };
    match sesion {
        Some(s) => format!(r#"{{"id":{id},"{que}":{valor},"sessionId":{}}}"#, json!(s)),
        None => format!(r#"{{"id":{id},"{que}":{valor}}}"#),
    }
}

impl App {
    /// Devuelve si hay algo que repintar.
    pub fn llega_playwright(&mut self, m: Pw) -> bool {
        match m {
            Pw::Entra(n, envia) => {
                // De uno en uno; uno nuevo echa al que hubiera.
                self.soltar_playwright();
                if self.cfg.ia && self.cfg.ia_playwright {
                    self.playwright.cliente = Some((n, envia));
                } else {
                    let _ = envia.send(marco(8, &[]));
                }
                true
            }
            Pw::Sale(n) => {
                if self.playwright.cliente.as_ref().is_some_and(|c| c.0 == n) {
                    self.soltar_playwright();
                }
                true
            }
            Pw::Dice(n, t) => {
                let Some(envia) = self.playwright.cliente.as_ref().filter(|c| c.0 == n).map(|c| c.1.clone()) else { return false };
                let Ok(v) = serde_json::from_str::<Value>(&t) else { return false };
                self.orden_playwright(envia, &v, &t)
            }
        }
    }

    pub fn soltar_playwright(&mut self) {
        let p = std::mem::take(&mut self.playwright);
        for u in &p.unidas {
            self.soltar_unida(u);
        }
        if let Some((_, envia)) = p.cliente {
            let _ = envia.send(marco(8, &[]));
        }
    }

    fn soltar_unida(&self, u: &Unida) {
        motor::no_oir(&u.oyentes);
        if let Some(v) = self.pos(u.id).and_then(|i| self.pestanas[i].vista.as_ref()) {
            motor::pedir_en(v, "", "Target.detachFromTarget", &json!({"sessionId": u.sesion}).to_string(), |_| ());
        }
    }

    pub fn con_playwright(&self, id: u32) -> bool {
        self.playwright.unidas.iter().any(|u| u.id == id)
    }

    fn orden_playwright(&mut self, envia: Sender<Vec<u8>>, v: &Value, crudo: &str) -> bool {
        let (id, metodo, params, sesion) = (&v["id"], v["method"].as_str().unwrap_or(""), &v["params"], v["sessionId"].as_str());
        let bien = |r: Value| mensaje(&envia, &respuesta(id, sesion, Ok(&r.to_string())));
        let mal = |e: &str| mensaje(&envia, &respuesta(id, sesion, Err(&json!({"code": -32000, "message": e}).to_string())));
        let Some(s) = sesion else { return self.orden_general(envia, id, metodo, params) };
        let Some(tab) = self.playwright.sesiones.borrow().get(s).copied() else {
            mal("Session with given id not found.");
            return false;
        };
        if vetado(metodo, params) {
            mal("Not allowed");
            return false;
        }
        // Una pestaña de detrás no dibuja, y sin dibujar no se puede saber si algo ya está quieto.
        let delante = A_LA_VISTA.contains(&metodo) || metodo.starts_with("Input.") || (metodo == "Runtime.callFunctionOn" && (crudo.contains("checkElementStates") || crudo.contains("requestAnimationFrame")));
        let cambia = delante && self.activa != tab;
        if cambia {
            self.activar(tab);
        }
        if metodo == "Page.close" {
            bien(json!({}));
            self.cerrar(tab);
            return true;
        }
        match self.pos(tab).and_then(|i| self.pestanas[i].vista.as_ref()) {
            Some(w) => {
                let (id, s, envia) = (id.clone(), s.to_string(), envia.clone());
                let datos = if params.is_null() { "{}".into() } else { params.to_string() };
                motor::pedir_en(w, &s.clone(), metodo, &datos, move |r| mensaje(&envia, &respuesta(&id, Some(&s), r.as_deref().map_err(|e| e.as_str()))));
            }
            None => mal("Target closed"),
        }
        cambia
    }

    /// Lo que se pregunta al navegador entero, que aquí es solo el conjunto de webs.
    fn orden_general(&mut self, envia: Sender<Vec<u8>>, id: &Value, metodo: &str, params: &Value) -> bool {
        let bien = |r: Value| mensaje(&envia, &respuesta(id, None, Ok(&r.to_string())));
        let mal = |e: &str| mensaje(&envia, &respuesta(id, None, Err(&json!({"code": -32000, "message": e}).to_string())));
        let pedida = || self.playwright.unidas.iter().find(|u| params["targetId"] == u.destino.as_str()).map(|u| u.id);
        match metodo {
            "Browser.getVersion" => {
                let v = wry::webview_version().unwrap_or_default();
                bien(json!({"protocolVersion": "1.3", "product": format!("Chrome/{v}"), "revision": "", "userAgent": format!("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{v} Safari/537.36"), "jsVersion": ""}));
            }
            "Target.setAutoAttach" => {
                self.playwright.todas = params["autoAttach"] == true;
                self.playwright.empieza = Some(id.clone());
                self.mirar_playwright();
            }
            "Target.getTargetInfo" if params["targetId"].is_null() => bien(json!({"targetInfo": {"targetId": "majin", "type": "browser", "title": "", "url": "", "attached": true, "canAccessOpener": false}})),
            "Target.getBrowserContexts" => bien(json!({"browserContextIds": []})),
            "Target.setDiscoverTargets" | "Browser.setDownloadBehavior" | "Browser.close" => bien(json!({})),
            "Target.createTarget" => {
                let url = params["url"].as_str().filter(|u| !u.is_empty()).unwrap_or("about:blank");
                if !abrible(url) {
                    mal("Not allowed");
                    return false;
                }
                self.nueva(url.into());
                self.playwright.suyas.insert(self.activa);
                self.playwright.pedidas.push((id.clone(), self.activa));
                self.mirar_playwright();
                return true;
            }
            "Target.closeTarget" | "Target.activateTarget" => match pedida() {
                Some(tab) => {
                    if metodo == "Target.closeTarget" { self.cerrar(tab) } else { self.activar(tab) }
                    self.mirar_playwright();
                    bien(json!({"success": true}));
                    return true;
                }
                None => mal("No target with given id found"),
            },
            // Las cookies se piden a cualquiera: todas las webs comparten las mismas.
            m if m.starts_with("Storage.") => match self.playwright.unidas.iter().find_map(|u| Some((self.pestanas[self.pos(u.id)?].vista.as_ref()?, u.sesion.clone()))) {
                Some((v, s)) => {
                    let (id, envia) = (id.clone(), envia.clone());
                    motor::pedir_en(v, &s, m, &params.to_string(), move |r| mensaje(&envia, &respuesta(&id, None, r.as_deref().map_err(|e| e.as_str()))));
                }
                None => mal("No page"),
            },
            _ => mal(&format!("'{metodo}' wasn't found")),
        }
        false
    }

    /// Le da las webs nuevas y le dice cuáles se han ido.
    pub fn mirar_playwright(&mut self) {
        let Some((n, envia)) = self.playwright.cliente.clone().filter(|_| self.playwright.todas) else { return };
        let viva = |a: &App, id: u32| a.pos(id).is_some_and(|i| a.pestanas[i].vista.is_some());
        let idas: Vec<usize> = (0..self.playwright.unidas.len()).rev().filter(|i| !viva(self, self.playwright.unidas[*i].id)).collect();
        for i in idas {
            let u = self.playwright.unidas.remove(i);
            self.playwright.sesiones.borrow_mut().retain(|_, t| *t != u.id);
            mensaje(&envia, &json!({"method": "Target.detachedFromTarget", "params": {"sessionId": u.sesion, "targetId": u.destino}}).to_string());
        }
        let nuevas: Vec<u32> = self.pestanas.iter().filter(|p| p.vista.is_some() && (p.url.starts_with("http") || self.playwright.suyas.contains(&p.id))).map(|p| p.id)
            .filter(|id| !self.es_musica(*id) && !self.con_playwright(*id) && !self.playwright.uniendo.contains(id)).collect();
        for id in nuevas {
            let Some(i) = self.pos(id) else { continue };
            let p = &self.pestanas[i];
            if (p.cargando || !p.lista) && self.playwright.cargando.entry(id).or_insert_with(Instant::now).elapsed() < CARGA {
                continue;
            }
            self.playwright.cargando.remove(&id);
            let Some(v) = &p.vista else { continue };
            let (proxy, w) = (self.proxy.clone(), motor::mando(v));
            motor::pedir_en(v, "", "Target.getTargetInfo", "{}", move |r| {
                let info: Value = r.ok().and_then(|r| serde_json::from_str(&r).ok()).unwrap_or_default();
                let info = info["targetInfo"].clone();
                let pide = json!({"targetId": info["targetId"], "flatten": true}).to_string();
                motor::pedir_por(&w, "", "Target.attachToTarget", &pide, move |r| {
                    let r: Value = r.ok().and_then(|r| serde_json::from_str(&r).ok()).unwrap_or_default();
                    let _ = proxy.send_event(Ev::Unida(n, id, info, r["sessionId"].as_str().unwrap_or("").into()));
                });
            });
            self.playwright.uniendo.insert(id);
        }
        let hay: HashSet<u32> = self.pestanas.iter().filter(|p| p.vista.is_some()).map(|p| p.id).collect();
        self.playwright.cargando.retain(|id, _| hay.contains(id));
        self.contestar_empieza();
    }

    /// Quien se conecta cuenta con ver las pestañas en cuanto se le conteste.
    fn contestar_empieza(&mut self) {
        if self.playwright.uniendo.is_empty() && self.playwright.cargando.is_empty()
            && let (Some(id), Some((_, envia))) = (self.playwright.empieza.take(), &self.playwright.cliente)
        {
            mensaje(envia, &respuesta(&id, None, Ok("{}")));
        }
    }

    pub fn unida(&mut self, n: u32, id: u32, info: Value, sesion: String) {
        self.unir(n, id, info, sesion);
        self.contestar_empieza();
    }

    /// La pestaña ya tiene su sesión.
    fn unir(&mut self, n: u32, id: u32, mut info: Value, sesion: String) {
        let Some(envia) = self.playwright.cliente.as_ref().filter(|c| c.0 == n).map(|c| c.1.clone()) else { return };
        self.playwright.uniendo.remove(&id);
        let destino = info["targetId"].as_str().unwrap_or("").to_string();
        let Some(v) = self.pos(id).and_then(|i| self.pestanas[i].vista.as_ref()).filter(|_| !sesion.is_empty()) else { return };
        self.playwright.sesiones.borrow_mut().insert(sesion.clone(), id);
        let (sesiones, sale) = (self.playwright.sesiones.clone(), envia.clone());
        let oyentes = motor::oir(v, move |metodo, params, de| {
            if !sesiones.borrow().contains_key(de) {
                return;
            }
            if metodo.starts_with("Target.") {
                let p: Value = serde_json::from_str(params).unwrap_or_default();
                match (metodo, p["sessionId"].as_str()) {
                    ("Target.attachedToTarget", Some(s)) => _ = sesiones.borrow_mut().insert(s.into(), id),
                    ("Target.detachedFromTarget", Some(s)) => _ = sesiones.borrow_mut().remove(s),
                    _ => {}
                }
            }
            mensaje(&sale, &format!(r#"{{"method":"{metodo}","params":{params},"sessionId":"{de}"}}"#));
        });
        info["attached"] = json!(true);
        mensaje(&envia, &json!({"method": "Target.attachedToTarget", "params": {"sessionId": sesion, "targetInfo": info, "waitingForDebugger": false}}).to_string());
        if let Some(i) = self.playwright.pedidas.iter().position(|p| p.1 == id) {
            let (pedido, _) = self.playwright.pedidas.remove(i);
            mensaje(&envia, &respuesta(&pedido, None, Ok(&json!({"targetId": destino}).to_string())));
        }
        self.playwright.unidas.push(Unida { id, sesion, destino, oyentes });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marcos() {
        assert_eq!(marco(1, b"hola"), b"\x81\x04hola");
        assert_eq!(marco(1, &[7; 300])[..4], [0x81, 126, 1, 44]);
        assert_eq!(marco(1, &[7; 70000])[..10], [0x81, 127, 0, 0, 0, 0, 0, 1, 0x11, 0x70]);
        let mut d = &b"\x81\x84\x01\x02\x03\x04\x69\x6d\x6f\x65"[..];
        assert_eq!(leer_marco(&mut d), Some((true, 1, b"hola".to_vec())));
        assert_eq!(leer_marco(&mut &b"\x81\x04hola"[..]), None);
        assert_eq!(leer_marco(&mut &b"\x81\xff\xff\xff\xff\xff\xff\xff\xff\xff\0\0\0\0"[..]), None);
    }

    #[test]
    fn no_sale_de_las_webs() {
        for m in ["Target.attachToTarget", "Target.getTargets", "Target.createTarget", "Target.attachToBrowserTarget", "Target.exposeDevToolsProtocol", "Target.sendMessageToTarget", "Target.setRemoteLocations", "Browser.close", "Browser.grantPermissions"] {
            assert!(vetado(m, &json!({})), "{m}");
        }
        assert!(vetado("Target.getTargetInfo", &json!({"targetId": "x"})));
        assert!(vetado("Page.navigate", &json!({"url": "file:///C:/"})) && vetado("Page.navigate", &json!({"url": "majin:ajustes"})));
        assert!(!vetado("Page.navigate", &json!({"url": "https://a.es"})) && !vetado("Target.setAutoAttach", &json!({})) && !vetado("Runtime.evaluate", &json!({})));
    }
}
