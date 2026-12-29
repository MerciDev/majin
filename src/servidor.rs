//! La cuenta de sincronización, en Supabase. Solo recibe el correo, una clave derivada de la contraseña y archivos ya cifrados.
use crate::{claves, red};
use serde_json::{Value, json};
use std::time::{SystemTime, UNIX_EPOCH};
use zeroize::Zeroizing;

const URL: &str = "https://krdsvjvruimkspxqfola.supabase.co";
/// Es pública: lo que protege cada cuenta son los permisos de la tabla.
const PUBLICA: &str = "sb_publishable_kMcpT1kYZ441B6gmeB44rw_X7k7LQ49";
/// El mismo tope que la tabla.
const TOPE: usize = 4 << 20;

type R<T> = Result<T, &'static str>;

#[derive(Clone, Default, PartialEq)]
pub struct Sesion {
    pub correo: String,
    acceso: Zeroizing<String>,
    caduca: u64,
    /// Cambia cada vez que se usa. Vacío: hay que volver a entrar.
    refresco: Zeroizing<String>,
}

pub struct Fila {
    pub id: String,
    pub cambiado: String,
    pub archivo: Value,
}

fn ahora() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Para probar contra otro servidor; en la aplicación publicada no se puede cambiar.
fn sitio() -> String {
    if cfg!(debug_assertions) { std::env::var("MAJIN_SERVIDOR").ok() } else { None }.unwrap_or_else(|| URL.into())
}

fn pedir(metodo: &str, ruta: &str, cuerpo: Option<Value>, acceso: Option<&str>) -> R<(u32, Value)> {
    let cuerpo = cuerpo.map(|c| Zeroizing::new(c.to_string()));
    let permiso = acceso.map(|a| Zeroizing::new(format!("Bearer {a}")));
    let mut cabeceras = vec![("apikey", PUBLICA), ("Content-Type", "application/json"), ("Prefer", "resolution=merge-duplicates,return=representation")];
    cabeceras.extend(permiso.as_ref().map(|p| ("Authorization", p.as_str())));
    let (codigo, d) = red::pedir(metodo, &format!("{}{ruta}", sitio()), cuerpo.as_ref().map(|c| c.as_bytes()), &cabeceras).ok_or("red")?;
    if codigo == 429 {
        return Err("muchas");
    }
    // Un proyecto en pausa o caído no es que la cuenta esté mal.
    if codigo == 0 || codigo >= 500 {
        return Err("red");
    }
    Ok((codigo, serde_json::from_slice(&d).unwrap_or(Value::Null)))
}

impl Sesion {
    pub fn leer(v: &Value) -> Option<Self> {
        let t = |k: &str| v[k].as_str().map(str::to_string);
        Some(Self { correo: t("correo")?, acceso: t("acceso")?.into(), caduca: v["caduca"].as_u64()?, refresco: t("refresco")?.into() })
    }

    pub fn json(&self) -> Value {
        json!({"correo": self.correo, "acceso": *self.acceso, "caduca": self.caduca, "refresco": *self.refresco})
    }

    fn nueva(correo: &str, v: &Value) -> Option<Self> {
        let (acceso, refresco) = (v["access_token"].as_str()?, v["refresh_token"].as_str()?);
        let caduca = ahora() + v["expires_in"].as_u64().unwrap_or(3600).saturating_sub(60);
        Some(Self { correo: correo.into(), acceso: acceso.to_string().into(), caduca, refresco: refresco.to_string().into() })
    }

