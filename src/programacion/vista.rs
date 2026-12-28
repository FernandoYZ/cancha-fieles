use chrono::{Datelike, NaiveDate};
use maud::{Markup, html};

use super::{Programa, Vista, url};
use crate::{
    ingresos::Periodo,
    pagos::{modelo::EstadoPago, vista::indicador},
    plantillas,
    reservas::modelo::{Cancha, Reserva},
    tiempo::{self, APERTURA, CIERRE, INTERVALO, NOCHE},
};

/// The whole schedule screen. Every navigation replaces this element.
pub(super) fn programa(p: &Programa) -> Markup {
    let direccion = url(p.vista, p.fecha);
    // `--noche`: slots between opening and night, where the background is tinted.
    let medidas = format!(
        "--canchas:{};--intervalos:{};--noche:{}",
        p.canchas.len(),
        (CIERRE - APERTURA) / INTERVALO,
        (NOCHE - APERTURA) / INTERVALO
    );
    html! {
        // `refrescar` is fired by app.js; an unchanged schedule answers 204.
        main #programa class=(p.vista.clave()) style=(medidas)
            hx-get={ (direccion) "&rev=" (p.revision) } hx-trigger="refrescar"
            hx-swap="outerHTML" hx-sync="this:drop" hx-disinherit="*" {
            header.cabecera
                hx-boost="true" hx-target="#programa" hx-swap="outerHTML transition:true"
                hx-replace-url="true" hx-sync="#programa:replace" {
                h1 { (plantillas::NOMBRE) }
                (titulo(p))
                (navegacion(p))
            }
            div #rejilla.rejilla role="region" aria-label="Horarios" tabindex="0"
                hx-boost="true" hx-target="#panel-contenido" hx-swap="innerHTML"
                hx-push-url="false" hx-sync="#panel-contenido:replace" {
                div.lienzo {
                    (eje())
                    @for cancha in &p.canchas { (tablero(p, cancha)) }
                }
                @if !p.canceladas.is_empty() { (canceladas(p)) }
            }
            (barra(Pestana::Programa(p.vista), p.fecha, p.hoy))
        }
    }
}

/// Date on screen. The date field covers it: tapping opens the calendar.
fn titulo(p: &Programa) -> Markup {
    html! {
        label.titulo {
            @match p.vista {
                Vista::Dia => {
                    strong { (tiempo::dia(p.fecha)) " " (p.fecha.day()) (icono("M7 10l5 5 5-5")) }
                    span { (tiempo::mes(p.fecha)) " de " (p.fecha.year()) }
                }
                Vista::Semana => {
                    strong { "Semana" (icono("M7 10l5 5 5-5")) }
                    span { (tiempo::semana(tiempo::lunes_de(p.fecha))) }
                }
            }
            input type="date" name="fecha" value=(p.fecha) aria-label="Ir a una fecha"
                hx-get={ "/?vista=" (p.vista.clave()) } hx-trigger="change";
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
        a.hoy href=(url(p.vista, p.hoy)) data-dir=(direccion(p.fecha, p.hoy))
            aria-current=[en_hoy.then_some("date")] { "Hoy" }
        a.cuenta href="/cuenta" aria-label="Tu sesión"
            hx-target="#panel-contenido" hx-swap="innerHTML"
            hx-push-url="false" hx-replace-url="false" hx-sync="#panel-contenido:replace" {
            (icono("M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4.5 20.5c.8-3.6 3.8-5.5 7.5-5.5s6.7 1.9 7.5 5.5"))
        }
        nav.fechas aria-label="Fechas" {
            a.flecha href=(ir(-7)) data-dir="atras" aria-label="Semana anterior" { (icono("M15 5l-7 7 7 7")) }
            @if p.vista == Vista::Dia { (tira_de_dias(p.fecha, p.hoy, |dia| url(Vista::Dia, dia))) }
            a.flecha href=(ir(7)) data-dir="adelante" aria-label="Semana siguiente" { (icono("M9 5l7 7-7 7")) }
        }
    }
}

pub(crate) fn icono(trazo: &str) -> Markup {
    html! {
        svg viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor"
            stroke-width="2.25" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" {
            path d=(trazo) {}
        }
    }
}

