use chrono::{Datelike, Months, NaiveDate};
use maud::{Markup, html};

use super::{
    handler::Pantalla,
    modelo::{Deuda, Dia, Ingresos, Movimiento, Periodo},
};
use crate::{
    dinero::Centimos,
    pagos::vista::{importe, indicador},
    plantillas::encabezado,
    programacion::vista::{Pestana, barra, icono, tira_de_dias},
    reservas::modelo::Reserva,
    tiempo,
};

/// The whole income screen. Every navigation replaces this element, and
/// `refrescar` is fired by app.js; an unchanged screen answers 204.
pub(super) fn pantalla(p: &Pantalla) -> Markup {
    let clase = match p.periodo {
        Periodo::Dia(_) => "dia",
        Periodo::Semana(_) => "semana",
        Periodo::Mes(_) => "mes",
        Periodo::Fechas(..) => "elegidas",
    };
    html! {
        main #ingresos class=(clase)
            hx-get={ (p.periodo.url()) "&rev=" (p.revision) } hx-trigger="refrescar"
            hx-swap="outerHTML" hx-sync="this:drop" hx-disinherit="*" {
            header.cabecera
                hx-boost="true" hx-target="#ingresos" hx-swap="outerHTML"
                hx-replace-url="true" hx-sync="#ingresos:replace" {
                (titulo(p.periodo))
                (navegacion(p.periodo, p.hoy))
            }
            div.ingresos-cuerpo {
                div.periodo hx-boost="true" hx-target="#ingresos" hx-swap="outerHTML"
                    hx-replace-url="true" hx-sync="#ingresos:replace" {
                    h1 { "Ingresos" }
                    (selector(p.periodo, p.hoy))
                    @if let Periodo::Fechas(desde, hasta) = p.periodo { (fechas(desde, hasta)) }
                }
                (recibido(&p.ingresos))
                (por_cobrar(p))
                @if matches!(p.periodo, Periodo::Dia(_)) {
                    (pagos(&p.pagos))
                } @else {
                    (desglose(p.periodo, &p.ingresos))
                }
            }
            (barra(Pestana::Ingresos, p.periodo.referencia(p.hoy), p.hoy))
        }
    }
}

// ---- Dates ----

/// Dates on screen. The date field covers them: tapping opens the calendar.
fn titulo(periodo: Periodo) -> Markup {
    let flecha = icono("M7 10l5 5 5-5");
    let rango = tiempo::periodo(periodo.desde(), periodo.hasta());
    let (ver, texto) = match periodo {
        Periodo::Dia(f) => (
            "dia",
            html! {
                strong { (tiempo::dia(f)) " " (f.day()) (flecha) }
                span { (tiempo::mes(f)) " de " (f.year()) }
            },
        ),
        Periodo::Semana(_) => (
            "semana",
            html! { strong { "Semana" (flecha) } span { (rango) } },
        ),
        Periodo::Mes(f) => (
            "mes",
            html! { strong { (tiempo::mes(f)) (flecha) } span { (f.year()) } },
        ),
        // Its two fields are below.
        Periodo::Fechas(..) => {
            return html! { div.titulo { strong { "Fechas" } span { (rango) } } };
        }
    };
    html! {
        label.titulo {
            (texto)
            input type="date" name="fecha" value=(periodo.desde()) aria-label="Ir a una fecha"
                hx-get={ "/ingresos?ver=" (ver) } hx-trigger="change";
        }
    }
}

fn navegacion(periodo: Periodo, hoy: NaiveDate) -> Markup {
    let semanas = |fecha, dias| tiempo::sumar_dias(fecha, dias);
    let (actual, antes, despues, unidad) = match periodo {
        Periodo::Dia(f) => (
            Periodo::Dia(hoy),
            Periodo::Dia(semanas(f, -7)),
            Periodo::Dia(semanas(f, 7)),
            "Semana",
        ),
        Periodo::Semana(f) => (
            Periodo::semana(hoy),
            Periodo::Semana(semanas(f, -7)),
            Periodo::Semana(semanas(f, 7)),
            "Semana",
        ),
        Periodo::Mes(f) => (
            Periodo::mes(hoy),
            Periodo::Mes(f - Months::new(1)),
            Periodo::Mes(f + Months::new(1)),
            "Mes",
        ),
        Periodo::Fechas(..) => return html! {},
    };
    html! {
        a.hoy href=(actual.url()) aria-current=[(periodo == actual).then_some("date")] { "Hoy" }
        nav.fechas aria-label="Fechas" {
            a.flecha href=(antes.url()) aria-label={ (unidad) " anterior" } { (icono("M15 5l-7 7 7 7")) }
            @if let Periodo::Dia(f) = periodo {
                (tira_de_dias(f, hoy, |dia| Periodo::Dia(dia).url()))
            }
            a.flecha href=(despues.url()) aria-label={ (unidad) " siguiente" } { (icono("M9 5l7 7-7 7")) }
        }
    }
}

/// Day, week, month or any dates, keeping the date on screen.
fn selector(periodo: Periodo, hoy: NaiveDate) -> Markup {
    let fecha = periodo.referencia(hoy);
    let opciones = [
        ("Día", Periodo::Dia(fecha)),
        ("Semana", Periodo::semana(fecha)),
        ("Mes", Periodo::mes(fecha)),
        ("Fechas", Periodo::Fechas(periodo.desde(), periodo.hasta())),
    ];
    html! {
        nav.selector aria-label="Período" {
            @for (texto, opcion) in opciones {
                a href=(opcion.url()) aria-current=[(opcion == periodo).then_some("page")] { (texto) }
            }
        }
    }
}

