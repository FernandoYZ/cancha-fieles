use chrono::{Datelike, NaiveDate};
use maud::{Markup, html};

use super::{Programa, Vista, url};
use crate::{
    plantillas,
    reservas::modelo::{Cancha, Reserva},
    tiempo::{self, APERTURA, CIERRE, INTERVALO, NOCHE},
};

/// The whole schedule screen. Every navigation replaces this element.
pub(super) fn programa(p: &Programa) -> Markup {
    let clave = p.vista.clave();
    let direccion = url(p.vista, p.fecha);
    // A new booking cannot start in the past.
    let para_nueva = p.fecha.max(p.hoy);
    html! {
        // `refrescar` is fired by app.js; an unchanged schedule answers 204.
        main #programa class=(clave)
            hx-get={ (direccion) "&rev=" (p.revision) } hx-trigger="refrescar"
            hx-swap="outerHTML" hx-sync="this:drop" hx-disinherit="*" {
            header.cabecera
                hx-boost="true" hx-target="#programa" hx-swap="outerHTML transition:true"
                hx-replace-url="true" hx-sync="#programa:replace" {
                h1 { (plantillas::NOMBRE) }
                (selector_de_vista(p))
                (navegacion(p))
                @if p.vista == Vista::Dia { (tira_de_dias(p)) }
            }
            div #rejilla.rejilla role="region" aria-label="Horarios" tabindex="0"
                hx-boost="true" hx-target="#panel-contenido" hx-swap="innerHTML"
                hx-push-url="false" hx-sync="#panel-contenido:replace" {
                div.lienzo style={ "--canchas:" (p.canchas.len()) } {
                    (eje(p))
                    @match p.vista {
                        Vista::Dia => (tablero_del_dia(p)),
                        Vista::Semana => @for cancha in &p.canchas { (tablero_de_cancha(p, cancha)) },
                    }
                }
            }
            div.accion hx-boost="true" hx-target="#panel-contenido" hx-swap="innerHTML"
                hx-push-url="false" hx-sync="#panel-contenido:replace" {
                a.boton.principal href={ "/reservas/nueva?fecha=" (para_nueva) } { "Separar" }
            }
        }
    }
}

fn selector_de_vista(p: &Programa) -> Markup {
    let opcion = |vista: Vista, texto: &str| {
        html! {
            a href=(url(vista, p.fecha)) aria-current=[(p.vista == vista).then_some("page")] {
                (texto)
            }
        }
    };
    html! {
        nav.vistas aria-label="Vista" {
            (opcion(Vista::Dia, "Día"))
            (opcion(Vista::Semana, "Semana"))
        }
    }
}

/// `data-dir` tells the transition which way the schedule moves.
fn direccion(actual: NaiveDate, destino: NaiveDate) -> &'static str {
    if destino < actual {
        "atras"
    } else {
        "adelante"
    }
}

fn navegacion(p: &Programa) -> Markup {
    let lunes = tiempo::lunes_de(p.fecha);
    let ir = |dias: i64| url(p.vista, tiempo::sumar_dias(p.fecha, dias));
    let en_hoy = match p.vista {
        Vista::Dia => p.fecha == p.hoy,
        Vista::Semana => lunes == tiempo::lunes_de(p.hoy),
    };
    html! {
        nav.fechas aria-label="Fechas" {
            a.flecha href=(ir(-7)) data-dir="atras" aria-label="Semana anterior" { (flecha("M15 5l-7 7 7 7")) }
            // The date field covers the label: tapping the week opens the calendar.
            label.semana-actual {
                span { (tiempo::semana(lunes)) }
                input type="date" name="fecha" value=(p.fecha) aria-label="Ir a una fecha"
                    hx-get={ "/?vista=" (p.vista.clave()) } hx-trigger="change";
            }
            a.flecha href=(ir(7)) data-dir="adelante" aria-label="Semana siguiente" { (flecha("M9 5l7 7-7 7")) }
            a.hoy href=(url(p.vista, p.hoy)) data-dir=(direccion(p.fecha, p.hoy))
                aria-current=[en_hoy.then_some("date")] { "Hoy" }
        }
    }
}

fn flecha(trazo: &str) -> Markup {
    html! {
        svg viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor"
            stroke-width="2.25" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" {
            path d=(trazo) {}
        }
    }
}

