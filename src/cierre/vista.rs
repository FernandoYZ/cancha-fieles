use chrono::{Datelike, Months, NaiveDate};
use maud::{Markup, html};

use super::{
    handler::{Historial, Jornada},
    modelo::{Deuda, Movimiento, Posteriores, Resumen},
    url, url_historial,
};
use crate::{
    dinero::Centimos,
    pagos::{
        modelo::{Metodo, Pago},
        vista::{importe, indicador},
    },
    plantillas::encabezado,
    programacion::vista::{Pestana, barra, icono, tira_de_dias},
    reservas::modelo::{Estado, Reserva},
    tiempo,
};

/// Shell of both screens. Every navigation replaces this element, and
/// `refrescar` is fired by app.js; an unchanged screen answers 204.
fn marco(
    clase: &str,
    direccion: &str,
    revision: &str,
    cabecera: &Markup,
    contenido: &Markup,
    barra: &Markup,
) -> Markup {
    html! {
        main #cierre class=(clase)
            hx-get={ (direccion) "&rev=" (revision) } hx-trigger="refrescar"
            hx-swap="outerHTML" hx-sync="this:drop" hx-disinherit="*" {
            header.cabecera
                hx-boost="true" hx-target="#cierre" hx-swap="outerHTML"
                hx-replace-url="true" hx-sync="#cierre:replace" { (cabecera) }
            div.cierre-cuerpo { (contenido) }
            (barra)
        }
    }
}

/// `N separación` or `N separaciones`.
fn separaciones(n: i64) -> String {
    let palabra = if n == 1 {
        "separación"
    } else {
        "separaciones"
    };
    format!("{n} {palabra}")
}

// ---- One date ----

pub(super) fn jornada(j: &Jornada) -> Markup {
    let cabecera = html! {
        label.titulo {
            strong { (tiempo::dia(j.fecha)) " " (j.fecha.day()) (icono("M7 10l5 5 5-5")) }
            span { (tiempo::mes(j.fecha)) " de " (j.fecha.year()) }
            input type="date" name="fecha" value=(j.fecha) aria-label="Ir a una fecha"
                hx-get="/cierre" hx-trigger="change";
        }
        a.hoy href=(url(j.hoy)) aria-current=[(j.fecha == j.hoy).then_some("date")] { "Hoy" }
        nav.fechas aria-label="Fechas" {
            a.flecha href=(url(tiempo::sumar_dias(j.fecha, -7))) aria-label="Semana anterior" { (icono("M15 5l-7 7 7 7")) }
            (tira_de_dias(j.fecha, j.hoy, url))
            a.flecha href=(url(tiempo::sumar_dias(j.fecha, 7))) aria-label="Semana siguiente" { (icono("M9 5l7 7-7 7")) }
        }
    };
    let contenido = html! {
        div.cierre-titulo {
            h1 { "Cierre diario" }
            @if j.cierre.is_some() {
                p.etiqueta.pagado { "Jornada cerrada" }
            } @else if j.fecha <= j.hoy {
                p.etiqueta.parcial { "Jornada abierta" }
            }
            a.enlace href=(url_historial(j.fecha)) hx-boost="true" hx-target="#cierre"
                hx-swap="outerHTML show:window:top" hx-push-url="true" { "Historial" }
        }
        @if let Some(cierre) = &j.cierre {
            p.nota { "Cifras registradas al cerrar, el " (tiempo::momento(&cierre.cerrado)) "." }
        }
        @if let Some(p) = &j.posteriores { (posteriores(&j.resumen, p)) }
        (recaudacion(&j.resumen))
        (reservas_del_dia(&j.resumen))
        @if j.cierre.is_none() && j.fecha <= j.hoy {
            a.boton.principal.cerrar-jornada href={ "/cierre/confirmar?fecha=" (j.fecha) }
                hx-boost="true" hx-target="#panel-contenido" hx-swap="innerHTML"
                hx-push-url="false" hx-sync="#panel-contenido:replace" { "Cerrar jornada" }
        }
        div.columnas hx-boost="true" hx-target="#panel-contenido" hx-swap="innerHTML"
            hx-push-url="false" hx-sync="#panel-contenido:replace" {
            (pendientes_de_cobro(j))
            section.tarjeta {
                h2 { "Pagos recibidos este día" }
                @if j.pagos.is_empty() {
                    p.nota { "No hay pagos registrados en esta fecha." }
                } @else {
                    (lista_de_pagos(&j.pagos, |p| tiempo::hora_de(&p.fecha)))
                }
            }
            section.tarjeta {
                h2 { "Separaciones de este día" }
                @if j.reservas.is_empty() {
                    p.nota { "No hay separaciones en esta fecha." }
                } @else {
                    @if j.cierre.is_some() { p.nota { "Como están ahora." } }
                    ul.filas { @for r in &j.reservas { (atencion(r, j.hoy)) } }
                }
            }
        }
    };
    marco(
        "dia",
        &url(j.fecha),
        &j.revision,
        &cabecera,
        &contenido,
        &barra(Pestana::Cierre, j.fecha, j.hoy),
    )
}

