//! La caja fuerte dentro del navegador: cuándo se bloquea, qué ve la barra y en qué página se rellena.
use crate::{App, Ev, acceso::{Acceso, Peticion}, bitwarden::{self, Cambio, Sesion, Sincro}, claves::{self, Entrada, Fallo, Llave, Secreto}, motor};
use serde_json::{Value, json};
use std::{collections::HashMap, time::Duration};
use zeroize::Zeroizing;

/// Lo que dura una contraseña en el portapapeles.
const COPIADA: Duration = Duration::from_secs(30);

#[derive(Default)]
pub struct Llavero {
    /// Solo mientras está abierta. Lo demás se descifra al usarlo.
    llave: Option<Llave>,
    /// Si hay caja y si tiene PIN.
    pub disco: (bool, bool),
    /// Archivo del que se acaban de importar contraseñas: sigue en claro en el disco.
    importado: Option<std::path::PathBuf>,
    /// Derivar una clave tarda: mientras, no se atiende otra cosa.
    ocupada: bool,
    /// Pestaña y origen para los que se abrió el menú.
    sitio: Option<(u32, String)>,
    /// Turno del portapapeles con lo último copiado.
    copiada: Option<u32>,
    bw: Conexion,
    /// Claves de acceso que esperan las páginas, por pestaña.
    peticiones: HashMap<u32, Peticion>,
}

/// Lo que se enseña de la conexión con Bitwarden.
#[derive(Default)]
struct Conexion {
    correo: Option<String>,
    cuentas: usize,
    pendientes: usize,
    ocupada: bool,
    /// Se ha añadido algo mientras sincronizaba.
    otra: bool,
    /// Los que esperan a enviarse, y si hay alguno de camino.
    cambios: Vec<Cambio>,
    cambiando: bool,
    aviso: &'static str,
    /// El mismo en todos los intentos: el código del correo solo vale para él.
    aparato: String,
}

pub enum Bw {
    Entrar(Result<Sesion, bitwarden::Fallo>),
    /// Con la clave de entonces: la caja ha podido cerrarse mientras.
    Sincro(Llave, Box<Result<Sincro, (bitwarden::Fallo, Sesion)>>),
}

impl App {
    pub fn json_claves(&self) -> Value {
        let l = &self.llavero;
        let b = &l.bw;
        let bw = l.llave.as_ref().map(|_| json!({"correo": b.correo, "cuentas": b.cuentas, "pendientes": b.pendientes, "ocupada": b.ocupada, "aviso": b.aviso}));
        json!({"hay": l.disco.0, "pin": l.disco.1, "abierta": l.llave.is_some(), "bw": bw})
    }

    fn decir_claves(&self, v: Value) {
        if let Some(b) = &self.barra {
            let _ = b.evaluate_script(&format!("window.claves && claves({v})"));
        }
    }

    pub fn mirar_caja(&mut self) {
        self.llavero.disco = claves::estado(&self.datos);
    }

    pub fn cerrar_caja(&mut self) {
        self.llavero.bw.cambios.clear();
        if self.llavero.llave.take().is_some() {
            self.decir_claves(json!({"que": "cerrada"}));
        }
    }

    /// Se bloquea sola al dejar el equipo.
    pub fn vigilar_caja(&mut self) {
        self.mirar_caja();
        if self.llavero.llave.is_some() && (motor::quieto() >= Duration::from_secs(self.cfg.claves_min * 60) || motor::sesion_bloqueada()) {
            self.cerrar_caja();
        }
    }

    /// Deriva la clave en otro hilo; el resultado llega en `Ev::Caja`.
    fn abrir_caja(&mut self, que: &'static str, f: impl FnOnce(&std::path::Path) -> Result<Llave, Fallo> + Send + 'static) {
        if std::mem::replace(&mut self.llavero.ocupada, true) {
            return;
        }
        let (datos, proxy) = (self.datos.clone(), self.proxy.clone());
        std::thread::spawn(move || {
            let _ = proxy.send_event(Ev::Caja(que, f(&datos)));
        });
    }

