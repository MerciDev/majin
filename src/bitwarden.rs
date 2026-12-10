//! Cliente de Bitwarden: entra con correo y contraseña, lee las cuentas, añade nuevas y cambia las que se editan.
//! Nunca borra lo que ya hay. Todo se cifra y descifra aquí; al servidor no llega la contraseña maestra.
use crate::{acceso::{Acceso, credencial}, claves::{Entrada, Secreto, azar}, red};
use aes::cipher::{BlockDecryptMut, BlockEncryptMut, KeyIvInit, block_padding::Pkcs7};
use base64ct::{Base64, Base64UrlUnpadded, Encoding};
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

/// Cifrado (32) y autenticación (32).
type Par = Zeroizing<[u8; 64]>;

/// Lo necesario para volver a entrar sin contraseña; vive cifrado en la caja de Majin.
#[derive(Clone)]
pub struct Sesion {
    pub servidor: String,
    pub correo: String,
    pub aparato: String,
    pub refresco: Secreto,
    /// Clave de la cuenta, en base64.
    pub llave: Secreto,
}

#[derive(Debug, PartialEq)]
pub enum Fallo {
    /// Contraseña o código incorrectos.
    Mal,
    /// Hace falta un código: de la aplicación (0), del correo (1) o de aparato nuevo (9).
    Codigo(u8),
    /// Pide un segundo paso que no se admite, como una llave física.
    Paso,
    /// La cuenta usa un cifrado que no se conoce.
    Formato,
    /// Hay que volver a entrar.
    Caducada,
    Red,
}

pub struct Sincro {
    pub sesion: Sesion,
    pub lista: Vec<Entrada>,
    /// Las pendientes que ya están en Bitwarden.
    pub subidas: Vec<String>,
    /// Alguna no se ha podido subir.
    pub falta: bool,
    /// Algún cambio no se ha podido guardar.
    pub perdido: bool,
}

/// Lo que se cambia de una cuenta; el resto se queda como esté en el servidor.
#[derive(Default)]
pub struct Cambio {
    pub uid: String,
    pub nombre: Option<String>,
    pub webs: Option<Vec<String>>,
    pub usuario: Option<String>,
    pub clave: Option<Secreto>,
    /// Usos de una clave de acceso.
    pub contador: Option<(String, u64)>,
}

impl Sesion {
    pub fn json(&self) -> Value {
        json!({"servidor": self.servidor, "correo": self.correo, "aparato": self.aparato, "refresco": *self.refresco, "llave": *self.llave})
    }

    pub fn leer(v: &Value) -> Option<Self> {
        let t = |k: &str| v[k].as_str().map(String::from);
        Some(Self { servidor: t("servidor")?, correo: t("correo")?, aparato: t("aparato")?, refresco: t("refresco")?.into(), llave: t("llave")?.into() })
    }

    fn par(&self) -> Option<Par> {
        let mut p = Par::new([0; 64]);
        (Base64::decode(self.llave.as_bytes(), &mut *p).ok()?.len() == 64).then_some(p)
    }
}

/// Servidor escrito por el usuario; cifrado siempre, salvo en este equipo.
pub fn servidor(t: &str) -> Option<String> {
    let t = if t.contains("://") { t.trim().to_string() } else { format!("https://{}", t.trim()) };
    let o = crate::claves::origen(&t)?;
    let host = o.split("://").nth(1)?.split(':').next()?;
    // Un servidor propio puede estar en una subcarpeta.
    let carpeta = t.split("://").nth(1)?.split_once('/').map_or("", |p| p.1).trim_end_matches('/');
    let limpia = carpeta.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_./".contains(&b)) && !carpeta.contains("..");
    ((o.starts_with("https://") || ["127.0.0.1", "localhost"].contains(&host)) && limpia)
        .then(|| if carpeta.is_empty() { o } else { format!("{o}/{carpeta}") })
}

