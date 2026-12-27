//! Booking rules, checked through HTTP and in the stored data.

use crate::comun::{App, formulario};
use axum::http::StatusCode;

const ACTIVAS: &str = "SELECT COUNT(*) FROM reserva WHERE estado = 'activa'";

#[tokio::test]
async fn crear_guarda_todos_los_datos() {
    let app = App::nueva().await;
    let r = app
        .post(
            "/reservas",
            "cancha_id=2&fecha=2026-12-28&hora_inicio=15%3A00&hora_fin=20%3A00&responsable=+Se%C3%B1or+Juan+&observaciones=Trae+balones",
        )
        .await;
    assert_eq!(r.estado, StatusCode::OK);
    let fila: String = app
        .valor(
            "SELECT concat_ws('|', cancha_id, serie_id, responsable, fecha, hora_inicio, hora_fin,
                              observaciones, estado, version, created_at, updated_at) FROM reserva",
        )
        .await;
    assert_eq!(
        fila,
        "2|Señor Juan|2026-12-28|900|1200|Trae balones|activa|1|2026-12-27T10:10:00-05:00|2026-12-27T10:10:00-05:00"
    );
}

#[tokio::test]
async fn rechaza_cualquier_cruce_en_la_misma_cancha_y_no_guarda_nada() {
    let app = App::nueva().await;
    app.reservar(1, "2026-12-28", "09:00", "11:00").await;
    for (inicio, fin) in [
        ("09:00", "11:00"),
        ("08:00", "09:30"),
        ("10:30", "12:00"),
        ("09:30", "10:00"),
        ("08:00", "12:00"),
    ] {
        let r = app.reservar(1, "2026-12-28", inicio, fin).await;
        assert_eq!(r.estado, StatusCode::CONFLICT, "{inicio}-{fin}");
        assert!(r.cuerpo.contains("CHUNGA, lun 28 dic, 9:00 a 11:00 am"));
    }
    assert_eq!(app.valor::<i64>(ACTIVAS).await, 1);
}

#[tokio::test]
async fn permite_horarios_contiguos_otras_canchas_y_otros_dias() {
    let app = App::nueva().await;
    for (cancha, fecha, inicio, fin) in [
        (1, "2026-12-28", "09:00", "11:00"),
        (1, "2026-12-28", "08:30", "09:00"),
        (1, "2026-12-28", "11:00", "11:30"),
        (2, "2026-12-28", "09:00", "11:00"),
        (3, "2026-12-28", "09:00", "11:00"),
        (1, "2026-12-29", "09:00", "11:00"),
        (1, "2026-12-28", "23:30", "24:00"),
    ] {
        let r = app.reservar(cancha, fecha, inicio, fin).await;
        assert_eq!(r.estado, StatusCode::OK, "{cancha} {fecha} {inicio}");
    }
    assert_eq!(app.valor::<i64>(ACTIVAS).await, 7);
}

#[tokio::test]
async fn dos_solicitudes_simultaneas_del_mismo_horario_dejan_una_sola() {
    let app = App::nueva().await;
    let (a, b) = tokio::join!(
        app.reservar(1, "2026-12-28", "09:00", "10:00"),
        app.reservar(1, "2026-12-28", "09:30", "10:30"),
    );
    let mut estados = [a.estado.as_u16(), b.estado.as_u16()];
    estados.sort_unstable();
    assert_eq!(estados, [200, 409]);
    assert_eq!(app.valor::<i64>(ACTIVAS).await, 1);
}