    pub fn caja_lista(&mut self, que: &str, r: Result<Llave, Fallo>) {
        self.llavero.ocupada = false;
        self.mirar_caja();
        match r {
            Ok(k) => {
                self.llavero.llave = Some(k);
                // El estado antes que la lista.
                self.pintar();
                self.decir_claves(json!({"que": "hecho", "orden": que}));
                // Antes que la lista: puede traer la clave de acceso que se espera.
                if ["abrir", "pin"].contains(&que) {
                    self.sincronizar();
                }
                self.enviar_lista();
                self.avisar_campos();
            }
            Err(Fallo::Mal(n)) => self.decir_claves(json!({"que": "mal", "orden": que, "quedan": n})),
            Err(Fallo::Disco) => self.decir_claves(json!({"que": "error"})),
        }
    }

    pub fn llave_caja(&self) -> Option<Llave> {
        self.llavero.llave.clone()
    }

    /// Las propias y las de Bitwarden; de paso apunta cómo está la conexión.
    fn entradas(&mut self) -> Vec<Entrada> {
        let d = self.llavero.llave.as_ref().and_then(|k| claves::leer(&self.datos, k).ok()).unwrap_or_default();
        let (s, suyas) = d.bw.unzip();
        let mut lista = d.lista;
        let b = &mut self.llavero.bw;
        (b.correo, b.cuentas, b.pendientes) = (s.map(|s| s.correo), suyas.as_ref().map_or(0, Vec::len), lista.iter().filter(|e| e.subir).count());
        lista.extend(suyas.into_iter().flatten());
        lista.sort_by_key(|e| e.nombre.to_lowercase());
        lista
    }

    fn sincronizar(&mut self) {
        let Some((k, d)) = self.llavero.llave.clone().and_then(|k| claves::leer(&self.datos, &k).ok().map(|d| (k, d))) else { return };
        let Some((sesion, _)) = d.bw else { return };
        if std::mem::replace(&mut self.llavero.bw.ocupada, true) {
            self.llavero.bw.otra = true;
            return;
        }
        let cambios = std::mem::take(&mut self.llavero.bw.cambios);
        self.llavero.bw.cambiando = !cambios.is_empty();
        let (proxy, pendientes) = (self.proxy.clone(), d.lista.into_iter().filter(|e| e.subir).collect());
        std::thread::spawn(move || {
            let r = bitwarden::sincronizar(sesion, pendientes, cambios);
            let _ = proxy.send_event(Ev::Bw(Bw::Sincro(k, Box::new(r))));
        });
    }

    pub fn llega_bw(&mut self, b: Bw) {
        self.llavero.bw.ocupada = false;
        match b {
            Bw::Entrar(Ok(s)) => {
                let Some(k) = &self.llavero.llave else { return };
                if claves::modificar(&self.datos, k, |d| d.bw = Some((s, vec![]))).is_err() {
                    return self.decir_claves(json!({"que": "error"}));
                }
                (self.llavero.bw.aviso, self.llavero.bw.aparato) = ("", String::new());
                self.enviar_lista();
                self.sincronizar();
            }
            Bw::Entrar(Err(f)) => {
                use bitwarden::Fallo::*;
                let (aviso, codigo) = match f {
                    Codigo(n) => ("codigo", Some(n)),
                    Mal => ("mal", None),
                    Paso => ("paso", None),
                    Formato => ("formato", None),
                    Caducada | Red => ("red", None),
                };
                self.decir_claves(json!({"que": "bw", "aviso": aviso, "codigo": codigo}));
            }
            Bw::Sincro(k, r) => {
                let (nueva, cuentas, aviso) = match *r {
                    Ok(s) => (s.sesion, Some((s.lista, s.subidas)), if s.perdido { "cambio" } else if s.falta { "falta" } else { "" }),
                    Err((f, s)) => (s, None, if matches!(f, bitwarden::Fallo::Caducada | bitwarden::Fallo::Formato) { "caducada" } else if self.llavero.bw.cambiando { "cambio" } else { "red" }),
                };
                let guardar = |d: &mut claves::Dentro| {
                    // Han podido desconectarla o entrar con otra mientras.
                    let Some((s, l)) = d.bw.as_mut().filter(|(s, _)| s.aparato == nueva.aparato) else { return };
                    *s = nueva;
                    if let Some((lista, subidas)) = cuentas {
                        // La copia de aquí solo se quita si la de allí es igual.
                        d.lista.retain(|e| !(subidas.contains(&e.uid) && lista.iter().any(|x| x.igual(e))));
                        *l = lista;
                    }
                };
                // Si cambió la contraseña maestra, vale la clave nueva.
                let k = if claves::leer(&self.datos, &k).is_ok() { Some(&k) } else { self.llavero.llave.as_ref() };
                let bien = k.is_some_and(|k| claves::modificar(&self.datos, k, guardar).is_ok());
                self.llavero.bw.aviso = if bien { aviso } else { "red" };
                self.enviar_lista();
                if std::mem::take(&mut self.llavero.bw.otra) {
                    self.sincronizar();
                }
            }
        }
    }

