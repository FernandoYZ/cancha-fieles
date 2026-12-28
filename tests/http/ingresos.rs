//! Income: money by day of payment, for each court and in total, over a day,
//! a week, a month or the dates the user picks.

use crate::comun::{App, Respuesta, contiene, poner_reloj, texto};
use axum::http::StatusCode;

const SABADO: &str = "2026-12-26T09:00:00-05:00";
const DOMINGO: &str = "2026-12-27T10:10:00-05:00";
const LUNES: &str = "2026-12-28T09:00:00-05:00";

impl App {
    async fn ingresos(&self, consulta: &str) -> Respuesta {
        let r = self.get(&format!("/ingresos?{consulta}")).await;
        assert_eq!(r.estado, StatusCode::OK);
        r
    }
}

/// Saturday S/30 on court 1; Sunday S/40 on court 1 and S/50 on court 2;
/// Monday, already another week, S/20 on court 1.
async fn tres_dias() -> App {
    poner_reloj(SABADO);
    let mut app = App::nueva().await;
    app.separar(1, "2026-12-27").await;
    app.separar(2, "2026-12-27").await;
    app.pagar(1, "30", "efectivo", 0).await;
    app.adelantar(DOMINGO).await;
    app.pagar(1, "40", "yape", 1).await;
    app.pagar(2, "50", "transferencia", 0).await;
    app.adelantar(LUNES).await;
    app.pagar(1, "20", "yape", 2).await;
    app
}

// ---- Totals ----

#[tokio::test]
async fn muestra_lo_recibido_por_cancha_por_metodo_y_en_total() {
    let app = App::nueva().await;
    for cancha in 1..=3 {
        app.separar(cancha, "2026-12-28").await;
    }
    app.pagar(1, "30", "efectivo", 0).await;
    app.pagar(1, "20.50", "yape", 1).await;
    app.pagar(1, "9.50", "efectivo", 2).await;
    app.pagar(2, "15", "transferencia", 0).await;
    let r = app.ingresos("ver=dia&fecha=2026-12-27").await;
    contiene(
        &r,
        &[
            "Total recibido S/75",
            "Cancha 1 S/60",
            "Cancha 2 S/15",
            "Cancha 3 S/0",
            "Efectivo S/39.50",
            "Yape S/20.50",
            "Transferencia S/15",
        ],
    );
}

#[tokio::test]
async fn cada_pago_cuenta_en_el_dia_en_que_se_registro() {
    let app = tres_dias().await;
    for (fecha, partes) in [
        ("2026-12-26", ["Total recibido S/30", "Cancha 2 S/0"]),
        ("2026-12-27", ["Total recibido S/90", "Cancha 2 S/50"]),
        ("2026-12-28", ["Total recibido S/20", "Cancha 1 S/20"]),
        ("2026-12-29", ["Total recibido S/0", "No hay pagos"]),
    ] {
        contiene(
            &app.ingresos(&format!("ver=dia&fecha={fecha}")).await,
            &partes,
        );
    }
}

#[tokio::test]
async fn la_semana_va_de_lunes_a_domingo() {
    let app = tres_dias().await;
    // Any date of the week gives the same one.
    for fecha in ["2026-12-21", "2026-12-27"] {
        let r = app.ingresos(&format!("ver=semana&fecha={fecha}")).await;
        contiene(
            &r,
            &[
                "21 al 27 dic 2026",
                "Total recibido S/120",
                "Cancha 1 S/70",
                "Cancha 2 S/50",
                "Efectivo S/30",
                "Yape S/40",
                "sáb 26 dic S/30 S/0 S/0 S/30",
                "dom 27 dic S/40 S/50 S/0 S/90",
            ],
        );
        assert!(!texto(&r).contains("lun 28 dic"));
        for enlace in ["2026-12-14", "2026-12-28"] {
            let href = format!("href=\"/ingresos?ver=semana&amp;fecha={enlace}\"");
            assert!(r.cuerpo.contains(&href), "{href}");
        }
    }
    contiene(
        &app.ingresos("ver=semana&fecha=2026-12-28").await,
        &["28 dic 2026 al 3 ene 2027", "Total recibido S/20"],
    );
}

#[tokio::test]
async fn el_mes_suma_todos_sus_dias_y_cada_uno_se_puede_abrir() {
    let app = tres_dias().await;
    let r = app.ingresos("ver=mes&fecha=2026-12-10").await;
    contiene(
        &r,
        &[
            "diciembre",
            "Total recibido S/140",
            "Cancha 1 S/90",
            "Cancha 2 S/50",
            "lun 28 dic S/20 S/0 S/0 S/20",
        ],
    );
    for enlace in [
        "ver=dia&amp;fecha=2026-12-26",
        "ver=mes&amp;fecha=2026-11-01",
        "ver=mes&amp;fecha=2027-01-01",
    ] {
        let href = format!("href=\"/ingresos?{enlace}\"");
        assert!(r.cuerpo.contains(&href), "{href}");
    }
    contiene(
        &app.ingresos("ver=mes&fecha=2026-11-30").await,
        &["Total recibido S/0", "No hay pagos"],
    );
}

