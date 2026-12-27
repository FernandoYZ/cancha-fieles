use axum::{
    Form,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Redirect, Response},
};
use chrono::NaiveDate;
use maud::Markup;
use serde::Deserialize;

use super::{
    formulario::{Errores, Formulario},
    modelo::{Alcance, Cancha, Cruce, Estado, Reserva},
    repositorio::{self, ReservaError},
    vista,
};
use crate::{
    app::AppState,
    error::AppError,
    plantillas::{self, htmx::Htmx},
    programacion::{self, Vista},
    tiempo::{self, APERTURA, CIERRE, INTERVALO},
};

/// Length proposed for a new booking when the time is free.
const DURACION_PROPUESTA: u16 = 60;
/// Bookings listed when a request is rejected; the rest are only counted.
const CRUCES_VISIBLES: usize = 4;

/// Slot tapped on the schedule. Wrong values just leave the field empty.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Intervalo {
    cancha: String,
    fecha: String,
    hora: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Cancelacion {
    alcance: String,
}

/// Shows a screen in the panel (HTMX) or as a page of its own.
fn panel(htmx: &Htmx, titulo: &str, contenido: Markup) -> Response {
    if htmx.fragmento {
        contenido.into_response()
    } else {
        plantillas::pagina_simple(titulo, contenido).into_response()
    }
}

/// `GET /reservas/nueva`
pub(crate) async fn nueva(
    State(state): State<AppState>,
    Query(q): Query<Intervalo>,
    htmx: Htmx,
) -> Result<Response, AppError> {
    let inicio =
        tiempo::leer_hora(&q.hora).filter(|h| h % INTERVALO == 0 && (APERTURA..CIERRE).contains(h));
    let hueco = q
        .cancha
        .parse::<i64>()
        .ok()
        .zip(tiempo::leer_fecha(&q.fecha));
    let (canchas, proximo) = state
        .db
        .call(move |c| {
            let proximo = match (hueco, inicio) {
                (Some((cancha, fecha)), Some(inicio)) => {
                    repositorio::proximo_inicio(c, cancha, fecha, inicio)?
                }
                _ => None,
            };
            Ok::<_, ReservaError>((repositorio::canchas_activas(c)?, proximo))
        })
        .await?;
    let fin = inicio.map(|i| (i + DURACION_PROPUESTA).min(proximo.unwrap_or(CIERRE)));
    let formulario = Formulario {
        cancha_id: q.cancha,
        fecha: q.fecha,
        hora_inicio: inicio.map(tiempo::hora_iso).unwrap_or_default(),
        hora_fin: fin.map(tiempo::hora_iso).unwrap_or_default(),
        ..Formulario::default()
    };
    let contenido = vista::formulario(None, &canchas, &formulario, &Errores::default());
    Ok(panel(&htmx, "Nueva separación", contenido))
}

/// `POST /reservas`
pub(crate) async fn crear(
    State(state): State<AppState>,
    htmx: Htmx,
    Form(formulario): Form<Formulario>,
) -> Result<Response, AppError> {
    let ahora = (state.ahora)();
    let nueva = match formulario.validar_nueva(ahora.date_naive()) {
        Ok(nueva) => nueva,
        Err(errores) => {
            return rechazar(&state, &htmx, None, &formulario, errores, None).await;
        }
    };
    let (fecha, cantidad) = (nueva.datos.fecha, nueva.fechas.len());
    match state
        .db
        .call(move |c| repositorio::crear(c, &nueva, ahora))
        .await
    {
        Ok(_) if cantidad > 1 => {
            let mensaje = format!("{cantidad} separaciones registradas, una por semana");
            guardado(&state, &htmx, fecha, &mensaje).await
        }
        Ok(_) => guardado(&state, &htmx, fecha, "Separación registrada").await,
        Err(error) => rechazar_por_datos(&state, &htmx, None, &formulario, error).await,
    }
}

/// `GET /reservas/{id}`
pub(crate) async fn detalle(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    htmx: Htmx,
) -> Result<Response, AppError> {
    let (reserva, serie) = leer_con_serie(&state, id).await?;
    let contenido = vista::detalle(&reserva, serie);
    Ok(panel(&htmx, &reserva.responsable, contenido))
}

/// `GET /reservas/{id}/editar`
pub(crate) async fn editar(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    htmx: Htmx,
) -> Result<Response, AppError> {
    let (reserva, canchas) = state
        .db
        .call(move |c| {
            Ok::<_, ReservaError>((
                repositorio::buscar(c, id)?,
                repositorio::canchas_activas(c)?,
            ))
        })
        .await
        .map_err(desenvolver)?;
    if reserva.estado == Estado::Cancelada {
        return Err(ReservaError::Cancelada.into());
    }
    let contenido = vista::formulario(
        Some(id),
        &canchas,
        &Formulario::desde_reserva(&reserva),
        &Errores::default(),
    );
    Ok(panel(&htmx, "Modificar separación", contenido))
}

/// `POST /reservas/{id}`
pub(crate) async fn modificar(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    htmx: Htmx,
    Form(formulario): Form<Formulario>,
) -> Result<Response, AppError> {
    let ahora = (state.ahora)();
    let actual = state
        .db
        .call(move |c| repositorio::buscar(c, id))
        .await
        .map_err(desenvolver)?;
    let datos = match formulario.validar_cambio(ahora.date_naive(), actual.fecha) {
        Ok(datos) => datos,
        Err(errores) => {
            return rechazar(&state, &htmx, Some(id), &formulario, errores, None).await;
        }
    };
    // A missing version never matches, so it is reported as outdated.
    let version = formulario.version.parse().unwrap_or(0);
    let fecha = datos.fecha;
    match state
        .db
        .call(move |c| repositorio::modificar(c, id, version, &datos, ahora))
        .await
    {
        Ok(()) => guardado(&state, &htmx, fecha, "Cambios guardados").await,
        Err(error) => rechazar_por_datos(&state, &htmx, Some(id), &formulario, error).await,
    }
}