/// Money that came in on the date, whatever booking it was for.
fn recaudacion(r: &Resumen) -> Markup {
    html! {
        section.tarjeta.recibido {
            p.total-dia { "Total recibido " strong { (r.recaudado()) } }
            dl.importes {
                @for m in Metodo::TODOS { (importe(m.nombre(), r.por_metodo(m))) }
            }
            p.nota { "Pagos registrados en esta fecha, de cualquier separación." }
        }
    }
}

/// Bookings for the date: what they are worth, not what came in that day.
fn reservas_del_dia(r: &Resumen) -> Markup {
    let cantidad = |etiqueta: &str, n: i64| html! { div { dt { (etiqueta) } dd { (n) } } };
    html! {
        section.tarjeta {
            h2 { "Separaciones para este día" }
            dl.importes.cantidades {
                (cantidad("Programadas", r.programadas()))
                (cantidad("Atendidas", r.atendidas))
                (cantidad("Por atender", r.por_atender))
                (cantidad("Canceladas", r.canceladas))
            }
            dl.importes {
                (importe("Valor", r.valor))
                (importe("Ya pagado", r.pagado()))
                (importe("Saldo pendiente", r.saldo))
            }
            p.nota { "Lo ya pagado incluye adelantos de otros días. Las canceladas no suman." }
        }
    }
}

/// Warning over a photograph that is no longer the current state: only the
/// figures that differ, and the payments it does not include.
fn posteriores(foto: &Resumen, p: &Posteriores) -> Markup {
    let importes = |etiqueta: &'static str, f: fn(&Resumen) -> Centimos| {
        (etiqueta, f(foto).to_string(), f(&p.ahora).to_string())
    };
    let cantidades = |etiqueta: &'static str, f: fn(&Resumen) -> i64| {
        (etiqueta, f(foto).to_string(), f(&p.ahora).to_string())
    };
    let cambios: Vec<_> = [
        importes("Total recibido", Resumen::recaudado),
        importes("Efectivo", |r| r.efectivo),
        importes("Yape", |r| r.yape),
        importes("Transferencia", |r| r.transferencia),
        cantidades("Atendidas", |r| r.atendidas),
        cantidades("Por atender", |r| r.por_atender),
        cantidades("Canceladas", |r| r.canceladas),
        importes("Valor", |r| r.valor),
        importes("Saldo pendiente", |r| r.saldo),
    ]
    .into_iter()
    .filter(|(_, antes, ahora)| antes != ahora)
    .collect();
    html! {
        section.alerta.posteriores {
            p { "Hay movimientos posteriores al cierre" }
            "El cierre conserva sus cifras. Esto cambió después."
            @if !cambios.is_empty() {
                table {
                    thead { tr { td {} th scope="col" { "Al cerrar" } th scope="col" { "Ahora" } } }
                    tbody {
                        @for (etiqueta, antes, ahora) in cambios {
                            tr { th scope="row" { (etiqueta) } td { (antes) } td { (ahora) } }
                        }
                    }
                }
            }
            @if !p.pagos.is_empty() {
                h2 { "Pagos posteriores" }
                div hx-boost="true" hx-target="#panel-contenido" hx-swap="innerHTML"
                    hx-push-url="false" hx-sync="#panel-contenido:replace" {
                    (lista_de_pagos(&p.pagos, |p| tiempo::momento(&p.fecha)))
                }
                "Cada pago cuenta en la recaudación del día en que se registró."
            }
        }
    }
}