fn tira_de_dias(p: &Programa) -> Markup {
    let lunes = tiempo::lunes_de(p.fecha);
    html! {
        nav.dias aria-label="Días de la semana" {
            // Used by the swipe gesture and by keyboard users.
            a.oculto #dia-anterior href=(url(Vista::Dia, tiempo::sumar_dias(p.fecha, -1)))
                data-dir="atras" { "Día anterior" }
            @for i in 0..7 {
                @let dia = tiempo::sumar_dias(lunes, i);
                a.es-hoy[dia == p.hoy] href=(url(Vista::Dia, dia)) data-dir=(direccion(p.fecha, dia))
                    aria-label=(tiempo::fecha_larga(dia))
                    aria-current=[(dia == p.fecha).then_some("date")] {
                    span { (tiempo::dia_corto(dia)) }
                    strong { (dia.day()) }
                }
            }
            a.oculto #dia-siguiente href=(url(Vista::Dia, tiempo::sumar_dias(p.fecha, 1)))
                data-dir="adelante" { "Día siguiente" }
        }
    }
}

/// Column of hours, always visible on the left.
fn eje(p: &Programa) -> Markup {
    let hoy_visible = match p.vista {
        Vista::Dia => p.fecha == p.hoy,
        Vista::Semana => tiempo::lunes_de(p.fecha) == tiempo::lunes_de(p.hoy),
    };
    html! {
        div.eje aria-hidden="true" {
            div.esquina {}
            @for m in tiempo::intervalos(APERTURA, CIERRE) {
                @let en_punto = m % 60 == 0;
                span.noche[m >= NOCHE].media[!en_punto].ahora[hoy_visible && m == p.ahora] {
                    @if en_punto { (tiempo::hora(m).replace(":00", "")) } @else { ":30" }
                }
            }
        }
    }
}

fn tablero_del_dia(p: &Programa) -> Markup {
    html! {
        section.tablero aria-label=(tiempo::fecha_larga(p.fecha))
            style={ "--columnas:" (p.canchas.len()) } {
            div.titulos {
                @for cancha in &p.canchas { h2 { (cancha.nombre) } }
            }
            @for cancha in &p.canchas { (columna(p, cancha, p.fecha)) }
        }
    }
}

fn tablero_de_cancha(p: &Programa, cancha: &Cancha) -> Markup {
    let lunes = tiempo::lunes_de(p.fecha);
    let dias = (0..7).map(|i| tiempo::sumar_dias(lunes, i));
    html! {
        section.tablero aria-label=(cancha.nombre) style="--columnas:7" {
            div.titulos {
                h2 { (cancha.nombre) }
                @for dia in dias.clone() {
                    span.es-hoy[dia == p.hoy] { (tiempo::dia_corto(dia)) " " strong { (dia.day()) } }
                }
            }
            @for dia in dias { (columna(p, cancha, dia)) }
        }
    }
}

/// One court on one date: bookings as blocks, free slots as links to book.
fn columna(p: &Programa, cancha: &Cancha, dia: NaiveDate) -> Markup {
    let reservas: Vec<&Reserva> = p
        .reservas
        .iter()
        .filter(|r| r.cancha_id == cancha.id && r.fecha == dia)
        .collect();
    // Free time before each booking starts where the previous one ends.
    let desde = std::iter::once(APERTURA).chain(reservas.iter().map(|r| r.fin));
    let fin_ultima = reservas.last().map_or(APERTURA, |r| r.fin);
    html! {
        div.columna {
            @for (libre_desde, r) in desde.zip(&reservas) {
                (libres(p, cancha, dia, libre_desde, r.inicio))
                (ocupado(r))
            }
            (libres(p, cancha, dia, fin_ultima, CIERRE))
        }
    }
}

fn libres(p: &Programa, cancha: &Cancha, dia: NaiveDate, desde: u16, hasta: u16) -> Markup {
    let dia_corto = tiempo::fecha_corta(dia);
    html! {
        @for m in tiempo::intervalos(desde, hasta) {
            @if dia < p.hoy {
                span.libre.pasado.noche[m >= NOCHE].fin-hora[m % 60 != 0] {}
            } @else {
                // Out of the tab order (up to 756 of them): the keyboard uses "Separar".
                a.libre.noche[m >= NOCHE].fin-hora[m % 60 != 0] tabindex="-1"
                    href={ "/reservas/nueva?cancha=" (cancha.id) "&fecha=" (dia) "&hora=" (tiempo::hora_iso(m)) }
                    aria-label={ "Libre: " (cancha.nombre) ", " (dia_corto) ", " (tiempo::hora(m)) } {}
            }
        }
    }
}

fn ocupado(r: &Reserva) -> Markup {
    let intervalos = (r.fin - r.inicio) / INTERVALO;
    let rango = tiempo::rango(r.inicio, r.fin);
    let descripcion = format!(
        "{}: {}, {}, {rango}",
        r.responsable,
        r.cancha,
        tiempo::fecha_corta(r.fecha)
    );
    html! {
        a.ocupado href={ "/reservas/" (r.id) } style={ "grid-row:span " (intervalos) }
            title=(descripcion) aria-label=(descripcion) {
            strong { (r.responsable) }
            @if intervalos > 1 { span { (rango) } }
        }
    }
}