    /// A la barra no le llega ninguna contraseña hasta que se pide verla.
    pub fn enviar_lista(&mut self) {
        if self.llavero.llave.is_none() {
            return;
        }
        let de = |e: &Entrada| json!({"uid": e.uid, "nombre": e.nombre, "webs": e.webs, "usuario": e.usuario, "bw": e.uid.starts_with("bw:")});
        let lista = self.entradas();
        let aqui = self.llavero.sitio.as_ref().map(|(_, o)| lista.iter().filter(|e| e.webs.iter().any(|w| claves::coincide(w, o))).map(de).collect::<Vec<_>>());
        let pide = self.llavero.sitio.as_ref().and_then(|(id, o)| self.llavero.peticiones.get(id).filter(|p| p.origen == *o));
        let accesos: Vec<Value> = pide.into_iter().flat_map(|p| lista.iter().flat_map(move |e| e.accesos.iter().filter(|a| p.sirve(a)).map(move |a| (e, a))))
            .map(|(e, a)| json!({"uid": e.uid, "id": a.id, "nombre": e.nombre, "usuario": if a.usuario.is_empty() { &e.usuario } else { &a.usuario }})).collect();
        // Si no hay ninguna para esta web, que pregunte Windows.
        if accesos.is_empty() && pide.is_some_and(|p| p.modal) && !self.llavero.bw.ocupada {
            self.soltar_acceso(json!({"normal": true}));
            return self.decir_claves(json!({"que": "fuera"}));
        }
        self.decir_claves(json!({"que": "lista", "lista": lista.iter().map(de).collect::<Vec<_>>(), "aqui": aqui, "accesos": accesos}));
    }

    fn contestar_acceso(&self, id: u32, n: u64, origen: &str, mut r: Value) {
        r["n"] = json!(n);
        if let Some(v) = self.vista_de(id) {
            // La página ha podido cambiar mientras.
            let _ = v.evaluate_script(&format!("if (location.origin === {}) document.dispatchEvent(new CustomEvent('majin-acceso', {{ detail: {r} }}))", json!(origen)));
        }
    }

    /// Contesta a la página del menú sin darle ninguna clave y le devuelve el teclado.
    fn soltar_acceso(&mut self, r: Value) {
        let Some((id, _)) = self.llavero.sitio.take() else { return };
        if self.llavero.peticiones.get(&id).is_some_and(|p| p.modal)
            && let Some(p) = self.llavero.peticiones.remove(&id)
        {
            if let Some(v) = self.vista_de(id).filter(|_| self.de_frente(id)) {
                let _ = v.focus();
            }
            self.contestar_acceso(id, p.n, &p.origen, r);
        }
    }

