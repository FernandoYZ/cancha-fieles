//! SQLite connection and schema migrations.
//!
//! One connection is shared by the whole server (`tokio-rusqlite` runs it on
//! its own thread), so writes never compete inside the process. Transactions
//! are still `IMMEDIATE`: another program may have the file open.

use std::{path::Path, time::Duration};

use tokio_rusqlite::{
    Connection,
    rusqlite::{self, TransactionBehavior},
};

use crate::{config::StartupError, respaldo};

/// Migration files, in order. The position (from 1) is the schema version,
/// kept in `PRAGMA user_version`.
const MIGRACIONES: &[&str] = &[
    include_str!("../migrations/001_inicial.sql"),
    include_str!("../migrations/002_usuarios.sql"),
];

#[derive(Debug, thiserror::Error)]
pub enum MigracionError {
    #[error("migration {version:03} failed: {source}")]
    Fallo {
        version: u32,
        source: rusqlite::Error,
    },
    #[error("the database has schema version {0}, newer than this program supports")]
    BaseMasNueva(u32),
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error("copy before migrating failed: {0}")]
    Respaldo(#[from] std::io::Error),
}

/// Opens (or creates) the database and applies pending migrations, copying an
/// existing database to `respaldos` first.
///
/// # Errors
///
/// Fails when the file cannot be opened or a migration does not apply.
pub async fn abrir(ruta: &Path, respaldos: &Path) -> Result<Connection, StartupError> {
    if let Some(carpeta) = ruta.parent() {
        std::fs::create_dir_all(carpeta)?;
    }
    let conn = Connection::open(ruta)
        .await
        .map_err(MigracionError::Sqlite)?;
    let respaldos = respaldos.to_path_buf();
    conn.call(move |c| preparar(c, Some(&respaldos)))
        .await
        .map_err(desenvolver)?;
    tracing::info!(path = %ruta.display(), "database ready");
    Ok(conn)
}

/// In-memory database with the full schema, for tests.
///
/// # Errors
///
/// Fails when a migration does not apply.
pub async fn en_memoria() -> Result<Connection, StartupError> {
    let conn = Connection::open_in_memory()
        .await
        .map_err(MigracionError::Sqlite)?;
    conn.call(|c| preparar(c, None))
        .await
        .map_err(desenvolver)?;
    Ok(conn)
}

fn desenvolver(error: tokio_rusqlite::Error<MigracionError>) -> StartupError {
    match error {
        tokio_rusqlite::Error::Error(e) => e.into(),
        _ => tokio_rusqlite::Error::ConnectionClosed.into(),
    }
}

fn preparar(c: &mut rusqlite::Connection, respaldos: Option<&Path>) -> Result<(), MigracionError> {
    c.busy_timeout(Duration::from_secs(5))?;
    c.pragma_update_and_check(None, "journal_mode", "WAL", |_| Ok(()))?;
    // FULL: a confirmed booking survives a power cut, for a few ms per write.
    c.pragma_update(None, "synchronous", "FULL")?;
    c.pragma_update(None, "foreign_keys", "ON")?;
    migrar(c, respaldos)
}

fn migrar(c: &mut rusqlite::Connection, respaldos: Option<&Path>) -> Result<(), MigracionError> {
    let actual: u32 = c.pragma_query_value(None, "user_version", |r| r.get(0))?;
    let ultima = (1..)
        .zip(MIGRACIONES)
        .last()
        .map_or(0, |(version, _)| version);
    if actual > ultima {
        return Err(MigracionError::BaseMasNueva(actual));
    }
    if actual == ultima {
        return Ok(());
    }
    if let (Some(carpeta), true) = (respaldos, actual > 0) {
        respaldo::copiar(c, carpeta, &format!("antes-de-migrar-{actual:03}.db"))?;
    }
    for (version, sql) in (1u32..).zip(MIGRACIONES).filter(|(v, _)| *v > actual) {
        // Dropping the transaction on error rolls it back.
        c.transaction_with_behavior(TransactionBehavior::Immediate)
            .and_then(|tx| {
                tx.execute_batch(sql)?;
                tx.pragma_update(None, "user_version", version)?;
                tx.commit()
            })
            .map_err(|source| MigracionError::Fallo { version, source })?;
        tracing::info!(version, "migration applied");
    }
    Ok(())
}
