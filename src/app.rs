//! Router and shared state.

use axum::{
    Router,
    extract::{Request, State},
    http::{HeaderValue, Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use chrono::{DateTime, FixedOffset};
use tokio_rusqlite::Connection;
use tower_http::{
    compression::{
        CompressionLayer,
        predicate::{DefaultPredicate, NotForContentType, Predicate},
    },
    set_header::SetResponseHeaderLayer,
    trace::TraceLayer,
};

use crate::{
    acceso::{self, Acceso},
    assets, cierre,
    config::Conexion,
    error::{self, AppError},
    pagos, programacion, reservas,
};

#[derive(Debug, Clone)]
pub struct AppState {
    pub db: Connection,
    /// Current time in Lima: `tiempo::ahora` in production, a fixed one in tests.
    pub ahora: fn() -> DateTime<FixedOffset>,
    /// Tells apart the data revisions of two runs of the server.
    pub arranque: i64,
    pub acceso: Acceso,
}

impl AppState {
    pub fn new(db: Connection, ahora: fn() -> DateTime<FixedOffset>, conexion: Conexion) -> Self {
        Self {
            db,
            ahora,
            arranque: chrono::Utc::now().timestamp_millis(),
            acceso: Acceso::nuevo(conexion),
        }
    }
}

/// Scripts only from this server. Inline styles place bookings on the grid.
const CSP: &str = "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; \
                   base-uri 'none'; form-action 'self'; frame-ancestors 'none'";

pub fn router(state: AppState) -> Router {
    let con_sesion = Router::new()
        .route("/", get(programacion::handler::mostrar))
        .route("/reservas/nueva", get(reservas::handler::nueva))
        .route("/reservas/precio", get(reservas::handler::precio_nueva))
        .route("/reservas", axum::routing::post(reservas::handler::crear))
        .route(
            "/reservas/{id}",
            get(reservas::handler::detalle).post(reservas::handler::modificar),
        )
        .route("/reservas/{id}/editar", get(reservas::handler::editar))
        .route(
            "/reservas/{id}/precio",
            get(reservas::handler::precio_cambio),
        )
        .route("/reservas/{id}/pagos/nuevo", get(pagos::handler::nuevo))
        .route(
            "/reservas/{id}/pagos",
            axum::routing::post(pagos::handler::registrar),
        )
        .route(
            "/reservas/{id}/cancelar",
            get(reservas::handler::confirmar_cancelacion).post(reservas::handler::cancelar),
        )
        .route(
            "/reservas/{id}/atender",
            axum::routing::post(reservas::handler::atender),
        )
        .route(
            "/cierre",
            get(cierre::handler::mostrar).post(cierre::handler::cerrar),
        )
        .route("/cierre/confirmar", get(cierre::handler::confirmar))
        .route("/cierre/pendientes", get(cierre::handler::pendientes))
        .route("/cierre/historial", get(cierre::handler::historial))
        .route("/cuenta", get(acceso::handler::cuenta))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            acceso::requiere_sesion,
        ));

    Router::new()
        .merge(con_sesion)
        .route(
            "/login",
            get(acceso::handler::mostrar).post(acceso::handler::ingresar),
        )
        .route("/logout", axum::routing::post(acceso::handler::salir))
        .route("/salud", get(salud))
        .fallback(|| async { AppError::NoEncontrado("Esta página no existe.") })
        .layer(middleware::from_fn(mismo_origen))
        .layer(middleware::from_fn(error::dibujar))
        // Availability must never come from the browser cache.
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(CSP),
        ))
        // Added after the layers above, so static files stay cacheable.
        .route("/public/{*ruta}", get(assets::servir))
        .layer(
            CompressionLayer::new()
                .gzip(true)
                .compress_when(DefaultPredicate::new().and(NotForContentType::const_new("font/"))),
        )
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

async fn salud(State(state): State<AppState>) -> Result<&'static str, AppError> {
    state
        .db
        .call(|c| c.query_row("SELECT COUNT(*) FROM cancha", [], |_| Ok(())))
        .await?;
    Ok("ok")
}

/// Rejects forms sent from other websites: browsers always add `Origin` to a
/// POST, and it must be the address the page was opened with.
async fn mismo_origen(request: Request, next: Next) -> Response {
    if request.method() == Method::POST
        && let Some(origen) = request.headers().get(header::ORIGIN)
    {
        let host = request
            .headers()
            .get(header::HOST)
            .and_then(|v| v.to_str().ok());
        let origen = origen
            .to_str()
            .ok()
            .and_then(|o| o.split_once("://"))
            .map(|(_, resto)| resto);
        if origen.is_none() || origen != host {
            tracing::warn!(?origen, ?host, "cross-origin POST rejected");
            return StatusCode::FORBIDDEN.into_response();
        }
    }
    next.run(request).await
}
