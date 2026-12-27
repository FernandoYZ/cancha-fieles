use std::{
    net::{IpAddr, SocketAddr},
    time::Instant,
};

use axum::{
    Extension, Form,
    extract::{ConnectInfo, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
};
use maud::{Markup, html};
use serde::Deserialize;

use super::{clave, repositorio, repositorio::Usuario, sesion, usuario_actual};
use crate::{
    app::AppState,
    assets,
    error::AppError,
    plantillas::{self, htmx::Htmx},
};

const CREDENCIALES: &str = "Usuario o contraseña incorrectos";
const BLOQUEADO: &str = "Demasiados intentos. Intenta de nuevo en 15 minutos.";

#[derive(Default, Deserialize)]
#[serde(default)]
pub(crate) struct Ingreso {
    usuario: String,
    clave: String,
}

/// `GET /login`
pub(crate) async fn mostrar(
    State(state): State<AppState>,
    cabeceras: HeaderMap,
) -> Result<Response, AppError> {
    Ok(if usuario_actual(&state, &cabeceras).await?.is_some() {
        Redirect::to("/").into_response()
    } else {
        vista_login("", None).into_response()
    })
}

/// `POST /login`
pub(crate) async fn ingresar(
    State(state): State<AppState>,
    conexion: Option<Extension<ConnectInfo<SocketAddr>>>,
    cabeceras: HeaderMap,
    Form(ingreso): Form<Ingreso>,
) -> Result<Response, AppError> {
    let ip = state.acceso.ip(conexion.map(|c| c.0.0), &cabeceras);
    // A task of its own: if the client disconnects, the request is dropped but
    // the attempt still ends, is counted and keeps its turn.
    tokio::spawn(intentar(state, ip, ingreso))
        .await
        .map_err(|e| AppError::Base(e.to_string()))?
}

async fn intentar(state: AppState, ip: IpAddr, ingreso: Ingreso) -> Result<Response, AppError> {
    let nombre = ingreso.usuario.trim().to_owned();

    // Held until the result is recorded.
    let mut intentos = state.acceso.intentos.turno().await;
    if intentos.bloqueada(ip, Instant::now()) {
        tracing::warn!(%ip, "login blocked: too many failures");
        let pagina = vista_login(&nombre, Some(BLOQUEADO));
        return Ok((StatusCode::TOO_MANY_REQUESTS, pagina).into_response());
    }

    let buscado = nombre.clone();
    let usuario = state
        .db
        .call(move |c| repositorio::por_nombre(c, &buscado))
        .await?;
    // Slow on purpose, so it runs away from the threads that serve requests.
    let usuario = tokio::task::spawn_blocking(move || {
        let hash = usuario.as_ref().map_or(&*clave::SENUELO, |u| &u.clave);
        let correcta = clave::verificar(&ingreso.clave, hash);
        usuario.filter(|_| correcta)
    })
    .await
    .map_err(|e| AppError::Base(e.to_string()))?;

    let Some(usuario) = usuario else {
        intentos.fallo(ip, &nombre, Instant::now());
        tracing::warn!(%ip, "failed login");
        let pagina = vista_login(&nombre, Some(CREDENCIALES));
        return Ok((StatusCode::UNAUTHORIZED, pagina).into_response());
    };
    intentos.exito(ip, &nombre);
    let ahora = (state.ahora)().timestamp();
    let token = state.acceso.llave.firmar(usuario.id, &usuario.clave, ahora);
    Ok((
        [(
            header::SET_COOKIE,
            state.acceso.cookie(&token, sesion::DURACION_SEGUNDOS),
        )],
        Redirect::to("/"),
    )
        .into_response())
}

/// `POST /logout`
pub(crate) async fn salir(State(state): State<AppState>) -> Response {
    (
        [(header::SET_COOKIE, state.acceso.cookie("", 0))],
        Redirect::to("/login"),
    )
        .into_response()
}

/// `GET /cuenta`: who is logged in, and the way out.
pub(crate) async fn cuenta(Extension(usuario): Extension<Usuario>, htmx: Htmx) -> Response {
    let contenido = html! {
        (plantillas::encabezado(&usuario.nombre, "/"))
        // A real navigation: the whole screen changes.
        form.panel-cuerpo method="post" action="/logout" hx-boost="false" {
            p.nota { "Tienes la sesión abierta en este dispositivo." }
            div.acciones { button.boton type="submit" { "Cerrar sesión" } }
        }
    };
    if htmx.fragmento {
        contenido.into_response()
    } else {
        plantillas::pagina_simple("Tu sesión", contenido).into_response()
    }
}

fn vista_login(usuario: &str, error: Option<&str>) -> Markup {
    plantillas::documento(
        "Iniciar sesión",
        html! {
            main.ingreso {
                img src=(assets::url("images/icono-192.png")) alt="" width="72" height="72";
                h1 { (plantillas::NOMBRE) }
                p { "Identifícate para continuar" }
                form method="post" action="/login" {
                    @if let Some(error) = error { p.error role="alert" { (error) } }
                    div.campo {
                        label for="usuario" { "Usuario" }
                        input #usuario type="text" name="usuario" value=(usuario) required maxlength="40"
                            autofocus[usuario.is_empty()] autocomplete="username"
                            autocapitalize="none" spellcheck="false" enterkeyhint="next";
                    }
                    div.campo {
                        label for="clave" { "Clave" }
                        input #clave type="password" name="clave" required
                            autofocus[!usuario.is_empty()] autocomplete="current-password" enterkeyhint="go";
                    }
                    button.boton.principal type="submit" { "Iniciar sesión" }
                }
            }
        },
    )
}
