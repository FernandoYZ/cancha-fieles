//! Daily closing: money by day of payment, attendance, photograph and history.

use crate::comun::{App, Respuesta, formulario, poner_reloj, texto};
use axum::http::StatusCode;

const SABADO: &str = "2026-12-26T09:00:00-05:00";
const DOMINGO: &str = "2026-12-27T10:10:00-05:00";
const DOMINGO_NOCHE: &str = "2026-12-27T23:30:00-05:00";
const LUNES: &str = "2026-12-28T09:00:00-05:00";

#[track_caller]
fn contiene(r: &Respuesta, partes: &[&str]) {
    let t = texto(r);
    for parte in partes {
        assert!(t.contains(parte), "missing {parte:?} in: {t}");
    }
}

impl App {
    /// Books 17:00 to 19:00 (S/90).
    async fn separar(&self, cancha: u8, fecha: &str) {
        let r = self.reservar(cancha, fecha, "17:00", "19:00").await;
        assert_eq!(r.estado, StatusCode::OK, "{}", texto(&r));
    }

    async fn cierre(&self, fecha: &str) -> Respuesta {
        let r = self.get(&format!("/cierre?fecha={fecha}")).await;
        assert_eq!(r.estado, StatusCode::OK);
        r
    }

    /// Reads the confirmation and accepts what it shows.
    async fn cerrar(&self, fecha: &str) -> Respuesta {
        let r = self.get(&format!("/cierre/confirmar?fecha={fecha}")).await;
        assert_eq!(r.estado, StatusCode::OK, "{}", texto(&r));
        self.confirmar(fecha, &visto(&r)).await
    }

    async fn confirmar(&self, fecha: &str, visto: &str) -> Respuesta {
        self.post("/cierre", &format!("fecha={fecha}&visto={visto}"))
            .await
    }

    async fn atender(&self, id: i64, valor: &str) -> Respuesta {
        self.post(
            &format!("/reservas/{id}/atender"),
            &format!("atendida={valor}"),
        )
        .await
    }

    async fn foto(&self) -> String {
        self.valor(
            "SELECT group_concat(concat_ws('|', fecha, total_recaudado, total_efectivo, total_yape,
                 total_transferencia, cantidad_atendidas, cantidad_canceladas, cantidad_pendientes,
                 valor_reservas, saldo_pendiente, ultimo_pago_id, cerrado_at), ' ; ')
             FROM cierres_diarios",
        )
        .await
    }
}

/// Figures shown on a confirmation, as its form sends them back.
fn visto(r: &Respuesta) -> String {
    let (_, resto) = r.cuerpo.split_once("name=\"visto\" value=\"").unwrap();
    resto.split_once('"').unwrap().0.to_owned()
}

// ---- Money received ----

#[tokio::test]
async fn cada_metodo_suma_en_lo_suyo_y_el_total_es_la_suma() {
    let app = App::nueva().await;
    for cancha in 1..=3 {
        app.separar(cancha, "2026-12-28").await;
    }
    // Several payments of one booking, and payments of different ones.
    app.pagar(1, "30", "efectivo", 0).await;
    app.pagar(1, "20.50", "yape", 1).await;
    app.pagar(1, "9.50", "efectivo", 2).await;
    app.pagar(2, "15", "transferencia", 0).await;
    contiene(
        &app.cierre("2026-12-27").await,
        &[
            "Total recibido S/75",
            "Efectivo S/39.50",
            "Yape S/20.50",
            "Transferencia S/15",
        ],
    );
}