fn lista_de_pagos(movimientos: &[Movimiento], cuando: fn(&Pago) -> String) -> Markup {
    html! {
        ul.filas {
            @for m in movimientos {
                li {
                    a href={ "/reservas/" (m.reserva_id) } {
                        strong { (m.responsable) }
                        strong.monto { (m.pago.monto) }
                        span {
                            (m.pago.metodo.nombre()) ", " (cuando(&m.pago)) ". "
                            (m.cancha) ", " (tiempo::fecha_corta(m.fecha_reserva))
                        }
                        @if !m.pago.observacion.is_empty() { span { (m.pago.observacion) } }
                    }
                }
            }
        }
    }
}

/// A booking of the date and whether the group came, with a button to say so.
fn atencion(r: &Reserva, hoy: NaiveDate) -> Markup {
    let accion = format!("/reservas/{}/atender", r.id);
    html! {
        li {
            a href={ "/reservas/" (r.id) } {
                strong { (r.responsable) }
                span { (r.cancha) ", " (tiempo::rango(r.inicio, r.fin)) }
                @if r.estado == Estado::Activa && r.saldo() > Centimos::CERO {
                    span.debe { "Debe " (r.saldo()) }
                }
            }
            @if r.estado == Estado::Cancelada {
                p.marca { "Cancelada" }
            } @else if r.atendida {
                p.marca.si { "Atendida" }
            } @else if r.fecha <= hoy {
                // The answer is the detail of the booking, not needed here: the
                // screen updates itself on `programa-cambio`.
                form method="post" action=(accion) hx-post=(accion) hx-target="this" hx-swap="none"
                    hx-disabled-elt="find button" {
                    button.boton type="submit" name="atendida" value="si"
                        aria-label={ "Marcar como atendida: " (r.responsable) } { "Marcar atendida" }
                }
            }
        }
    }
}

/// Debts, apart from the money of the date: none of it has been received.
fn pendientes_de_cobro(j: &Jornada) -> Markup {
    let grupo = |de: &str, etiqueta: &str, deuda: Deuda| {
        html! {
            li {
                @if deuda.cantidad == 0 {
                    p { (etiqueta) } p { "Nada pendiente" }
                } @else {
                    a href={ "/cierre/pendientes?fecha=" (j.fecha) "&de=" (de) } {
                        strong { (etiqueta) }
                        span { (separaciones(deuda.cantidad)) }
                        strong.monto { (deuda.saldo) }
                    }
                }
            }
        }
    };
    html! {
        section.tarjeta.por-cobrar {
            h2 { "Pendientes de cobro" }
            ul.filas {
                (grupo("dia", "De este día", Deuda::de(&j.reservas)))
                (grupo("anteriores", "De fechas anteriores", j.deuda_anterior))
            }
            p.nota { "Como están ahora. No es dinero recibido." }
        }
    }
}

// ---- Panel ----

pub(super) fn pendientes(
    titulo: &str,
    fecha: NaiveDate,
    reservas: &[Reserva],
    deuda: Deuda,
) -> Markup {
    html! {
        (encabezado(titulo, &url(fecha)))
        div.panel-cuerpo {
            p.total { (separaciones(deuda.cantidad)) strong { (deuda.saldo) } }
            ul.filas.deudas {
                @for r in reservas {
                    li {
                        a href={ "/reservas/" (r.id) } {
                            strong { (r.responsable) }
                            p class={ "etiqueta " (r.estado_pago().clave()) } {
                                (indicador(r.estado_pago())) " " (r.estado_pago().nombre())
                            }
                            span { (r.cancha) ", " (tiempo::fecha_corta(r.fecha)) ", " (tiempo::rango(r.inicio, r.fin)) }
                            dl.importes {
                                (importe("Precio", r.precio))
                                (importe("Pagado", r.pagado))
                                (importe("Saldo", r.saldo()))
                            }
                        }
                    }
                }
            }
            @if usize::try_from(deuda.cantidad).is_ok_and(|n| n > reservas.len()) {
                p.nota { "Se muestran las " (reservas.len()) " más recientes." }
            }
        }
    }
}