    pub fn entrar(correo: &str, clave: &str, crear: bool) -> R<Self> {
        let correo = correo.trim().to_lowercase();
        let clave = claves::para_servidor(&correo, clave).ok_or("red")?;
        let ruta = if crear { "/auth/v1/signup" } else { "/auth/v1/token?grant_type=password" };
        let (codigo, v) = pedir("POST", ruta, Some(json!({"email": correo, "password": *clave})), None)?;
        match v["error_code"].as_str().or(v["code"].as_str()).unwrap_or("") {
            _ if codigo < 300 => Self::nueva(&correo, &v).ok_or("confirmar"),
            "invalid_credentials" | "invalid_grant" => Err("mal"),
            "user_already_exists" | "email_exists" => Err("existe"),
            "email_not_confirmed" => Err("confirmar"),
            "email_address_invalid" | "validation_failed" => Err("correo"),
            _ => Err("red"),
        }
    }

    pub fn caducada(&self) -> bool {
        self.refresco.is_empty()
    }

    fn renovar(&mut self) -> R<()> {
        if self.caducada() {
            return Err("sesion");
        }
        let (codigo, v) = pedir("POST", "/auth/v1/token?grant_type=refresh_token", Some(json!({"refresh_token": *self.refresco})), None)?;
        match Self::nueva(&self.correo, &v).filter(|_| codigo < 300) {
            Some(s) => *self = s,
            // La clave pública equivocada no dice nada de la sesión.
            None if v["error_code"].is_string() || v["error"] == "invalid_grant" => {
                self.refresco = Default::default();
                return Err("sesion");
            }
            None => return Err("red"),
        }
        Ok(())
    }

    /// Una petición a la tabla, con la sesión al día.
    fn tabla(&mut self, metodo: &str, filtro: &str, cuerpo: Option<Value>) -> R<Vec<Value>> {
        let mut renovada = ahora() >= self.caduca;
        if renovada {
            self.renovar()?;
        }
        loop {
            let (codigo, v) = pedir(metodo, &format!("/rest/v1/equipos?{filtro}"), cuerpo.clone(), Some(&self.acceso))?;
            match v {
                Value::Array(l) if codigo < 300 => return Ok(l),
                _ if codigo == 401 && !renovada => {
                    renovada = true;
                    self.renovar()?;
                }
                v if v["message"] == "demasiados equipos" => return Err("equipos"),
                _ => return Err("red"),
            }
        }
    }

    /// Qué hay y cuándo cambió.
    pub fn lista(&mut self) -> R<Vec<(String, String)>> {
        Ok(self.tabla("GET", "select=equipo,cambiado", None)?.iter().filter_map(fila).collect())
    }

    pub fn bajar(&mut self, ids: &[String]) -> R<Vec<Fila>> {
        let ids: Vec<String> = ids.iter().filter(|i| i.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')).cloned().collect();
        if ids.is_empty() {
            return Ok(vec![]);
        }
        let l = self.tabla("GET", &format!("select=equipo,cambiado,archivo&equipo=in.({})", ids.join(",")), None)?;
        Ok(l.iter().filter_map(|x| {
            let (id, cambiado) = fila(x)?;
            Some(Fila { id, cambiado, archivo: x["archivo"].as_str().and_then(|t| serde_json::from_str(t).ok()).unwrap_or(Value::Null) })
        }).collect())
    }

    /// Devuelve cuándo ha quedado guardado.
    pub fn guardar(&mut self, id: &str, archivo: &Value) -> R<String> {
        let archivo = archivo.to_string();
        if archivo.len() > TOPE {
            return Err("grande");
        }
        let l = self.tabla("POST", "on_conflict=usuario,equipo&select=equipo,cambiado", Some(json!([{"equipo": id, "archivo": archivo}])))?;
        l.first().and_then(fila).map(|x| x.1).ok_or("red")
    }

    pub fn borrar(&mut self, ids: &[String]) -> R<()> {
        self.tabla("DELETE", &format!("equipo=in.({})&select=equipo,cambiado", ids.join(",")), None).map(|_| ())
    }

    pub fn salir(&self) {
        let _ = pedir("POST", "/auth/v1/logout?scope=local", None, Some(&self.acceso));
    }
}

fn fila(x: &Value) -> Option<(String, String)> {
    Some((x["equipo"].as_str()?.into(), x["cambiado"].as_str()?.into()))
}
