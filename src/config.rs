use std::{
    env,
    net::{Ipv4Addr, SocketAddr},
    path::PathBuf,
};

/// How the browsers reach this server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conexion {
    /// Plain HTTP on the local network.
    Directa,
    /// Through an HTTPS proxy on this same computer. The session cookie only
    /// travels encrypted, and the address of the device is the last one in
    /// `X-Forwarded-For`, the one the proxy adds.
    Proxy,
}

/// Settings, all with a default so the program runs with no setup.
#[derive(Debug, Clone)]
pub struct Config {
    /// `CANCHA_DIRECCION`. By default every network interface, because the
    /// system is used mostly from phones on the same Wi-Fi.
    pub direccion: SocketAddr,
    /// `CANCHA_PROXY`: `true` when published behind an HTTPS proxy.
    pub conexion: Conexion,
    /// `CANCHA_BASE`: SQLite file, created on the first start.
    pub base: PathBuf,
    /// `CANCHA_RESPALDOS`: folder for the daily copies.
    pub respaldos: PathBuf,
}

impl Config {
    /// # Errors
    ///
    /// Fails when `CANCHA_DIRECCION` is not an `ip:port` pair or
    /// `CANCHA_PROXY` is neither `true` nor `false`.
    pub fn desde_entorno() -> Result<Self, StartupError> {
        let direccion = match env::var("CANCHA_DIRECCION") {
            Ok(valor) => valor
                .parse()
                .map_err(|_| StartupError::DireccionInvalida(valor))?,
            Err(_) => SocketAddr::from((Ipv4Addr::UNSPECIFIED, 3300)),
        };
        let conexion = match env::var("CANCHA_PROXY").as_deref() {
            Ok("true") => Conexion::Proxy,
            Ok("false") | Err(_) => Conexion::Directa,
            Ok(otro) => return Err(StartupError::ProxyInvalido(otro.to_owned())),
        };
        let ruta = |nombre: &str, por_defecto: &str| {
            env::var_os(nombre).map_or_else(|| PathBuf::from(por_defecto), PathBuf::from)
        };
        Ok(Self {
            direccion,
            conexion,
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
    #[error("invalid CANCHA_PROXY {0:?}: expected true or false")]
    ProxyInvalido(String),
    #[error("database: {0}")]
    Base(#[from] tokio_rusqlite::Error),
    #[error("database setup: {0}")]
    Migracion(#[from] crate::db::MigracionError),
    #[error("i/o: {0}")]
    Io(#[from] std::io::Error),
}
