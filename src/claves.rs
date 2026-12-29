//! Caja fuerte de contraseñas: todo lo que toca el disco va cifrado y autenticado.
//!
//! Una clave al azar cifra los datos. Esa clave se guarda envuelta por la contraseña maestra y, si hay PIN,
//! otra vez por el PIN y por la cuenta de Windows: un PIN es corto y por sí solo se adivinaría.
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce, aead::{Aead, Payload}};
use crate::{acceso::Acceso, bitwarden::Sesion, sistema::{self, cuenta}};
use serde_json::{Value, json};
use std::{fs, io::Write, path::{Path, PathBuf}};
use zeroize::Zeroizing;

pub type Secreto = Zeroizing<String>;
pub type Llave = Zeroizing<[u8; 32]>;

/// Memoria (KiB) y vueltas para derivar una clave de lo que se teclea.
const COSTE: (u32, u32) = (64 * 1024, 3);
const INTENTOS: u64 = 5;
pub const MAESTRA_MIN: usize = 10;
pub const PIN_MIN: usize = 4;

#[derive(Debug, PartialEq)]
pub enum Fallo {
    /// No es la contraseña; con PIN, cuántos intentos quedan.
    Mal(u64),
    /// No se ha podido leer o guardar.
    Disco,
}

pub struct Entrada {
    pub uid: String,
    pub nombre: String,
    /// Orígenes exactos: «https://ejemplo.com».
    pub webs: Vec<String>,
    pub usuario: String,
    pub clave: Secreto,
    /// Espera a guardarse en Bitwarden.
    pub subir: bool,
    /// Claves de acceso; solo las hay en cuentas de Bitwarden.
    pub accesos: Vec<Acceso>,
}

impl Entrada {
    /// La misma cuenta, esté donde esté.
    pub fn igual(&self, o: &Self) -> bool {
        (&self.nombre, &self.webs, &self.usuario, &self.clave) == (&o.nombre, &o.webs, &o.usuario, &o.clave)
    }
}

/// Lo que hay dentro de la caja.
#[derive(Default)]
pub struct Dentro {
    pub lista: Vec<Entrada>,
    /// Conexión con Bitwarden y sus cuentas, tal como llegaron la última vez.
    pub bw: Option<(Sesion, Vec<Entrada>)>,
    /// Sincronización: la llave de las contraseñas y lo que se sabe de los demás equipos.
    pub nube: Value,
}

fn archivo(datos: &Path) -> PathBuf {
    datos.join("claves.json")
}

/// Si hay caja y si tiene PIN.
pub fn estado(datos: &Path) -> (bool, bool) {
    let f = archivo(datos);
    (f.exists(), leer_archivo(datos).is_some_and(|v| v["pin"].is_object()))
}

fn leer_archivo(datos: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(archivo(datos)).ok()?).ok().filter(|v: &Value| v["version"] == 1)
}

fn escribir(datos: &Path, v: &Value) -> Result<(), Fallo> {
    let tmp = datos.join("claves.tmp");
    let guardar = || {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(v.to_string().as_bytes())?;
        // Que esté en el disco antes de sustituir a la anterior.
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, archivo(datos))
    };
    guardar().map_err(|_| Fallo::Disco)
}