#[tokio::test]
async fn cada_pago_cuenta_en_el_dia_en_que_se_registro() {
    // The example of the request, with the prices of the rates in force.
    poner_reloj(SABADO);
    let mut app = App::nueva().await;
    app.separar(1, "2026-12-27").await;
    app.pagar(1, "30", "efectivo", 0).await;
    app.adelantar(DOMINGO).await;
    app.pagar(1, "40", "yape", 1).await;
    // After the date of the booking.
    app.adelantar(LUNES).await;
    app.pagar(1, "20", "transferencia", 2).await;

    for (fecha, partes) in [
        ("2026-12-26", ["Total recibido S/30", "Programadas 0"]),
        ("2026-12-27", ["Total recibido S/40", "Programadas 1"]),
        ("2026-12-28", ["Total recibido S/20", "Programadas 0"]),
    ] {
        contiene(&app.cierre(fecha).await, &partes);
    }
    // The booking counts whole on its own date, whenever it was paid.
    contiene(
        &app.cierre("2026-12-27").await,
        &["Valor S/90", "Ya pagado S/90", "Saldo pendiente S/0"],
    );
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
            &app.cierre(fecha).await,
            &[&format!("Total recibido {total}")],
        );
    }
    let sin_fecha = app.get("/cierre").await;
    contiene(&sin_fecha, &["martes 29", "Total recibido S/10"]);
}

#[tokio::test]
async fn lista_los_pagos_del_dia_con_su_separacion() {
    let app = App::nueva().await;
    app.separar(1, "2026-12-29").await;
    app.pagar(1, "30", "yape", 0).await;
    let r = app.cierre("2026-12-27").await;
    contiene(&r, &["CHUNGA S/30", "Yape", "10:10 am", "mar 29 dic"]);
    assert!(r.cuerpo.contains("href=\"/reservas/1\""));
    contiene(
        &app.cierre("2026-12-29").await,
        &["No hay pagos registrados en esta fecha"],
    );
}

// ---- Balances ----

#[tokio::test]
async fn separa_lo_reservado_lo_pagado_y_lo_pendiente() {
    let app = App::nueva().await;
    for cancha in 1..=3 {
        app.separar(cancha, "2026-12-27").await;
    }
    app.reservar(1, "2026-12-27", "20:00", "21:00").await;
    app.pagar(2, "30", "yape", 0).await;
    app.pagar(3, "90", "efectivo", 0).await;
    // Cancelled with money: it was received, but nothing is owed.
    app.pagar(4, "10", "efectivo", 0).await;
    app.post("/reservas/4/cancelar", "").await;
    contiene(
        &app.cierre("2026-12-27").await,
        &[
            "Total recibido S/130",
            "Programadas 3",
            "Canceladas 1",
            "Valor S/270",
            "Ya pagado S/120",
            "Saldo pendiente S/150",
        ],
    );
}

#[tokio::test]
async fn los_pendientes_del_dia_y_los_anteriores_van_aparte() {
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
        &app.cierre("2026-12-27").await,
        &[
            "Total recibido S/0",
            "Saldo pendiente S/90",
            "De este día 1 separación S/90",
            "De fechas anteriores 1 separación S/60",
        ],
    );
    let dia = app.get("/cierre/pendientes?fecha=2026-12-27&de=dia").await;
    contiene(&dia, &["dom 27 dic", "Pendiente"]);
    assert!(!texto(&dia).contains("sáb 26 dic"));
    let anteriores = app
        .get("/cierre/pendientes?fecha=2026-12-27&de=anteriores")
        .await;
    contiene(
        &anteriores,
        &[
            "CHUNGA",
            "Cancha 1, sáb 26 dic, 5:00 a 7:00 pm",
            "Parcial",
            "Precio S/90",
            "Pagado S/30",
            "Saldo S/60",
        ],
    );
    assert_eq!(anteriores.cuerpo.matches("href=\"/reservas/").count(), 1);
}

// ---- Attendance ----

#[tokio::test]
async fn atendida_se_marca_a_mano_y_no_depende_del_pago_ni_de_la_hora() {
    let mut app = App::nueva().await;
    app.separar(1, "2026-12-27").await;
    app.adelantar(LUNES).await;
    let r = app.cierre("2026-12-27").await;
    contiene(&r, &["Atendidas 0", "Por atender 1"]);

    let r = app.atender(1, "si").await;
    assert_eq!(r.estado, StatusCode::OK);
    assert!(r.cabecera("HX-Trigger").contains("programa-cambio"));
    contiene(&r, &["Atendida", "Saldo pendiente S/90"]);
    contiene(
        &app.cierre("2026-12-27").await,
        &["Atendidas 1", "Por atender 0", "Saldo pendiente S/90"],
    );
    // Twice is the same as once, and it still accepts payments.
    assert_eq!(app.atender(1, "si").await.estado, StatusCode::OK);
    assert_eq!(app.pagar(1, "90", "yape", 0).await.estado, StatusCode::OK);
    assert_eq!(app.atender(1, "no").await.estado, StatusCode::OK);
    contiene(
        &app.cierre("2026-12-27").await,
        &["Atendidas 0", "Por atender 1"],
    );
}

