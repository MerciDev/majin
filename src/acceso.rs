//! Claves de acceso (WebAuthn) guardadas en Bitwarden: comprueba la web y firma. La clave privada no sale de aquí.
use crate::claves::Secreto;
use base64ct::{Base64UrlUnpadded, Encoding};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use windows::Win32::Security::Cryptography::{
    BCRYPT_ECCPRIVATE_BLOB, BCRYPT_ECDSA_P256_ALG_HANDLE, BCRYPT_ECDSA_PRIVATE_P256_MAGIC, BCRYPT_FLAGS, BCRYPT_KEY_HANDLE, BCryptDestroyKey, BCryptImportKeyPair, BCryptSignHash,
};
use zeroize::Zeroizing;

/// Presencia y verificación del usuario (la caja se abre con contraseña o PIN), y clave con copia en la nube.
const MARCAS: u8 = 0x01 | 0x04 | 0x08 | 0x10;
const P256: [u8; 10] = [0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07];

/// Los binarios, en base64 para direcciones.
#[derive(Clone)]
pub struct Acceso {
    pub id: String,
    /// Dominio al que pertenece.
    pub rp: String,
    pub usuario: String,
    /// Cómo llama la web al usuario.
    pub asa: String,
    pub llave: Secreto,
    /// Cero si no lleva la cuenta de los usos.
    pub contador: u64,
    /// Sirve sin que la web diga cuál quiere.
    pub visible: bool,
}

/// Lo que ha pedido una página.
pub struct Peticion {
    pub n: u64,
    pub origen: String,
    rp: String,
    reto: String,
    permitidas: Vec<String>,
    /// Abre el menú; si no, espera a que el usuario lo abra desde el campo.
    pub modal: bool,
}

fn de64(t: &str) -> Option<Vec<u8>> {
    Base64UrlUnpadded::decode_vec(t.trim_end_matches('=')).ok()
}

/// Identificador tal como lo guarda Bitwarden: un GUID, o base64 con prefijo.
pub fn credencial(t: &str) -> Option<String> {
    if let Some(b) = t.strip_prefix("b64.") {
        return de64(b).map(|b| Base64UrlUnpadded::encode_string(&b));
    }
    let h = t.replace('-', "");
    if h.len() != 32 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let b: Vec<u8> = (0..16).filter_map(|i| u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).ok()).collect();
    Some(Base64UrlUnpadded::encode_string(&b))
}

/// Una web solo puede pedir claves de su dominio o de uno por encima.
fn permitido(origen: &str, rp: &str) -> bool {
    let Some((protocolo, sitio)) = origen.split_once("://") else { return false };
    let host = sitio.split(':').next().unwrap_or("");
    let suyo = host == rp || host.strip_suffix(rp).is_some_and(|r| r.ends_with('.'));
    let local = host == "localhost" || host.ends_with(".localhost");
    suyo && (local || (protocolo == "https" && rp.contains('.') && !rp.starts_with('.')))
}

impl Peticion {
    /// `origen` lo dice el motor; lo demás, la página.
    pub fn leer(origen: String, v: &Value) -> Option<Self> {
        let (rp, reto) = (v["rp"].as_str()?.to_ascii_lowercase(), v["reto"].as_str()?.to_string());
        let bien = permitido(&origen, &rp) && !reto.is_empty() && !reto.contains('=') && de64(&reto).is_some();
        let permitidas = v["permitidas"].as_array()?.iter().filter_map(|p| p.as_str().map(String::from)).collect();
        bien.then(|| Self { n: v["n"].as_u64().unwrap_or(0), origen, rp, reto, permitidas, modal: v["condicional"] != true })
    }

    pub fn sirve(&self, a: &Acceso) -> bool {
        a.rp == self.rp && if self.permitidas.is_empty() { a.visible } else { self.permitidas.contains(&a.id) }
    }

    /// Respuesta para la página.
    pub fn firmar(&self, a: &Acceso, contador: u64) -> Option<Value> {
        if !self.sirve(a) {
            return None;
        }
        // El orden es el que manda la norma.
        let cliente = format!(r#"{{"type":"webauthn.get","challenge":"{}","origin":"{}","crossOrigin":false}}"#, self.reto, self.origen);
        let mut datos = Sha256::digest(&a.rp).to_vec();
        datos.push(MARCAS);
        datos.extend((contador as u32).to_be_bytes());
        let resumen = Sha256::new().chain_update(&datos).chain_update(Sha256::digest(&cliente)).finalize();
        let firma = firmar(&Zeroizing::new(de64(&a.llave)?), &resumen)?;
        let t = |b: &[u8]| Base64UrlUnpadded::encode_string(b);
        Some(json!({"n": self.n, "id": a.id, "cliente": t(cliente.as_bytes()), "datos": t(&datos), "firma": t(&firma), "asa": a.asa}))
    }
}

impl Acceso {
    pub fn json(&self) -> Value {
        json!({"id": self.id, "rp": self.rp, "usuario": self.usuario, "asa": self.asa, "llave": *self.llave, "contador": self.contador, "visible": self.visible})
    }