fn direccion(servidor: &str, parte: &str, ruta: &str) -> String {
    match servidor {
        "https://bitwarden.com" | "https://vault.bitwarden.com" => format!("https://{parte}.bitwarden.com{ruta}"),
        "https://bitwarden.eu" | "https://vault.bitwarden.eu" => format!("https://{parte}.bitwarden.eu{ruta}"),
        s => format!("{s}/{parte}{ruta}"),
    }
}

/// Los servidores antiguos empiezan los nombres con mayúscula.
fn de<'a>(v: &'a Value, k: &str) -> &'a Value {
    if !v[k].is_null() {
        return &v[k];
    }
    let mut g = k.to_string();
    g[..1].make_ascii_uppercase();
    &v[g.as_str()]
}

fn pedir(url: &str, cuerpo: Option<(&str, &[u8])>, mas: &[(&str, &str)]) -> Result<(u32, Value), Fallo> {
    pedir_con(if cuerpo.is_some() { "POST" } else { "GET" }, url, cuerpo, mas)
}

fn pedir_con(metodo: &str, url: &str, cuerpo: Option<(&str, &[u8])>, mas: &[(&str, &str)]) -> Result<(u32, Value), Fallo> {
    let mut cabeceras = vec![("Accept", "application/json"), ("Bitwarden-Client-Name", "cli"), ("Bitwarden-Client-Version", "2024.12.0"), ("Device-Type", "23")];
    cabeceras.extend(cuerpo.map(|c| ("Content-Type", c.0)));
    cabeceras.extend(mas);
    let (codigo, d) = red::pedir(metodo, url, cuerpo.map(|c| c.1), &cabeceras).ok_or(Fallo::Red)?;
    Ok((codigo, serde_json::from_slice(&Zeroizing::new(d)).unwrap_or_default()))
}

const JSON: &str = "application/json; charset=utf-8";

fn formulario(pares: &[(&str, &str)]) -> Zeroizing<String> {
    let escapar = |t: &str| t.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>();
    Zeroizing::new(pares.iter().map(|(k, v)| format!("{k}={}", escapar(v))).collect::<Vec<_>>().join("&"))
}

fn derivar(clave: &str, sal: &str, kdf: &Value) -> Option<Zeroizing<[u8; 32]>> {
    let n = |k: &str| de(kdf, k).as_u64().unwrap_or(0);
    let vueltas = n("kdfIterations");
    let mut k = Zeroizing::new([0; 32]);
    // Un servidor falso podría pedir pocas vueltas para adivinar la contraseña después.
    match de(kdf, "kdf").as_u64()? {
        0 if (5_000..=5_000_000).contains(&vueltas) => pbkdf2::pbkdf2_hmac::<Sha256>(clave.as_bytes(), sal.as_bytes(), vueltas as u32, &mut *k),
        1 if (2..=20).contains(&vueltas) && (15..=1024).contains(&n("kdfMemory")) && (1..=16).contains(&n("kdfParallelism")) => {
            let p = argon2::Params::new(n("kdfMemory") as u32 * 1024, vueltas as u32, n("kdfParallelism") as u32, Some(32)).ok()?;
            argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, p).hash_password_into(clave.as_bytes(), &Sha256::digest(sal), &mut *k).ok()?;
        }
        _ => return None,
    }
    Some(k)
}

/// Lo único de la contraseña que ve el servidor.
fn huella(maestra: &[u8; 32], clave: &str) -> Secreto {
    let mut h = Zeroizing::new([0; 32]);
    pbkdf2::pbkdf2_hmac::<Sha256>(maestra, clave.as_bytes(), 1, &mut *h);
    Zeroizing::new(Base64::encode_string(&*h))
}

fn estirar(maestra: &[u8; 32]) -> Option<Par> {
    let h = hkdf::Hkdf::<Sha256>::from_prk(maestra).ok()?;
    let mut p = Par::new([0; 64]);
    h.expand(b"enc", &mut p[..32]).ok()?;
    h.expand(b"mac", &mut p[32..]).ok()?;
    Some(p)
}