#[tokio::test]
async fn no_se_marca_antes_de_su_fecha_ni_cancelada_ni_inexistente() {
    let mut app = App::nueva().await;
    app.separar(1, "2026-12-28").await;
    assert_eq!(app.atender(1, "si").await.estado, StatusCode::CONFLICT);
    assert!(!texto(&app.get("/reservas/1").await).contains("Marcar como atendida"));
    app.adelantar(LUNES).await;
    contiene(&app.get("/reservas/1").await, &["Marcar como atendida"]);
    app.post("/reservas/1/cancelar", "").await;
    assert_eq!(app.atender(1, "si").await.estado, StatusCode::CONFLICT);
    assert_eq!(app.atender(9, "si").await.estado, StatusCode::NOT_FOUND);
    let marcadas: i64 = app
        .valor("SELECT COUNT(*) FROM reserva WHERE atendida_at IS NOT NULL")
        .await;
    assert_eq!(marcadas, 0);
}

#[tokio::test]
async fn una_atendida_no_se_cancela_y_moverla_de_fecha_quita_la_marca() {
    let mut app = App::nueva().await;
    let semanal =
        formulario(1, "2026-12-27", "17:00", "19:00") + "&repetir=on&repetir_hasta=2027-01-10";
    app.post("/reservas", &semanal).await;
    app.adelantar("2027-01-05T09:00:00-05:00").await;
    app.atender(2, "si").await;
    assert_eq!(
        app.get("/reservas/2/cancelar").await.estado,
        StatusCode::CONFLICT
    );
    assert_eq!(
        app.post("/reservas/2/cancelar", "").await.estado,
        StatusCode::CONFLICT
    );
    // Cancelling the series from an earlier date respects it too.
    contiene(
        &app.get("/reservas/1/cancelar").await,
        &["Esta y las siguientes (2 fechas)"],
    );
    let r = app.post("/reservas/1/cancelar", "alcance=siguientes").await;
    contiene(&r, &["2 separaciones canceladas"]);

    let marca = "SELECT concat_ws('|', estado, atendida_at IS NOT NULL) FROM reserva WHERE id = 2";
    assert_eq!(app.valor::<String>(marca).await, "activa|1");
    let version: i64 = app.valor("SELECT version FROM reserva WHERE id = 2").await;
    let mover =
        |fecha, version| formulario(1, fecha, "17:00", "19:00") + &format!("&version={version}");
    app.post("/reservas/2", &mover("2027-01-03", version)).await;
    assert_eq!(app.valor::<String>(marca).await, "activa|1", "same date");
    let r = app
        .post("/reservas/2", &mover("2027-01-20", version + 1))
        .await;
    assert_eq!(r.estado, StatusCode::OK, "{}", texto(&r));
    assert_eq!(app.valor::<String>(marca).await, "activa|0");
}

// ---- Closing ----

/// Sunday with one attended booking half paid, one to attend and one cancelled.
async fn domingo_con_actividad() -> App {
    let app = App::nueva().await;
    for cancha in 1..=3 {
        app.separar(cancha, "2026-12-27").await;
    }
    app.pagar(1, "40", "efectivo", 0).await;
    app.pagar(1, "20", "yape", 1).await;
    app.pagar(2, "5", "transferencia", 0).await;
    app.atender(1, "si").await;
    app.post("/reservas/3/cancelar", "").await;
    app
}

