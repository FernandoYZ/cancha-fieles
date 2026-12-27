use std::{
    net::{IpAddr, SocketAddr, UdpSocket},
    process::ExitCode,
};

use cancha_fieles::{
    acceso::consola::{self, Orden},
    app::{self, AppState},
    config::{Config, StartupError},
    db, respaldo, tiempo,
};
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> ExitCode {
    let argumentos: Vec<String> = std::env::args().skip(1).collect();
    // A console order shows its own result, without the server's messages.
    let nivel = if argumentos.is_empty() {
        "info"
    } else {
        "warn"
    };
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(nivel)),
        )
        .init();
    if !argumentos.is_empty() {
        return match ejecutar(&argumentos).await {
            Ok(mensaje) => {
                println!("{mensaje}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        };
    }
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            tracing::error!(error = %err, "server stopped with an error");
            ExitCode::FAILURE
        }
    }
}

async fn ejecutar(argumentos: &[String]) -> Result<String, Box<dyn std::error::Error>> {
    // Before opening the database: a typing mistake must not create one.
    let orden = Orden::leer(argumentos)?;
    let config = Config::desde_entorno()?;
    let db = db::abrir(&config.base, &config.respaldos).await?;
    let mensaje = orden.ejecutar(&db).await?;
    db.close().await?;
    Ok(mensaje)
}

async fn run() -> Result<(), StartupError> {
    let config = Config::desde_entorno()?;
    let db = db::abrir(&config.base, &config.respaldos).await?;
    let listener = TcpListener::bind(config.direccion).await?;
    respaldo::programar(db.clone(), config.respaldos.clone());

    tracing::info!("listening on http://localhost:{}", config.direccion.port());
    if let Some(ip) = ip_en_la_red(config.direccion) {
        tracing::info!(
            "from a phone on the same Wi-Fi: http://{}",
            SocketAddr::new(ip, config.direccion.port())
        );
    }

    if !consola::hay_usuarios(&db).await? {
        tracing::warn!(
            "no users yet, nobody can log in: run `cancha-fieles usuario guardar NOMBRE`"
        );
    }

    axum::serve(
        listener,
        // Address of each device, for the limit of failed logins.
        app::router(AppState::new(db.clone(), tiempo::ahora, config.conexion))
            .into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(senal_de_apagado())
    .await?;

    db.close().await?;
    tracing::info!("server stopped");
    Ok(())
}

/// Address of this computer on the local network, when the server accepts
/// connections from it. "Connecting" a UDP socket sends nothing: it only asks
/// the system which interface it would use (192.0.2.1 is a documentation address).
fn ip_en_la_red(direccion: SocketAddr) -> Option<IpAddr> {
    if !direccion.ip().is_unspecified() {
        return None;
    }
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    Some(socket.local_addr().ok()?.ip())
}

/// Resolves on Ctrl+C or, on Unix, on SIGTERM (what systemd sends on stop).
async fn senal_de_apagado() {
    let ctrl_c = async {
        if let Err(err) = tokio::signal::ctrl_c().await {
            tracing::error!(error = %err, "cannot listen for Ctrl+C");
            std::future::pending::<()>().await;
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(err) => {
                tracing::error!(error = %err, "cannot listen for SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    tracing::info!("shutdown signal received");
}