fn firma(p: &Par, iv: &[u8], d: &[u8]) -> Hmac<Sha256> {
    <Hmac<Sha256> as Mac>::new_from_slice(&p[32..]).expect("clave").chain_update(iv).chain_update(d)
}

/// Solo el formato autenticado: sin firma, el servidor podría cambiar lo cifrado.
fn descifrar(p: &Par, t: &str) -> Option<Zeroizing<Vec<u8>>> {
    let l: Vec<Vec<u8>> = t.strip_prefix("2.")?.split('|').map(|x| Base64::decode_vec(x).ok()).collect::<Option<_>>()?;
    let [iv, d, mac] = &l[..] else { return None };
    firma(p, iv, d).verify_slice(mac).ok()?;
    cbc::Decryptor::<aes::Aes256>::new_from_slices(&p[..32], iv).ok()?.decrypt_padded_vec_mut::<Pkcs7>(d).ok().map(Zeroizing::new)
}

fn cifrar(p: &Par, t: &str) -> String {
    let iv = azar::<16>();
    let d = cbc::Encryptor::<aes::Aes256>::new_from_slices(&p[..32], &iv).expect("clave").encrypt_padded_vec_mut::<Pkcs7>(t.as_bytes());
    let mac = firma(p, &iv, &d).finalize().into_bytes();
    format!("2.{}|{}|{}", Base64::encode_string(&iv), Base64::encode_string(&d), Base64::encode_string(&mac))
}

fn como_par(d: &[u8]) -> Option<Par> {
    let mut p = Par::new([0; 64]);
    (d.len() == 64).then(|| p.copy_from_slice(d))?;
    Some(p)
}

pub fn aparato_nuevo() -> String {
    let mut b = azar::<16>();
    (b[6], b[8]) = (b[6] & 0x0f | 0x40, b[8] & 0x3f | 0x80);
    let h: String = b.iter().map(|b| format!("{b:02x}")).collect();
    [&h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..]].join("-")
}

/// `codigo`: de qué tipo es y lo que ha escrito el usuario.
pub fn entrar(servidor: &str, correo: &str, clave: &str, aparato: &str, codigo: Option<(u8, &str)>) -> Result<Sesion, Fallo> {
    let correo = correo.trim().to_lowercase();
    let (c, kdf) = pedir(&direccion(servidor, "identity", "/accounts/prelogin"), Some((JSON, json!({"email": correo}).to_string().as_bytes())), &[])?;
    if c != 200 {
        return Err(Fallo::Red);
    }
    let sal = de(&kdf, "salt").as_str().unwrap_or(&correo).to_string();
    let maestra = derivar(clave, &sal, &kdf).ok_or(Fallo::Formato)?;
    let hash = huella(&maestra, clave);
    let mut pares = vec![
        ("grant_type", "password"), ("username", &correo), ("password", &hash), ("scope", "api offline_access"), ("client_id", "cli"),
        ("deviceType", "23"), ("deviceIdentifier", aparato), ("deviceName", "Majin"),
    ];
    let tipo = codigo.map(|c| c.0.to_string()).unwrap_or_default();
    match codigo {
        Some((9, t)) => pares.push(("newDeviceOtp", t.trim())),
        Some((_, t)) => pares.extend([("twoFactorToken", t.trim()), ("twoFactorProvider", &tipo), ("twoFactorRemember", "0")]),
        None => {}
    }
    let quien = Base64UrlUnpadded::encode_string(correo.as_bytes());
    let f = formulario(&pares);
    let (c, r) = pedir(&direccion(servidor, "identity", "/connect/token"), Some(("application/x-www-form-urlencoded; charset=utf-8", f.as_bytes())), &[("Auth-Email", &quien)])?;
    if c != 200 {
        let pasos: Vec<u64> = de(&r, "twoFactorProviders").as_array().into_iter().flatten().filter_map(|p| p.as_u64().or_else(|| p.as_str()?.parse().ok())).collect();
        if pasos.contains(&0) {
            return Err(Fallo::Codigo(0));
        } else if pasos.contains(&1) {
            let m = Zeroizing::new(json!({"email": correo, "masterPasswordHash": *hash, "deviceIdentifier": aparato}).to_string());
            pedir(&direccion(servidor, "api", "/two-factor/send-email-login"), Some((JSON, m.as_bytes())), &[("Auth-Email", &quien)])?;
            return Err(Fallo::Codigo(1));
        } else if !pasos.is_empty() {
            return Err(Fallo::Paso);
        }
        let aviso = de(de(&r, "errorModel"), "message").as_str().unwrap_or("").to_lowercase();
        return Err(if aviso == "new device verification required" { Fallo::Codigo(9) } else if c == 400 || c == 401 { Fallo::Mal } else { Fallo::Red });
    }
    let envuelta = de(&r, "key").as_str().or_else(|| de(de(de(&r, "userDecryptionOptions"), "masterPasswordUnlock"), "masterKeyEncryptedUserKey").as_str());
    let llave = envuelta.zip(estirar(&maestra)).and_then(|(e, p)| descifrar(&p, e)).and_then(|d| como_par(&d)).ok_or(Fallo::Formato)?;
    Ok(Sesion {
        servidor: servidor.into(),
        correo,
        aparato: aparato.into(),
        refresco: r["refresh_token"].as_str().ok_or(Fallo::Formato)?.to_string().into(),
        llave: Base64::encode_string(&*llave).into(),
    })
}

