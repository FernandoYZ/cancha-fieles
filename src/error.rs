//! Errors of a request and how they reach the screen.

use axum::{
    extract::Request,
    http::StatusCode,
    middleware::Next,
    response::{IntoResponse, Response},
};
use maud::html;

use crate::{
    plantillas::{self, htmx::Htmx},
    reservas::repositorio::ReservaError,
};

#[derive(Debug, thiserror::Error)]
pub(crate) enum AppError {
    #[error("database: {0}")]
    Base(String),
    #[error("not found")]
    NoEncontrado(&'static str),
    #[error("conflict")]
    Conflicto(&'static str),
}

impl<E: std::fmt::Display> From<tokio_rusqlite::Error<E>> for AppError {
    fn from(error: tokio_rusqlite::Error<E>) -> Self {
        Self::Base(error.to_string())
    }
}

/// For screens that only read or cancel one booking; forms show these
/// problems next to the fields instead.
impl From<ReservaError> for AppError {
    fn from(error: ReservaError) -> Self {
        match error {
            ReservaError::NoEncontrada => Self::NoEncontrado("Esa separación no existe."),
            ReservaError::Cancelada => Self::Conflicto("Esa separación ya estaba cancelada."),
            ReservaError::Atendida => Self::Conflicto(
                "Esa separación está marcada como atendida. Quita la marca antes de cancelarla.",
            ),
            ReservaError::Futura => Self::Conflicto("Todavía no llega la fecha de esa separación."),
            otro => Self::Base(otro.to_string()),
        }
    }
}

/// Text for the user, drawn later by [`dibujar`], which knows the request.
#[derive(Clone)]
struct Mensaje(&'static str);

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (estado, mensaje) = match self {
            Self::Base(detalle) => {
                tracing::error!(error = %detalle, "request failed");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "El sistema no pudo completar la operación. Inténtalo otra vez.",
                )
            }
            Self::NoEncontrado(mensaje) => (StatusCode::NOT_FOUND, mensaje),
            Self::Conflicto(mensaje) => (StatusCode::CONFLICT, mensaje),
        };
        let mut respuesta = estado.into_response();
        respuesta.extensions_mut().insert(Mensaje(mensaje));
        respuesta
    }
}

/// Turns an [`AppError`] into a notice over the current screen (HTMX) or a
/// full page (direct visit).
pub(crate) async fn dibujar(htmx: Htmx, request: Request, next: Next) -> Response {
    let respuesta = next.run(request).await;
    let Some(Mensaje(mensaje)) = respuesta.extensions().get().cloned() else {
        return respuesta;
    };
    let estado = respuesta.status();
    if htmx.fragmento {
        return (
            estado,
            [("HX-Retarget", "#aviso"), ("HX-Reswap", "innerHTML")],
            plantillas::aviso_error(mensaje),
        )
            .into_response();
    }
    let pagina = plantillas::pagina_simple(
        "No se pudo abrir",
        html! {
            h1 { "No se pudo abrir" }
            p { (mensaje) }
            a.boton.principal href="/" { "Ver la programación" }
        },
    );
    (estado, pagina).into_response()
}
