//! What each screen answers to a direct visit and to HTMX.

use crate::comun::{App, formulario};
use axum::{
    body::Body,
    http::{Request, StatusCode},
};

#[tokio::test]
async fn la_semana_muestra_tres_canchas_siete_dias_y_sus_horas_libres() {
    let app = App::nueva().await;
    let r = app.get("/?vista=semana&fecha=2026-12-30").await;
    for cancha in ["Cancha 1", "Cancha 2", "Cancha 3"] {
        assert!(r.cuerpo.contains(&format!("<h2>{cancha}</h2>")));
    }
    // 3 courts x 7 days, each one free from opening to closing.
    assert_eq!(r.cuerpo.matches("aria-label=\"Libre: ").count(), 21);
    assert!(r.cuerpo.contains("28 dic 2026 al 3 ene 2027"));

    app.reservar(1, "2026-12-30", "09:00", "10:30").await;
    let r = app.get("/?vista=semana&fecha=2026-12-30").await;
    assert_eq!(r.cuerpo.matches("aria-label=\"Libre: ").count(), 22);
    for libre in ["6:00 a 9:00 am", "10:30 am a 12:00 am"] {
        let hueco = format!("Libre: Cancha 1, mié 30 dic, {libre}");
        assert!(r.cuerpo.contains(&hueco), "{hueco}");
    }
    assert!(
        r.cuerpo
            .contains("CHUNGA: Cancha 1, mié 30 dic, 9:00 a 10:30 am")
    );
}

#[tokio::test]
async fn los_dias_pasados_no_ofrecen_separar() {
    let app = App::nueva().await;
    let r = app.get("/?vista=dia&fecha=2026-12-26").await;
    assert!(!r.cuerpo.contains("aria-label=\"Libre: "));
    assert!(r.cuerpo.contains("/reservas/nueva?fecha=2026-12-27"));
}

#[tokio::test]
async fn una_visita_recibe_la_pagina_y_htmx_solo_el_fragmento() {
    let app = App::nueva().await;
    for uri in ["/", "/reservas/nueva"] {
        let pagina = app.visitar(uri).await;
        assert!(pagina.cuerpo.starts_with("<!DOCTYPE html>"), "{uri}");
        assert_eq!(pagina.cabecera("cache-control"), "no-store");
        let fragmento = app.get(uri).await;
        assert!(!fragmento.cuerpo.contains("<html"), "{uri}");
    }
}

#[tokio::test]
async fn el_celular_empieza_en_el_dia_y_la_laptop_en_la_semana() {
    let app = App::nueva().await;
    for (agente, clase) in [
        (
            "Mozilla/5.0 (Linux; Android 16) Chrome/143 Mobile Safari/537.36",
            "dia",
        ),
        (
            "Mozilla/5.0 (X11; Linux x86_64) Chrome/143 Safari/537.36",
            "semana",
        ),
    ] {
        let r = app
            .enviar(
                Request::get("/")
                    .header("User-Agent", agente)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await;
        let main = format!("<main id=\"programa\" class=\"{clase}\"");
        assert!(r.cuerpo.contains(&main), "{agente}");
    }
}

#[tokio::test]
async fn el_refresco_solo_responde_contenido_si_hubo_cambios() {
    let app = App::nueva().await;
    let r = app.get("/?vista=dia&fecha=2026-12-28").await;
    let refresco = |cuerpo: &str| {
        let inicio = cuerpo.find("hx-get=\"").unwrap() + 8;
        let fin = inicio + cuerpo[inicio..].find('"').unwrap();
        cuerpo[inicio..fin].replace("&amp;", "&")
    };
    let uri = refresco(&r.cuerpo);
    assert_eq!(app.get(&uri).await.estado, StatusCode::NO_CONTENT);
    app.reservar(1, "2026-12-28", "09:00", "10:00").await;
    let r = app.get(&uri).await;
    assert_eq!(r.estado, StatusCode::OK);
    assert!(r.cuerpo.contains("CHUNGA"));
}

#[tokio::test]
async fn guardar_actualiza_la_programacion_en_la_vista_actual_y_cierra_el_panel() {
    let app = App::nueva().await;
    let r = app.reservar(1, "2027-01-05", "09:00", "10:00").await;
    assert_eq!(r.cabecera("HX-Trigger"), "panel-cerrar");
    assert_eq!(
        r.cabecera("HX-Replace-Url"),
        "/?vista=semana&fecha=2027-01-05"
    );
    assert!(r.cuerpo.contains("id=\"programa\"") && r.cuerpo.contains("CHUNGA"));
    assert!(r.cuerpo.contains("hx-swap-oob") && r.cuerpo.contains("Separación registrada"));
}

#[tokio::test]
async fn sin_htmx_el_formulario_redirige_a_la_programacion() {
    let app = App::nueva().await;
    let r = app
        .enviar(
            Request::post("/reservas")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(formulario(1, "2026-12-28", "09:00", "10:00")))
                .unwrap(),
        )
        .await;
    assert_eq!(r.estado, StatusCode::SEE_OTHER);
    assert_eq!(r.cabecera("location"), "/?vista=dia&fecha=2026-12-28");
}