fn renovar(s: &mut Sesion) -> Result<Secreto, Fallo> {
    let f = formulario(&[("grant_type", "refresh_token"), ("client_id", "cli"), ("refresh_token", &s.refresco)]);
    let (c, r) = pedir(&direccion(&s.servidor, "identity", "/connect/token"), Some(("application/x-www-form-urlencoded; charset=utf-8", f.as_bytes())), &[])?;
    match c {
        200 => {}
        400 | 401 => return Err(Fallo::Caducada),
        _ => return Err(Fallo::Red),
    }
    if let Some(t) = r["refresh_token"].as_str() {
        s.refresco = t.to_string().into();
    }
    Ok(Zeroizing::new(format!("Bearer {}", r["access_token"].as_str().ok_or(Fallo::Red)?)))
}

/// Clave con la que está cifrada una cuenta: la suya, si la tiene, o la general.
fn suya(p: &Par, c: &Value) -> Option<Par> {
    match de(c, "key").as_str() {
        Some(k) => como_par(&descifrar(p, k)?),
        None => Some(p.clone()),
    }
}

fn claro(p: &Par, v: &Value) -> Option<Secreto> {
    descifrar(p, v.as_str()?).and_then(|d| std::str::from_utf8(&d).ok().map(|t| Zeroizing::new(t.to_string())))
}

/// Origen de una dirección guardada. En «match», 4 es una expresión regular y 5, nunca.
fn web(p: &Par, u: &Value) -> Option<String> {
    let t = claro(p, de(u, "uri")).filter(|_| de(u, "match").as_u64().unwrap_or(0) < 4)?;
    crate::claves::origen(&if t.contains("://") { t.to_string() } else { format!("https://{}", *t) })
}

