use axum::{
    Form,
    extract::{Query, State},
    http::StatusCode,
    response::{IntoResponse, Redirect, Response},
};
use chrono::{Datelike, Months, NaiveDate};
use maud::{Markup, html};
use serde::Deserialize;
use tokio_rusqlite::rusqlite;

use super::{
    modelo::{Cierre, Deuda, Movimiento, Posteriores, Resumen},
    repositorio::{self, CierreError},
    url, vista,
};
use crate::{
    app::AppState,
    db,
    error::AppError,
    plantillas::{self, htmx::Htmx},
    reservas::{handler::panel, modelo::Reserva, repositorio as repo_reservas},
    tiempo,
};

/// Older debts listed at once; the total always counts all of them.
const PENDIENTES_VISIBLES: u32 = 100;

const YA_CERRADA: &str = "Esa jornada ya está cerrada.";
const FUTURA: &str = "Esa jornada todavía no llega. Se puede cerrar desde ese día.";

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Consulta {
    fecha: String,
    /// `YYYY-MM`, only for the history.
    mes: String,
    /// Which balances to list: `anteriores`, or those of the date.
    de: String,
    /// Revision already on screen, sent by the automatic refresh.
    rev: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Confirmacion {
    fecha: String,
    /// Figures that were on screen, see [`Resumen::huella`].
    visto: String,
}

/// Everything the closing screen of a date needs.
#[derive(Debug)]
pub(super) struct Jornada {
    pub(super) fecha: NaiveDate,
    pub(super) hoy: NaiveDate,
    /// The photograph when the date is closed, the current figures otherwise.
    pub(super) resumen: Resumen,
    pub(super) cierre: Option<Cierre>,
    pub(super) posteriores: Option<Posteriores>,
    /// Those added up in `resumen`.
    pub(super) pagos: Vec<Movimiento>,
    /// As they are now, cancelled ones included.
    pub(super) reservas: Vec<Reserva>,
    pub(super) deuda_anterior: Deuda,
    pub(super) revision: String,
}

/// The closings of a month.
#[derive(Debug)]
pub(super) struct Historial {
    /// First day of the month.
    pub(super) mes: NaiveDate,
    pub(super) hoy: NaiveDate,
    /// Latest first, and whether something changed after each one.
    pub(super) cierres: Vec<(Cierre, bool)>,
    pub(super) revision: String,
}

/// `GET /cierre`
pub(crate) async fn mostrar(
    State(state): State<AppState>,
    Query(consulta): Query<Consulta>,
    htmx: Htmx,
) -> Result<Response, AppError> {
    let fecha = tiempo::leer_fecha_o(&consulta.fecha, (state.ahora)().date_naive());
    let jornada = cargar(&state, fecha).await?;
    let sin_cambios = consulta.rev == jornada.revision;
    Ok(pantalla(&htmx, sin_cambios, "Cierre diario", || {
        vista::jornada(&jornada)
    }))
}

/// `GET /cierre/historial`
pub(crate) async fn historial(
    State(state): State<AppState>,
    Query(consulta): Query<Consulta>,
    htmx: Htmx,
) -> Result<Response, AppError> {
    let hoy = (state.ahora)().date_naive();
    let mes = tiempo::leer_fecha_o(&format!("{}-01", consulta.mes), hoy);
    let mes = mes.with_day(1).expect("every month has a first day");
    let ultimo = tiempo::sumar_dias(mes + Months::new(1), -1);
    let (cierres, cambios) = state
        .db
        .call(move |c| {
            let cierres = repositorio::entre(c, mes, ultimo)?
                .into_iter()
                .map(|cierre| {
                    let cambio = repositorio::posteriores(c, &cierre)?.is_some();
                    Ok((cierre, cambio))
                })
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok::<_, rusqlite::Error>((cierres, db::cambios(c)?))
        })
        .await?;
    let historial = Historial {
        mes,
        hoy,
        cierres,
        revision: format!("{}-{cambios}-{hoy}", state.arranque),
    };
    let sin_cambios = consulta.rev == historial.revision;
    Ok(pantalla(&htmx, sin_cambios, "Cierres", || {
        vista::historial(&historial)
    }))
}

/// `GET /cierre/pendientes`
pub(crate) async fn pendientes(
    State(state): State<AppState>,
    Query(consulta): Query<Consulta>,
    htmx: Htmx,
) -> Result<Response, AppError> {
    let fecha = tiempo::leer_fecha_o(&consulta.fecha, (state.ahora)().date_naive());
    let anteriores = consulta.de == "anteriores";
    let (reservas, deuda) = state
        .db
        .call(move |c| {
            let (desde, hasta) = if anteriores {
                (NaiveDate::default(), tiempo::sumar_dias(fecha, -1))
            } else {
                (fecha, fecha)
            };
            let reservas = repo_reservas::con_saldo(c, desde, hasta, PENDIENTES_VISIBLES)?;
            let deuda = if anteriores {
                repositorio::deuda_anterior(c, fecha)?
            } else {
                Deuda::de(&reservas)
            };
            Ok::<_, rusqlite::Error>((reservas, deuda))
        })
        .await?;
    let titulo = if anteriores {
        format!("Pendientes antes del {}", tiempo::fecha_corta(fecha))
    } else {
        format!("Pendientes del {}", tiempo::fecha_corta(fecha))
    };
    let contenido = vista::pendientes(&titulo, fecha, &reservas, deuda);
    Ok(panel(&htmx, &titulo, contenido))
}

/// `GET /cierre/confirmar`
pub(crate) async fn confirmar(
    State(state): State<AppState>,
    Query(consulta): Query<Consulta>,
    htmx: Htmx,
) -> Result<Response, AppError> {
    let hoy = (state.ahora)().date_naive();
    let fecha = leer_cerrable(&consulta.fecha, hoy)?;
    let (cerrada, resumen) = leer_resumen(&state, fecha).await?;
    if cerrada {
        return Err(AppError::Conflicto(YA_CERRADA));
    }
    let contenido = vista::confirmacion(fecha, hoy, &resumen, None);
    Ok(panel(&htmx, "Cerrar jornada", contenido))
}

/// `POST /cierre`
pub(crate) async fn cerrar(
    State(state): State<AppState>,
    htmx: Htmx,
    Form(confirmacion): Form<Confirmacion>,
) -> Result<Response, AppError> {
    let ahora = (state.ahora)();
    let hoy = ahora.date_naive();
    let fecha = leer_cerrable(&confirmacion.fecha, hoy)?;
    let resultado = state
        .db
        .call(move |c| repositorio::cerrar(c, fecha, &confirmacion.visto, ahora))
        .await;
    match resultado {
        Ok(()) if htmx.fragmento => {
            let aviso = plantillas::aviso_oob("Jornada cerrada");
            tras_guardar(&state, fecha, &aviso).await
        }
        Ok(()) => Ok(Redirect::to(&url(fecha)).into_response()),
        // Someone else closed it: show that closing instead of the old screen.
        Err(tokio_rusqlite::Error::Error(CierreError::YaCerrada)) if htmx.fragmento => {
            let aviso = plantillas::error_oob(YA_CERRADA);
            let respuesta = tras_guardar(&state, fecha, &aviso).await?;
            Ok((StatusCode::CONFLICT, respuesta).into_response())
        }
        Err(tokio_rusqlite::Error::Error(CierreError::YaCerrada)) => {
            Err(AppError::Conflicto(YA_CERRADA))
        }
        Err(tokio_rusqlite::Error::Error(CierreError::Futura)) => Err(AppError::Conflicto(FUTURA)),
        Err(tokio_rusqlite::Error::Error(CierreError::Desactualizado)) => {
            let (_, resumen) = leer_resumen(&state, fecha).await?;
            let contenido = vista::confirmacion(
                fecha,
                hoy,
                &resumen,
                Some(
                    "Las cifras cambiaron mientras las revisabas. Mira las actuales y confirma otra vez.",
                ),
            );
            Ok((
                StatusCode::CONFLICT,
                [
                    ("HX-Retarget", "#panel-contenido"),
                    ("HX-Reswap", "innerHTML"),
                ],
                panel(&htmx, "Cerrar jornada", contenido),
            )
                .into_response())
        }
        Err(otro) => Err(otro.into()),
    }
}

/// Answer to a change saved from the closing screen: that screen again, with
/// a notice. The panel closes on `panel-cerrar`.
pub(crate) async fn tras_guardar(
    state: &AppState,
    fecha: NaiveDate,
    aviso: &Markup,
) -> Result<Response, AppError> {
    let jornada = cargar(state, fecha).await?;
    Ok((
        [
            ("HX-Trigger", "panel-cerrar".to_owned()),
            ("HX-Replace-Url", url(fecha)),
        ],
        html! { (vista::jornada(&jornada)) (aviso) },
    )
        .into_response())
}

/// A whole page, the fragment for HTMX, or nothing when the automatic refresh
/// already has it on screen.
fn pantalla(
    htmx: &Htmx,
    sin_cambios: bool,
    titulo: &str,
    contenido: impl FnOnce() -> Markup,
) -> Response {
    if !htmx.fragmento {
        plantillas::documento(titulo, contenido()).into_response()
    } else if sin_cambios {
        StatusCode::NO_CONTENT.into_response()
    } else {
        contenido().into_response()
    }
}

fn leer_cerrable(texto: &str, hoy: NaiveDate) -> Result<NaiveDate, AppError> {
    match tiempo::leer_fecha(texto) {
        Some(fecha) if fecha <= hoy => Ok(fecha),
        Some(_) => Err(AppError::Conflicto(FUTURA)),
        None => Err(AppError::Conflicto("Elige una fecha válida para cerrar.")),
    }
}

/// Whether the date is closed, and its current figures.
async fn leer_resumen(state: &AppState, fecha: NaiveDate) -> Result<(bool, Resumen), AppError> {
    Ok(state
        .db
        .call(move |c| {
            Ok::<_, rusqlite::Error>((
                repositorio::buscar(c, fecha)?.is_some(),
                repositorio::resumen(c, fecha)?,
            ))
        })
        .await?)
}

async fn cargar(state: &AppState, fecha: NaiveDate) -> Result<Jornada, AppError> {
    let hoy = (state.ahora)().date_naive();
    let arranque = state.arranque;
    Ok(state
        .db
        .call(move |c| {
            let cierre = repositorio::buscar(c, fecha)?;
            let (resumen, posteriores) = match &cierre {
                Some(cierre) => (cierre.resumen, repositorio::posteriores(c, cierre)?),
                None => (repositorio::resumen(c, fecha)?, None),
            };
            Ok::<_, rusqlite::Error>(Jornada {
                fecha,
                hoy,
                resumen,
                posteriores,
                pagos: repositorio::pagos_del_dia(c, fecha, cierre.as_ref())?,
                cierre,
                reservas: repo_reservas::del_dia(c, fecha)?,
                deuda_anterior: repositorio::deuda_anterior(c, fecha)?,
                revision: format!("{arranque}-{}-{hoy}", db::cambios(c)?),
            })
        })
        .await?)
}
