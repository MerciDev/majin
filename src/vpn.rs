//! VPN: las webs salen por un proxy SOCKS5 de Majin, y la salida se elige en marcha.
//! Cada proveedor es una variante de `Salida`; por ahora, Tor con país de salida.
use crate::Ev;
use arti_client::{CountryCode, StreamPrefs, TorClient, TorClientConfig, config::TorClientConfigBuilder};
use std::{
    path::PathBuf,
    str::FromStr,
    sync::{Arc, Mutex, OnceLock},
    time::Duration,
};
use tao::event_loop::EventLoopProxy;
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    runtime::Runtime,
    sync::{OnceCell, watch},
};

#[derive(Clone, PartialEq, Debug)]
pub enum Salida {
    Directa,
    /// País de salida en dos letras; sin él, el que toque.
    Tor(Option<String>),
}

impl Salida {
    /// «» | «tor» | «tor:de»
    pub fn leer(t: &str) -> Self {
        let (prov, lugar) = t.split_once(':').unwrap_or((t, ""));
        let lugar = (lugar.len() == 2 && lugar.bytes().all(|b| b.is_ascii_alphabetic())).then(|| lugar.to_ascii_lowercase());
        match prov {
            "tor" => Self::Tor(lugar),
            _ => Self::Directa,
        }
    }
}

struct Vpn {
    rt: Runtime,
    salida: watch::Sender<Salida>,
    tor: OnceCell<Arc<TorClient<tor_rtcompat::PreferredRuntime>>>,
    datos: PathBuf,
    proxy: Mutex<EventLoopProxy<Ev>>,
}

static VPN: OnceLock<Vpn> = OnceLock::new();
static PUERTO: OnceLock<u16> = OnceLock::new();
/// Cada cambio de salida tiene su número; un aviso de un cambio viejo no se da.
static VUELTA: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[cfg(target_os = "macos")]
/// El puerto del proxy, si la VPN está puesta en este arranque.
pub fn puerto() -> Option<u16> {
    PUERTO.get().copied()
}

/// La primera ventana elige el puerto y las demás usan el mismo: en Windows comparten motor.
/// La que lo tiene lo atiende; si se cierra, otra lo recoge.
pub fn empezar(propio: Option<std::net::TcpListener>, puerto: u16, datos: PathBuf, proxy: EventLoopProxy<Ev>) {
    let Ok(rt) = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().thread_name("vpn").build() else { return };
    let _ = PUERTO.set(puerto);
    let (salida, _) = watch::channel(Salida::Directa);
    let vpn = VPN.get_or_init(|| Vpn { rt, salida, tor: OnceCell::new(), datos, proxy: Mutex::new(proxy) });
    vpn.rt.spawn(async move {
        let escucha = match propio.and_then(|l| l.set_nonblocking(true).ok().map(|_| l)).and_then(|l| TcpListener::from_std(l).ok()) {
            Some(l) => l,
            None => loop {
                if let Ok(l) = TcpListener::bind(("127.0.0.1", puerto)).await {
                    break l;
                }
                tokio::time::sleep(Duration::from_secs(3)).await;
            },
        };
        while let Ok((s, _)) = escucha.accept().await {
            let _ = s.set_nodelay(true);
            tokio::spawn(atender(s));
        }
    });
}

/// Cambia la salida; las conexiones abiertas se cortan para que nada siga por la anterior.
pub fn elegir(t: &str) {
    let Some(v) = VPN.get() else { return };
    let nueva = Salida::leer(t);
    if *v.salida.borrow() == nueva {
        return;
    }
    let nueva_copia = nueva.clone();
    v.salida.send_replace(nueva);
    let vuelta = VUELTA.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    if let Salida::Tor(pais) = nueva_copia {
        v.rt.spawn(probar(pais, vuelta));
    } else {
        avisar(if v.tor.initialized() { "apagada" } else { "" });
    }
}

fn preferencias(pais: Option<&str>) -> StreamPrefs {
    let mut prefs = StreamPrefs::new();
    if let Some(c) = pais.and_then(|p| CountryCode::from_str(&p.to_ascii_uppercase()).ok()) {
        prefs.exit_country(c);
    }
    prefs
}

/// Abre de verdad un circuito por el país elegido: solo entonces se dice «lista».
async fn probar(pais: Option<String>, vuelta: u64) {
    let sigue = || VUELTA.load(std::sync::atomic::Ordering::SeqCst) == vuelta;
    avisar("conectando");
    let bien = match tor_listo().await {
        Some(t) => tokio::time::timeout(Duration::from_secs(60), t.connect_with_prefs(("check.torproject.org", 443), &preferencias(pais.as_deref())))
            .await
            .is_ok_and(|r| r.is_ok()),
        None => false,
    };
    if sigue() {
        avisar(if bien { "lista" } else { "fallo" });
    }
}