/// The week of a date, one link per day.
pub(crate) fn tira_de_dias(
    fecha: NaiveDate,
    hoy: NaiveDate,
    url: impl Fn(NaiveDate) -> String,
) -> Markup {
    let lunes = tiempo::lunes_de(fecha);
    html! {
        div.dias {
            // Used by the swipe gesture and by keyboard users.
            a.oculto #dia-anterior href=(url(tiempo::sumar_dias(fecha, -1)))
                data-dir="atras" { "Día anterior" }
            @for i in 0..7 {
                @let dia = tiempo::sumar_dias(lunes, i);
                a.dia-tira.es-hoy[dia == hoy] href=(url(dia)) data-dir=(direccion(fecha, dia))
                    aria-label=(tiempo::fecha_larga(dia))
                    aria-current=[(dia == fecha).then_some("date")] {
                    span { (tiempo::dia_corto(dia)) }
                    strong { (dia.day()) }
                }
            }
            a.oculto #dia-siguiente href=(url(tiempo::sumar_dias(fecha, 1)))
                data-dir="adelante" { "Día siguiente" }
        }
    }
}

/// Entry of the main bar that is on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pestana {
    Programa(Vista),
    Ingresos,
}

/// Screens and main action: a bottom bar on phones, top right on a laptop.
/// The income is only for looking, so it does not show "Separar".
pub(crate) fn barra(actual: Pestana, fecha: NaiveDate, hoy: NaiveDate) -> Markup {
    let en_programa = actual != Pestana::Ingresos;
    let opcion = |pestana: Pestana, texto: &str, trazo: &str| {
        let destino = match pestana {
            Pestana::Programa(vista) => url(vista, fecha),
            Pestana::Ingresos => Periodo::Dia(fecha).url(),
        };
        // Between the schedule and the income, the whole page changes.
        let parcial = en_programa && pestana != Pestana::Ingresos;
        html! {
            a href=(destino) aria-current=[(actual == pestana).then_some("page")]
                hx-boost=[parcial.then_some("true")] hx-target=[parcial.then_some("#programa")]
                hx-swap=[parcial.then_some("outerHTML transition:true")]
                hx-replace-url=[parcial.then_some("true")] hx-sync=[parcial.then_some("#programa:replace")] {
                (icono(trazo))
                (texto)
            }
        }
    };
    // A new booking cannot start in the past.
    let para_nueva = fecha.max(hoy);
    html! {
        nav.barra aria-label="Principal" {
            (opcion(Pestana::Programa(Vista::Dia), "Día", "M5 6h14v13H5zM5 10h14M9 3.5V6M15 3.5V6M10 14.5h4"))
            (opcion(Pestana::Programa(Vista::Semana), "Semana", "M4 5h4v14H4zM10 5h4v14h-4zM16 5h4v14h-4z"))
            @if en_programa {
                a.boton.principal href={ "/reservas/nueva?fecha=" (para_nueva) }
                    hx-boost="true" hx-target="#panel-contenido" hx-swap="innerHTML"
                    hx-push-url="false" hx-sync="#panel-contenido:replace" {
                    (icono("M12 5v14M5 12h14"))
                    "Separar"
                }
            }
            (opcion(Pestana::Ingresos, "Ingresos", "M4 7h16v11H4zM12 15a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5z"))
        }
    }
}

/// The only way back to a cancelled booking: its time is free again, but the
/// money received has to stay in sight.
fn canceladas(p: &Programa) -> Markup {
    html! {
        section.canceladas {
            h2 { "Canceladas con pagos" }
            ul {
                @for r in &p.canceladas {
                    li {
                        a href={ "/reservas/" (r.id) } {
                            strong { (r.responsable) }
                            span { (r.cancha) ", " (tiempo::rango(r.inicio, r.fin)) }
                            span { "Pagado: " (r.pagado) }
                        }
                    }
                }
            }
        }
    }
}

/// Hours, always visible on the left.
fn eje() -> Markup {
    html! {
        div.eje aria-hidden="true" {
            div.esquina {}
            div.horas {
                @for m in (APERTURA..CIERRE).step_by(60) {
                    span { (tiempo::hora(m).replace(":00", "")) }
                }
            }
        }
    }
}

/// One court: one lane for the day, or seven for the week.
fn tablero(p: &Programa, cancha: &Cancha) -> Markup {
    let dias: Vec<NaiveDate> = match p.vista {
        Vista::Dia => vec![p.fecha],
        Vista::Semana => {
            let lunes = tiempo::lunes_de(p.fecha);
            (0..7).map(|i| tiempo::sumar_dias(lunes, i)).collect()
        }
    };
    html! {
        section class={ "tablero " (cancha.color()) } aria-label=(cancha.nombre) style={ "--carriles:" (dias.len()) } {
            div.titulos {
                h2 { (cancha.nombre) }
                @match p.vista {
                    Vista::Dia => p { (horas_libres(p, cancha)) },
                    Vista::Semana => (dias_del_tablero(p, &dias)),
                }
            }
            div.horario-cancha {
                @for dia in dias { (carril(p, cancha, dia)) }
            }
        }
    }
}

