//! Document shell and pieces shared by every screen.

pub(crate) mod htmx;

use maud::{DOCTYPE, Markup, html};

use crate::assets;

/// Name of the business, as its customers know it.
pub(crate) const NOMBRE: &str = "Cancha de los Fieles";
/// Fits under the icon on a phone. `manifest.json` repeats both names.
const NOMBRE_CORTO: &str = "Los Fieles";

/// - 422 and 409 bring the form back with its errors, other errors a notice:
///   all of them are swapped in.
/// - Snapshots of old screens would show stale availability, so no history
///   cache. Scroll is kept by `app.js`.
/// - No settle delay: new links work from the moment they are visible.
/// - No `eval` and no injected styles, to work under the CSP.
const HTMX_CONFIG: &str = r#"{"historyCacheSize":0,"refreshOnHistoryMiss":true,"defaultSettleDelay":0,"scrollIntoViewOnBoost":false,"includeIndicatorStyles":false,"allowEval":false,"timeout":15000,"responseHandling":[{"code":"204","swap":false},{"code":"[23]..","swap":true},{"code":"[45]..","swap":true,"error":true}]}"#;

/// Whole document around a screen, with the empty panel and notice area that
/// HTMX fills.
pub(crate) fn documento(titulo: &str, contenido: Markup) -> Markup {
    html! {
        (DOCTYPE)
        html lang="es-PE" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover, interactive-widget=resizes-content";
                meta name="theme-color" content="#f1f4ee";
                meta name="mobile-web-app-capable" content="yes";
                meta name="apple-mobile-web-app-capable" content="yes";
                meta name="apple-mobile-web-app-status-bar-style" content="default";
                meta name="apple-mobile-web-app-title" content=(NOMBRE_CORTO);
                meta name="htmx-config" content=(HTMX_CONFIG);
                title { (titulo) " | " (NOMBRE) }
                link rel="icon" href=(assets::url("images/icono-192.png")) type="image/png";
                link rel="apple-touch-icon" href=(assets::url("images/icono-180.png"));
                link rel="manifest" href=(assets::url("manifest.json"));
                link rel="preload" href="/public/fonts/archivo-latin.woff2" as="font" type="font/woff2" crossorigin;
                link rel="stylesheet" href=(assets::url("css/app.css"));
                script src=(assets::url("js/vendor/htmx-2.0.11.min.js")) defer {}
                script src=(assets::url("js/app.js")) defer {}
            }
            body hx-indicator="#carga" {
                div #carga aria-hidden="true" {}
                (contenido)
                // Links inside the panel load their screen in the same panel.
                dialog #panel aria-labelledby="panel-titulo" {
                    div #panel-contenido
                        hx-boost="true" hx-target="#panel-contenido" hx-swap="innerHTML"
                        hx-push-url="false" hx-sync="this:replace" {}
                }
                div #aviso popover="manual" role="status" {}
            }
        }
    }
}

/// Full page for what is normally shown in the panel: direct visits, or a
/// browser without JavaScript. There is no schedule or panel to update here,
/// so its forms and links work as plain ones.
pub(crate) fn pagina_simple(titulo: &str, contenido: Markup) -> Markup {
    documento(titulo, html! { main.hoja hx-disable { (contenido) } })
}

/// Confirmation that travels next to the main fragment of a response.
pub(crate) fn aviso_oob(mensaje: &str) -> Markup {
    html! { div #aviso hx-swap-oob="innerHTML" { p { (mensaje) } } }
}

/// Problem that travels next to the main fragment of a response.
pub(crate) fn error_oob(mensaje: &str) -> Markup {
    html! { div #aviso hx-swap-oob="innerHTML" { (aviso_error(mensaje)) } }
}

pub(crate) fn aviso_error(mensaje: &str) -> Markup {
    html! { p.error role="alert" { (mensaje) } }
}

/// Problem of a form field, below it.
pub(crate) fn mensaje_error(id: &str, texto: Option<&str>) -> Markup {
    html! { @if let Some(texto) = texto { p.error id=(id) { (texto) } } }
}

/// Link from a form back to the detail, in the panel. It says so itself: it
/// would otherwise inherit where the form sends its answer.
pub(crate) fn volver_al_detalle(reserva_id: i64) -> Markup {
    html! {
        a.boton href={ "/reservas/" (reserva_id) } hx-target="#panel-contenido" hx-swap="innerHTML"
            hx-disabled-elt="unset" { "Volver" }
    }
}

/// Title and close button of the panel. Without JavaScript the button is a plain link
/// back to the schedule.
pub(crate) fn encabezado(titulo: &str, volver: &str) -> Markup {
    html! {
        header.panel-cabecera {
            h2 #panel-titulo { (titulo) }
            a.cerrar href=(volver) data-cerrar aria-label="Cerrar" {
                svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor"
                    stroke-width="2.25" stroke-linecap="round" aria-hidden="true" {
                    path d="M6 6l12 12M18 6L6 18" {}
                }
            }
        }
    }
}