    /// Una página pide una clave de acceso, o deja de esperarla.
    pub fn pedir_acceso(&mut self, id: u32, emisor: &str, t: &str) {
        let v: Value = serde_json::from_str(t).unwrap_or_default();
        let Some(n) = v["n"].as_u64() else { return };
        if v["fin"] == true {
            if self.llavero.peticiones.get(&id).is_some_and(|p| p.n == n)
                && let Some(p) = self.llavero.peticiones.remove(&id)
                && p.modal
                && self.llavero.sitio.as_ref().is_some_and(|s| s.0 == id)
            {
                self.llavero.sitio = None;
                self.decir_claves(json!({"que": "fuera"}));
            }
            return;
        }
        // El origen lo dice el motor, no la página.
        let Some(o) = self.vista_de(id).and_then(|v| v.url().ok()).and_then(|u| claves::origen(&u)).filter(|o| claves::origen(emisor).as_ref() == Some(o)) else { return };
        let normal = json!({"normal": true});
        let Some(p) = Peticion::leer(o.clone(), &v).filter(|_| self.llavero.disco.0) else { return self.contestar_acceso(id, n, &o, normal) };
        let hay = match &self.llavero.llave {
            Some(k) if !self.llavero.bw.ocupada => claves::leer(&self.datos, k).is_ok_and(|d| d.bw.iter().flat_map(|b| &b.1).flat_map(|e| &e.accesos).any(|a| p.sirve(a))),
            _ => true,
        };
        let modal = p.modal;
        self.llavero.peticiones.insert(id, p);
        if modal && (!hay || !self.mostrar_claves(id, Some(emisor), None)) {
            self.llavero.peticiones.remove(&id);
            self.contestar_acceso(id, n, &o, normal);
        }
    }

    fn usar_acceso(&mut self, uid: &str, cual: &str) {
        let Some((id, o)) = self.llavero.sitio.take().filter(|(id, _)| self.de_frente(*id)) else { return };
        let Some(p) = self.llavero.peticiones.remove(&id).filter(|p| p.origen == o) else { return };
        let d = self.llavero.llave.as_ref().and_then(|k| claves::leer(&self.datos, k).ok());
        let a: Option<Acceso> = d.and_then(|d| d.bw).and_then(|b| b.1.into_iter().find(|e| e.uid == uid)).and_then(|e| e.accesos.into_iter().find(|a| a.id == cual));
        let usos = a.as_ref().map_or(0, |a| if a.contador > 0 { a.contador + 1 } else { 0 });
        let r = a.and_then(|a| p.firmar(&a, usos));
        if let Some(v) = self.vista_de(id) {
            let _ = v.focus();
        }
        let bien = r.is_some();
        self.contestar_acceso(id, p.n, &o, r.unwrap_or(json!({})));
        // Las que cuentan los usos no pueden repetir número en otro aparato.
        if bien && usos > 0 {
            if let Some(k) = &self.llavero.llave {
                let _ = claves::modificar(&self.datos, k, |d| {
                    if let Some(a) = d.bw.iter_mut().flat_map(|b| &mut b.1).flat_map(|e| &mut e.accesos).find(|a| a.id == cual) {
                        a.contador = usos;
                    }
                });
            }
            self.llavero.bw.cambios.push(Cambio { uid: uid.into(), contador: Some((cual.into(), usos)), ..Default::default() });
            self.sincronizar();
        }
    }

