//! Users, login and sessions, modelled on `cnsv-kiosco`:
//!
//! - passwords are stored as Argon2id hashes;
//! - the session is a signed cookie; its key is created at startup, so a
//!   restart logs everyone out;
//! - five failed logins in 15 minutes block that device's address.
//!
//! There are no roles, and users are managed from the console ([`consola`]).

mod clave;
pub mod consola;
pub(crate) mod handler;
mod intentos;
mod repositorio;
mod sesion;

use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use axum::{
    extract::{Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Redirect, Response},
};

use self::{intentos::Intentos, repositorio::Usuario, sesion::Llave};
use crate::{app::AppState, config::Conexion, error::AppError};

/// Login part of the shared state.
#[derive(Debug, Clone)]
pub struct Acceso {
    conexion: Conexion,
    llave: Llave,
    intentos: Intentos,
}

impl Acceso {
    pub(crate) fn nuevo(conexion: Conexion) -> Self {
        Self {
            conexion,
            llave: Llave::aleatoria(),
            intentos: Intentos::default(),
        }
    }

    /// `Set-Cookie` for the session; zero seconds deletes it.
    fn cookie(&self, valor: &str, segundos: i64) -> HeaderValue {
        let solo_https = match self.conexion {
            Conexion::Directa => "",
            Conexion::Proxy => "; Secure",
        };
        HeaderValue::try_from(format!(
            "{}={valor}; Path=/; Max-Age={segundos}; HttpOnly; SameSite=Lax{solo_https}",
            sesion::COOKIE
        ))
        .expect("the session token is ASCII")
    }

    /// Address of the device, for the limit of failed logins.
    fn ip(&self, conexion: Option<SocketAddr>, cabeceras: &HeaderMap) -> IpAddr {
        let reenviada = match self.conexion {
            // Anyone on the network could write this header.
            Conexion::Directa => None,
            Conexion::Proxy => cabeceras
                .get_all("x-forwarded-for")
                .iter()
                .filter_map(|v| v.to_str().ok())
                .flat_map(|v| v.split(','))
                .next_back()
                .and_then(|ip| ip.trim().parse().ok()),
        };
        reenviada
            .or(conexion.map(|c| c.ip()))
            .unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED))
    }
}

/// Lets a request through only with a valid session, and gives the handlers
/// the user as an `Extension<Usuario>`.
pub(crate) async fn requiere_sesion(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Response {
    match usuario_actual(&state, request.headers()).await {
        Ok(Some(usuario)) => {
            request.extensions_mut().insert(usuario);
            next.run(request).await
        }
        // HTMX would paint the login page inside the current screen, so it is
        // told to leave the page instead.
        Ok(None) if request.headers().contains_key("hx-request") => {
            (StatusCode::UNAUTHORIZED, [("HX-Redirect", "/login")]).into_response()
        }
        Ok(None) => Redirect::to("/login").into_response(),
        Err(error) => error.into_response(),
    }
}

/// User of the session cookie. It is read from the database every time, so
/// removing a user or changing the password ends their sessions at once.
async fn usuario_actual(
    state: &AppState,
    cabeceras: &HeaderMap,
) -> Result<Option<Usuario>, AppError> {
    let Some(token) = leer_cookie(cabeceras, sesion::COOKIE).and_then(sesion::Token::leer) else {
        return Ok(None);
    };
    let id = token.id_usuario;
    let usuario = state.db.call(move |c| repositorio::por_id(c, id)).await?;
    let ahora = (state.ahora)().timestamp();
    Ok(usuario.filter(|u| state.acceso.llave.valida(&token, &u.clave, ahora)))
}

fn leer_cookie<'a>(cabeceras: &'a HeaderMap, nombre: &str) -> Option<&'a str> {
    cabeceras
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|par| {
            let (clave, valor) = par.trim().split_once('=')?;
            (clave == nombre).then_some(valor)
        })
}