/// `GET /reservas/{id}/cancelar`
pub(crate) async fn confirmar_cancelacion(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    htmx: Htmx,
) -> Result<Response, AppError> {
    let (reserva, serie) = leer_con_serie(&state, id).await?;
    if reserva.estado == Estado::Cancelada {
        return Err(ReservaError::Cancelada.into());
    }
    let contenido = vista::confirmar_cancelacion(&reserva, serie);
    Ok(panel(&htmx, "Cancelar separación", contenido))
}

/// `POST /reservas/{id}/cancelar`
pub(crate) async fn cancelar(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    htmx: Htmx,
    Form(cancelacion): Form<Cancelacion>,
) -> Result<Response, AppError> {
    let ahora = (state.ahora)();
    let alcance = if cancelacion.alcance == "siguientes" {
        Alcance::EstaYSiguientes
    } else {
        Alcance::SoloEsta
    };
    let (fecha, canceladas) = state
        .db
        .call(move |c| {
            let fecha = repositorio::buscar(c, id)?.fecha;
            Ok((fecha, repositorio::cancelar(c, id, alcance, ahora)?))
        })
        .await
        .map_err(desenvolver)?;
    let mensaje = if canceladas == 1 {
        "Separación cancelada".to_owned()
    } else {
        format!("{canceladas} separaciones canceladas")
    };
    guardado(&state, &htmx, fecha, &mensaje).await
}

async fn leer_con_serie(
    state: &AppState,
    id: i64,
) -> Result<(Reserva, Option<(i64, NaiveDate)>), AppError> {
    state
        .db
        .call(move |c| {
            let reserva = repositorio::buscar(c, id)?;
            let serie = repositorio::siguientes(c, &reserva)?;
            Ok((reserva, serie))
        })
        .await
        .map_err(desenvolver)
}

/// Keeps "not found" and "cancelled" apart from connection failures.
fn desenvolver(error: tokio_rusqlite::Error<ReservaError>) -> AppError {
    match error {
        tokio_rusqlite::Error::Error(e) => e.into(),
        otro => otro.into(),
    }
}

async fn guardado(
    state: &AppState,
    htmx: &Htmx,
    fecha: NaiveDate,
    mensaje: &str,
) -> Result<Response, AppError> {
    if htmx.fragmento {
        programacion::handler::tras_guardar(state, htmx, fecha, mensaje).await
    } else {
        Ok(Redirect::to(&programacion::url(Vista::Dia, fecha)).into_response())
    }
}

/// The data was valid but the database state does not allow it.
async fn rechazar_por_datos(
    state: &AppState,
    htmx: &Htmx,
    id: Option<i64>,
    formulario: &Formulario,
    error: tokio_rusqlite::Error<ReservaError>,
) -> Result<Response, AppError> {
    let error = match error {
        tokio_rusqlite::Error::Error(e) => e,
        otro => return Err(otro.into()),
    };
    let (errores, cruces) = match error {
        ReservaError::Ocupado(cruces) => (Errores::default(), Some(cruces)),
        ReservaError::CanchaNoDisponible => (
            Errores {
                cancha: Some("Esa cancha no está disponible. Elige otra."),
                ..Errores::default()
            },
            None,
        ),
        ReservaError::Desactualizada => (
            Errores::general(
                "Alguien cambió esta separación mientras la editabas. Ciérrala y ábrela otra vez para ver los datos actuales.",
            ),
            None,
        ),
        otro => return Err(otro.into()),
    };
    rechazar(state, htmx, id, formulario, errores, cruces).await
}

/// Shows the form again with what the user typed and what is wrong: 409 when
/// the time is taken, 422 otherwise.
async fn rechazar(
    state: &AppState,
    htmx: &Htmx,
    id: Option<i64>,
    formulario: &Formulario,
    mut errores: Errores,
    cruces: Option<Vec<Cruce>>,
) -> Result<Response, AppError> {
    let canchas: Vec<Cancha> = state.db.call(|c| repositorio::canchas_activas(c)).await?;
    let estado = if let Some(cruces) = cruces {
        errores.general = describir(&cruces);
        StatusCode::CONFLICT
    } else {
        StatusCode::UNPROCESSABLE_ENTITY
    };
    let contenido = vista::formulario(id, &canchas, formulario, &errores);
    let respuesta = panel(htmx, "Revisa los datos", contenido);
    Ok((
        estado,
        [
            ("HX-Retarget", "#panel-contenido"),
            ("HX-Reswap", "innerHTML"),
        ],
        respuesta,
    )
        .into_response())
}

fn describir(cruces: &[Cruce]) -> Vec<String> {
    let mut lineas = vec!["Ese horario ya está ocupado:".to_owned()];
    lineas.extend(cruces.iter().take(CRUCES_VISIBLES).map(|c| {
        format!(
            "{}, {}, {}",
            c.responsable,
            tiempo::fecha_corta(c.fecha),
            tiempo::rango(c.inicio, c.fin)
        )
    }));
    match cruces.len().saturating_sub(CRUCES_VISIBLES) {
        0 => {}
        1 => lineas.push("y 1 separación más".to_owned()),
        resto => lineas.push(format!("y {resto} separaciones más")),
    }
    lineas
}
