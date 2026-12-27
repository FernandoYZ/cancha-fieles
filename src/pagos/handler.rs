use axum::{
    Form,
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Redirect, Response},
};
use maud::html;
use serde::Deserialize;

use super::{
    modelo::{Metodo, NuevoPago},
    repositorio::{self, PagoError},
    vista,
};
use crate::{
    app::AppState,
    dinero::Centimos,
    error::AppError,
    plantillas::{self, htmx::Htmx},
    reservas::{
        self,
        handler::panel,
        modelo::Reserva,
        repositorio::{self as repo_reservas, ReservaError},
    },
};

const MAX_OBSERVACION: usize = 200;

/// Raw text of every field, so a rejected form is shown again as it was typed.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Formulario {
    pub(super) importe: String,
    pub(super) metodo: String,
    pub(super) observacion: String,
    /// Payments in the history when the form was opened.
    pagos_vistos: String,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Errores {
    pub(super) general: Option<&'static str>,
    pub(super) importe: Option<String>,
    pub(super) metodo: Option<&'static str>,
    pub(super) observacion: Option<&'static str>,
}

impl Formulario {
    fn validar(&self) -> Result<NuevoPago, Errores> {
        let mut e = Errores::default();
        let monto = Centimos::leer(&self.importe);
        e.importe = match monto {
            None => Some("Escribe el importe en soles, por ejemplo 40 o 40.50.".to_owned()),
            Some(m) if m <= Centimos::CERO => {
                Some("El importe debe ser mayor que cero.".to_owned())
            }
            Some(_) => None,
        };
        let metodo = Metodo::leer(&self.metodo);
        if metodo.is_none() {
            e.metodo = Some("Elige el método de pago.");
        }
        let observacion = self.observacion.trim();
        if observacion.chars().count() > MAX_OBSERVACION {
            e.observacion = Some("La observación admite hasta 200 caracteres.");
        }
        match (monto, metodo) {
            (Some(monto), Some(metodo)) if e == Errores::default() => Ok(NuevoPago {
                monto,
                metodo,
                observacion: observacion.to_owned(),
            }),
            _ => Err(e),
        }
    }
}

/// `GET /reservas/{id}/pagos/nuevo`
pub(crate) async fn nuevo(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    htmx: Htmx,
) -> Result<Response, AppError> {
    let (reserva, vistos) = leer_activa(&state, id).await?;
    if reserva.saldo() == Centimos::CERO {
        return Err(AppError::Conflicto("Esa separación ya está pagada."));
    }
    let contenido = vista::formulario(
        &reserva,
        vistos,
        &Formulario::default(),
        &Errores::default(),
    );
    Ok(panel(&htmx, "Registrar pago", contenido))
}

/// `POST /reservas/{id}/pagos`
pub(crate) async fn registrar(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    htmx: Htmx,
    Form(formulario): Form<Formulario>,
) -> Result<Response, AppError> {
    let ahora = (state.ahora)();
    let nuevo = match formulario.validar() {
        Ok(nuevo) => nuevo,
        Err(errores) => {
            let estado = StatusCode::UNPROCESSABLE_ENTITY;
            return rechazar(&state, &htmx, id, &formulario, estado, &errores).await;
        }
    };
    // A missing count never matches, so it is reported as outdated.
    let vistos = formulario.pagos_vistos.parse().ok();
    let resultado = state
        .db
        .call(move |c| repositorio::registrar(c, id, vistos, &nuevo, ahora))
        .await;
    let (estado, errores) = match resultado {
        Ok(()) => return registrado(&state, &htmx, id).await,
        Err(tokio_rusqlite::Error::Error(PagoError::SuperaSaldo(saldo))) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Errores {
                importe: Some(format!("El importe supera el saldo pendiente, {saldo}.")),
                ..Errores::default()
            },
        ),
        Err(tokio_rusqlite::Error::Error(PagoError::Desactualizado)) => (
            StatusCode::CONFLICT,
            Errores {
                general: Some(
                    "En esta separación ya se registró otro pago. Revisa el saldo antes de registrar este.",
                ),
                ..Errores::default()
            },
        ),
        Err(tokio_rusqlite::Error::Error(PagoError::Reserva(error))) => return Err(error.into()),
        Err(otro) => return Err(otro.into()),
    };
    rechazar(&state, &htmx, id, &formulario, estado, &errores).await
}

/// The detail with the new balance and history. The schedule behind the panel
/// updates itself on `programa-cambio`.
async fn registrado(state: &AppState, htmx: &Htmx, id: i64) -> Result<Response, AppError> {
    if !htmx.fragmento {
        return Ok(Redirect::to(&format!("/reservas/{id}")).into_response());
    }
    let (_, detalle) = reservas::handler::leer_detalle(state, id).await?;
    let contenido = html! { (detalle) (plantillas::aviso_oob("Pago registrado")) };
    Ok(([("HX-Trigger", "programa-cambio")], contenido).into_response())
}

/// Shows the form again over the current balance and history.
async fn rechazar(
    state: &AppState,
    htmx: &Htmx,
    id: i64,
    formulario: &Formulario,
    estado: StatusCode,
    errores: &Errores,
) -> Result<Response, AppError> {
    let (reserva, vistos) = leer_activa(state, id).await?;
    let contenido = vista::formulario(&reserva, vistos, formulario, errores);
    Ok((estado, panel(htmx, "Revisa los datos", contenido)).into_response())
}

/// The booking, if it still accepts payments, and how many it has.
async fn leer_activa(state: &AppState, id: i64) -> Result<(Reserva, usize), AppError> {
    state
        .db
        .call(move |c| {
            let reserva = repo_reservas::buscar_activa(c, id)?;
            let vistos = repositorio::de_reserva(c, id)?.len();
            Ok::<_, ReservaError>((reserva, vistos))
        })
        .await
        .map_err(reservas::handler::desenvolver)
}
