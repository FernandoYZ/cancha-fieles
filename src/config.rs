use std::{
    env,
    net::{Ipv4Addr, SocketAddr},
    path::PathBuf,
};

/// Settings, all with a default so the program runs with no setup.
#[derive(Debug, Clone)]
pub struct Config {
    /// `CANCHA_DIRECCION`. By default every network interface, because the
    /// system is used mostly from phones on the same Wi-Fi.
    pub direccion: SocketAddr,
    /// `CANCHA_BASE`: SQLite file, created on the first start.
    pub base: PathBuf,
    /// `CANCHA_RESPALDOS`: folder for the daily copies.
    pub respaldos: PathBuf,
}

impl Config {
    /// # Errors
    ///
    /// Fails when `CANCHA_DIRECCION` is not an `ip:port` pair.
    pub fn desde_entorno() -> Result<Self, StartupError> {
        let direccion = match env::var("CANCHA_DIRECCION") {
            Ok(valor) => valor
                .parse()
                .map_err(|_| StartupError::DireccionInvalida(valor))?,
            Err(_) => SocketAddr::from((Ipv4Addr::UNSPECIFIED, 3300)),
        };
        let ruta = |nombre: &str, por_defecto: &str| {
            env::var_os(nombre).map_or_else(|| PathBuf::from(por_defecto), PathBuf::from)
        };
        Ok(Self {
            direccion,
            base: ruta("CANCHA_BASE", "datos/canchas.db"),
            respaldos: ruta("CANCHA_RESPALDOS", "datos/respaldos"),
        })
    }
}

/// Errors that prevent the server from starting or stopping cleanly.
#[derive(Debug, thiserror::Error)]
pub enum StartupError {
    #[error("invalid CANCHA_DIRECCION {0:?}: expected ip:port, for example 0.0.0.0:3300")]
    DireccionInvalida(String),
    #[error("database: {0}")]
    Base(#[from] tokio_rusqlite::Error),
    #[error("database setup: {0}")]
    Migracion(#[from] crate::db::MigracionError),
    #[error("i/o: {0}")]
    Io(#[from] std::io::Error),
}