#[tokio::test]
async fn el_rango_elegido_incluye_sus_dos_extremos() {
    let app = tres_dias().await;
    for (desde, hasta, total) in [
        ("2026-12-26", "2026-12-28", "S/140"),
        ("2026-12-26", "2026-12-27", "S/120"),
        ("2026-12-27", "2026-12-27", "S/90"),
        // The other way round is the same range.
        ("2026-12-28", "2026-12-27", "S/110"),
    ] {
        let r = app
            .ingresos(&format!("ver=fechas&desde={desde}&hasta={hasta}"))
            .await;
        contiene(&r, &[&format!("Total recibido {total}")]);
    }
}

#[tokio::test]
async fn un_rango_largo_se_agrupa_por_mes_y_cada_mes_suma_lo_mismo_al_abrirlo() {
    let app = tres_dias().await;
    // 62 days are still listed one by one.
    let r = app
        .ingresos("ver=fechas&desde=2026-10-28&hasta=2026-12-28")
        .await;
    contiene(&r, &["Día por día", "lun 28 dic S/20 S/0 S/0 S/20"]);

    let r = app
        .ingresos("ver=fechas&desde=2026-10-27&hasta=2026-12-28")
        .await;
    contiene(
        &r,
        &[
            "Total recibido S/140",
            "Mes por mes",
            "dic 2026 S/90 S/50 S/0 S/140",
        ],
    );
    assert!(!texto(&r).contains("lun 28 dic"));
    // The range ends before the month does, so the link keeps that end.
    let href = "href=\"/ingresos?ver=fechas&amp;desde=2026-12-01&amp;hasta=2026-12-28\"";
    assert!(r.cuerpo.contains(href), "{}", r.cuerpo);

    let r = app
        .ingresos("ver=fechas&desde=2026-01-01&hasta=2026-12-31")
        .await;
    assert!(
        r.cuerpo
            .contains("href=\"/ingresos?ver=mes&amp;fecha=2026-12-01\"")
    );
}

#[tokio::test]
async fn una_direccion_incompleta_o_invalida_muestra_hoy() {
    let app = tres_dias().await;
    for consulta in [
        "",
        "ver=otra",
        "fecha=2026-02-30",
        "ver=fechas",
        "ver=fechas&desde=x&hasta=9999-01-01",
    ] {
        contiene(&app.ingresos(consulta).await, &["Total recibido S/20"]);
    }
}

#[tokio::test]
async fn el_dia_empieza_y_termina_a_la_medianoche_de_lima() {
    let mut app = App::nueva().await;
    app.separar(1, "2026-12-29").await;
    for (vistos, momento) in [
        // Already the 28th in UTC, still the 27th in Lima.
        "2026-12-27T19:00:00-05:00",
        "2026-12-28T04:59:59+00:00",
        "2026-12-28T05:00:00+00:00",
        "2026-12-28T23:59:59-05:00",
        "2026-12-29T00:00:00-05:00",
    ]
    .into_iter()
    .enumerate()
    {
        app.adelantar(momento).await;
        let vistos = u8::try_from(vistos).unwrap();
        let r = app.pagar(1, "10", "yape", vistos).await;
        assert_eq!(r.estado, StatusCode::OK);
    }
    for (fecha, total) in [
        ("2026-12-26", "S/0"),
        ("2026-12-27", "S/20"),
        ("2026-12-28", "S/20"),
        ("2026-12-29", "S/10"),
    ] {
        contiene(
            &app.ingresos(&format!("ver=dia&fecha={fecha}")).await,
            &[&format!("Total recibido {total}")],
        );
    }
    contiene(
        &app.ingresos("ver=semana&fecha=2026-12-28").await,
        &["lun 28 dic S/20", "mar 29 dic S/10"],
    );
}

#[tokio::test]
async fn lo_cobrado_de_una_cancelada_y_de_una_cancha_inactiva_sigue_contando() {
    let app = App::nueva().await;
    app.separar(1, "2026-12-27").await;
    app.separar(3, "2026-12-27").await;
    app.pagar(1, "10", "efectivo", 0).await;
    app.pagar(2, "25", "yape", 0).await;
    app.post("/reservas/1/cancelar", "").await;
    app.sql("UPDATE cancha SET estado = 'inactiva' WHERE id IN (2, 3)")
        .await
        .unwrap();
    let r = app.ingresos("ver=dia&fecha=2026-12-27").await;
    contiene(
        &r,
        &["Total recibido S/35", "Cancha 1 S/10", "Cancha 3 S/25"],
    );
    assert!(!texto(&r).contains("Cancha 2"), "closed and without money");
}

#[tokio::test]
async fn el_dia_lista_sus_pagos_con_su_separacion() {
    let app = App::nueva().await;
    app.separar(1, "2026-12-29").await;
    app.pagar(1, "30", "yape", 0).await;
    let r = app.ingresos("ver=dia&fecha=2026-12-27").await;
    contiene(&r, &["CHUNGA S/30", "Yape", "10:10 am", "mar 29 dic"]);
    assert!(r.cuerpo.contains("href=\"/reservas/1\""));
}