    /// Abre el menú de cuentas para la pestaña activa; `campo` es dónde está el campo en la página.
    pub fn mostrar_claves(&mut self, id: u32, emisor: Option<&str>, campo: Option<[f64; 4]>) -> bool {
        if !self.de_frente(id) || self.completa || (campo.is_some() && !self.cfg.claves_icono) {
            return false;
        }
        let Some(v) = self.vista_de(id) else { return false };
        // El origen lo dice el motor, no la página.
        let Some(o) = v.url().ok().and_then(|u| claves::origen(&u)) else { return false };
        if emisor.is_some_and(|e| claves::origen(e).as_ref() != Some(&o)) {
            return false;
        }
        let (z, p) = (motor::zoom(v), self.zonas().1.position.to_logical::<f64>(self.ventana.scale_factor()));
        let campo = campo.map(|[x, y, a, h]| [p.x + x * z, p.y + y * z, a * z, h * z]);
        self.llavero.sitio = Some((id, o.clone()));
        self.mirar_caja();
        self.pintar();
        if let Some(b) = &self.barra {
            let _ = b.focus();
        }
        let acceso = self.llavero.peticiones.get(&id).is_some_and(|p| p.modal && p.origen == o);
        self.decir_claves(json!({"que": "menu", "origen": o, "campo": campo, "acceso": acceso}));
        self.enviar_lista();
        true
    }

    /// El panel del botón de la barra, para la web de la pestaña activa (si es una web).
    fn panel_claves(&mut self) {
        let o = self.vista_de(self.activa).and_then(|v| v.url().ok()).and_then(|u| claves::origen(&u));
        self.llavero.sitio = o.clone().map(|o| (self.activa, o));
        self.mirar_caja();
        self.pintar();
        self.decir_claves(json!({"que": "panel", "origen": o}));
        self.enviar_lista();
    }

    /// Dice a las páginas abiertas si deben enseñar la llave en sus campos.
    pub fn avisar_campos(&self) {
        for v in self.pestanas.iter().filter_map(|p| p.vista.as_ref()).chain(self.emergentes.iter().map(|e| &e.vista)) {
            let _ = v.evaluate_script(&format!("document.dispatchEvent(new CustomEvent('majin-claves', {{ detail: {} }}))", self.con_llave()));
        }
    }

    /// Una página que se va ya no espera nada de las claves.
    pub fn olvidar_claves(&mut self, id: u32) {
        self.llavero.peticiones.remove(&id);
        if self.llavero.sitio.as_ref().is_some_and(|s| s.0 == id) {
            self.llavero.sitio = None;
            self.decir_claves(json!({"que": "fuera"}));
        }
    }

    pub fn con_llave(&self) -> bool {
        self.llavero.disco.0 && self.cfg.claves_icono
    }

    fn rellenar(&mut self, usuario: &str, clave: &str, nueva: bool) {
        let Some((id, o)) = self.llavero.sitio.take().filter(|(id, _)| self.de_frente(*id)) else { return };
        if let Some(v) = self.vista_de(id) {
            let _ = v.focus();
            motor::rellenar(v, o, json!({"usuario": usuario, "clave": clave, "nueva": nueva}));
        }
    }

    /// Quita del portapapeles lo copiado, si sigue ahí.
    pub fn olvidar_copia(&mut self, turno: Option<u32>) {
        if self.llavero.copiada.is_some() && (turno.is_none() || turno == self.llavero.copiada) {
            motor::vaciar_portapapeles(&self.ventana, self.llavero.copiada.take());
        }
    }

    /// El archivo con las contraseñas que exporta otro navegador.
    fn importar_claves(&mut self) {
        if self.llavero.llave.is_none() || self.llavero.ocupada {
            return;
        }
        let Some(f) = crate::sistema::elegir_archivo("csv") else { return };
        // La caja ha podido cerrarse mientras se elegía.
        let Some(k) = &self.llavero.llave else { return };
        let r = crate::importar::importar_cuentas(&self.datos, k, &f);
        let mut v = match &r {
            Ok(c) => c.json(),
            Err(e) => json!({"fallo": e}),
        };
        if r.is_ok() {
            v["archivo"] = json!(f.file_name().unwrap_or_default().to_string_lossy());
            self.llavero.importado = Some(f);
        }
        v["que"] = json!("importado");
        self.mirar_caja();
        self.pintar();
        self.decir_claves(v);
        self.enviar_lista();
    }

