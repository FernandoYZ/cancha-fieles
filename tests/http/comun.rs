//! Requests against the whole router, with a fixed clock.

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{HeaderMap, Request, StatusCode, header},
};
use cancha_fieles::{
    acceso::consola,
    app::{self, AppState},
    config::Conexion,
};
use chrono::{DateTime, FixedOffset};
use tokio_rusqlite::{Connection, rusqlite};
use tower::ServiceExt;

/// Sunday 2026-12-27, 10:10 in Lima.
pub fn reloj() -> DateTime<FixedOffset> {
    DateTime::parse_from_rfc3339("2026-12-27T10:10:00-05:00").unwrap()
}

pub struct App {
    pub router: Router,
    pub db: Connection,
    /// Session sent with every request; empty to act as a stranger.
    pub cookie: String,
}

pub const USUARIO: &str = "ana";
pub const CLAVE: &str = "pelota-roja-7";

pub struct Respuesta {
    pub estado: StatusCode,
    pub cabeceras: HeaderMap,
    pub cuerpo: String,
}

impl Respuesta {
    pub fn cabecera(&self, nombre: &str) -> &str {
        self.cabeceras
            .get(nombre)
            .map_or("", |v| v.to_str().unwrap())
    }

    /// `name=value` of the session cookie, as the browser sends it back.
    pub fn sesion(&self) -> String {
        let cookie = self.cabecera("set-cookie");
        cookie.split(';').next().unwrap_or_default().to_owned()
    }
}

impl App {
    pub async fn nueva() -> Self {
        Self::con(cancha_fieles::db::en_memoria().await.unwrap()).await
    }

    /// Logged in as [`USUARIO`].
    pub async fn con(db: Connection) -> Self {
        let mut app = Self::sin_sesion(db).await;
        let r = app.ingresar(USUARIO, CLAVE).await;
        app.cookie = r.sesion();
        assert!(!app.cookie.is_empty(), "login failed: {}", r.cuerpo);
        app
    }

    pub async fn sin_sesion(db: Connection) -> Self {
        Self::conectada(db, Conexion::Directa).await
    }

    pub async fn conectada(db: Connection, conexion: Conexion) -> Self {
        consola::guardar(&db, USUARIO, CLAVE).await.unwrap();
        Self {
            router: app::router(AppState::new(db.clone(), reloj, conexion)),
            db,
            cookie: String::new(),
        }
    }

    /// POST of the login form, without HTMX.
    pub async fn ingresar(&self, usuario: &str, clave: &str) -> Respuesta {
        self.ingresar_desde("", usuario, clave).await
    }

    /// `reenviada`: value of `X-Forwarded-For`.
    pub async fn ingresar_desde(&self, reenviada: &str, usuario: &str, clave: &str) -> Respuesta {
        self.enviar(
            Request::post("/login")
                .header("X-Forwarded-For", reenviada)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(format!("usuario={usuario}&clave={clave}")))
                .unwrap(),
        )
        .await
    }

    pub async fn enviar(&self, mut request: Request<Body>) -> Respuesta {
        if !self.cookie.is_empty() {
            let cookie = self.cookie.parse().unwrap();
            request.headers_mut().insert(header::COOKIE, cookie);
        }
        let r = self.router.clone().oneshot(request).await.unwrap();
        let (partes, cuerpo) = r.into_parts();
        let bytes = to_bytes(cuerpo, usize::MAX).await.unwrap();
        Respuesta {
            estado: partes.status,
            cabeceras: partes.headers,
            cuerpo: String::from_utf8(bytes.to_vec()).unwrap(),
        }
    }

    /// GET as HTMX does it.
    pub async fn get(&self, uri: &str) -> Respuesta {
        self.enviar(
            Request::get(uri)
                .header("HX-Request", "true")
                .body(Body::empty())
                .unwrap(),
        )
        .await
    }

    /// GET of a direct visit.
    pub async fn visitar(&self, uri: &str) -> Respuesta {
        self.enviar(Request::get(uri).body(Body::empty()).unwrap())
            .await
    }

    /// POST as HTMX does it, from the week view.
    pub async fn post(&self, uri: &str, cuerpo: &str) -> Respuesta {
        self.enviar(
            Request::post(uri)
                .header("HX-Request", "true")
                .header(
                    "HX-Current-URL",
                    "http://localhost/?vista=semana&fecha=2026-12-27",
                )
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(cuerpo.to_owned()))
                .unwrap(),
        )
        .await
    }

    pub async fn reservar(&self, cancha: u8, fecha: &str, inicio: &str, fin: &str) -> Respuesta {
        self.post("/reservas", &formulario(cancha, fecha, inicio, fin))
            .await
    }

    pub async fn valor<T>(&self, sql: &'static str) -> T
    where
        T: rusqlite::types::FromSql + Send + 'static,
    {
        self.db
            .call(move |c| c.query_row(sql, [], |r| r.get(0)))
            .await
            .unwrap()
    }

    pub async fn sql(&self, sql: &'static str) -> Result<(), String> {
        self.db
            .call(move |c| c.execute_batch(sql))
            .await
            .map_err(|e| e.to_string())
    }
}

pub fn formulario(cancha: u8, fecha: &str, inicio: &str, fin: &str) -> String {
    format!(
        "cancha_id={cancha}&fecha={fecha}&hora_inicio={inicio}&hora_fin={fin}&responsable=CHUNGA&observaciones="
    )
}