#[tokio::test]
async fn el_hueco_tocado_llega_al_formulario_sin_invadir_la_siguiente_reserva() {
    let app = App::nueva().await;
    app.reservar(2, "2026-12-28", "10:00", "11:00").await;
    let abrir = async |hora: &str| {
        app.get(&format!(
            "/reservas/nueva?cancha=2&fecha=2026-12-28&hora={hora}"
        ))
        .await
        .cuerpo
    };
    let cuerpo = abrir("08:00").await;
    assert!(cuerpo.contains("value=\"2\" checked"));
    assert!(cuerpo.contains("value=\"2026-12-28\""));
    assert!(cuerpo.contains("<option value=\"08:00\" selected>"));
    assert!(
        cuerpo.contains("<option value=\"09:00\" selected>"),
        "one hour"
    );
    assert!(
        abrir("09:30")
            .await
            .contains("<option value=\"10:00\" selected>"),
        "only 30 minutes are free"
    );
}

#[tokio::test]
async fn el_detalle_muestra_la_reserva_y_su_repeticion() {
    let app = App::nueva().await;
    let semanal =
        formulario(1, "2026-12-28", "09:00", "10:00") + "&repetir=on&repetir_hasta=2027-01-18";
    app.post(
        "/reservas",
        &semanal.replace("observaciones=", "observaciones=Trae+petos"),
    )
    .await;
    let r = app.get("/reservas/2").await;
    for texto in [
        "CHUNGA",
        "Cancha 1",
        "lunes 4 de enero de 2027",
        "9:00 a 10:00 am",
        "Cancha 1, 1 h",
        "hasta el lunes 18 de enero de 2027",
        "Trae petos",
    ] {
        assert!(r.cuerpo.contains(texto), "{texto}");
    }
    let r = app.get("/reservas/2/cancelar").await;
    assert!(r.cuerpo.contains("Esta y las siguientes (3 fechas)"));
}

#[tokio::test]
async fn los_errores_llegan_como_aviso_o_como_pagina() {
    let app = App::nueva().await;
    let aviso = app.get("/reservas/99").await;
    assert_eq!(aviso.estado, StatusCode::NOT_FOUND);
    assert_eq!(aviso.cabecera("HX-Retarget"), "#aviso");
    assert!(aviso.cuerpo.contains("Esa separación no existe."));
    let pagina = app.visitar("/no-existe").await;
    assert_eq!(pagina.estado, StatusCode::NOT_FOUND);
    assert!(pagina.cuerpo.contains("Ver la programación"));
}

#[tokio::test]
async fn rechaza_formularios_enviados_desde_otro_sitio() {
    let app = App::nueva().await;
    for (origen, estado) in [
        ("http://otro.example", StatusCode::FORBIDDEN),
        ("null", StatusCode::FORBIDDEN),
        ("http://192.168.1.5:3300", StatusCode::SEE_OTHER),
    ] {
        let r = app
            .enviar(
                Request::post("/reservas")
                    .header("host", "192.168.1.5:3300")
                    .header("origin", origen)
                    .header("content-type", "application/x-www-form-urlencoded")
                    .body(Body::from(formulario(1, "2026-12-28", "09:00", "10:00")))
                    .unwrap(),
            )
            .await;
        assert_eq!(r.estado, estado, "{origen}");
    }
}

#[tokio::test]
async fn una_pagina_directa_no_depende_de_la_programacion_para_guardar() {
    let app = App::nueva().await;
    app.reservar(1, "2026-12-28", "09:00", "10:00").await;
    for uri in [
        "/reservas/nueva",
        "/reservas/1/editar",
        "/reservas/1/pagos/nuevo",
    ] {
        let pagina = app.visitar(uri).await.cuerpo;
        assert!(!pagina.contains("id=\"programa\""), "{uri}");
        assert!(pagina.contains("<main class=\"hoja\" hx-disable>"), "{uri}");
    }
}