#[tokio::test]
async fn los_datos_invalidos_devuelven_el_formulario_con_lo_escrito() {
    let app = App::nueva().await;
    let r = app
        .post(
            "/reservas",
            "cancha_id=1&fecha=2026-02-30&hora_inicio=10:00&hora_fin=09:00&responsable=%3Cb%3EAna",
        )
        .await;
    assert_eq!(r.estado, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cabecera("HX-Retarget"), "#panel-contenido");
    assert!(r.cuerpo.contains("Escribe una fecha válida."));
    assert!(r.cuerpo.contains("La hora de fin debe ser posterior"));
    assert!(r.cuerpo.contains(r#"value="&lt;b&gt;Ana""#), "escaped");
    assert_eq!(app.valor::<i64>(ACTIVAS).await, 0);
}

#[tokio::test]
async fn una_cancha_inexistente_o_inactiva_no_se_puede_separar() {
    let app = App::nueva().await;
    app.sql("UPDATE cancha SET estado = 'inactiva' WHERE id = 3")
        .await
        .unwrap();
    for cancha in [3, 9] {
        let r = app.reservar(cancha, "2026-12-28", "09:00", "10:00").await;
        assert_eq!(r.estado, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(r.cuerpo.contains("Esa cancha no está disponible"));
    }
}

#[tokio::test]
async fn modificar_cambia_los_datos_y_libera_el_horario_anterior() {
    let app = App::nueva().await;
    app.reservar(1, "2026-12-28", "09:00", "10:00").await;
    // Overlaps its own previous time: allowed.
    let cambio = formulario(1, "2026-12-28", "09:30", "11:00").replace("CHUNGA", "NINI");
    let r = app
        .post(
            "/reservas/1",
            &format!("{cambio}&version=1&precio_visto=6000"),
        )
        .await;
    assert_eq!(r.estado, StatusCode::OK);
    let fila: String = app
        .valor("SELECT concat_ws('|', responsable, hora_inicio, hora_fin, version) FROM reserva")
        .await;
    assert_eq!(fila, "NINI|570|660|2");
    let libre = app.reservar(1, "2026-12-28", "09:00", "09:30").await;
    assert_eq!(libre.estado, StatusCode::OK);
}

#[tokio::test]
async fn modificar_no_puede_cruzarse_con_otra() {
    let app = App::nueva().await;
    app.reservar(1, "2026-12-28", "09:00", "10:00").await;
    app.reservar(2, "2026-12-28", "09:00", "10:00").await;
    let cambio = formulario(1, "2026-12-28", "09:30", "10:30") + "&version=1";
    let r = app.post("/reservas/2", &cambio).await;
    assert_eq!(r.estado, StatusCode::CONFLICT);
    let cancha: i64 = app
        .valor("SELECT cancha_id FROM reserva WHERE id = 2")
        .await;
    assert_eq!(cancha, 2);
}

#[tokio::test]
async fn modificar_sobre_datos_viejos_no_pisa_el_cambio_de_otra_persona() {
    let app = App::nueva().await;
    app.reservar(1, "2026-12-28", "09:00", "10:00").await;
    let a = formulario(1, "2026-12-28", "11:00", "12:00") + "&version=1";
    let b = formulario(1, "2026-12-28", "15:00", "16:00") + "&version=1";
    assert_eq!(app.post("/reservas/1", &a).await.estado, StatusCode::OK);
    let r = app.post("/reservas/1", &b).await;
    assert_eq!(r.estado, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(r.cuerpo.contains("Alguien cambió esta separación"));
    let inicio: i64 = app.valor("SELECT hora_inicio FROM reserva").await;
    assert_eq!(inicio, 660);
}

#[tokio::test]
async fn cancelar_conserva_el_registro_y_libera_el_horario() {
    let app = App::nueva().await;
    app.reservar(1, "2026-12-28", "09:00", "10:00").await;
    let r = app.post("/reservas/1/cancelar", "").await;
    assert_eq!(r.estado, StatusCode::OK);
    assert!(!r.cuerpo.contains("/reservas/1\""));
    let estado: String = app.valor("SELECT estado FROM reserva WHERE id = 1").await;
    assert_eq!(estado, "cancelada");

    let otra = app.reservar(1, "2026-12-28", "09:00", "10:00").await;
    assert_eq!(otra.estado, StatusCode::OK);

    // Nothing else can be done with a cancelled booking.
    let cambio = formulario(1, "2026-12-29", "09:00", "10:00") + "&version=2";
    assert_eq!(
        app.post("/reservas/1", &cambio).await.estado,
        StatusCode::CONFLICT
    );
    assert_eq!(
        app.post("/reservas/1/cancelar", "").await.estado,
        StatusCode::CONFLICT
    );
}

#[tokio::test]
async fn repetir_crea_una_por_semana_o_ninguna() {
    let app = App::nueva().await;
    let semanal =
        formulario(1, "2026-12-28", "09:00", "10:00") + "&repetir=on&repetir_hasta=2027-01-18";
    app.reservar(1, "2027-01-11", "09:30", "10:30").await;
    let r = app.post("/reservas", &semanal).await;
    assert_eq!(r.estado, StatusCode::CONFLICT);
    assert!(r.cuerpo.contains("lun 11 ene"));
    assert_eq!(app.valor::<i64>(ACTIVAS).await, 1, "all or nothing");

    app.post("/reservas/1/cancelar", "").await;
    assert_eq!(app.post("/reservas", &semanal).await.estado, StatusCode::OK);
    let fechas: String = app
        .valor("SELECT group_concat(fecha, ' ') FROM reserva WHERE serie_id = 2")
        .await;
    assert_eq!(fechas, "2026-12-28 2027-01-04 2027-01-11 2027-01-18");
}

#[tokio::test]
async fn una_serie_se_cancela_por_fecha_o_desde_una_fecha() {
    let app = App::nueva().await;
    let semanal =
        formulario(1, "2026-12-28", "09:00", "10:00") + "&repetir=on&repetir_hasta=2027-01-25";
    app.post("/reservas", &semanal).await;
    app.reservar(1, "2027-01-12", "09:00", "10:00").await;

    app.post("/reservas/2/cancelar", "alcance=esta").await;
    assert_eq!(app.valor::<i64>(ACTIVAS).await, 5);
    let r = app.post("/reservas/3/cancelar", "alcance=siguientes").await;
    assert!(r.cuerpo.contains("3 separaciones canceladas"));
    let quedan: String = app
        .valor("SELECT group_concat(id, ' ') FROM reserva WHERE estado = 'activa'")
        .await;
    assert_eq!(quedan, "1 6", "earlier dates and other bookings stay");
}

#[tokio::test]
async fn la_base_de_datos_rechaza_por_si_sola_los_datos_invalidos() {
    let app = App::nueva().await;
    let base = "INSERT INTO reserva (cancha_id, responsable, fecha, hora_inicio, hora_fin, created_at, updated_at, precio_total) VALUES";
    app.reservar(1, "2026-12-28", "09:00", "10:00").await;
    app.reservar(1, "2026-12-28", "10:00", "11:00").await;
    for (valores, motivo) in [
        (
            "(1, 'X', '2026-12-28', 570, 600, '', '', 2000)",
            "superpuesta",
        ),
        (
            "(9, 'X', '2026-12-28', 720, 750, '', '', 2000)",
            "FOREIGN KEY",
        ),
        ("(1, 'X', '2026-02-30', 720, 750, '', '', 2000)", "CHECK"),
        ("(1, 'X', '2026-12-28', 750, 720, '', '', 2000)", "CHECK"),
        ("(1, 'X', '2026-12-28', 735, 780, '', '', 2000)", "CHECK"),
        ("(1, 'X', '2026-12-28', 330, 390, '', '', 2000)", "CHECK"),
        ("(1, 'X', '2026-12-28', 1410, 1470, '', '', 2000)", "CHECK"),
        ("(1, '  ', '2026-12-28', 720, 750, '', '', 2000)", "CHECK"),
    ] {
        let sql: &'static str = format!("{base} {valores}").leak();
        let error = app.sql(sql).await.unwrap_err();
        assert!(error.contains(motivo), "{valores}: {error}");
    }
    let mover = app
        .sql("UPDATE reserva SET hora_inicio = 570 WHERE id = 2")
        .await;
    assert!(mover.unwrap_err().contains("superpuesta"));

    app.sql("UPDATE reserva SET estado = 'cancelada' WHERE id = 1; UPDATE reserva SET hora_inicio = 570 WHERE id = 2;")
        .await
        .unwrap();
    let reactivar = app
        .sql("UPDATE reserva SET estado = 'activa' WHERE id = 1")
        .await;
    assert!(reactivar.unwrap_err().contains("superpuesta"));
}

#[tokio::test]
async fn las_reservas_siguen_despues_de_reiniciar() {
    let carpeta = std::env::temp_dir().join(format!("canchas-reinicio-{}", std::process::id()));
    let ruta = carpeta.join("canchas.db");
    let abrir = || cancha_fieles::db::abrir(&ruta, &carpeta);

    let app = App::con(abrir().await.unwrap()).await;
    app.reservar(1, "2026-12-28", "09:00", "10:00").await;
    app.db.close().await.unwrap();

    let app = App::con(abrir().await.unwrap()).await;
    let r = app.get("/?vista=dia&fecha=2026-12-28").await;
    assert!(r.cuerpo.contains("CHUNGA"));
    let cruce = app.reservar(1, "2026-12-28", "09:00", "10:00").await;
    assert_eq!(cruce.estado, StatusCode::CONFLICT);
    app.db.close().await.unwrap();
    std::fs::remove_dir_all(&carpeta).unwrap();
}
