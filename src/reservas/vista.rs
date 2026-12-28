//! Screens of the panel: form, detail and cancellation.

use chrono::NaiveDate;
use maud::{Markup, html};

use super::{
    formulario::{Cotizacion, Errores, Formulario, SIN_PAGO},
    modelo::{Cancha, Estado, Reserva},
};
use crate::{
    dinero::Centimos,
    pagos::{
        self,
        modelo::{Metodo, Pago},
    },
    plantillas::{encabezado, mensaje_error, volver_al_detalle},
    programacion::{self, Vista},
    tiempo::{self, APERTURA, CIERRE, INTERVALO},
};

/// Screen behind the panel, which a saved change replaces: the schedule or the
/// daily closing.
const PANTALLA: &str = "#programa, #ingresos";

/// Form for a new booking, or for changing `actual`.
pub(super) fn formulario(
    actual: Option<&Reserva>,
    canchas: &[Cancha],
    f: &Formulario,
    e: &Errores,
) -> Markup {
    let id = actual.map(|r| r.id);
    let (titulo, accion, boton) = match id {
        Some(id) => (
            "Modificar separación",
            format!("/reservas/{id}"),
            "Guardar cambios",
        ),
        None => (
            "Nueva separación",
            "/reservas".to_owned(),
            "Registrar separación",
        ),
    };
    let volver = tiempo::leer_fecha(&f.fecha)
        .map_or_else(|| "/".to_owned(), |d| programacion::url(Vista::Dia, d));
    let repite = f.repetir.is_some();
    html! {
        (encabezado(titulo, &volver))
        form.panel-cuerpo method="post" action=(accion) novalidate
            hx-post=(accion) hx-target=(PANTALLA) hx-swap="outerHTML"
            hx-disabled-elt="find button[type=submit]" hx-disinherit="*" {
            @if let Some((primera, detalle)) = e.general.split_first() {
                div.alerta role="alert" {
                    p { (primera) }
                    @if !detalle.is_empty() { ul { @for linea in detalle { li { (linea) } } } }
                }
            }
            fieldset.campo aria-describedby=[e.cancha.map(|_| "e-cancha")] {
                legend { "Cancha" }
                div.opciones {
                    @for c in canchas {
                        label class=(c.color()) {
                            input type="radio" name="cancha_id" value=(c.id)
                                checked[f.cancha_id == c.id.to_string()];
                            span { (c.nombre) }
                        }
                    }
                }
                (mensaje_error("e-cancha", e.cancha))
            }
            div.campo {
                label for="f-fecha" { "Fecha" }
                input #f-fecha type="date" name="fecha" value=(f.fecha)
                    aria-invalid=[e.fecha.map(|_| "true")] aria-describedby=[e.fecha.map(|_| "e-fecha")];
                (mensaje_error("e-fecha", e.fecha))
            }
            div.campo {
                div.par {
                    (selector_hora("f-inicio", "hora_inicio", "Desde", APERTURA, &f.hora_inicio, e))
                    (selector_hora("f-fin", "hora_fin", "Hasta", APERTURA + INTERVALO, &f.hora_fin, e))
                }
                (mensaje_error("e-horario", e.horario))
            }
            // The delay lets app.js move the end after the start changes.
            div.precio aria-live="polite"
                hx-get=(id.map_or_else(|| "/reservas/precio".to_owned(), |id| format!("/reservas/{id}/precio")))
                hx-trigger="change from:closest form delay:50ms"
                hx-include="#f-fecha, #f-inicio, #f-fin"
                hx-target="this" hx-swap="innerHTML" hx-sync="this:replace" {
                (cotizacion(f.cotizar(actual)))
            }
            div.campo {
                label for="f-responsable" { "Responsable o grupo" }
                input #f-responsable type="text" name="responsable" value=(f.responsable)
                    maxlength="80" autocomplete="off" autocapitalize="words" enterkeyhint="done"
                    autofocus[id.is_none() && !f.hora_inicio.is_empty()]
                    aria-invalid=[e.responsable.map(|_| "true")]
                    aria-describedby=[e.responsable.map(|_| "e-responsable")];
                (mensaje_error("e-responsable", e.responsable))
            }
            @if id.is_none() { (pago_inicial(f, e)) }
            div.campo {
                label for="f-observaciones" { "Observaciones " span.opcional { "(opcional)" } }
                textarea #f-observaciones name="observaciones" rows="2" maxlength="500" { (f.observaciones) }
                (mensaje_error("e-observaciones", e.observaciones))
            }
            @if id.is_none() {
                div.campo.repeticion {
                    label.interruptor {
                        span { "Repetir cada semana" }
                        input type="checkbox" name="repetir" role="switch" checked[repite];
                    }
                    div.hasta {
                        label for="f-hasta" { "Hasta el" }
                        input #f-hasta type="date" name="repetir_hasta" value=(f.repetir_hasta)
                            aria-invalid=[e.repetir.map(|_| "true")]
                            aria-describedby=[e.repetir.map(|_| "e-repetir")];
                        (mensaje_error("e-repetir", e.repetir))
                    }
                }
            } @else {
                input type="hidden" name="version" value=(f.version);
            }
            div.acciones { button.boton.principal type="submit" { (boton) } }
        }
    }
}