fn avisar(estado: &str) {
    if let Some(v) = VPN.get() {
        let _ = v.proxy.lock().unwrap_or_else(|e| e.into_inner()).send_event(Ev::Vpn(estado.into()));
    }
}

async fn tor_listo() -> Option<Arc<TorClient<tor_rtcompat::PreferredRuntime>>> {
    let v = VPN.get()?;
    if let Some(t) = v.tor.get() {
        return Some(t.clone());
    }
    avisar("conectando");
    let r = v
        .tor
        .get_or_try_init(|| async {
            let d = v.datos.join("tor");
            let cfg: TorClientConfig = TorClientConfigBuilder::from_directories(d.join("estado"), d.join("cache")).build().map_err(|_| ())?;
            TorClient::create_bootstrapped(cfg).await.map_err(|_| ())
        })
        .await;
    if r.is_err() {
        avisar("fallo");
    }
    r.ok().cloned()
}

/// SOCKS5 sin usuario, solo CONNECT. Los nombres llegan sin resolver y se resuelven a la salida.
async fn atender(mut s: TcpStream) -> Option<()> {
    let v = VPN.get()?;
    let mut b = [0u8; 2];
    s.read_exact(&mut b).await.ok()?;
    let mut metodos = vec![0u8; b[1] as usize];
    s.read_exact(&mut metodos).await.ok()?;
    if b[0] != 5 || !metodos.contains(&0) {
        let _ = s.write_all(&[5, 0xff]).await;
        return None;
    }
    s.write_all(&[5, 0]).await.ok()?;
    let mut p = [0u8; 4];
    s.read_exact(&mut p).await.ok()?;
    let host = match p[3] {
        1 => {
            let mut a = [0u8; 4];
            s.read_exact(&mut a).await.ok()?;
            std::net::Ipv4Addr::from(a).to_string()
        }
        3 => {
            let n = s.read_u8().await.ok()?;
            let mut a = vec![0u8; n as usize];
            s.read_exact(&mut a).await.ok()?;
            String::from_utf8(a).ok()?
        }
        4 => {
            let mut a = [0u8; 16];
            s.read_exact(&mut a).await.ok()?;
            std::net::Ipv6Addr::from(a).to_string()
        }
        _ => return None,
    };
    let puerto = s.read_u16().await.ok()?;
    if p[1] != 1 {
        let _ = s.write_all(&[5, 7, 0, 1, 0, 0, 0, 0, 0, 0]).await;
        return None;
    }
    let mut cambio = v.salida.subscribe();
    let salida = cambio.borrow_and_update().clone();
    const BIEN: [u8; 10] = [5, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    const MAL: [u8; 10] = [5, 4, 0, 1, 0, 0, 0, 0, 0, 0];
    match salida {
        Salida::Directa => match TcpStream::connect((host.as_str(), puerto)).await {
            Ok(mut r) => {
                let _ = r.set_nodelay(true);
                s.write_all(&BIEN).await.ok()?;
                unir(&mut s, &mut r, &mut cambio).await;
            }
            Err(_) => _ = s.write_all(&MAL).await,
        },
        Salida::Tor(pais) => {
            let prefs = preferencias(pais.as_deref());
            // Si Tor no arranca, no se sale por ningún otro lado.
            let r = match tor_listo().await {
                Some(t) => t.connect_with_prefs((host.as_str(), puerto), &prefs).await.ok(),
                None => None,
            };
            match r {
                Some(mut r) => {
                    s.write_all(&BIEN).await.ok()?;
                    unir(&mut s, &mut r, &mut cambio).await;
                }
                None => _ = s.write_all(&MAL).await,
            }
        }
    }
    Some(())
}

async fn unir<R: AsyncRead + AsyncWrite + Unpin>(s: &mut TcpStream, r: &mut R, cambio: &mut watch::Receiver<Salida>) {
    tokio::select! {
        _ = tokio::io::copy_bidirectional(s, r) => {}
        _ = cambio.changed() => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn salidas() {
        assert_eq!(Salida::leer(""), Salida::Directa);
        assert_eq!(Salida::leer("tor"), Salida::Tor(None));
        assert_eq!(Salida::leer("tor:DE"), Salida::Tor(Some("de".into())));
        assert_eq!(Salida::leer("tor:d1"), Salida::Tor(None));
        assert_eq!(Salida::leer("otra:de"), Salida::Directa);
    }
}