    pub fn orden_claves(&mut self, m: &Value) {
        let secreto = |k: &str| -> Secreto { Zeroizing::new(m[k].as_str().unwrap_or("").to_string()) };
        let (maestra, pin, nueva) = (secreto("maestra"), secreto("pin"), secreto("nueva"));
        let uid = m["uid"].as_str().unwrap_or("").to_string();
        match m["que"].as_str().unwrap_or("") {
            "crear" => return self.abrir_caja("crear", move |d| claves::crear(d, &maestra)),
            "abrir" => return self.abrir_caja("abrir", move |d| claves::abrir(d, &maestra)),
            "pin" => return self.abrir_caja("pin", move |d| claves::abrir_pin(d, &pin)),
            "poner_pin" => return self.abrir_caja("poner_pin", move |d| claves::poner_pin(d, &maestra, &pin)),
            "cambiar" => return self.abrir_caja("cambiar", move |d| claves::cambiar(d, &maestra, &nueva)),
            "lista" => return self.enviar_lista(),
            "panel" => return self.panel_claves(),
            "cerrar" => return self.cerrar_caja(),
            "bw_sincronizar" => return self.sincronizar(),
            "suelta" => return self.soltar_acceso(json!({})),
            "importar" => return self.importar_claves(),
            "importar_borrar" => {
                let Some(f) = self.llavero.importado.take() else { return };
                let _ = std::fs::remove_file(&f);
                return self.decir_claves(json!({"que": "importado", "borrado": !f.exists()}));
            }
            "acceso_otro" => return self.soltar_acceso(json!({"normal": true})),
            "acceso" => return self.usar_acceso(&uid, m["id"].as_str().unwrap_or("")),
            "generar" => {
                let c = claves::generar(self.cfg.clave_largo as usize, self.cfg.clave_simbolos);
                return self.decir_claves(json!({"que": "generada", "clave": *c}));
            }
            _ if self.llavero.ocupada => return,
            "destruir" => {
                self.cerrar_caja();
                if claves::destruir(&self.datos).is_err() {
                    self.decir_claves(json!({"que": "error"}));
                }
                self.mirar_caja();
                return self.avisar_campos();
            }
            _ => {}
        }
        if m["que"] == "bw_entrar" {
            if self.llavero.llave.is_none() || self.llavero.bw.ocupada {
                return;
            }
            let Some(servidor) = bitwarden::servidor(m["servidor"].as_str().unwrap_or("")) else {
                return self.decir_claves(json!({"que": "bw", "aviso": "servidor"}));
            };
            let b = &mut self.llavero.bw;
            b.ocupada = true;
            if b.aparato.is_empty() {
                b.aparato = bitwarden::aparato_nuevo();
            }
            let (proxy, aparato, correo, codigo, tipo) = (self.proxy.clone(), b.aparato.clone(), secreto("correo"), secreto("codigo"), m["tipo"].as_u64());
            std::thread::spawn(move || {
                let codigo = tipo.filter(|_| !codigo.is_empty()).map(|t| (t as u8, codigo.as_str()));
                let _ = proxy.send_event(Ev::Bw(Bw::Entrar(bitwarden::entrar(&servidor, &correo, &maestra, &aparato, codigo))));
            });
            return;
        }
        let Some(k) = &self.llavero.llave else { return };
        let una = || claves::leer(&self.datos, k).ok().and_then(|d| d.lista.into_iter().chain(d.bw.into_iter().flat_map(|b| b.1)).find(|e| e.uid == uid));
        let mut sube = false;
        let hecho = match m["que"].as_str().unwrap_or("") {
            "ver" => {
                if let Some(e) = una() {
                    self.decir_claves(json!({"que": "vista", "uid": uid, "clave": *e.clave}));
                }
                return;
            }
            "copiar" => {
                if let Some(e) = una() {
                    let es_clave = m["campo"] == "clave";
                    let turno = motor::copiar_secreto(&self.ventana, if es_clave { &e.clave } else { &e.usuario });
                    if let Some(t) = turno.filter(|_| es_clave) {
                        self.llavero.copiada = Some(t);
                        let proxy = self.proxy.clone();
                        std::thread::spawn(move || {
                            std::thread::sleep(COPIADA);
                            let _ = proxy.send_event(Ev::Copiada(t));
                        });
                    }
                }
                return;
            }
            "rellenar" => {
                // Aunque lo pida la barra, solo en la web de esa cuenta.
                let e = una().filter(|e| self.llavero.sitio.as_ref().is_some_and(|(_, o)| e.webs.iter().any(|w| claves::coincide(w, o))));
                if let Some(e) = e {
                    self.rellenar(&e.usuario, &e.clave, false);
                }
                return;
            }
            "quitar_pin" => claves::quitar_pin(&self.datos),
            "borrar" => claves::modificar(&self.datos, k, |d| d.lista.retain(|e| e.uid != uid)),
            "bw_salir" => claves::modificar(&self.datos, k, |d| {
                d.bw = None;
                d.lista.iter_mut().for_each(|e| e.subir = false);
            }),
            // Se envía solo lo que se ha cambiado aquí.
            "guardar" if uid.starts_with("bw:") => {
                let Some(e) = una() else { return };
                let texto = |c: &str| m[c].as_str().unwrap_or("").trim().to_string();
                let webs: Vec<String> = m["webs"].as_array().into_iter().flatten().filter_map(|w| claves::origen(w.as_str()?)).collect();
                let x = Cambio {
                    nombre: Some(texto("nombre")).filter(|n| !n.is_empty() && *n != e.nombre),
                    webs: Some(webs).filter(|w| *w != e.webs),
                    usuario: Some(texto("usuario")).filter(|u| *u != e.usuario),
                    clave: m["clave"].as_str().filter(|c| *c != e.clave.as_str()).map(|c| Zeroizing::new(c.to_string())),
                    contador: None,
                    uid: e.uid,
                };
                if x.nombre.is_some() || x.webs.is_some() || x.usuario.is_some() || x.clave.is_some() {
                    self.llavero.bw.cambios.push(x);
                    sube = true;
                }
                Ok(())
            }
            "guardar" => {
                let texto = |c: &str| m[c].as_str().unwrap_or("").trim().to_string();
                let webs = if m["aqui"] == true {
                    self.llavero.sitio.iter().map(|s| s.1.clone()).collect()
                } else {
                    m["webs"].as_array().into_iter().flatten().filter_map(|w| claves::origen(w.as_str()?)).collect::<Vec<_>>()
                };
                let nombre = Some(texto("nombre")).filter(|n| !n.is_empty()).or_else(|| webs.first().and_then(|w| crate::bloqueo::sitio(w))).unwrap_or_else(|| "Sin nombre".into());
                // Sin contraseña nueva se queda la que había.
                let clave = m["clave"].as_str().map(|c| Zeroizing::new(c.to_string()));
                let r = claves::modificar(&self.datos, k, |d| match d.lista.iter_mut().find(|e| !uid.is_empty() && e.uid == uid) {
                    Some(e) => {
                        (e.nombre, e.webs, e.usuario) = (nombre, webs, texto("usuario"));
                        if let Some(c) = clave {
                            e.clave = c;
                        }
                    }
                    None => {
                        let uid = claves::azar::<8>().iter().map(|b| format!("{b:02x}")).collect();
                        sube = self.cfg.bw_guardar && d.bw.is_some();
                        d.lista.push(Entrada { uid, nombre, webs, usuario: texto("usuario"), clave: clave.unwrap_or_default(), subir: sube, accesos: vec![] });
                    }
                });
                if r.is_ok() && m["aqui"] == true {
                    self.rellenar(&texto("usuario"), &secreto("clave"), true);
                }
                r
            }
            _ => return,
        };
        if sube {
            self.sincronizar();
        }
        self.mirar_caja();
        self.pintar();
        self.decir_claves(json!({"que": if hecho.is_ok() { "hecho" } else { "error" }, "orden": m["que"]}));
        self.enviar_lista();
    }
}