    pub fn leer(v: &Value) -> Option<Self> {
        let t = |k: &str| v[k].as_str().map(String::from);
        Some(Self { id: t("id")?, rp: t("rp")?, usuario: t("usuario")?, asa: t("asa")?, llave: t("llave")?.into(), contador: v["contador"].as_u64()?, visible: v["visible"] == true })
    }
}

/// Etiqueta, contenido y lo que sigue.
fn der(d: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (etiqueta, largo) = (*d.first()?, *d.get(1)? as usize);
    let (n, inicio) = match largo {
        0..=0x7f => (largo, 2),
        0x81 => (*d.get(2)? as usize, 3),
        0x82 => (((*d.get(2)? as usize) << 8) | *d.get(3)? as usize, 4),
        _ => return None,
    };
    Some((etiqueta, d.get(inicio..inicio + n)?, &d[inicio + n..]))
}

/// X, Y y número secreto de una clave PKCS#8 de la curva P-256.
fn partes(pkcs8: &[u8]) -> Option<Zeroizing<[u8; 96]>> {
    let (0x30, d, _) = der(pkcs8)? else { return None };
    let (0x02, _, d) = der(d)? else { return None };
    let (0x30, curva, d) = der(d)? else { return None };
    curva.ends_with(&P256).then_some(())?;
    let (0x04, d, _) = der(d)? else { return None };
    let (0x30, d, _) = der(d)? else { return None };
    let (0x02, _, d) = der(d)? else { return None };
    let (0x04, secreto, mut resto) = der(d)? else { return None };
    let mut r = Zeroizing::new([0; 96]);
    (secreto.len() == 32).then(|| r[64..].copy_from_slice(secreto))?;
    // La parte pública es opcional; con ceros, Windows la calcula.
    while let Some((etiqueta, c, sigue)) = der(resto) {
        if etiqueta == 0xa1
            && let Some((0x03, [0, 4, punto @ ..], _)) = der(c)
            && punto.len() == 64
        {
            r[..64].copy_from_slice(punto);
        }
        resto = sigue;
    }
    Some(r)
}

fn firmar(pkcs8: &[u8], resumen: &[u8]) -> Option<Vec<u8>> {
    let mut clave = Zeroizing::new(Vec::with_capacity(104));
    clave.extend(BCRYPT_ECDSA_PRIVATE_P256_MAGIC.to_le_bytes());
    clave.extend(32u32.to_le_bytes());
    clave.extend_from_slice(&*partes(pkcs8)?);
    let (mut k, mut firma, mut n) = (BCRYPT_KEY_HANDLE::default(), [0; 64], 0);
    let bien = unsafe {
        BCryptImportKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, None, BCRYPT_ECCPRIVATE_BLOB, &mut k, &clave, 0).ok().ok()?;
        let r = BCryptSignHash(k, None, resumen, Some(&mut firma), &mut n, BCRYPT_FLAGS(0));
        let _ = BCryptDestroyKey(k);
        r.is_ok() && n == 64
    };
    bien.then(|| {
        let numero = |t: &[u8]| {
            let t = &t[t.iter().position(|b| *b != 0).unwrap_or(31)..];
            // Sin un cero delante se leería como negativo.
            let cero = t[0] >= 0x80;
            let mut v = vec![0x02, t.len() as u8 + cero as u8];
            v.extend(cero.then_some(0));
            v.extend(t);
            v
        };
        let l = [numero(&firma[..32]), numero(&firma[32..])].concat();
        [&[0x30, l.len() as u8][..], &l].concat()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Security::Cryptography::{BCRYPT_ECCPUBLIC_BLOB, BCRYPT_ECDSA_PUBLIC_P256_MAGIC, BCryptVerifySignature};

    // Clave creada para esta prueba con Node; no es de nadie.
    const LLAVE: &str = "MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQg-6JURAX-45vxTDjdh2txVyBOntBt4G7143CiWmf9yLWhRANCAASfp92Q-W_5UlEQvYYoyxKpk7JO-UhcF63ZUPPk0YCAca5mLb3jIw4e8Sjn956nBClOhe7vEhH3hQnrdtV0ptgu";
    const PUBLICA: [&str; 2] = ["n6fdkPlv-VJREL2GKMsSqZOyTvlIXBet2VDz5NGAgHE", "rmYtveMjDh7xKOf3nqcEKU6F7u8SEfeFCet21XSm2C4"];

    fn vale(resumen: &[u8], firma: &[u8]) -> bool {
        let (_, l, _) = der(firma).unwrap();
        let (_, r, l) = der(l).unwrap();
        let (_, s, _) = der(l).unwrap();
        let fijo = |n: &[u8]| {
            let n = if n[0] == 0 { &n[1..] } else { n };
            [vec![0; 32 - n.len()], n.to_vec()].concat()
        };
        let [x, y] = PUBLICA.map(|t| de64(t).unwrap());
        let clave = [&BCRYPT_ECDSA_PUBLIC_P256_MAGIC.to_le_bytes()[..], &32u32.to_le_bytes(), &x, &y].concat();
        let mut k = BCRYPT_KEY_HANDLE::default();
        unsafe {
            BCryptImportKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, None, BCRYPT_ECCPUBLIC_BLOB, &mut k, &clave, 0).ok().unwrap();
            BCryptVerifySignature(k, None, resumen, &[fijo(r), fijo(s)].concat(), BCRYPT_FLAGS(0)).is_ok()
        }
    }

    #[test]
    fn firma_con_y_sin_parte_publica() {
        let completa = de64(LLAVE).unwrap();
        let p = partes(&completa).unwrap();
        assert_eq!(&p[..32], &de64(PUBLICA[0]).unwrap()[..]);
        let corta = [&[0x30, 0x41, 2, 1, 0][..], &completa[6..27], &[0x04, 0x27, 0x30, 0x25, 2, 1, 1, 4, 32], &p[64..]].concat();
        for llave in [&completa, &corta] {
            // Varias, para que salgan números que empiezan por cero o por un bit alto.
            for i in 0..300u32 {
                let h = Sha256::digest(i.to_le_bytes());
                let f = firmar(llave, &h).unwrap();
                assert!(vale(&h, &f) && !vale(&Sha256::digest("otra"), &f));
            }
        }
        assert!(firmar(&completa[..60], &[0; 32]).is_none() && firmar(&[], &[0; 32]).is_none());
    }

    #[test]
    fn solo_en_su_web() {
        assert!(permitido("https://a.com", "a.com") && permitido("https://x.a.com:8443", "a.com") && permitido("http://localhost:3000", "localhost"));
        assert!(!permitido("https://mala.com", "a.com") && !permitido("https://a.com", "x.a.com") && !permitido("http://a.com", "a.com"));
        assert!(!permitido("https://a.com", "com.") && !permitido("https://a.com", "com") && !permitido("https://a.com", "") && !permitido("https://a.com.mala.es", "a.com"));
    }

    #[test]
    fn respuesta() {
        let id = credencial("00010203-0405-0607-0809-0a0b0c0d0e0f").unwrap();
        assert_eq!(id, "AAECAwQFBgcICQoLDA0ODw");
        assert_eq!(credencial("b64.AAEC").as_deref(), Some("AAEC"));
        assert!(credencial("nada").is_none() && credencial("ññññññññññññññññ").is_none());
        let mut a = Acceso { id: id.clone(), rp: "a.com".into(), usuario: "ana".into(), asa: "YW5h".into(), llave: LLAVE.to_string().into(), contador: 0, visible: true };
        let pide = |rp: &str, l: &[&str]| Peticion::leer("https://www.a.com".into(), &json!({"n": 3, "rp": rp, "reto": "cmV0bw", "permitidas": l}));
        let p = pide("a.com", &[]).unwrap();
        let r = p.firmar(&a, 7).unwrap();
        let t = |k: &str| de64(r[k].as_str().unwrap()).unwrap();
        assert_eq!(String::from_utf8(t("cliente")).unwrap(), r#"{"type":"webauthn.get","challenge":"cmV0bw","origin":"https://www.a.com","crossOrigin":false}"#);
        assert_eq!((t("datos").len(), t("datos")[32], &t("datos")[33..]), (37, 0x1d, &[0, 0, 0, 7][..]));
        assert!(vale(&Sha256::digest([t("datos"), Sha256::digest(t("cliente")).to_vec()].concat()), &t("firma")));
        // Ni otra web, ni otra clave, ni un reto que se salga del texto.
        assert!(pide("b.com", &[]).is_none() && !pide("a.com", &["AAEC"]).unwrap().sirve(&a) && pide("a.com", &[&id]).unwrap().sirve(&a));
        assert!(Peticion::leer("https://a.com".into(), &json!({"rp": "a.com", "reto": "a\",\"x", "permitidas": []})).is_none());
        a.visible = false;
        assert!(!p.sirve(&a) && pide("a.com", &[&id]).unwrap().sirve(&a));
    }
}