fn horas_libres(p: &Programa, cancha: &Cancha) -> String {
    let ocupado: u16 = p
        .reservas
        .iter()
        .filter(|r| r.cancha_id == cancha.id)
        .map(|r| r.fin - r.inicio)
        .sum();
    match CIERRE - APERTURA - ocupado {
        0 => "Sin horas libres".to_owned(),
        libre => {
            let horas = f32::from(libre) / 60.0;
            format!("{horas} h libres")
        }
    }
}

/// Day names over the lanes; each one opens that day.
fn dias_del_tablero(p: &Programa, dias: &[NaiveDate]) -> Markup {
    html! {
        div.dias-tablero hx-boost="true" hx-target="#programa" hx-swap="outerHTML transition:true"
            hx-push-url="unset" hx-replace-url="true" hx-sync="#programa:replace" {
            @for dia in dias {
                a.es-hoy[*dia == p.hoy] href=(url(Vista::Dia, *dia)) aria-label=(tiempo::fecha_larga(*dia)) {
                    (tiempo::dia_corto(*dia)) strong { (dia.day()) }
                }
            }
        }
    }
}

/// One court on one date: bookings as cards, free time as open stretches.
fn carril(p: &Programa, cancha: &Cancha, dia: NaiveDate) -> Markup {
    let reservas: Vec<&Reserva> = p
        .reservas
        .iter()
        .filter(|r| r.cancha_id == cancha.id && r.fecha == dia)
        .collect();
    // Free time before each booking starts where the previous one ends.
    let desde = std::iter::once(APERTURA).chain(reservas.iter().map(|r| r.fin));
    let fin_ultima = reservas.last().map_or(APERTURA, |r| r.fin);
    html! {
        div.carril.pasado[dia < p.hoy] {
            @for (libre_desde, r) in desde.zip(&reservas) {
                (hueco(p, cancha, dia, libre_desde, r.inicio))
                (ocupado(r))
            }
            (hueco(p, cancha, dia, fin_ultima, CIERRE))
            @if dia == p.hoy && p.ahora >= APERTURA {
                div.linea-ahora style={ "--minuto:" (p.ahora - APERTURA) } {}
            }
        }
    }
}

/// Free stretch. app.js turns the point tapped into a start time; without it,
/// the booking starts where the stretch does.
fn hueco(p: &Programa, cancha: &Cancha, dia: NaiveDate, desde: u16, hasta: u16) -> Markup {
    if desde >= hasta {
        return html! {};
    }
    let alto = format!("grid-row:span {}", (hasta - desde) / INTERVALO);
    html! {
        @if dia < p.hoy {
            span.hueco style=(alto) {}
        } @else {
            a.hueco style=(alto) data-inicio=(desde) data-fin=(hasta)
                href={ "/reservas/nueva?cancha=" (cancha.id) "&fecha=" (dia) "&hora=" (tiempo::hora_iso(desde)) }
                aria-label={ "Libre: " (cancha.nombre) ", " (tiempo::fecha_corta(dia)) ", " (tiempo::rango(desde, hasta)) } {
                @if p.vista == Vista::Dia {
                    span { "Libre" @if hasta - desde > INTERVALO { " " (tiempo::duracion(hasta - desde)) } }
                }
            }
        }
    }
}

fn ocupado(r: &Reserva) -> Markup {
    let intervalos = (r.fin - r.inicio) / INTERVALO;
    let rango = tiempo::rango(r.inicio, r.fin);
    let estado = r.estado_pago();
    let pagado = estado == EstadoPago::Pagado;
    let mut descripcion = format!(
        "{}: {}, {}, {rango}, {}, {}",
        r.responsable,
        r.cancha,
        tiempo::fecha_corta(r.fecha),
        r.precio,
        estado.clave()
    );
    if !pagado {
        descripcion = format!("{descripcion}, debe {}", r.saldo());
    }
    html! {
        a.ocupado.corto[intervalos == 1] href={ "/reservas/" (r.id) } style={ "--intervalos-r:" (intervalos) }
            title=(descripcion) aria-label=(descripcion) {
            strong { (r.responsable) }
            // Half an hour is one line; the week view keeps only the circle there.
            span class={ "cobro etiqueta " (estado.clave()) } {
                (indicador(estado))
                // What is left to pay, which is what has to be collected.
                @if pagado {
                    span.palabra { (estado.nombre()) }
                } @else {
                    span.debe { "Debe " } span.saldo { (r.saldo()) }
                }
            }
            // Last, because it is what the stylesheet hides when a long name
            // needs the space: the position of the card already tells the time.
            @if intervalos > 1 { span.rango { (rango) } }
        }
    }
}
