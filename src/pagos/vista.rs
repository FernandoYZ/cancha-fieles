//! Payment pieces of the booking detail, and the form for a new payment.

use maud::{Markup, html};

use super::{
    handler::{Errores, Formulario},
    modelo::{EstadoPago, Metodo, Pago},
};
use crate::{
    dinero::Centimos,
    plantillas::{encabezado, mensaje_error, volver_al_detalle},
    reservas::modelo::{Estado, Reserva},
    tiempo,
};

/// Empty circle, half circle or check: the shape tells the state, not only
/// the color of the label around it.
pub(crate) fn indicador(estado: EstadoPago) -> Markup {
    html! { i class={ "pago " (estado.clave()) } aria-hidden="true" {} }
}

pub(crate) fn importe(etiqueta: &str, valor: Centimos) -> Markup {
    html! { div { dt { (etiqueta) } dd { (valor) } } }
}

/// Price, total paid, balance, state and history of a booking.
pub(crate) fn cuenta(r: &Reserva, pagos: &[Pago]) -> Markup {
    let activa = r.estado == Estado::Activa;
    html! {
        section.cobro aria-label="Pagos" {
            @if activa {
                p class={ "estado-pago etiqueta " (r.estado_pago().clave()) } { (indicador(r.estado_pago())) (r.estado_pago().nombre()) }
            }
            dl.importes {
                (importe("Precio total", r.precio))
                (importe("Total pagado", r.pagado))
                // Whether a cancelled booking still owes money is not defined.
                @if activa { (importe("Saldo pendiente", r.saldo())) }
            }
            @if !pagos.is_empty() {
                h3 { "Historial de pagos" }
                ol.pagos {
                    @for p in pagos {
                        li {
                            p { (p.metodo.nombre()) strong { (p.monto) } }
                            p.momento { (tiempo::momento(&p.fecha)) }
                            @if !p.observacion.is_empty() { p.observacion { (p.observacion) } }
                        }
                    }
                }
            } @else if activa {
                p.nota { "Todavía no hay pagos." }
            }
        }
    }
}

pub(super) fn formulario(r: &Reserva, vistos: usize, f: &Formulario, e: &Errores) -> Markup {
    let accion = format!("/reservas/{}/pagos", r.id);
    html! {
        (encabezado("Registrar pago", &format!("/reservas/{}", r.id)))
        form.panel-cuerpo method="post" action=(accion) novalidate
            hx-post=(accion) hx-target="#panel-contenido" hx-swap="innerHTML"
            hx-disabled-elt="find button[type=submit]" {
            @if let Some(general) = e.general { div.alerta role="alert" { p { (general) } } }
            p.resumen {
                strong { (r.responsable) } br;
                (r.cancha) ", " (tiempo::fecha_corta(r.fecha)) ", " (tiempo::rango(r.inicio, r.fin))
            }
            dl.importes {
                (importe("Precio total", r.precio))
                (importe("Total pagado", r.pagado))
                (importe("Saldo pendiente", r.saldo()))
            }
            div.campo {
                label for="f-importe" { "Importe en soles" }
                div.con-boton {
                    input #f-importe type="text" name="importe" value=(f.importe)
                        inputmode="decimal" autocomplete="off" maxlength="12" enterkeyhint="done" autofocus
                        aria-invalid=[e.importe.as_ref().map(|_| "true")]
                        aria-describedby=[e.importe.as_ref().map(|_| "e-importe")];
                    // app.js copies the amount into the field.
                    button.boton type="button" data-importe=(r.saldo().numero()) { "Todo el saldo" }
                }
                (mensaje_error("e-importe", e.importe.as_deref()))
            }
            fieldset.campo aria-describedby=[e.metodo.map(|_| "e-metodo")] {
                legend { "Método de pago" }
                div.opciones.neutras {
                    @for m in Metodo::TODOS {
                        label {
                            input type="radio" name="metodo" value=(m.clave()) checked[f.metodo == m.clave()];
                            span { (m.nombre()) }
                        }
                    }
                }
                (mensaje_error("e-metodo", e.metodo))
            }
            div.campo {
                label for="f-observacion" { "Observación " span.opcional { "(opcional)" } }
                input #f-observacion type="text" name="observacion" value=(f.observacion)
                    maxlength="200" autocomplete="off" enterkeyhint="done";
                (mensaje_error("e-observacion", e.observacion))
            }
            input type="hidden" name="pagos_vistos" value=(vistos);
            div.acciones {
                button.boton.principal type="submit" { "Registrar pago" }
                (volver_al_detalle(r.id))
            }
        }
    }
}
