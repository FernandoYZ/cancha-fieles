use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use cancha_fieles::{acceso::consola, config::Conexion, db};

use crate::comun::{App, CLAVE, USUARIO, formulario};

async fn sin_sesion() -> App {
    App::sin_sesion(db::en_memoria().await.unwrap()).await
}

#[tokio::test]
async fn sin_sesion_ninguna_pantalla_se_ve_ni_se_guarda_nada() {
    let mut app = App::nueva().await;
    app.reservar(1, "2026-12-28", "09:00", "10:00").await;
    app.cookie.clear();

    let lecturas = [
        "/",
        "/?vista=semana",
        "/cuenta",
        "/reservas/nueva",
        "/reservas/1",
        "/reservas/1/editar",
        "/reservas/1/cancelar",
    ];
    for ruta in lecturas {
        let r = app.visitar(ruta).await;
        assert_eq!(r.estado, StatusCode::SEE_OTHER, "{ruta}");
        assert_eq!(r.cabecera("location"), "/login", "{ruta}");
        // HTMX leaves the page instead of painting the login inside it.
        let r = app.get(ruta).await;
        assert_eq!(r.estado, StatusCode::UNAUTHORIZED, "{ruta}");
        assert_eq!(r.cabecera("hx-redirect"), "/login", "{ruta}");
        assert!(r.cuerpo.is_empty(), "{ruta}");
    }
    let datos = formulario(2, "2026-12-28", "09:00", "10:00") + "&version=1";
    for ruta in ["/reservas", "/reservas/1", "/reservas/1/cancelar"] {
        let r = app.post(ruta, &datos).await;
        assert_eq!(r.estado, StatusCode::UNAUTHORIZED, "{ruta}");
    }
    let sin_cambios: i64 = app
        .valor("SELECT COUNT(*) FROM reserva WHERE id = 1 AND cancha_id = 1 AND estado = 'activa' AND version = 1")
        .await;
    assert_eq!(sin_cambios, 1);
    assert_eq!(app.valor::<i64>("SELECT COUNT(*) FROM reserva").await, 1);
}

#[tokio::test]
async fn lo_necesario_para_la_pantalla_de_ingreso_es_publico() {
    let app = sin_sesion().await;
    let r = app.visitar("/login").await;
    assert_eq!(r.estado, StatusCode::OK);
    for texto in [
        "Cancha de los Fieles",
        "Identifícate para continuar",
        r#"name="usuario""#,
        r#"type="password""#,
        "Iniciar sesión",
    ] {
        assert!(r.cuerpo.contains(texto), "{texto}");
    }
    assert_eq!(
        app.visitar("/public/css/app.css").await.estado,
        StatusCode::OK
    );
    assert_eq!(app.visitar("/salud").await.estado, StatusCode::OK);
}

