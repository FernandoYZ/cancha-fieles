//! Prices and payments, checked through HTTP and in the stored data.

use crate::comun::{App, Respuesta, formulario};
use axum::http::StatusCode;

const PAGOS: &str = "SELECT COUNT(*) FROM pagos";

impl App {
    /// Registers a payment, having seen `vistos` payments on the form.
    async fn pagar(&self, reserva: i64, importe: &str, metodo: &str, vistos: u8) -> Respuesta {
        self.post(
            &format!("/reservas/{reserva}/pagos"),
            &format!("importe={importe}&metodo={metodo}&pagos_vistos={vistos}"),
        )
        .await
    }

    /// One booking, 17:00 to 19:00 (S/90), on court 1.
    async fn con_reserva() -> Self {
        let app = Self::nueva().await;
        let r = app.reservar(1, "2026-12-28", "17:00", "19:00").await;
        assert_eq!(r.estado, StatusCode::OK);
        app
    }
}

/// Text of a page without tags, with single spaces.
fn texto(r: &Respuesta) -> String {
    let mut limpio = String::new();
    let mut dentro = false;
    for c in r.cuerpo.chars() {
        match c {
            '<' => dentro = true,
            '>' => {
                dentro = false;
                limpio.push(' ');
            }
            c if !dentro => limpio.push(c),
            _ => {}
        }
    }
    limpio.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[tokio::test]
async fn el_precio_se_guarda_al_separar_tambien_en_cada_semana() {
    let app = App::con_reserva().await;
    let precio: i64 = app.valor("SELECT precio_total FROM reserva").await;
    assert_eq!(precio, 9000);
    let semanal =
        formulario(2, "2026-12-28", "17:30", "18:30") + "&repetir=on&repetir_hasta=2027-01-11";
    app.post("/reservas", &semanal).await;
    let precios: String = app
        .valor("SELECT group_concat(precio_total, ' ') FROM reserva WHERE cancha_id = 2")
        .await;
    assert_eq!(precios, "4500 4500 4500");
}

#[tokio::test]
async fn una_reserva_sin_pagos_muestra_todo_pendiente() {
    let app = App::con_reserva().await;
    let t = texto(&app.get("/reservas/1").await);
    for parte in [
        "Pendiente",
        "Precio total S/90",
        "Total pagado S/0",
        "Saldo pendiente S/90",
        "Todavía no hay pagos",
    ] {
        assert!(t.contains(parte), "{parte}: {t}");
    }
}

#[tokio::test]
async fn adelanto_segundo_pago_y_pago_final_actualizan_saldo_estado_e_historial() {
    let app = App::con_reserva().await;

    let r = app.pagar(1, "30", "efectivo", 0).await;
    assert_eq!(r.estado, StatusCode::OK);
    assert!(r.cabecera("HX-Trigger").contains("programa-cambio"));
    let t = texto(&r);
    for parte in [
        "Parcial",
        "Total pagado S/30",
        "Saldo pendiente S/60",
        "Efectivo",
    ] {
        assert!(t.contains(parte), "{parte}: {t}");
    }
    assert!(t.contains("Pago registrado"));

    let r = app
        .post(
            "/reservas/1/pagos",
            "importe=20.50&metodo=yape&pagos_vistos=1&observacion=+Pag%C3%B3+Luis+",
        )
        .await;
    assert!(texto(&r).contains("Saldo pendiente S/39.50"));

    let r = app.pagar(1, "39%2C50", "transferencia", 2).await;
    let t = texto(&r);
    for parte in [
        "Pagado",
        "Total pagado S/90",
        "Saldo pendiente S/0",
        "dom 27 dic 2026, 10:10 am",
        "Pagó Luis",
    ] {
        assert!(t.contains(parte), "{parte}: {t}");
    }
    let orden = ["Efectivo", "Yape", "Transferencia"].map(|m| t.find(m).unwrap());
    assert!(orden.is_sorted(), "oldest first");
    assert!(!r.cuerpo.contains("/reservas/1/pagos/nuevo"), "nothing due");

    let filas: String = app
        .valor(
            "SELECT group_concat(concat_ws('|', id, reserva_id, monto, metodo_pago, fecha_pago, observacion), ' ; ') FROM pagos",
        )
        .await;
    assert_eq!(
        filas,
        "1|1|3000|efectivo|2026-12-27T10:10:00-05:00| ; \
         2|1|2050|yape|2026-12-27T10:10:00-05:00|Pagó Luis ; \
         3|1|3950|transferencia|2026-12-27T10:10:00-05:00|"
    );
}

#[tokio::test]
async fn rechaza_importes_y_metodos_invalidos_sin_perder_lo_escrito() {
    let app = App::con_reserva().await;
    for (importe, metodo, mensaje) in [
        ("0", "yape", "mayor que cero"),
        ("0.00", "yape", "mayor que cero"),
        ("-10", "yape", "mayor que cero"),
        ("", "yape", "Escribe el importe"),
        ("diez", "yape", "Escribe el importe"),
        ("10.555", "yape", "Escribe el importe"),
        ("1e3", "yape", "Escribe el importe"),
        ("99999999999999999999", "yape", "Escribe el importe"),
        ("90.01", "yape", "supera el saldo pendiente, S/90"),
        ("10", "plin", "Elige el método"),
        ("10", "", "Elige el método"),
    ] {
        let r = app.pagar(1, importe, metodo, 0).await;
        assert_eq!(
            r.estado,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{importe} {metodo}"
        );
        assert!(texto(&r).contains(mensaje), "{importe} {metodo}");
        assert!(r.cuerpo.contains(&format!("value=\"{importe}\"")));
    }
    app.pagar(1, "60", "yape", 0).await;
    let r = app.pagar(1, "30.01", "yape", 1).await;
    assert!(texto(&r).contains("supera el saldo pendiente, S/30"));
    assert_eq!(app.valor::<i64>(PAGOS).await, 1);
}

#[tokio::test]
async fn no_acepta_pagos_en_canceladas_ni_en_inexistentes() {
    let app = App::con_reserva().await;
    app.post("/reservas/1/cancelar", "").await;
    assert_eq!(
        app.pagar(1, "10", "yape", 0).await.estado,
        StatusCode::CONFLICT
    );
    assert_eq!(
        app.get("/reservas/1/pagos/nuevo").await.estado,
        StatusCode::CONFLICT
    );
    assert_eq!(
        app.pagar(99, "10", "yape", 0).await.estado,
        StatusCode::NOT_FOUND
    );
    assert_eq!(app.valor::<i64>(PAGOS).await, 0);
}

#[tokio::test]
async fn pagos_simultaneos_o_repetidos_se_registran_una_sola_vez() {
    let app = App::con_reserva().await;
    let (a, b) = tokio::join!(app.pagar(1, "40", "yape", 0), app.pagar(1, "40", "yape", 0),);
    let mut estados = [a.estado.as_u16(), b.estado.as_u16()];
    estados.sort_unstable();
    assert_eq!(estados, [200, 409]);
    let rechazado = if a.estado.is_success() { b } else { a };
    assert!(texto(&rechazado).contains("ya se registró otro pago"));
    assert!(texto(&rechazado).contains("Saldo pendiente S/50"));
    // Shown again with the current history, so a real second payment works.
    assert!(
        rechazado
            .cuerpo
            .contains("name=\"pagos_vistos\" value=\"1\"")
    );
    let total: i64 = app.valor("SELECT SUM(monto) FROM pagos").await;
    assert_eq!(total, 4000);
    // Without the field it is not possible to know what the user saw.
    let r = app
        .post("/reservas/1/pagos", "importe=10&metodo=yape")
        .await;
    assert_eq!(r.estado, StatusCode::CONFLICT);
}

#[tokio::test]
async fn el_formulario_de_pago_muestra_el_saldo() {
    let app = App::con_reserva().await;
    app.pagar(1, "40", "yape", 0).await;
    let r = app.get("/reservas/1/pagos/nuevo").await;
    let t = texto(&r);
    assert!(t.contains("Saldo pendiente S/50"));
    for metodo in ["Efectivo", "Yape", "Transferencia"] {
        assert!(t.contains(metodo));
    }
    app.pagar(1, "50", "yape", 1).await;
    let r = app.get("/reservas/1/pagos/nuevo").await;
    assert_eq!(r.estado, StatusCode::CONFLICT, "nothing left to pay");
}

#[tokio::test]
async fn sin_htmx_el_pago_vuelve_al_detalle() {
    let app = App::con_reserva().await;
    let r = app
        .enviar(
            axum::http::Request::post("/reservas/1/pagos")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(axum::body::Body::from(
                    "importe=10&metodo=yape&pagos_vistos=0",
                ))
                .unwrap(),
        )
        .await;
    assert_eq!(r.estado, StatusCode::SEE_OTHER);
    assert_eq!(r.cabecera("location"), "/reservas/1");
}

#[tokio::test]
async fn la_programacion_muestra_lo_que_falta_pagar() {
    let app = App::con_reserva().await;
    for (importe, vistos, estado, visible, descrito) in [
        ("", 0, "pendiente", "Debe S/90", "pendiente, debe S/90"),
        ("30", 0, "parcial", "Debe S/60", "parcial, debe S/60"),
        ("60", 1, "pagado", "Pagado", "pagado"),
    ] {
        if !importe.is_empty() {
            app.pagar(1, importe, "yape", vistos).await;
        }
        for vista in ["dia", "semana"] {
            let r = app.get(&format!("/?vista={vista}&fecha=2026-12-28")).await;
            assert!(texto(&r).contains(visible), "{vista} {visible}");
            assert!(r.cuerpo.contains(&format!("class=\"pago {estado}\"")));
            // For screen readers, and as a tooltip where the word does not fit.
            assert!(
                r.cuerpo
                    .contains(&format!("5:00 a 7:00 pm, S/90, {descrito}\""))
            );
        }
    }
}

#[tokio::test]
async fn el_precio_se_ve_antes_de_guardar() {
    let app = App::con_reserva().await;
    app.pagar(1, "80", "yape", 0).await;
    let nueva = |a: &str, b: &str| format!("/reservas/precio?hora_inicio={a}&hora_fin={b}");
    assert!(texto(&app.get(&nueva("17:30", "18:30")).await).contains("S/45"));
    let r = app.get(&nueva("18:00", "17:00")).await;
    assert_eq!(r.estado, StatusCode::OK);
    assert!(!r.cuerpo.contains("S/"));

    let r = app
        .get("/reservas/1/precio?fecha=2026-12-28&hora_inicio=18:00&hora_fin=20:00")
        .await;
    let t = texto(&r);
    for parte in ["S/100", "S/90", "S/80", "S/20"] {
        assert!(t.contains(parte), "{parte}: {t}");
    }
    let r = app
        .get("/reservas/1/precio?fecha=2026-12-28&hora_inicio=18:00&hora_fin=19:00")
        .await;
    assert!(texto(&r).contains("superan el nuevo precio (S/50) por S/30"));
}

#[tokio::test]
async fn cambiar_el_horario_recalcula_el_precio_solo_despues_de_mostrarlo() {
    let app = App::con_reserva().await;
    app.pagar(1, "30", "yape", 0).await;
    let cambio = formulario(1, "2026-12-28", "18:00", "20:00") + "&version=1";
    let fila = "SELECT concat_ws('|', hora_inicio, precio_total, version) FROM reserva";

    let r = app.post("/reservas/1", &cambio).await;
    assert_eq!(r.estado, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(texto(&r).contains("El precio cambia de S/90 a S/100"));
    assert!(r.cuerpo.contains("name=\"precio_visto\" value=\"10000\""));
    assert_eq!(app.valor::<String>(fila).await, "1020|9000|1");

    let r = app
        .post("/reservas/1", &(cambio + "&precio_visto=10000"))
        .await;
    assert_eq!(r.estado, StatusCode::OK);
    assert_eq!(app.valor::<String>(fila).await, "1080|10000|2");
    let t = texto(&app.get("/reservas/1").await);
    assert!(t.contains("Total pagado S/30") && t.contains("Saldo pendiente S/70"));
}

#[tokio::test]
async fn un_horario_mas_barato_que_lo_pagado_no_se_guarda() {
    let app = App::con_reserva().await;
    app.pagar(1, "80", "yape", 0).await;
    let menos = formulario(1, "2026-12-28", "17:00", "18:00") + "&version=1&precio_visto=4000";
    let r = app.post("/reservas/1", &menos).await;
    assert_eq!(r.estado, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(texto(&r).contains("superan el nuevo precio (S/40) por S/40"));
    let queda: String = app
        .valor("SELECT concat_ws('|', hora_fin, precio_total, (SELECT SUM(monto) FROM pagos)) FROM reserva")
        .await;
    assert_eq!(queda, "1140|9000|8000");

    // Exactly what was paid: allowed.
    let justo = formulario(1, "2026-12-28", "08:00", "10:00") + "&version=1&precio_visto=8000";
    assert_eq!(app.post("/reservas/1", &justo).await.estado, StatusCode::OK);
    assert!(texto(&app.get("/reservas/1").await).contains("Saldo pendiente S/0"));
}

#[tokio::test]
async fn una_tarifa_nueva_no_cambia_el_precio_de_una_reserva_que_conserva_su_horario() {
    let app = App::con_reserva().await;
    // As if it had been booked with another rate.
    app.sql("UPDATE reserva SET precio_total = 7000")
        .await
        .unwrap();
    let nombre =
        formulario(2, "2026-12-28", "17:00", "19:00").replace("CHUNGA", "NINI") + "&version=1";
    assert_eq!(
        app.post("/reservas/1", &nombre).await.estado,
        StatusCode::OK
    );
    let fila: String = app
        .valor("SELECT concat_ws('|', responsable, cancha_id, precio_total) FROM reserva")
        .await;
    assert_eq!(fila, "NINI|2|7000");
}

#[tokio::test]
async fn cancelar_conserva_los_pagos_y_la_cancelada_se_puede_consultar() {
    let app = App::con_reserva().await;
    app.pagar(1, "30", "yape", 0).await;
    let aviso = texto(&app.get("/reservas/1/cancelar").await);
    assert!(aviso.contains("S/30 en pagos registrados"), "{aviso}");
    app.post("/reservas/1/cancelar", "").await;
    assert_eq!(app.valor::<i64>(PAGOS).await, 1);

    let t = texto(&app.get("/reservas/1").await);
    for parte in ["cancelada", "S/30", "Yape", "no los da por devueltos"] {
        assert!(t.contains(parte), "{parte}: {t}");
    }
    // Reachable from its day, although the time is free again.
    let r = app.get("/?vista=dia&fecha=2026-12-28").await;
    assert!(texto(&r).contains("Canceladas con pagos"));
    assert!(r.cuerpo.contains("href=\"/reservas/1\""));
    let otro = app.get("/?vista=dia&fecha=2026-12-29").await;
    assert!(!texto(&otro).contains("Canceladas con pagos"));
}

#[tokio::test]
async fn cancelar_una_serie_avisa_cuantas_fechas_tienen_pagos() {
    let app = App::nueva().await;
    let semanal =
        formulario(1, "2026-12-28", "09:00", "10:00") + "&repetir=on&repetir_hasta=2027-01-18";
    app.post("/reservas", &semanal).await;
    app.pagar(1, "10", "yape", 0).await;
    app.pagar(3, "10", "yape", 0).await;
    let t = texto(&app.get("/reservas/2/cancelar").await);
    assert!(t.contains("1 de estas fechas tiene pagos"), "{t}");
    app.post("/reservas/2/cancelar", "alcance=siguientes").await;
    assert_eq!(app.valor::<i64>(PAGOS).await, 2);
}

#[tokio::test]
async fn la_base_de_datos_protege_los_importes_por_si_sola() {
    let app = App::con_reserva().await;
    app.pagar(1, "80", "yape", 0).await;
    for (sql, motivo) in [
        (
            "INSERT INTO pagos (reserva_id, monto, metodo_pago, fecha_pago) VALUES (1, 1001, 'yape', 'x')",
            "supera el precio",
        ),
        (
            "INSERT INTO pagos (reserva_id, monto, metodo_pago, fecha_pago) VALUES (1, 0, 'yape', 'x')",
            "CHECK",
        ),
        (
            "INSERT INTO pagos (reserva_id, monto, metodo_pago, fecha_pago) VALUES (1, 10.5, 'yape', 'x')",
            "cannot store REAL",
        ),
        (
            "INSERT INTO pagos (reserva_id, monto, metodo_pago, fecha_pago) VALUES (1, 100, 'plin', 'x')",
            "CHECK",
        ),
        (
            "INSERT INTO pagos (reserva_id, monto, metodo_pago, fecha_pago) VALUES (9, 100, 'yape', 'x')",
            "FOREIGN KEY",
        ),
        ("UPDATE pagos SET monto = 1", "no se modifican"),
        (
            "INSERT OR REPLACE INTO pagos (id, reserva_id, monto, metodo_pago, fecha_pago) VALUES (1, 1, 100, 'yape', 'x')",
            "no se modifican",
        ),
        ("DELETE FROM pagos", "no se eliminan"),
        (
            "UPDATE reserva SET precio_total = 7999",
            "precio menor que lo pagado",
        ),
        ("UPDATE reserva SET precio_total = NULL", "sin precio"),
        ("DELETE FROM reserva", "FOREIGN KEY"),
        (
            "UPDATE reserva SET estado = 'cancelada'; INSERT INTO pagos (reserva_id, monto, metodo_pago, fecha_pago) VALUES (1, 100, 'yape', 'x')",
            "cancelada",
        ),
        (
            "INSERT INTO reserva (cancha_id, responsable, fecha, hora_inicio, hora_fin, created_at, updated_at) VALUES (2, 'X', '2026-12-28', 720, 750, '', '')",
            "sin precio",
        ),
    ] {
        let error = app.sql(sql).await.unwrap_err();
        assert!(error.contains(motivo), "{sql}: {error}");
    }
}

#[tokio::test]
async fn media_hora_muestra_su_precio_y_volver_se_queda_en_el_panel() {
    let app = App::nueva().await;
    app.reservar(1, "2026-12-28", "17:30", "18:00").await;
    let r = app.get("/?vista=dia&fecha=2026-12-28").await;
    assert!(texto(&r).contains("S/20"));
    for uri in ["/reservas/1/cancelar", "/reservas/1/pagos/nuevo"] {
        let r = app.get(uri).await;
        assert!(
            r.cuerpo.contains(
                "href=\"/reservas/1\" hx-target=\"#panel-contenido\" hx-swap=\"innerHTML\""
            ),
            "{uri}"
        );
    }
}

#[tokio::test]
async fn el_pago_se_puede_registrar_junto_con_la_separacion() {
    let app = App::nueva().await;
    let nueva = |cancha, pago: &str| formulario(cancha, "2026-12-28", "17:00", "19:00") + pago;
    let r = app
        .post("/reservas", &nueva(1, "&pago_metodo=yape&pago_importe=30"))
        .await;
    assert_eq!(r.estado, StatusCode::OK);
    assert!(texto(&r).contains("Separación registrada con un pago de S/30"));
    let fila: String = app
        .valor("SELECT concat_ws('|', reserva_id, monto, metodo_pago, fecha_pago) FROM pagos")
        .await;
    assert_eq!(fila, "1|3000|yape|2026-12-27T10:10:00-05:00");

    // Not paid yet: an amount left in the hidden field does not count.
    let r = app
        .post("/reservas", &nueva(2, "&pago_metodo=no&pago_importe=30"))
        .await;
    assert_eq!(r.estado, StatusCode::OK);
    assert_eq!(app.valor::<i64>(PAGOS).await, 1);
}

#[tokio::test]
async fn un_pago_invalido_al_separar_no_guarda_ni_la_separacion() {
    let app = App::nueva().await;
    for (pago, mensaje) in [
        ("&pago_metodo=yape&pago_importe=", "Escribe el importe"),
        ("&pago_metodo=yape&pago_importe=0", "mayor que cero"),
        (
            "&pago_metodo=yape&pago_importe=90.01",
            "supera el precio, S/90",
        ),
        ("&pago_metodo=plin&pago_importe=10", "Elige el método"),
        ("&pago_importe=10", "Elige el método"),
    ] {
        let r = app
            .post(
                "/reservas",
                &(formulario(1, "2026-12-28", "17:00", "19:00") + pago),
            )
            .await;
        assert_eq!(r.estado, StatusCode::UNPROCESSABLE_ENTITY, "{pago}");
        assert!(texto(&r).contains(mensaje), "{pago}");
    }
    let total: i64 = app
        .valor("SELECT (SELECT COUNT(*) FROM reserva) + (SELECT COUNT(*) FROM pagos)")
        .await;
    assert_eq!(total, 0);
}

#[tokio::test]
async fn en_una_repeticion_el_pago_queda_en_la_primera_fecha() {
    let app = App::nueva().await;
    let semanal = formulario(1, "2026-12-28", "09:00", "10:00")
        + "&repetir=on&repetir_hasta=2027-01-11&pago_metodo=efectivo&pago_importe=40";
    assert_eq!(app.post("/reservas", &semanal).await.estado, StatusCode::OK);
    let fechas: String = app
        .valor("SELECT group_concat(fecha) FROM reserva r JOIN pagos p ON p.reserva_id = r.id")
        .await;
    assert_eq!(fechas, "2026-12-28");
}

#[tokio::test]
async fn solo_una_separacion_nueva_pregunta_si_ya_pago() {
    let app = App::con_reserva().await;
    assert!(texto(&app.get("/reservas/nueva").await).contains("¿Ya pagó?"));
    assert!(!texto(&app.get("/reservas/1/editar").await).contains("¿Ya pagó?"));
}