const FOTO: &str = "2026-12-27|6500|4000|2000|500|1|1|1|18000|11500|3|2026-12-27T23:30:00-05:00";
const TODO: &str = "SELECT (SELECT group_concat(concat_ws('|', id, estado, version, updated_at, precio_total)) FROM reserva)
    || (SELECT group_concat(concat_ws('|', id, reserva_id, monto, fecha_pago)) FROM pagos)";

#[tokio::test]
async fn cerrar_guarda_la_fotografia_sin_tocar_reservas_ni_pagos() {
    let mut app = domingo_con_actividad().await;
    app.adelantar(DOMINGO_NOCHE).await;
    let antes: String = app.valor(TODO).await;
    let r = app.get("/cierre/confirmar?fecha=2026-12-27").await;
    contiene(
        &r,
        &["Total recibido S/65", "1 separación sigue por atender"],
    );
    let r = app.cerrar("2026-12-27").await;
    assert_eq!(r.estado, StatusCode::OK);
    assert!(r.cabecera("HX-Trigger").contains("panel-cerrar"));
    contiene(
        &r,
        &[
            "Jornada cerrada",
            "dom 27 dic 2026, 11:30 pm",
            "Total recibido S/65",
        ],
    );
    assert!(!r.cuerpo.contains("/cierre/confirmar"));
    assert!(!texto(&r).contains("movimientos posteriores"));
    assert_eq!(app.foto().await, FOTO);
    assert_eq!(app.valor::<String>(TODO).await, antes);
}

#[tokio::test]
async fn un_dia_sin_movimientos_tambien_se_cierra() {
    let app = App::nueva().await;
    assert_eq!(app.cerrar("2026-12-20").await.estado, StatusCode::OK);
    assert_eq!(
        app.foto().await,
        "2026-12-20|0|0|0|0|0|0|0|0|0|0|2026-12-27T10:10:00-05:00"
    );
}

#[tokio::test]
async fn una_jornada_se_cierra_una_sola_vez() {
    let mut app = domingo_con_actividad().await;
    app.adelantar(DOMINGO_NOCHE).await;
    let visto = visto(&app.get("/cierre/confirmar?fecha=2026-12-27").await);
    let (a, b) = tokio::join!(
        app.confirmar("2026-12-27", &visto),
        app.confirmar("2026-12-27", &visto)
    );
    let mut estados = [a.estado.as_u16(), b.estado.as_u16()];
    estados.sort_unstable();
    assert_eq!(estados, [200, 409]);
    let rechazado = if a.estado.is_success() { b } else { a };
    contiene(&rechazado, &["ya está cerrada", "Jornada cerrada"]);
    assert_eq!(
        app.get("/cierre/confirmar?fecha=2026-12-27").await.estado,
        StatusCode::CONFLICT
    );
    assert_eq!(app.foto().await, FOTO);
}

#[tokio::test]
async fn si_algo_cambia_mientras_se_revisa_pide_revisar_otra_vez() {
    let app = domingo_con_actividad().await;
    let viejo = visto(&app.get("/cierre/confirmar?fecha=2026-12-27").await);
    app.pagar(2, "10", "yape", 1).await;
    for dato in [viejo.as_str(), ""] {
        let r = app.confirmar("2026-12-27", dato).await;
        assert_eq!(r.estado, StatusCode::CONFLICT);
        assert_eq!(r.cabecera("HX-Retarget"), "#panel-contenido");
        contiene(&r, &["cambiaron", "Total recibido S/75"]);
        assert_ne!(visto(&r), viejo);
    }
    let cierres: i64 = app.valor("SELECT COUNT(*) FROM cierres_diarios").await;
    assert_eq!(cierres, 0);
}

#[tokio::test]
async fn no_se_cierra_una_fecha_futura_ni_invalida() {
    let app = App::nueva().await;
    let r = app.get("/cierre/confirmar?fecha=2026-12-28").await;
    assert_eq!(r.estado, StatusCode::CONFLICT);
    for fecha in ["2026-12-28", "2026-02-30", ""] {
        let r = app.confirmar(fecha, "0").await;
        assert_eq!(r.estado, StatusCode::CONFLICT, "{fecha:?}");
    }
    let r = app.cierre("2026-12-28").await;
    assert!(!r.cuerpo.contains("/cierre/confirmar"));
    let cierres: i64 = app.valor("SELECT COUNT(*) FROM cierres_diarios").await;
    assert_eq!(cierres, 0);
}

