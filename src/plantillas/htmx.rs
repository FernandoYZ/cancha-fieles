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
    /// The browser says it is a phone.
    pub(crate) movil: bool,
}

impl<S: Sync> FromRequestParts<S> for Htmx {
    type Rejection = Infallible;

    async fn from_request_parts(partes: &mut Parts, _: &S) -> Result<Self, Infallible> {
        let cabecera = |nombre: &str| partes.headers.get(nombre).and_then(|v| v.to_str().ok());
        // Going back in history needs the whole document again.
        let restaura = cabecera("hx-history-restore-request") == Some("true");
        Ok(Self {
            fragmento: cabecera("hx-request") == Some("true") && !restaura,
            vista_actual: cabecera("hx-current-url")
                .and_then(|url| url.split_once('?'))
                .and_then(|(_, consulta)| {
                    consulta
                        .split('&')
                        .find_map(|par| par.strip_prefix("vista=").and_then(Vista::leer))
                }),
            movil: cabecera("user-agent").is_some_and(|agente| agente.contains("Mobi")),
        })
    }
}
