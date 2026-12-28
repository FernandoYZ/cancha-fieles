//! What the server needs to know about the browser and its HTMX request.

use std::convert::Infallible;

use axum::{
    extract::{FromRequestParts, Query},
    http::request::Parts,
};

use crate::{ingresos::Consulta, programacion::Vista};

#[derive(Debug, Clone)]
pub(crate) struct Htmx {
    /// Answer with a piece of the page instead of the whole document.
    pub(crate) fragmento: bool,
    /// `vista` in the address of the screen the user is looking at.
    pub(crate) vista_actual: Option<Vista>,
    /// Dates in the address when the user is looking at the income.
    pub(crate) ingresos_actual: Option<Consulta>,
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
            ingresos_actual: ruta.ends_with("/ingresos").then(|| {
                format!("/?{consulta}")
                    .parse()
                    .ok()
                    .and_then(|uri| Query::try_from_uri(&uri).ok())
                    .map_or_else(Consulta::default, |Query(consulta)| consulta)
            }),
            movil: cabecera("user-agent").is_some_and(|agente| agente.contains("Mobi")),
        })
    }
}