#[tokio::test]
async fn lo_posterior_al_cierre_avisa_y_no_cambia_la_fotografia() {
    let mut app = domingo_con_actividad().await;
    app.cerrar("2026-12-27").await;
    let foto = app.foto().await;

    // Same day, after closing: same second as the closing.
    app.pagar(2, "10", "yape", 1).await;
    // The next day: that money belongs to Monday, but the balance goes down.
    app.adelantar(LUNES).await;
    app.pagar(1, "30", "efectivo", 2).await;
    app.atender(2, "si").await;

    let r = app.cierre("2026-12-27").await;
    contiene(
        &r,
        &[
            "Hay movimientos posteriores al cierre",
            "Total recibido S/65",
            "Al cerrar Ahora",
            "Total recibido S/65 S/75",
            "Yape S/20 S/30",
            "Atendidas 1 2",
            "Por atender 1 0",
            "Saldo pendiente S/115 S/75",
            "lun 28 dic 2026, 9:00 am",
        ],
    );
    // Only what changed is compared.
    assert!(!texto(&r).contains("Canceladas 1 1"));
    contiene(&app.cierre("2026-12-28").await, &["Total recibido S/30"]);
    assert_eq!(app.foto().await, foto);
}

#[tokio::test]
async fn un_cambio_sin_pagos_tambien_cuenta_como_posterior() {
    let app = domingo_con_actividad().await;
    app.cerrar("2026-12-27").await;
    app.post("/reservas/2/cancelar", "").await;
    contiene(
        &app.cierre("2026-12-27").await,
        &["Hay movimientos posteriores al cierre", "Canceladas 1 2"],
    );
    // What happens on other dates does not matter here.
    let app = App::nueva().await;
    app.cerrar("2026-12-26").await;
    app.separar(1, "2026-12-27").await;
    app.pagar(1, "10", "yape", 0).await;
    let r = app.cierre("2026-12-26").await;
    assert!(!texto(&r).contains("movimientos posteriores"));
}

// ---- History ----

#[tokio::test]
async fn el_historial_lista_los_cierres_del_mes_y_abre_cada_uno() {
    let app = domingo_con_actividad().await;
    app.cerrar("2026-12-26").await;
    app.cerrar("2026-12-27").await;
    app.cerrar("2026-11-30").await;
    app.pagar(2, "10", "yape", 1).await;

    let r = app.get("/cierre/historial?mes=2026-12").await;
    contiene(
        &r,
        &[
            "diciembre de 2026",
            "dom 27 dic",
            "S/65",
            "S/40",
            "S/20",
            "S/5",
            "Con movimientos posteriores",
            "sáb 26 dic",
            "Cerrado, sin cambios",
        ],
    );
    let t = texto(&r);
    assert!(t.find("dom 27 dic") < t.find("sáb 26 dic"), "latest first");
    assert!(!t.contains("lun 30 nov"));
    for enlace in [
        "/cierre?fecha=2026-12-27",
        "/cierre/historial?mes=2026-11",
        "/cierre/historial?mes=2027-01",
    ] {
        assert!(r.cuerpo.contains(&format!("href=\"{enlace}\"")), "{enlace}");
    }
    contiene(
        &app.get("/cierre/historial?mes=2026-10").await,
        &["No hay cierres en este mes"],
    );
    // Without a valid month, the current one.
    for uri in ["/cierre/historial", "/cierre/historial?mes=2026-13"] {
        contiene(&app.get(uri).await, &["diciembre de 2026"]);
    }
}

// ---- Screens ----

