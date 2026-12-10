//! Monitor de procesos: qué gasta cada pestaña y cada parte del navegador.
use crate::{App, motor};
use serde_json::{Value, json};
use std::time::Instant;
#[cfg_attr(windows, path = "win/lista.rs")]
#[cfg_attr(target_os = "macos", path = "mac/lista.rs")]
mod lista;

pub struct Proceso {
    pub pid: u32,
    /// Según WebView2: 0 navegador, 1 páginas, 4 gráficos; -1, la propia aplicación.
    pub tipo: i32,
    /// Páginas a las que pertenecen sus marcos.
    pub paginas: Vec<u32>,
    /// De ellas, las que tienen aquí su marco principal.
    pub propias: Vec<u32>,
    pub extension: bool,
}

impl App {
    pub fn pedir_procesos(&self) {
        if let Some(b) = &self.barra {
            let _ = lista::pedir(b, &self.pestanas, &self.proxy);
        }
    }

    pub fn enviar_procesos(&mut self, mut todos: Vec<Proceso>) {
        todos.push(Proceso { pid: std::process::id(), tipo: -1, paginas: vec![], propias: vec![], extension: false });
        let barra = self.barra.as_ref().and_then(lista::marco_principal);
        let pestanas: Vec<(u32, u32)> = self.pestanas.iter().filter_map(|p| Some((lista::marco_principal(p.vista.as_ref()?)?, p.id))).collect();
        let nucleos = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
        let antes = std::mem::take(&mut self.medidas);
        let mut filas: Vec<Value> = vec![];
        for p in &todos {
            let (ahora, t) = (Instant::now(), lista::tiempo(p.pid).unwrap_or(0));
            self.medidas.insert(p.pid, (ahora, t));
            let cpu = antes.get(&p.pid).map(|(i, a)| t.saturating_sub(*a) as f64 / 1e5 / (ahora - *i).as_secs_f64().max(0.01) / nucleos);
            let de = |marcos: &[u32]| -> Vec<u32> { pestanas.iter().filter(|(m, _)| marcos.contains(m)).map(|(_, id)| *id).collect() };
            // Un proceso de marcos incrustados puede servir a varias webs sin relación.
            let (propias, todas) = (de(&p.propias), de(&p.paginas));
            let compartido = propias.is_empty() && todas.len() > 1;
            let suyas = if compartido { vec![] } else if propias.is_empty() { todas } else { propias };
            let tipo = match p.tipo {
                -1 | 0 => "nucleo",
                4 => "graficos",
                1 if compartido => "marcos",
                1 if !suyas.is_empty() => "pestana",
                1 if barra.is_some_and(|b| p.paginas.contains(&b)) => "interfaz",
                1 if p.extension => "extensiones",
                1 if !p.propias.is_empty() => "ventanas",
                1 => "fondo",
                _ => "servicios",
            };
            filas.push(json!({"tipo": tipo, "pestanas": suyas, "ram": motor::privada(p.pid) as f64 / 1048576.0, "cpu": cpu}));
        }
        if let Some(b) = &self.barra {
            let _ = b.evaluate_script(&format!("pintarProcesos({})", Value::from(filas)));
        }
    }
}