fn fechas(desde: NaiveDate, hasta: NaiveDate) -> Markup {
    html! {
        form.elegir method="get" action="/ingresos" {
            input type="hidden" name="ver" value="fechas";
            label { "Desde" input type="date" name="desde" value=(desde) required; }
            label { "Hasta" input type="date" name="hasta" value=(hasta) required; }
            button.boton.principal type="submit" { "Ver" }
        }
    }
}

// ---- Money ----
// Green (`entra`) is money received and red (`falta`) money still owed, nothing
// else. Zero has no color, and a label always says the same as the color.

/// Money that came in on these dates, whatever booking it was for.
fn recibido(i: &Ingresos) -> Markup {
    html! {
        section.tarjeta {
            p.total-dia { "Total recibido " strong.entra[i.total() > Centimos::CERO] { (i.total()) } }
            dl.importes.por-cancha {
                @for c in &i.canchas { (importe(&c.cancha, c.total)) }
            }
            dl.importes {
                @for (metodo, total) in i.metodos { (importe(metodo.nombre(), total)) }
            }
            p.nota { "Cada pago cuenta el día en que se registró, aunque se juegue otro día." }
        }
    }
}

/// Day by day, or month by month when there are too many days.
fn desglose(periodo: Periodo, i: &Ingresos) -> Markup {
    let filas: Vec<_> = if periodo.por_mes() {
        let fila = |m: Dia| {
            let mes = periodo.dentro_del_mes(m.fecha);
            (mes, tiempo::mes_corto(m.fecha), m)
        };
        i.meses().into_iter().map(fila).collect()
    } else {
        let fila = |d: &Dia| {
            let dia = Periodo::Dia(d.fecha);
            (dia, tiempo::fecha_corta(d.fecha), d.clone())
        };
        i.dias.iter().map(fila).collect()
    };
    let (titulo, unidad) = if periodo.por_mes() {
        ("Mes por mes", "Mes")
    } else {
        ("Día por día", "Día")
    };
    let monto = |m: Centimos| html! { td.cero[m == Centimos::CERO] { (m) } };
    html! {
        section.tarjeta.ancha {
            h2 { (titulo) }
            @if filas.is_empty() {
                p.nota { "No hay pagos en estas fechas." }
            } @else {
                div.tabla {
                    table {
                        thead {
                            tr {
                                th scope="col" { (unidad) }
                                @for c in &i.canchas { th scope="col" { (c.cancha) } }
                                th scope="col" { "Total" }
                            }
                        }
                        tbody hx-boost="true" hx-target="#ingresos"
                            hx-swap="outerHTML show:window:top" hx-push-url="true" {
                            @for (destino, nombre, fila) in &filas {
                                tr {
                                    th scope="row" {
                                        a href=(destino.url()) { (nombre) }
                                    }
                                    @for m in &fila.canchas { (monto(*m)) }
                                    td.entra { (fila.total()) }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn pagos(movimientos: &[Movimiento]) -> Markup {
    html! {
        section.tarjeta.ancha {
            h2 { "Pagos de este día" }
            @if movimientos.is_empty() { p.nota { "No hay pagos en esta fecha." } }
            ul.filas hx-boost="true" hx-target="#panel-contenido" hx-swap="innerHTML"
                hx-push-url="false" hx-sync="#panel-contenido:replace" {
                @for m in movimientos {
                    li {
                        a href={ "/reservas/" (m.reserva_id) } {
                            strong { (m.responsable) }
                            strong.monto.entra { (m.pago.monto) }
                            span {
                                (m.pago.metodo.nombre()) ", " (tiempo::hora_de(&m.pago.fecha)) ". "
                                (m.cancha) ", " (tiempo::fecha_corta(m.fecha_reserva))
                            }
                            @if !m.pago.observacion.is_empty() { span { (m.pago.observacion) } }
                        }
                    }
                }
            }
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

/// Debts, apart from the income: none of it has been received.
fn por_cobrar(p: &Pantalla) -> Markup {
    let (desde, hasta) = (p.periodo.desde(), p.periodo.hasta());
    let etiqueta = if matches!(p.periodo, Periodo::Dia(_)) {
        "De este día"
    } else {
        "De estas fechas"
    };
    let grupo = |etiqueta: &str, consulta: String, deuda: Deuda| {
        html! {
            li {
                @if deuda.cantidad == 0 {
                    p { (etiqueta) } p.marca.si { "Nada pendiente" }
                } @else {
                    a href={ "/ingresos/pendientes?" (consulta) } {
                        strong { (etiqueta) }
                        span { (separaciones(deuda.cantidad)) }
                        strong.monto.falta { (deuda.saldo) }
                    }
                }
            }
        }
    };
    let anterior = tiempo::sumar_dias(desde, -1);
    html! {
        section.tarjeta.por-cobrar {
            h2 { "Falta cobrar" }
            ul.filas hx-boost="true" hx-target="#panel-contenido" hx-swap="innerHTML"
                hx-push-url="false" hx-sync="#panel-contenido:replace" {
                (grupo(etiqueta, format!("desde={desde}&hasta={hasta}"), p.deuda))
                (grupo("De fechas anteriores", format!("hasta={anterior}"), p.deuda_anterior))
            }
            p.nota { "Según la fecha de la separación. No está sumado en lo recibido." }
        }
    }
}

// ---- Panel ----

pub(super) fn pendientes(hasta: NaiveDate, reservas: &[Reserva], deuda: Deuda) -> Markup {
    html! {
        (encabezado("Falta cobrar", &Periodo::Dia(hasta).url()))
        div.panel-cuerpo {
            p.total { (separaciones(deuda.cantidad)) strong.falta[deuda.cantidad > 0] { (deuda.saldo) } }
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
                                div { dt { "Saldo" } dd.falta { (r.saldo()) } }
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