pub fn azar<const N: usize>() -> [u8; N] {
    let mut b = [0; N];
    // Sin azar de verdad no se puede seguir.
    sistema::azar(&mut b).expect("azar");
    b
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn deshex(v: &Value) -> Option<Vec<u8>> {
    let t = v.as_str()?.as_bytes();
    (t.len() % 2 == 0).then_some(())?;
    t.chunks(2).map(|p| u8::from_str_radix(std::str::from_utf8(p).ok()?, 16).ok()).collect()
}

fn derivar(texto: &str, sal: &[u8], (m, t): (u32, u32)) -> Option<Llave> {
    let p = Params::new(m, t, 1, Some(32)).ok()?;
    let mut k = Llave::default();
    Argon2::new(Algorithm::Argon2id, Version::V0x13, p).hash_password_into(texto.as_bytes(), sal, &mut *k).ok()?;
    Some(k)
}

/// El uso va autenticado: un trozo cifrado para una cosa no sirve para otra.
pub fn cifrar(k: &Llave, uso: &str, claro: &[u8]) -> Vec<u8> {
    let nonce = azar::<24>();
    let c = XChaCha20Poly1305::new((&**k).into()).encrypt(XNonce::from_slice(&nonce), Payload { msg: claro, aad: uso.as_bytes() });
    [&nonce[..], &c.expect("cifrar")].concat()
}

pub fn descifrar(k: &Llave, uso: &str, d: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
    let (nonce, c) = d.split_at_checked(24)?;
    XChaCha20Poly1305::new((&**k).into()).decrypt(XNonce::from_slice(nonce), Payload { msg: c, aad: uso.as_bytes() }).ok().map(Zeroizing::new)
}

pub fn como_llave(d: &[u8]) -> Option<Llave> {
    let mut k = Llave::default();
    (d.len() == 32).then(|| k.copy_from_slice(d))?;
    Some(k)
}

fn envolver(maestra: &str, llave: &Llave) -> Result<Value, Fallo> {
    envolver_para(maestra, llave, "majin:maestra:1")
}

fn envolver_para(maestra: &str, llave: &Llave, uso: &str) -> Result<Value, Fallo> {
    let sal = azar::<16>();
    let k = derivar(maestra, &sal, COSTE).ok_or(Fallo::Disco)?;
    Ok(json!({"m": COSTE.0, "t": COSTE.1, "sal": hex(&sal), "llave": hex(&cifrar(&k, uso, &**llave))}))
}

pub fn crear(datos: &Path, maestra: &str) -> Result<Llave, Fallo> {
    // Nunca se pisa una caja, aunque no se pueda leer.
    if archivo(datos).exists() || maestra.chars().count() < MAESTRA_MIN {
        return Err(Fallo::Disco);
    }
    let llave = Llave::new(azar());
    escribir(datos, &json!({"version": 1, "maestra": envolver(maestra, &llave)?, "pin": null, "datos": sellar(&llave, &Dentro::default())}))?;
    Ok(llave)
}

pub fn abrir(datos: &Path, maestra: &str) -> Result<Llave, Fallo> {
    let v = leer_archivo(datos).ok_or(Fallo::Disco)?;
    desenvolver(maestra, &v["maestra"], "majin:maestra:1")
}

/// Una llave envuelta con una contraseña, para guardarla fuera de la caja.
pub fn sobre(clave: &str, llave: &Llave) -> Option<Value> {
    envolver_para(clave, llave, "majin:sobre:1").ok()
}

/// Lo que sirve de contraseña en el servidor: con ella no se llega a la que abre los datos. Los adornos son por si pide símbolos.
pub fn para_servidor(correo: &str, clave: &str) -> Option<Secreto> {
    use sha2::{Digest, Sha256};
    let sal = Sha256::digest(format!("majin:cuenta:1:{correo}"));
    derivar(clave, &sal, COSTE).map(|k| format!("Mj1!{}", hex(&k[..])).into())
}

pub fn abrir_sobre(clave: &str, v: &Value) -> Option<Llave> {
    desenvolver(clave, v, "majin:sobre:1").ok()
}

fn desenvolver(maestra: &str, a: &Value, uso: &str) -> Result<Llave, Fallo> {
    let coste = (a["m"].as_u64().unwrap_or(0) as u32, a["t"].as_u64().unwrap_or(0) as u32);
    if !(8..=1 << 20).contains(&coste.0) || !(1..=20).contains(&coste.1) {
        return Err(Fallo::Disco);
    }
    let (sal, d) = deshex(&a["sal"]).zip(deshex(&a["llave"])).ok_or(Fallo::Disco)?;
    let k = derivar(maestra, &sal, coste).ok_or(Fallo::Disco)?;
    descifrar(&k, uso, &d).and_then(|d| como_llave(&d)).ok_or(Fallo::Mal(0))
}

pub fn abrir_pin(datos: &Path, pin: &str) -> Result<Llave, Fallo> {
    let mut v = leer_archivo(datos).ok_or(Fallo::Disco)?;
    let p = v["pin"].clone();
    let quedan = INTENTOS.saturating_sub(p["fallos"].as_u64().unwrap_or(INTENTOS) + 1);
    // Se apunta como fallo antes de mirar, para que cerrar a medias no regale intentos.
    if quedan == 0 {
        v["pin"] = Value::Null;
    } else {
        v["pin"]["fallos"] = json!(INTENTOS - quedan);
    }
    escribir(datos, &v)?;
    let llave = deshex(&p["sal"])
        .and_then(|sal| derivar(pin, &sal, COSTE))
        .zip(deshex(&p["llave"]).and_then(|d| cuenta(&d, false)))
        .and_then(|(k, d)| descifrar(&k, "majin:pin:1", &d))
        .and_then(|d| como_llave(&d))
        .ok_or(Fallo::Mal(quedan))?;
    let mut v = leer_archivo(datos).ok_or(Fallo::Disco)?;
    v["pin"] = p;
    v["pin"]["fallos"] = json!(0);
    escribir(datos, &v)?;
    Ok(llave)
}

/// Pide la maestra aunque esté abierta: quien la encuentre abierta no debe poder dejarse una entrada.
pub fn poner_pin(datos: &Path, maestra: &str, pin: &str) -> Result<Llave, Fallo> {
    let llave = abrir(datos, maestra)?;
    let sal = azar::<16>();
    let d = derivar(pin, &sal, COSTE).filter(|_| pin.chars().count() >= PIN_MIN).and_then(|k| cuenta(&cifrar(&k, "majin:pin:1", &*llave), true)).ok_or(Fallo::Disco)?;
    let mut v = leer_archivo(datos).ok_or(Fallo::Disco)?;
    v["pin"] = json!({"sal": hex(&sal), "llave": hex(&d), "fallos": 0});
    escribir(datos, &v)?;
    Ok(llave)
}

pub fn quitar_pin(datos: &Path) -> Result<(), Fallo> {
    let mut v = leer_archivo(datos).ok_or(Fallo::Disco)?;
    v["pin"] = Value::Null;
    escribir(datos, &v)
}

/// Estrena también la clave de los datos y quita el PIN: lo anterior deja de abrir nada.
pub fn cambiar(datos: &Path, maestra: &str, nueva: &str) -> Result<Llave, Fallo> {
    let antes = abrir(datos, maestra)?;
    if nueva.chars().count() < MAESTRA_MIN {
        return Err(Fallo::Disco);
    }
    let lista = leer(datos, &antes)?;
    let llave = Llave::new(azar());
    escribir(datos, &json!({"version": 1, "maestra": envolver(nueva, &llave)?, "pin": null, "datos": sellar(&llave, &lista)}))?;
    Ok(llave)
}

pub fn destruir(datos: &Path) -> Result<(), Fallo> {
    fs::remove_file(archivo(datos)).map_err(|_| Fallo::Disco)
}

fn sellar(llave: &Llave, d: &Dentro) -> String {
    let l = |l: &[Entrada]| l.iter().map(|e| json!({"uid": e.uid, "nombre": e.nombre, "webs": e.webs, "usuario": e.usuario, "clave": *e.clave, "subir": e.subir, "accesos": e.accesos.iter().map(Acceso::json).collect::<Vec<_>>()})).collect::<Vec<Value>>();
    let bw = d.bw.as_ref().map(|(s, c)| json!({"sesion": s.json(), "lista": l(c)}));
    let mut t = Zeroizing::new(json!({"lista": l(&d.lista), "bw": bw, "nube": d.nube}).to_string());
    // Relleno, para que el tamaño no diga cuánto hay.
    let falta = t.len().next_multiple_of(4096) - t.len();
    t.push_str(&" ".repeat(falta));
    hex(&cifrar(llave, "majin:datos:1", t.as_bytes()))
}

pub fn leer(datos: &Path, llave: &Llave) -> Result<Dentro, Fallo> {
    let v = leer_archivo(datos).ok_or(Fallo::Disco)?;
    let claro = deshex(&v["datos"]).and_then(|d| descifrar(llave, "majin:datos:1", &d)).ok_or(Fallo::Disco)?;
    let v: Value = serde_json::from_slice(&claro).map_err(|_| Fallo::Disco)?;
    let texto = |v: &Value| v.as_str().unwrap_or("").to_string();
    let leer = |v: &Value| Some(v.as_array()?.iter().map(|e| Entrada {
        uid: texto(&e["uid"]),
        nombre: texto(&e["nombre"]),
        webs: e["webs"].as_array().into_iter().flatten().map(texto).collect(),
        usuario: texto(&e["usuario"]),
        clave: Zeroizing::new(texto(&e["clave"])),
        subir: e["subir"] == true,
        accesos: e["accesos"].as_array().into_iter().flatten().filter_map(Acceso::leer).collect(),
    }).collect::<Vec<_>>());
    // Las primeras cajas eran solo la lista.
    let lista = leer(if v.is_array() { &v } else { &v["lista"] }).ok_or(Fallo::Disco)?;
    Ok(Dentro { lista, bw: Sesion::leer(&v["bw"]["sesion"]).zip(leer(&v["bw"]["lista"])), nube: v["nube"].clone() })
}

/// Parte siempre de lo que hay en el disco: puede haber otra ventana de Majin abierta.
pub fn modificar(datos: &Path, llave: &Llave, f: impl FnOnce(&mut Dentro)) -> Result<(), Fallo> {
    // De una en una; si otra se queda a medias, no se espera para siempre.
    let _turno = (0..50).find_map(|_| crate::sistema::abrir_solo(&datos.join("claves.lock")).or_else(|| {
        std::thread::sleep(std::time::Duration::from_millis(20));
        None
    }));
    let mut lista = leer(datos, llave)?;
    f(&mut lista);
    let mut v = leer_archivo(datos).ok_or(Fallo::Disco)?;
    v["datos"] = json!(sellar(llave, &lista));
    escribir(datos, &v)
}

/// Protocolo, dominio y puerto de una dirección; nada si no es de internet.
pub fn origen(url: &str) -> Option<String> {
    let (protocolo, resto) = url.trim().split_once("://")?;
    let protocolo = protocolo.to_ascii_lowercase();
    let normal = match protocolo.as_str() { "https" => ":443", "http" => ":80", _ => return None };
    let sitio = resto.split(['/', '?', '#', '\\']).next()?.to_ascii_lowercase();
    let sitio = sitio.strip_suffix(normal).unwrap_or(&sitio);
    let (host, puerto) = sitio.split_once(':').unwrap_or((sitio, "1"));
    let valido = !host.is_empty() && host.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b)) && puerto.parse::<u16>().is_ok();
    valido.then(|| format!("{protocolo}://{sitio}"))
}

