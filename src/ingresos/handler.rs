use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use chrono::NaiveDate;
use maud::{Markup, html};
use serde::Deserialize;
use tokio_rusqlite::rusqlite;

use super::{
    modelo::{Consulta, Deuda, Ingresos, Movimiento, Periodo},
    repositorio, vista,
};
use crate::{
    app::AppState,
    db,
    error::AppError,
    plantillas::{self, htmx::Htmx},
    reservas::{handler::panel, repositorio as repo_reservas},
    tiempo,
};

/// Debts listed at once; the total always counts all of them.
const PENDIENTES_VISIBLES: u32 = 100;

/// Everything the income screen needs.
#[derive(Debug)]
pub(super) struct Pantalla {
    pub(super) periodo: Periodo,
    pub(super) hoy: NaiveDate,
    pub(super) ingresos: Ingresos,
    /// Only when the period is one day.
    pub(super) pagos: Vec<Movimiento>,
    /// Of the bookings for these dates.
    pub(super) deuda: Deuda,
    /// Of the bookings before them.
    pub(super) deuda_anterior: Deuda,
    pub(super) revision: String,
}

/// Dates of the bookings to list; without `desde`, every one until `hasta`.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Pendientes {
    desde: String,
    hasta: String,
}

/// `GET /ingresos`
pub(crate) async fn mostrar(
    State(state): State<AppState>,
    Query(consulta): Query<Consulta>,
    htmx: Htmx,
) -> Result<Response, AppError> {
    let periodo = Periodo::leer(&consulta, (state.ahora)().date_naive());
    let pantalla = cargar(&state, periodo).await?;
    Ok(if !htmx.fragmento {
        plantillas::documento("Ingresos", vista::pantalla(&pantalla)).into_response()
    } else if consulta.rev == pantalla.revision {
        // The automatic refresh already has it on screen.
        StatusCode::NO_CONTENT.into_response()
    } else {
        vista::pantalla(&pantalla).into_response()
    })
}

/// `GET /ingresos/pendientes`
pub(crate) async fn pendientes(
    State(state): State<AppState>,
    Query(consulta): Query<Pendientes>,
    htmx: Htmx,
) -> Result<Response, AppError> {
    let hasta = tiempo::leer_fecha_o(&consulta.hasta, (state.ahora)().date_naive());
    let desde = tiempo::leer_fecha_o(&consulta.desde, NaiveDate::default());
    let (reservas, deuda) = state
        .db
        .call(move |c| {
            Ok::<_, rusqlite::Error>((
                repo_reservas::con_saldo(c, desde, hasta, PENDIENTES_VISIBLES)?,
                repositorio::deuda(c, desde, hasta)?,
            ))
        })
        .await?;
    let contenido = vista::pendientes(hasta, &reservas, deuda);
    Ok(panel(&htmx, "Pendientes de cobro", contenido))
}

/// Answer to a change saved from the income screen: that screen again, with a
/// notice. The panel closes on `panel-cerrar`.
pub(crate) async fn tras_guardar(
    state: &AppState,
    consulta: &Consulta,
    aviso: &Markup,
) -> Result<Response, AppError> {
    let periodo = Periodo::leer(consulta, (state.ahora)().date_naive());
    let pantalla = cargar(state, periodo).await?;
    Ok((
        [
            ("HX-Trigger", "panel-cerrar".to_owned()),
            ("HX-Replace-Url", periodo.url()),
        ],
        html! { (vista::pantalla(&pantalla)) (aviso) },
    )
        .into_response())
}

async fn cargar(state: &AppState, periodo: Periodo) -> Result<Pantalla, AppError> {
    let hoy = (state.ahora)().date_naive();
    let arranque = state.arranque;
    let (desde, hasta) = (periodo.desde(), periodo.hasta());
    Ok(state
        .db
        .call(move |c| {
            Ok::<_, rusqlite::Error>(Pantalla {
                periodo,
                hoy,
                ingresos: repositorio::ingresos(c, desde, hasta)?,
                pagos: match periodo {
                    Periodo::Dia(dia) => repositorio::pagos_del_dia(c, dia)?,
                    _ => Vec::new(),
                },
                deuda: repositorio::deuda(c, desde, hasta)?,
                deuda_anterior: repositorio::deuda(
                    c,
                    NaiveDate::default(),
                    tiempo::sumar_dias(desde, -1),
                )?,
                revision: format!("{arranque}-{}-{hoy}", db::cambios(c)?),
            })
        })
        .await?)
}
