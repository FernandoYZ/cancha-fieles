//! What the server needs to know about the browser and its HTMX request.

use std::convert::Infallible;

use axum::{extract::FromRequestParts, http::request::Parts};

use crate::programacion::Vista;

#[derive(Debug, Clone)]
pub(crate) struct Htmx {
    /// Answer with a piece of the page instead of the whole document.
    pub(crate) fragmento: bool,
    /// `vista` in the address of the screen the user is looking at.
    pub(crate) vista_actual: Option<Vista>,
    /// `fecha` in the address when the user is looking at the daily closing;
    /// empty when the address has none.
    pub(crate) cierre_actual: Option<String>,
    /// The browser says it is a phone.
    pub(crate) movil: bool,
}

impl<S: Sync> FromRequestParts<S> for Htmx {
    type Rejection = Infallible;

    async fn from_request_parts(partes: &mut Parts, _: &S) -> Result<Self, Infallible> {
        let cabecera = |nombre: &str| partes.headers.get(nombre).and_then(|v| v.to_str().ok());
        // Going back in history needs the whole document again.
        let restaura = cabecera("hx-history-restore-request") == Some("true");
        let (ruta, consulta) = cabecera("hx-current-url")
            .map_or(("", ""), |url| url.split_once('?').unwrap_or((url, "")));
        let parametro = |nombre: &str| {
            consulta
                .split('&')
                .find_map(|par| par.strip_prefix(nombre)?.strip_prefix('='))
        };
        Ok(Self {
            fragmento: cabecera("hx-request") == Some("true") && !restaura,
            vista_actual: parametro("vista").and_then(Vista::leer),
            cierre_actual: ruta
                .ends_with("/cierre")
                .then(|| parametro("fecha").unwrap_or_default().to_owned()),
            movil: cabecera("user-agent").is_some_and(|agente| agente.contains("Mobi")),
        })
    }
}