/// La misma web exacta; solo se perdona el «www.».
pub fn coincide(a: &str, b: &str) -> bool {
    let base = |u: &str| origen(u).map(|o| o.replacen("://www.", "://", 1));
    base(a).is_some() && base(a) == base(b)
}

pub fn generar(largo: usize, simbolos: bool) -> Secreto {
    // Sin letras que se confunden, como l, I, 1, O y 0.
    let grupos = ["abcdefghijkmnopqrstuvwxyz", "ABCDEFGHJKLMNPQRSTUVWXYZ", "23456789", "!#$%&*+-=?@_"];
    let grupos = &grupos[..if simbolos { 4 } else { 3 }];
    let letras: Vec<u8> = grupos.concat().into_bytes();
    let tope = 256 - 256 % letras.len();
    loop {
        let mut t = Zeroizing::new(String::with_capacity(largo));
        while t.len() < largo.max(8) {
            // Lo que pasa del tope se descarta: si no, unas letras saldrían más que otras.
            let [b] = azar::<1>();
            if (b as usize) < tope {
                t.push(letras[b as usize % letras.len()] as char);
            }
        }
        if grupos.iter().all(|g| t.contains(|c| g.contains(c))) {
            return t;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn carpeta(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("majin-claves-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn una() -> Entrada {
        Entrada { uid: "1".into(), nombre: "Uno".into(), webs: vec!["https://a.com".into()], usuario: "ana".into(), clave: Zeroizing::new("s3creto-ñ\"".into()), subir: false, accesos: vec![] }
    }

    #[test]
    fn caja() {
        let d = carpeta("caja");
        assert!(crear(&d, "corta").is_err());
        let k = crear(&d, "maestra larga").unwrap();
        assert!(crear(&d, "otra maestra").is_err());
        modificar(&d, &k, |d| d.lista.push(una())).unwrap();
        assert_eq!(abrir(&d, "maestra larg").unwrap_err(), Fallo::Mal(0));
        let k2 = abrir(&d, "maestra larga").unwrap();
        assert_eq!(*leer(&d, &k2).unwrap().lista[0].clave, "s3creto-ñ\"");
        let t = fs::read_to_string(archivo(&d)).unwrap();
        assert!(!t.contains("ana") && !t.contains("s3creto") && !t.contains("a.com"));
        // Una caja de la primera versión se sigue abriendo.
        let mut v = leer_archivo(&d).unwrap();
        v["datos"] = json!(hex(&cifrar(&k, "majin:datos:1", br#"[{"uid":"1","nombre":"Uno","webs":[],"usuario":"ana","clave":"x"}]"#)));
        escribir(&d, &v).unwrap();
        assert_eq!(leer(&d, &k).unwrap().lista[0].usuario, "ana");
        // Cambiar la maestra deja inservible todo lo anterior.
        poner_pin(&d, "maestra larga", "2580").unwrap();
        let k3 = cambiar(&d, "maestra larga", "maestra nueva").unwrap();
        assert!(abrir(&d, "maestra larga").is_err() && leer(&d, &k).is_err() && !estado(&d).1);
        assert_eq!(leer(&d, &k3).unwrap().lista.len(), 1);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn manipulada() {
        let d = carpeta("mal");
        let k = crear(&d, "maestra larga").unwrap();
        let bueno = leer_archivo(&d).unwrap();
        for (a, b) in [("datos", ""), ("maestra", "llave"), ("maestra", "sal")] {
            let mut v = bueno.clone();
            let c = if b.is_empty() { &mut v[a] } else { &mut v[a][b] };
            let mut t = c.as_str().unwrap().to_string();
            let u = if t.pop() == Some('0') { '1' } else { '0' };
            t.push(u);
            *c = json!(t);
            escribir(&d, &v).unwrap();
            assert!(abrir(&d, "maestra larga").and_then(|k| leer(&d, &k)).is_err(), "{a} {b}");
        }
        fs::write(archivo(&d), "roto").unwrap();
        assert!(estado(&d).0 && crear(&d, "maestra larga").is_err() && modificar(&d, &k, |_| ()).is_err());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn pin() {
        let d = carpeta("pin");
        let k = crear(&d, "maestra larga").unwrap();
        assert!(poner_pin(&d, "no es esta", "2580").is_err() && poner_pin(&d, "maestra larga", "258").is_err());
        poner_pin(&d, "maestra larga", "2580").unwrap();
        for _ in 0..3 {
            assert_eq!(abrir_pin(&d, "0000").unwrap_err(), Fallo::Mal(4));
            assert_eq!(*abrir_pin(&d, "2580").unwrap(), *k);
        }
        for n in (0..5).rev() {
            assert_eq!(abrir_pin(&d, "0000").unwrap_err(), Fallo::Mal(n));
        }
        assert!(!estado(&d).1 && abrir_pin(&d, "2580").is_err() && abrir(&d, "maestra larga").is_ok());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn webs() {
        assert!(coincide("https://www.A.com/entrar?x", "https://a.com:443"));
        for mala in ["http://a.com", "https://a.com:8443", "https://b.a.com", "https://a.com.b.es", "https://a.com@b.es", "https://ba.com", "file:///a.com", "a.com", ""] {
            assert!(!coincide("https://a.com", mala), "{mala}");
        }
        assert!(!coincide("", "") && coincide("http://127.0.0.1:90/a", "http://127.0.0.1:90"));
    }

    #[test]
    fn generador() {
        let a = generar(20, true);
        assert!(a.len() == 20 && *a != *generar(20, true));
        assert!(generar(64, false).bytes().all(|b| b.is_ascii_alphanumeric()));
    }
}