/// Una cuenta de acceso propia; nada si es de otro tipo, de una empresa, está borrada o pide confirmar la contraseña.
fn cuenta(p: &Par, c: &Value) -> Option<Entrada> {
    let fuera = de(c, "type") != 1 || ["organizationId", "deletedDate", "archivedDate"].iter().any(|k| !de(c, k).is_null()) || de(c, "reprompt").as_u64().unwrap_or(0) != 0;
    if fuera {
        return None;
    }
    let p = &suya(p, c)?;
    let claro = |v: &Value| claro(p, v);
    let l = de(c, "login");
    let uris = de(l, "uris").as_array().cloned().unwrap_or_default();
    Some(Entrada {
        uid: format!("bw:{}", de(c, "id").as_str()?),
        nombre: claro(de(c, "name"))?.to_string(),
        webs: uris.iter().filter_map(|u| web(p, u)).collect(),
        usuario: claro(de(l, "username")).map(|t| t.to_string()).unwrap_or_default(),
        clave: claro(de(l, "password")).unwrap_or_default(),
        subir: false,
        accesos: de(l, "fido2Credentials").as_array().into_iter().flatten().filter_map(|a| {
            let t = |k: &str| claro(de(a, k));
            (*t("keyCurve")? == "P-256").then_some(())?;
            Some(Acceso {
                id: credencial(&t("credentialId")?)?,
                rp: t("rpId")?.to_ascii_lowercase(),
                usuario: t("userName").or_else(|| t("userDisplayName")).map(|t| t.to_string()).unwrap_or_default(),
                asa: t("userHandle").map(|t| t.trim_end_matches('=').to_string()).unwrap_or_default(),
                llave: t("keyValue")?,
                contador: t("counter").and_then(|t| t.parse().ok()).unwrap_or(0),
                visible: t("discoverable").is_some_and(|t| *t == "true"),
            })
        }).collect(),
    })
}

fn uri(p: &Par, w: &str) -> Value {
    json!({"uri": cifrar(p, w), "uriChecksum": cifrar(p, &Base64::encode_string(&Sha256::digest(w))), "match": null})
}

/// Con la primera letra de cada nombre en minúscula, como los servidores actuales.
fn actual(v: &Value) -> Value {
    match v {
        Value::Object(o) => o.iter().map(|(k, v)| (k.chars().take(1).flat_map(char::to_lowercase).chain(k.chars().skip(1)).collect::<String>(), actual(v))).collect::<serde_json::Map<_, _>>().into(),
        Value::Array(l) => l.iter().map(actual).collect(),
        _ => v.clone(),
    }
}

/// La cuenta entera, tal como está en el servidor, con el cambio puesto: lo que no se envía se borra.
fn cambiada(p: &Par, c: &Value, x: &Cambio, ahora: &str) -> Option<Value> {
    cuenta(p, c)?;
    let p = &suya(p, c)?;
    let c = actual(c);
    let mut r = json!({"organizationId": null, "lastKnownRevisionDate": c["revisionDate"]});
    for k in ["type", "folderId", "favorite", "reprompt", "key", "name", "notes", "fields", "passwordHistory", "login"] {
        r[k] = c[k].clone();
    }
    let cifra = |t: &str| if t.is_empty() { Value::Null } else { json!(cifrar(p, t)) };
    if let Some(n) = x.nombre.as_ref().filter(|n| !n.is_empty()) {
        r["name"] = cifra(n);
    }
    let l = r["login"].as_object_mut()?;
    // Repite la primera dirección: al enviarla, saldría dos veces.
    l.remove("uri");
    if let Some(u) = &x.usuario {
        l.insert("username".into(), cifra(u));
    }
    if let Some(webs) = &x.webs {
        // Se conservan enteras las que siguen y las que aquí no se enseñan.
        let mut uris: Vec<Value> = l.get("uris").and_then(Value::as_array).into_iter().flatten().filter(|u| web(p, u).is_none_or(|w| webs.contains(&w))).cloned().collect();
        let faltan: Vec<Value> = webs.iter().filter(|w| !uris.iter().any(|u| web(p, u).as_ref() == Some(w))).map(|w| uri(p, w)).collect();
        uris.extend(faltan);
        l.insert("uris".into(), json!(uris));
    }
    if let Some((id, n)) = &x.contador {
        let a = l.get_mut("fido2Credentials")?.as_array_mut()?.iter_mut().find(|a| claro(p, &a["credentialId"]).and_then(|t| credencial(&t)).as_ref() == Some(id))?;
        a["counter"] = json!(cifrar(p, &n.to_string()));
    }
    if let Some(k) = &x.clave {
        let vieja = l.insert("password".into(), cifra(k)).filter(Value::is_string);
        l.insert("passwordRevisionDate".into(), json!(ahora));
        if let Some(v) = vieja {
            let mut antes = r["passwordHistory"].as_array().cloned().unwrap_or_default();
            antes.insert(0, json!({"password": v, "lastUsedDate": ahora}));
            antes.truncate(5);
            r["passwordHistory"] = json!(antes);
        }
    }
    Some(r)
}