/// Payment received while booking, so it does not take a second visit.
fn pago_inicial(f: &Formulario, e: &Errores) -> Markup {
    let opcion = |clave: &str, nombre: &str, marcada: bool| {
        html! {
            label {
                input type="radio" name="pago_metodo" value=(clave) checked[marcada];
                span { (nombre) }
            }
        }
    };
    let ninguno = Metodo::leer(&f.pago_metodo).is_none();
    html! {
        div.pago-inicial {
            fieldset.campo aria-describedby=[e.pago_metodo.map(|_| "e-pago-metodo")] {
                legend { "¿Ya pagó?" }
                div.opciones.neutras.dos-filas {
                    (opcion(SIN_PAGO, "Todavía no", ninguno))
                    @for m in Metodo::TODOS { (opcion(m.clave(), m.nombre(), f.pago_metodo == m.clave())) }
                }
                (mensaje_error("e-pago-metodo", e.pago_metodo))
            }
            div.campo.importe-inicial {
                label for="f-pago-importe" { "¿Cuánto pagó? " span.opcional { "(en soles)" } }
                div.con-boton {
                    input #f-pago-importe type="text" name="pago_importe" value=(f.pago_importe)
                        inputmode="decimal" autocomplete="off" maxlength="12" enterkeyhint="done"
                        aria-invalid=[e.pago_importe.as_ref().map(|_| "true")]
                        aria-describedby=[e.pago_importe.as_ref().map(|_| "e-pago-importe")];
                    // app.js copies the price on screen into the field.
                    button.boton type="button" data-copiar-precio { "Pagó todo" }
                }
                (mensaje_error("e-pago-importe", e.pago_importe.as_deref()))
                p.nota.por-fecha { "El pago queda en la primera fecha." }
            }
        }
    }
}

fn selector_hora(
    id: &str,
    nombre: &str,
    etiqueta: &str,
    desde: u16,
    elegida: &str,
    e: &Errores,
) -> Markup {
    let elegida = tiempo::leer_hora(elegida);
    html! {
        div {
            label for=(id) { (etiqueta) }
            select id=(id) name=(nombre) aria-invalid=[e.horario.map(|_| "true")]
                aria-describedby=[e.horario.map(|_| "e-horario")] {
                option value="" { "Elegir" }
                @for m in tiempo::intervalos(desde, desde + (CIERRE - APERTURA)) {
                    option value=(tiempo::hora_iso(m)) selected[elegida == Some(m)] { (tiempo::hora(m)) }
                }
            }
        }
    }
}

/// Price of the time chosen in the form. For a booking being changed, also
/// what changes with it.
pub(super) fn cotizacion(c: Cotizacion) -> Markup {
    let Some(precio) = c.precio else {
        return html! { p.nota { "Elige el horario para ver el precio." } };
    };
    html! {
        p.total data-importe=(precio.numero()) { "Precio" span.por-fecha { " por fecha" } strong { (precio) } }
        @if let Some((antes, pagado)) = c.actual {
            // Sent back on save, to know that this price was on screen.
            input type="hidden" name="precio_visto" value=(precio.valor());
            @if precio != antes { p.nota { "Antes: " (antes) "." } }
            @if pagado > precio {
                p.error { (excedente(precio, pagado)) }
            } @else if pagado > Centimos::CERO {
                p.nota { "Pagado: " (pagado) ". Saldo: " (precio - pagado) "." }
            }
        }
    }
}

fn excedente(precio: Centimos, pagado: Centimos) -> String {
    format!(
        "Los pagos registrados ({pagado}) superan el nuevo precio ({precio}) por {}. \
         Elige un horario que cueste {pagado} o más. Los pagos se conservan.",
        pagado - precio
    )
}