#[tokio::test]
async fn entrar_abre_una_sesion_de_24_horas_y_salir_la_cierra() {
    let mut app = sin_sesion().await;
    // Spaces around the name and its case do not matter.
    let r = app.ingresar("+ANA+", CLAVE).await;
    assert_eq!(r.estado, StatusCode::SEE_OTHER);
    assert_eq!(r.cabecera("location"), "/");
    let cookie = r.cabecera("set-cookie");
    for parte in [
        "cancha_sesion=",
        "Path=/",
        "Max-Age=86400",
        "HttpOnly",
        "SameSite=Lax",
    ] {
        assert!(cookie.contains(parte), "{parte} in {cookie}");
    }

    app.cookie = r.sesion();
    assert_eq!(app.visitar("/").await.estado, StatusCode::OK);
    assert_eq!(app.visitar("/login").await.cabecera("location"), "/");
    let cuenta = app.get("/cuenta").await.cuerpo;
    assert!(
        cuenta.contains(USUARIO) && cuenta.contains("Cerrar sesión"),
        "{cuenta}"
    );

    let r = app.post("/logout", "").await;
    assert_eq!(r.cabecera("location"), "/login");
    let cookie = r.cabecera("set-cookie");
    assert!(
        cookie.starts_with("cancha_sesion=;") && cookie.contains("Max-Age=0"),
        "{cookie}"
    );
    let por_enlace = app.visitar("/logout").await;
    assert_eq!(por_enlace.estado, StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn usuario_inexistente_y_clave_errada_reciben_la_misma_respuesta() {
    let app = sin_sesion().await;
    for (usuario, clave) in [
        (USUARIO, "equivocada"),
        ("nadie", CLAVE),
        (USUARIO, ""),
        ("", ""),
    ] {
        let r = app.ingresar(usuario, clave).await;
        assert_eq!(r.estado, StatusCode::UNAUTHORIZED, "{usuario}");
        assert!(
            r.cuerpo.contains("Usuario o contraseña incorrectos"),
            "{usuario}"
        );
        assert_eq!(r.cabecera("set-cookie"), "", "{usuario}");
    }
}

#[tokio::test]
async fn cinco_fallos_bloquean_incluso_con_la_clave_correcta() {
    let app = sin_sesion().await;
    // At the same time, so none can slip past the count of the others.
    let mut fallos = tokio::task::JoinSet::new();
    let app = std::sync::Arc::new(app);
    for _ in 0..8 {
        let app = app.clone();
        fallos.spawn(async move { app.ingresar(USUARIO, "equivocada").await.estado });
    }
    let estados = fallos.join_all().await;
    let rechazados = |e: StatusCode| estados.iter().filter(|x| **x == e).count();
    assert_eq!(rechazados(StatusCode::UNAUTHORIZED), 5);
    assert_eq!(rechazados(StatusCode::TOO_MANY_REQUESTS), 3);

    let r = app.ingresar(USUARIO, CLAVE).await;
    assert_eq!(r.estado, StatusCode::TOO_MANY_REQUESTS);
    assert!(r.cuerpo.contains("Demasiados intentos"));
    assert_eq!(r.cabecera("set-cookie"), "");
}

#[tokio::test]
async fn cambiar_la_clave_o_quitar_al_usuario_cierra_sus_sesiones() {
    let mut app = App::nueva().await;
    consola::guardar(&app.db, USUARIO, "otra-clave-9")
        .await
        .unwrap();
    assert_eq!(app.visitar("/").await.cabecera("location"), "/login");
    assert_eq!(
        app.ingresar(USUARIO, CLAVE).await.estado,
        StatusCode::UNAUTHORIZED
    );

    app.cookie = app.ingresar(USUARIO, "otra-clave-9").await.sesion();
    assert_eq!(app.visitar("/").await.estado, StatusCode::OK);
    consola::Orden::Quitar(USUARIO.to_owned())
        .ejecutar(&app.db)
        .await
        .unwrap();
    assert_eq!(app.visitar("/").await.cabecera("location"), "/login");
}

#[tokio::test]
async fn una_cookie_inventada_no_abre_nada() {
    let mut app = App::nueva().await;
    let (_, firma) = app.cookie.rsplit_once('.').unwrap();
    let inventadas = [
        "cancha_sesion=".to_owned(),
        "cancha_sesion=1".to_owned(),
        "cancha_sesion=1.9999999999.".to_owned(),
        format!("cancha_sesion=1.9999999999.{firma}"),
    ];
    for cookie in inventadas {
        app.cookie = cookie;
        assert_eq!(
            app.visitar("/").await.estado,
            StatusCode::SEE_OTHER,
            "{}",
            app.cookie
        );
    }
}

#[tokio::test]
async fn otro_sitio_no_puede_enviar_el_formulario_de_ingreso() {
    let app = sin_sesion().await;
    let r = app
        .enviar(
            Request::post("/login")
                .header("Host", "192.168.1.20:3300")
                .header("Origin", "http://otro.example")
                .header("Content-Type", "application/x-www-form-urlencoded")
                .body(Body::from(format!("usuario={USUARIO}&clave={CLAVE}")))
                .unwrap(),
        )
        .await;
    assert_eq!(r.estado, StatusCode::FORBIDDEN);
    assert_eq!(r.cabecera("set-cookie"), "");
}

#[tokio::test]
async fn la_clave_se_guarda_cifrada_y_debe_tener_ocho_caracteres() {
    let app = sin_sesion().await;
    let hash: String = app.valor("SELECT clave FROM usuario").await;
    assert!(
        hash.starts_with("$argon2id$") && !hash.contains(CLAVE),
        "{hash}"
    );

    assert!(consola::guardar(&app.db, "luis", "1234567").await.is_err());
    assert!(consola::guardar(&app.db, " ", CLAVE).await.is_err());
    assert_eq!(app.valor::<i64>("SELECT COUNT(*) FROM usuario").await, 1);
}

#[tokio::test]
async fn cortar_la_conexion_no_evita_que_el_fallo_se_cuente() {
    let app = sin_sesion().await;
    for _ in 0..5 {
        // Dropping the request is what the server does when the client leaves.
        let intento = app.ingresar(USUARIO, "equivocada");
        let r = tokio::time::timeout(std::time::Duration::from_millis(1), intento).await;
        assert!(r.is_err(), "the attempt must be cut before it ends");
    }
    let r = app.ingresar(USUARIO, CLAVE).await;
    assert_eq!(r.estado, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn detras_del_proxy_cada_dispositivo_tiene_su_limite_y_la_cookie_exige_https() {
    let db = db::en_memoria().await.unwrap();
    let app = App::conectada(db, Conexion::Proxy).await;
    for i in 0..5 {
        // Only the last address counts: the client can invent the others.
        let reenviada = format!("9.9.9.{i}, 181.0.0.1");
        app.ingresar_desde(&reenviada, USUARIO, "equivocada").await;
    }
    let r = app.ingresar_desde("181.0.0.1", USUARIO, CLAVE).await;
    assert_eq!(r.estado, StatusCode::TOO_MANY_REQUESTS);
    let r = app.ingresar_desde("181.0.0.2", USUARIO, CLAVE).await;
    assert_eq!(r.estado, StatusCode::SEE_OTHER);
    assert!(r.cabecera("set-cookie").ends_with("; Secure"));
    let r = app.post("/logout", "").await;
    assert!(r.cabecera("set-cookie").ends_with("; Secure"));
}

#[tokio::test]
async fn sin_proxy_la_direccion_reenviada_no_sirve_para_evitar_el_limite() {
    let app = sin_sesion().await;
    for i in 0..5 {
        app.ingresar_desde(&format!("9.9.9.{i}"), USUARIO, "equivocada")
            .await;
    }
    let r = app.ingresar_desde("9.9.9.9", USUARIO, CLAVE).await;
    assert_eq!(r.estado, StatusCode::TOO_MANY_REQUESTS);
}
