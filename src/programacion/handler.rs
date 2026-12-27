use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use chrono::{Datelike, NaiveDate};
use maud::{Markup, html};
use serde::Deserialize;
use tokio_rusqlite::rusqlite;

use super::{Programa, Vista, url, vista};
use crate::{
    app::AppState,
    error::AppError,
    plantillas::{self, htmx::Htmx},
    reservas::repositorio,
    tiempo,
};

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Consulta {
    vista: String,
    fecha: String,
    /// Revision already on screen, sent by the automatic refresh.
    rev: String,
}

/// `GET /`
pub(crate) async fn mostrar(
    State(state): State<AppState>,
    Query(consulta): Query<Consulta>,
    htmx: Htmx,
) -> Result<Response, AppError> {
    let vista = Vista::leer(&consulta.vista).unwrap_or(Vista::por_dispositivo(htmx.movil));
    let fecha = tiempo::leer_fecha(&consulta.fecha)
        .filter(|f| (2000..=2100).contains(&f.year()))
        .unwrap_or_else(|| (state.ahora)().date_naive());
    let programa = cargar(&state, vista, fecha).await?;
    if htmx.fragmento && consulta.rev == programa.revision {
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    let contenido = vista::programa(&programa);
    Ok(if htmx.fragmento {
        contenido.into_response()
    } else {
        plantillas::documento("Programación", contenido).into_response()
    })
}

async fn cargar(state: &AppState, vista: Vista, fecha: NaiveDate) -> Result<Programa, AppError> {
    let ahora = (state.ahora)();
    let (hoy, minuto) = (ahora.date_naive(), tiempo::minuto_actual(&ahora));
    let (desde, hasta) = match vista {
        Vista::Dia => (fecha, fecha),
        Vista::Semana => {
            let lunes = tiempo::lunes_de(fecha);
            (lunes, tiempo::sumar_dias(lunes, 6))
        }
    };
    let (canchas, reservas, canceladas, cambios) = state
        .db
        .call(move |c| {
            // Writes by this server, and by any other program using the file.
            let externos: i64 = c.pragma_query_value(None, "data_version", |r| r.get(0))?;
            let cambios = format!("{}-{externos}", c.total_changes());
            Ok::<_, rusqlite::Error>((
                repositorio::canchas_activas(c)?,
                repositorio::activas_entre(c, desde, hasta)?,
                match vista {
                    Vista::Dia => repositorio::canceladas_con_pagos(c, fecha)?,
                    Vista::Semana => Vec::new(),
                },
                cambios,
            ))
        })
        .await?;
    Ok(Programa {
        vista,
        fecha,
        hoy,
        ahora: minuto,
        canchas,
        reservas,
        canceladas,
        revision: format!("{}-{cambios}-{hoy}-{minuto}", state.arranque),
    })
}

/// Answer to a saved change: the schedule on the date affected, in the view
/// the user had, plus a notice. The panel closes on `panel-cerrar`.
pub(crate) async fn tras_guardar(
    state: &AppState,
    htmx: &Htmx,
    fecha: NaiveDate,
    mensaje: &str,
) -> Result<Response, AppError> {
    let vista = htmx
        .vista_actual
        .unwrap_or(Vista::por_dispositivo(htmx.movil));
    let programa = cargar(state, vista, fecha).await?;
    let contenido: Markup = html! {
        (vista::programa(&programa))
        (plantillas::aviso_oob(mensaje))
    };
    Ok((
        [
            ("HX-Trigger", "panel-cerrar".to_owned()),
            ("HX-Replace-Url", url(vista, fecha)),
        ],
        contenido,
    )
        .into_response())
}