// ---- Still to collect ----

#[tokio::test]
async fn lo_que_falta_cobrar_va_aparte_de_lo_recibido() {
    poner_reloj(SABADO);
    let mut app = App::nueva().await;
    app.separar(1, "2026-12-26").await;
    app.separar(2, "2026-12-26").await;
    app.separar(3, "2026-12-26").await;
    app.separar(1, "2026-12-27").await;
    app.separar(1, "2026-12-28").await;
    app.pagar(1, "30", "yape", 0).await;
    app.pagar(2, "90", "yape", 0).await;
    app.post("/reservas/3/cancelar", "").await;
    app.adelantar(DOMINGO).await;

    contiene(
        &app.ingresos("ver=dia&fecha=2026-12-27").await,
        &[
            "Total recibido S/0",
            "De este día 1 separación S/90",
            "De fechas anteriores 1 separación S/60",
        ],
    );
    let semana = app.ingresos("ver=semana&fecha=2026-12-27").await;
    contiene(
        &semana,
        &[
            "Total recibido S/120",
            "De estas fechas 2 separaciones S/150",
            "De fechas anteriores Nada pendiente",
        ],
    );
    let r = app
        .get("/ingresos/pendientes?desde=2026-12-27&hasta=2026-12-27")
        .await;
    contiene(&r, &["dom 27 dic", "Pendiente"]);
    assert!(!texto(&r).contains("sáb 26 dic"));
    let r = app.get("/ingresos/pendientes?hasta=2026-12-26").await;
    contiene(
        &r,
        &[
            "CHUNGA",
            "Cancha 1, sáb 26 dic, 5:00 a 7:00 pm",
            "Parcial",
            "Precio S/90",
            "Pagado S/30",
            "Saldo S/60",
        ],
    );
    assert_eq!(r.cuerpo.matches("href=\"/reservas/").count(), 1);
}

// ---- Screens ----

#[tokio::test]
async fn ya_no_hay_que_cerrar_nada() {
    let app = tres_dias().await;
    let r = app.ingresos("").await;
    let t = texto(&r).to_lowercase();
    assert!(!t.contains("cerrar") && !t.contains("cierre") && !t.contains("jornada"));
    contiene(&app.get("/").await, &["Ingresos"]);
    assert_eq!(app.get("/cierre").await.estado, StatusCode::NOT_FOUND);
    let tablas: i64 = app
        .valor("SELECT COUNT(*) FROM sqlite_schema WHERE name LIKE '%cierre%'")
        .await;
    assert_eq!(tablas, 0);
}

#[tokio::test]
async fn guardar_desde_ingresos_vuelve_al_mismo_periodo() {
    let app = App::nueva().await;
    app.separar(1, "2026-12-27").await;
    for pantalla in [
        "/ingresos?ver=mes&fecha=2026-12-01",
        "/ingresos?ver=fechas&desde=2026-12-20&hasta=2026-12-27",
    ] {
        app.separar(2, "2026-12-27").await;
        let id: i64 = app.valor("SELECT MAX(id) FROM reserva").await;
        let r = app
            .post_desde(pantalla, &format!("/reservas/{id}/cancelar"), "")
            .await;
        assert!(r.cuerpo.contains("<main id=\"ingresos\""));
        assert_eq!(r.cabecera("HX-Replace-Url"), pantalla);
        contiene(
            &r,
            &["De estas fechas 1 separación", "Separación cancelada"],
        );
    }
}

#[tokio::test]
async fn se_abre_como_pagina_y_se_refresca_solo_si_cambio() {
    let app = App::nueva().await;
    for uri in [
        "/ingresos",
        "/ingresos?ver=semana",
        "/ingresos?ver=mes",
        "/ingresos?ver=fechas",
        "/ingresos/pendientes?hasta=2026-12-27",
    ] {
        let pagina = app.visitar(uri).await;
        assert_eq!(pagina.estado, StatusCode::OK, "{uri}");
        assert!(pagina.cuerpo.starts_with("<!DOCTYPE html>"), "{uri}");
        assert!(!app.get(uri).await.cuerpo.contains("<html"), "{uri}");
    }
    let r = app.ingresos("ver=mes&fecha=2026-12-27").await;
    let (_, resto) = r.cuerpo.split_once("hx-get=\"").unwrap();
    let refresco = resto.split_once('"').unwrap().0.replace("&amp;", "&");
    assert_eq!(app.get(&refresco).await.estado, StatusCode::NO_CONTENT);
    app.separar(1, "2026-12-27").await;
    assert_eq!(app.get(&refresco).await.estado, StatusCode::OK);

    let extrano = App::sin_sesion(app.db.clone()).await;
    let r = extrano.visitar("/ingresos").await;
    assert_eq!(r.estado, StatusCode::SEE_OTHER);
}
