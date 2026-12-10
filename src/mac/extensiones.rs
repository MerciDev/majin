//! WebKit no admite las extensiones de Chrome: aquí solo queda lo que el resto espera encontrar.
use crate::App;
use serde_json::Value;
use std::path::PathBuf;

pub struct Extension;
pub struct Ventanita;

impl App {
    pub fn leer_extensiones(&mut self) {}

    pub fn enviar_extensiones(&mut self) {}

    pub fn orden_extension(&mut self, _: &Value) {}

    pub fn bajada(&mut self, _: String, _: PathBuf, _: bool) {}

    pub fn instalada(&mut self, _: Option<String>, _: PathBuf, _: bool) {}

    pub fn colocar_ventanita(&self) {}

    pub fn aviso_ventanita(&mut self, _: &str) {}
}