/// The figures to be kept, for a last look. `aviso` explains why they are
/// shown again.
pub(super) fn confirmacion(
    fecha: NaiveDate,
    hoy: NaiveDate,
    r: &Resumen,
    aviso: Option<&str>,
) -> Markup {
    html! {
        (encabezado("¿Cerrar esta jornada?", &url(fecha)))
        form.panel-cuerpo method="post" action="/cierre"
            hx-post="/cierre" hx-target="#cierre" hx-swap="outerHTML"
            hx-disabled-elt="find button[type=submit]" {
            @if let Some(aviso) = aviso { div.alerta role="alert" { p { (aviso) } } }
            p.resumen { strong { (tiempo::fecha_larga(fecha)) } }
            div {
                p.total { "Total recibido " strong { (r.recaudado()) } }
                dl.importes { @for m in Metodo::TODOS { (importe(m.nombre(), r.por_metodo(m))) } }
            }
            dl.importes {
                div { dt { "Atendidas" } dd { (r.atendidas) } }
                div { dt { "Canceladas" } dd { (r.canceladas) } }
                (importe("Saldo pendiente", r.saldo))
            }
            @if r.por_atender > 0 || fecha == hoy {
                div.nota.texto {
                    @if r.por_atender == 1 {
                        p { "1 separación sigue por atender." }
                    } @else if r.por_atender > 1 {
                        p { (separaciones(r.por_atender)) " siguen por atender." }
                    }
                    @if fecha == hoy {
                        p { "El día todavía no termina: lo que se registre después no entra en este cierre." }
                    }
                }
            }
            p { "Se guardan estas cifras tal como están ahora. Un cierre no se modifica ni se repite." }
            input type="hidden" name="fecha" value=(fecha);
            input type="hidden" name="visto" value=(r.huella());
            div.acciones {
                button.boton.principal type="submit" { "Cerrar jornada" }
                a.boton href=(url(fecha)) data-cerrar { "Volver" }
            }
        }
    }
}

// ---- History ----

pub(super) fn historial(h: &Historial) -> Markup {
    let cabecera = html! {
        div.titulo {
            strong { "Cierres" }
            span { (tiempo::mes(h.mes)) " de " (h.mes.year()) }
        }
        nav.fechas aria-label="Meses" {
            a.flecha href=(url_historial(h.mes - Months::new(1))) aria-label="Mes anterior" { (icono("M15 5l-7 7 7 7")) }
            a.flecha href=(url_historial(h.mes + Months::new(1))) aria-label="Mes siguiente" { (icono("M9 5l7 7-7 7")) }
        }
    };
    let contenido = html! {
        div.cierre-titulo {
            h1 { "Cierres anteriores" }
            a.enlace href=(url(h.hoy)) hx-boost="true" hx-target="#cierre"
                hx-swap="outerHTML show:window:top" hx-push-url="true" { "Cierre de hoy" }
        }
        @if h.cierres.is_empty() {
            p.nota { "No hay cierres en este mes." }
        }
        ul.cierres hx-boost="true" hx-target="#cierre" hx-swap="outerHTML show:window:top" hx-push-url="true" {
            @for (cierre, cambio) in &h.cierres {
                @let r = &cierre.resumen;
                li {
                    a.tarjeta href=(url(cierre.fecha)) {
                        strong { (tiempo::fecha_corta(cierre.fecha)) }
                        @if *cambio {
                            p.etiqueta.parcial { "Con movimientos posteriores" }
                        } @else {
                            p.etiqueta.pagado { "Cerrado, sin cambios" }
                        }
                        dl.importes {
                            (importe("Total recibido", r.recaudado()))
                            @for m in Metodo::TODOS { (importe(m.nombre(), r.por_metodo(m))) }
                            div { dt { "Atendidas" } dd { (r.atendidas) } }
                        }
                    }
                }
            }
        }
    };
    marco(
        "historial",
        &url_historial(h.mes),
        &h.revision,
        &cabecera,
        &contenido,
        &barra(Pestana::Cierre, h.hoy, h.hoy),
    )
}