#[tokio::test]
async fn guardar_desde_el_cierre_vuelve_al_cierre() {
    let app = App::nueva().await;
    app.separar(1, "2026-12-27").await;
    let pantalla = "/cierre?fecha=2026-12-27";
    let r = app.post_desde(pantalla, "/reservas/1/cancelar", "").await;
    assert!(r.cuerpo.contains("<main id=\"cierre\""));
    assert_eq!(r.cabecera("HX-Replace-Url"), pantalla);
    contiene(&r, &["Canceladas 1", "Separación cancelada"]);
}

#[tokio::test]
async fn el_cierre_se_abre_como_pagina_y_se_refresca_solo_si_cambio() {
    let app = App::nueva().await;
    for uri in [
        "/cierre?fecha=2026-12-27",
        "/cierre/historial",
        "/cierre/confirmar?fecha=2026-12-27",
        "/cierre/pendientes?fecha=2026-12-27&de=dia",
    ] {
        let pagina = app.visitar(uri).await;
        assert_eq!(pagina.estado, StatusCode::OK, "{uri}");
        assert!(pagina.cuerpo.starts_with("<!DOCTYPE html>"), "{uri}");
        assert!(!app.get(uri).await.cuerpo.contains("<html"), "{uri}");
    }
    let r = app.cierre("2026-12-27").await;
    let (_, resto) = r.cuerpo.split_once("hx-get=\"").unwrap();
    let refresco = resto.split_once('"').unwrap().0.replace("&amp;", "&");
    assert_eq!(app.get(&refresco).await.estado, StatusCode::NO_CONTENT);
    app.separar(1, "2026-12-27").await;
    assert_eq!(app.get(&refresco).await.estado, StatusCode::OK);

    contiene(&app.get("/").await, &["Cierre"]);
    let extrano = App::sin_sesion(app.db.clone()).await;
    let r = extrano.visitar("/cierre").await;
    assert_eq!(r.estado, StatusCode::SEE_OTHER);
}

// ---- Stored data ----

#[tokio::test]
async fn la_base_protege_los_cierres_y_la_marca_por_si_sola() {
    let app = domingo_con_actividad().await;
    app.cerrar("2026-12-27").await;
    for (sql, motivo) in [
        ("UPDATE cierres_diarios SET total_yape = 1", "no se modifican"),
        ("DELETE FROM cierres_diarios", "no se eliminan"),
        (
            "INSERT OR REPLACE INTO cierres_diarios SELECT * FROM cierres_diarios",
            "ya está cerrada",
        ),
        (
            "INSERT INTO cierres_diarios (fecha, total_recaudado, total_efectivo, total_yape, total_transferencia,
                 cantidad_atendidas, cantidad_canceladas, cantidad_pendientes, valor_reservas, saldo_pendiente,
                 ultimo_pago_id, cerrado_at)
             VALUES ('2026-12-26', 100, 40, 40, 10, 0, 0, 0, 0, 0, 0, 'x')",
            "CHECK",
        ),
        (
            "UPDATE reserva SET estado = 'cancelada' WHERE id = 1",
            "CHECK",
        ),
    ] {
        let error = app.sql(sql).await.unwrap_err();
        assert!(error.contains(motivo), "{sql}: {error}");
    }
}

#[tokio::test]
async fn el_cierre_sigue_igual_despues_de_reiniciar() {
    let carpeta = std::env::temp_dir().join(format!("cancha-cierre-{}", std::process::id()));
    let ruta = carpeta.join("canchas.db");
    let abrir = || cancha_fieles::db::abrir(&ruta, &carpeta);
    let app = App::con(abrir().await.unwrap()).await;
    app.separar(1, "2026-12-27").await;
    app.pagar(1, "40", "yape", 0).await;
    app.atender(1, "si").await;
    app.cerrar("2026-12-27").await;
    let foto = app.foto().await;
    app.db.clone().close().await.unwrap();

    let app = App::con(abrir().await.unwrap()).await;
    assert_eq!(app.foto().await, foto);
    contiene(
        &app.cierre("2026-12-27").await,
        &["Jornada cerrada", "Total recibido S/40", "Atendidas 1"],
    );
    app.db.close().await.unwrap();
    std::fs::remove_dir_all(&carpeta).unwrap();
}