/// Fecha en formato ISO, en hora universal, a partir de los milisegundos desde 1970.
fn fecha(ms: u64) -> String {
    let (s, dias) = (ms / 1000 % 86400, ms / 86_400_000 + 719_468);
    // Años que empiezan en marzo: el día de más queda al final.
    let era = dias / 146_097;
    let d = dias % 146_097;
    let a = (d - d / 1460 + d / 36_524 - d / 146_096) / 365;
    let d = d - (365 * a + a / 4 - a / 100);
    let m = (5 * d + 2) / 153;
    let (dia, mes) = (d - (153 * m + 2) / 5 + 1, if m < 10 { m + 3 } else { m - 9 });
    let ano = era * 400 + a + (mes <= 2) as u64;
    format!("{ano:04}-{mes:02}-{dia:02}T{:02}:{:02}:{:02}.{:03}Z", s / 3600, s / 60 % 60, s % 60, ms % 1000)
}

fn guardar_cambio(s: &Sesion, p: &Par, pase: &str, x: &Cambio) -> Option<()> {
    let id = x.uid.strip_prefix("bw:").filter(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-'))?;
    let url = direccion(&s.servidor, "api", &format!("/ciphers/{id}"));
    let (200, c) = pedir(&url, None, &[("Authorization", pase)]).ok()? else { return None };
    let ahora = fecha(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64);
    let m = cambiada(p, &c, x, &ahora)?.to_string();
    (pedir_con("PUT", &url, Some((JSON, m.as_bytes())), &[("Authorization", pase)]).ok()?.0 == 200).then_some(())
}

fn nueva(p: &Par, e: &Entrada) -> Value {
    let c = |t: &str| if t.is_empty() { Value::Null } else { json!(cifrar(p, t)) };
    let uris: Vec<Value> = e.webs.iter().map(|w| uri(p, w)).collect();
    json!({
        "type": 1, "name": c(&e.nombre), "notes": null, "favorite": false, "reprompt": 0, "folderId": null, "organizationId": null,
        "login": {"username": c(&e.usuario), "password": c(&e.clave), "totp": null, "uris": uris},
    })
}

/// Guarda los cambios, trae las cuentas y sube las pendientes.
pub fn sincronizar(mut s: Sesion, pendientes: Vec<Entrada>, cambios: Vec<Cambio>) -> Result<Sincro, (Fallo, Sesion)> {
    let r = (|| {
        let pase = renovar(&mut s)?;
        let p = s.par().ok_or(Fallo::Formato)?;
        let perdido = cambios.iter().filter(|x| guardar_cambio(&s, &p, &pase, x).is_none()).count() > 0;
        let (c, r) = pedir(&direccion(&s.servidor, "api", "/sync?excludeDomains=true"), None, &[("Authorization", &pase)])?;
        let todas = de(&r, "ciphers").as_array().filter(|_| c == 200).ok_or(if c == 401 { Fallo::Caducada } else { Fallo::Red })?;
        let mut lista: Vec<Entrada> = todas.iter().filter_map(|c| cuenta(&p, c)).collect();
        // Si ninguna se entiende, la clave de la cuenta ha cambiado.
        if lista.is_empty() && todas.iter().any(|c| de(c, "organizationId").is_null() && de(c, "name").as_str().is_some_and(|n| n.starts_with("2.")) && de(c, "key").is_null() && descifrar(&p, de(c, "name").as_str().unwrap_or("")).is_none()) {
            return Err(Fallo::Caducada);
        }
        let (mut subidas, mut falta) = (vec![], false);
        for e in pendientes {
            // Puede haber llegado aunque se cortara la respuesta.
            if lista.iter().any(|x| x.igual(&e)) {
                subidas.push(e.uid);
                continue;
            }
            let m = nueva(&p, &e).to_string();
            match pedir(&direccion(&s.servidor, "api", "/ciphers"), Some((JSON, m.as_bytes())), &[("Authorization", &pase)]) {
                Ok((200, r)) if de(&r, "id").is_string() => {
                    subidas.push(e.uid.clone());
                    lista.push(Entrada { uid: format!("bw:{}", de(&r, "id").as_str().unwrap_or("")), subir: false, ..e });
                }
                _ => falta = true,
            }
        }
        lista.sort_by_key(|e| e.nombre.to_lowercase());
        Ok((lista, subidas, falta, perdido))
    })();
    match r {
        Ok((lista, subidas, falta, perdido)) => Ok(Sincro { sesion: s, lista, subidas, falta, perdido }),
        // El pase de refresco ha podido cambiar aunque falle lo demás.
        Err(f) => Err((f, s)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Vectores de las pruebas del SDK oficial de Bitwarden.
    #[test]
    fn huellas_oficiales() {
        let k = json!({"kdf": 0, "kdfIterations": 100_000});
        assert_eq!(*huella(&derivar("asdfasdf", "test@bitwarden.com", &k).unwrap(), "asdfasdf"), "wmyadRMyBZOH7P/a/ucTCbSghKgdzDpPqUnu/DAVtSw=");
        let k = json!({"Kdf": 1, "KdfIterations": 4, "KdfMemory": 32, "KdfParallelism": 2});
        assert_eq!(*huella(&derivar("asdfasdf", "test_salt", &k).unwrap(), "asdfasdf"), "PR6UjYmjmppTYcdyTiNbAhPJuQQOmynKbdEl1oyi/iQ=");
        assert!(derivar("a", "b", &json!({"kdf": 0, "kdfIterations": 1})).is_none());
    }

    #[test]
    fn cifrado() {
        let p = Par::new(azar());
        let t = cifrar(&p, "ñandú 🔑");
        assert_eq!(std::str::from_utf8(&descifrar(&p, &t).unwrap()).unwrap(), "ñandú 🔑");
        let malo = t.replacen("2.", "0.", 1);
        assert!(descifrar(&p, &malo).is_none() && descifrar(&Par::new(azar()), &t).is_none() && descifrar(&p, "2.a|b").is_none());
        let i = t.find('|').unwrap() + 1;
        let otra = if &t[i..=i] == "A" { "B" } else { "A" };
        assert!(descifrar(&p, &format!("{}{otra}{}", &t[..i], &t[i + 1..])).is_none());
    }

    #[test]
    fn fechas() {
        assert_eq!(fecha(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(fecha(951_782_400_000), "2000-02-29T00:00:00.000Z");
        assert_eq!(fecha(1_798_761_599_999), "2026-12-31T23:59:59.999Z");
        assert_eq!(fecha(1_709_251_200_000), "2024-03-01T00:00:00.000Z");
    }

    #[test]
    fn cambiar_sin_perder_nada() {
        let (p, k) = (Par::new(azar()), Par::new(azar()));
        let t = |t: &str| json!(cifrar(&k, t));
        let llave = {
            let iv = azar::<16>();
            let d = cbc::Encryptor::<aes::Aes256>::new_from_slices(&p[..32], &iv).unwrap().encrypt_padded_vec_mut::<Pkcs7>(&k[..]);
            format!("2.{}|{}|{}", Base64::encode_string(&iv), Base64::encode_string(&d), Base64::encode_string(&firma(&p, &iv, &d).finalize().into_bytes()))
        };
        let c = json!({
            "Id": "ab-1", "Type": 1, "Key": llave, "Name": t("Uno"), "Notes": t("nota"), "FolderId": "f", "Favorite": true, "RevisionDate": "2026-01-01T00:00:00Z", "Fields": [{"Type": 0, "Name": t("x")}],
            "Login": {"Uri": t("https://a.com/entrar"), "Username": t("ana"), "Password": t("vieja"), "Totp": t("otp"),
                "Uris": [{"Uri": t("https://a.com/entrar"), "Match": 3}, {"Uri": t("androidapp://a"), "Match": null}, {"Uri": t("b.com"), "Match": null}],
                "Fido2Credentials": [{"CredentialId": t("00010203-0405-0607-0809-0a0b0c0d0e0f"), "KeyCurve": t("P-256"), "KeyValue": t("k"), "RpId": t("a.com"), "Counter": t("4"), "Discoverable": t("true"), "UserName": t("ana")}]},
        });
        let e = cuenta(&p, &c).unwrap();
        assert!(e.webs == ["https://a.com", "https://b.com"] && e.accesos.len() == 1 && e.accesos[0].contador == 4 && e.accesos[0].visible);
        let x = Cambio { webs: Some(vec!["https://a.com".into(), "https://c.com".into()]), clave: Some("nueva".to_string().into()), contador: Some((e.accesos[0].id.clone(), 5)), ..Default::default() };
        let r = cambiada(&p, &c, &x, "hoy").unwrap();
        let lee = |v: &Value| claro(&k, v).unwrap().to_string();
        let l = &r["login"];
        assert!(r["name"] == c["Name"] && r["notes"] == c["Notes"] && r["folderId"] == "f" && r["favorite"] == true && r["key"] == c["Key"] && r["fields"][0]["name"] == c["Fields"][0]["Name"]);
        assert!(r["lastKnownRevisionDate"] == c["RevisionDate"] && l["totp"] == c["Login"]["Totp"] && l["username"] == c["Login"]["Username"] && l.get("uri").is_none());
        assert_eq!(l["uris"].as_array().unwrap().iter().map(|u| lee(&u["uri"])).collect::<Vec<_>>(), ["https://a.com/entrar", "androidapp://a", "https://c.com"]);
        assert!(l["uris"][0]["match"] == 3 && lee(&l["password"]) == "nueva" && lee(&r["passwordHistory"][0]["password"]) == "vieja");
        assert!(lee(&l["fido2Credentials"][0]["counter"]) == "5" && lee(&l["fido2Credentials"][0]["keyValue"]) == "k");
        // Las de empresa no se tocan.
        let mut ajena = c.clone();
        ajena["OrganizationId"] = json!("o");
        assert!(cambiada(&p, &ajena, &x, "hoy").is_none());
    }

    // cargo test -- --ignored: pregunta a los servidores de verdad cómo derivar la clave de un correo inventado.
    #[test]
    #[ignore]
    fn en_linea() {
        for s in ["https://bitwarden.com", "https://bitwarden.eu"] {
            let (c, r) = pedir(&direccion(s, "identity", "/accounts/prelogin"), Some((JSON, br#"{"email":"nadie@example.com"}"#)), &[]).unwrap();
            println!("{s} {c} {r}");
            assert!(c == 200 && derivar("a", "nadie@example.com", &r).is_some());
        }
        // Certificados caducado, de otro sitio y sin autoridad.
        for malo in ["expired", "wrong.host", "self-signed"] {
            assert!(red::pedir("GET", &format!("https://{malo}.badssl.com/"), None, &[]).is_none(), "{malo}");
        }
        assert!(red::pedir("GET", "https://badssl.com/", None, &[]).is_some_and(|r| r.0 == 200));
    }

    #[test]
    fn servidores() {
        assert_eq!(servidor("bitwarden.eu").as_deref(), Some("https://bitwarden.eu"));
        assert_eq!(servidor("https://casa.es:8443/bw/").as_deref(), Some("https://casa.es:8443/bw"));
        assert!(servidor("http://casa.es").is_none() && servidor("").is_none() && servidor("a.es/../x?y").is_none());
        assert!(servidor("http://127.0.0.1:90").is_some() && servidor("http://127.0.0.1.casa.es").is_none());
        assert_eq!(direccion("https://bitwarden.eu", "api", "/sync"), "https://api.bitwarden.eu/sync");
    }
}
