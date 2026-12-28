//! Attendance: marked by hand, apart from payments and time.

use crate::comun::{App, Respuesta, contiene, formulario, texto};
use axum::http::StatusCode;

const LUNES: &str = "2026-12-28T09:00:00-05:00";

impl App {
    async fn atender(&self, id: i64, valor: &str) -> Respuesta {
        self.post(
            &format!("/reservas/{id}/atender"),
            &format!("atendida={valor}"),
        )
        .await
    }
}

#[tokio::test]
async fn atendida_se_marca_a_mano_y_no_depende_del_pago_ni_de_la_hora() {
    let mut app = App::nueva().await;
    app.separar(1, "2026-12-27").await;
    app.adelantar(LUNES).await;
    contiene(&app.get("/reservas/1").await, &["Marcar como atendida"]);

    let r = app.atender(1, "si").await;
    assert_eq!(r.estado, StatusCode::OK);
    assert!(r.cabecera("HX-Trigger").contains("programa-cambio"));
    contiene(&r, &["Atendida", "Saldo pendiente S/90"]);
    // Twice is the same as once, and it still accepts payments.
    assert_eq!(app.atender(1, "si").await.estado, StatusCode::OK);
    assert_eq!(app.pagar(1, "90", "yape", 0).await.estado, StatusCode::OK);
    assert_eq!(app.atender(1, "no").await.estado, StatusCode::OK);
    contiene(&app.get("/reservas/1").await, &["Marcar como atendida"]);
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

#[tokio::test]
async fn la_base_no_deja_cancelar_una_atendida() {
    let app = App::nueva().await;
    app.separar(1, "2026-12-27").await;
    app.atender(1, "si").await;
    let error = app
        .sql("UPDATE reserva SET estado = 'cancelada' WHERE id = 1")
        .await
        .unwrap_err();
    assert!(error.contains("CHECK"), "{error}");
}