/// `serie`: active bookings from this one on, and the date of the last.
pub(super) fn detalle(
    r: &Reserva,
    serie: Option<(i64, NaiveDate)>,
    historial: &[Pago],
    hoy: NaiveDate,
) -> Markup {
    let volver = programacion::url(Vista::Dia, r.fecha);
    html! {
        (encabezado(&r.responsable, &volver))
        div.panel-cuerpo {
            @if r.estado == Estado::Cancelada {
                div.alerta {
                    p { "Esta separación está cancelada. El horario quedó libre." }
                    @if !historial.is_empty() {
                        "Tiene pagos registrados. El sistema los conserva y no los da por devueltos."
                    }
                }
            }
            div.cuando {
                p.horario { (tiempo::rango(r.inicio, r.fin)) }
                p.fecha { (tiempo::fecha_larga(r.fecha)) }
                p.lugar { (r.cancha) ", " (tiempo::duracion(r.fin - r.inicio)) }
                @if r.atendida { p.marca.si { "Atendida" } }
            }
            @if let Some((_, ultima)) = serie.filter(|(cantidad, _)| *cantidad > 1) {
                p.nota { "Se repite cada semana, hasta el " (tiempo::fecha_larga(ultima)) "." }
            }
            @if !r.observaciones.is_empty() { p.nota.texto { (r.observaciones) } }
            (pagos::vista::cuenta(r, historial))
            @if r.estado == Estado::Activa {
                div.acciones {
                    @if r.saldo() > Centimos::CERO {
                        a.boton.principal href={ "/reservas/" (r.id) "/pagos/nuevo" } { "Registrar pago" }
                    }
                    @if r.atendida {
                        (atender(r.id, "no", "Quitar marca de atendida"))
                    } @else if r.fecha <= hoy {
                        (atender(r.id, "si", "Marcar como atendida"))
                    }
                    a.boton href={ "/reservas/" (r.id) "/editar" } { "Modificar" }
                    @if !r.atendida {
                        a.boton.peligro href={ "/reservas/" (r.id) "/cancelar" } { "Cancelar separación" }
                    }
                }
            }
        }
    }
}

fn atender(id: i64, valor: &str, texto: &str) -> Markup {
    let accion = format!("/reservas/{id}/atender");
    html! {
        form method="post" action=(accion)
            hx-post=(accion) hx-target="#panel-contenido" hx-swap="innerHTML"
            hx-disabled-elt="find button" {
            button.boton type="submit" name="atendida" value=(valor) { (texto) }
        }
    }
}

/// `con_pagos`: how many of the bookings in `serie` have payments.
pub(super) fn confirmar_cancelacion(
    r: &Reserva,
    serie: Option<(i64, NaiveDate)>,
    con_pagos: i64,
) -> Markup {
    let accion = format!("/reservas/{}/cancelar", r.id);
    let siguientes = serie.map_or(1, |(cantidad, _)| cantidad);
    html! {
        (encabezado("¿Cancelar esta separación?", &programacion::url(Vista::Dia, r.fecha)))
        form.panel-cuerpo method="post" action=(accion)
            hx-post=(accion) hx-target=(PANTALLA) hx-swap="outerHTML"
            hx-disabled-elt="find button[type=submit]" {
            p.resumen {
                strong { (r.responsable) } br;
                (r.cancha) ", " (tiempo::fecha_larga(r.fecha)) br;
                (tiempo::rango(r.inicio, r.fin))
            }
            p { "El horario quedará libre para otra separación." }
            @if r.pagado > Centimos::CERO {
                p.nota.texto {
                    "Tiene " (r.pagado) " en pagos registrados. Quedan en el historial y el sistema no los da por devueltos."
                }
            }
            @if siguientes > 1 {
                fieldset.campo.lista-opciones {
                    legend { "Se repite cada semana. ¿Qué cancelas?" }
                    label { input type="radio" name="alcance" value="esta" checked; span { "Solo esta fecha" } }
                    label {
                        input type="radio" name="alcance" value="siguientes";
                        span { "Esta y las siguientes (" (siguientes) " fechas)" }
                    }
                    @match con_pagos {
                        0 => {},
                        1 => p.nota { "1 de estas fechas tiene pagos registrados." },
                        n => p.nota { (n) " de estas fechas tienen pagos registrados." },
                    }
                }
            }
            div.acciones {
                button.boton.peligro.lleno type="submit" { "Cancelar separación" }
                (volver_al_detalle(r.id))
            }
        }
    }
}
