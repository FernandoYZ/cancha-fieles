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
    include_str!("../migrations/003_pagos.sql"),
    include_str!("../migrations/004_cierres.sql"),
    include_str!("../migrations/005_sin_cierres.sql"),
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

/// Changes whenever something was written, by this server or by any other
/// program using the file.
pub(crate) fn cambios(c: &rusqlite::Connection) -> rusqlite::Result<String> {
    let externos: i64 = c.pragma_query_value(None, "data_version", |r| r.get(0))?;
    Ok(format!("{}-{externos}", c.total_changes()))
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reservas::{repositorio, tarifa};

    /// A database of the first delivery, with bookings and users.
    fn primera_entrega() -> rusqlite::Connection {
        let c = rusqlite::Connection::open_in_memory().unwrap();
        c.pragma_update(None, "foreign_keys", "ON").unwrap();
        for sql in &MIGRACIONES[..2] {
            c.execute_batch(sql).unwrap();
        }
        c.pragma_update(None, "user_version", 2).unwrap();
        // Every possible time, one per date; one in three is cancelled.
        c.execute_batch(
            "WITH RECURSIVE m(n) AS (SELECT 360 UNION ALL SELECT n + 30 FROM m WHERE n < 1440)
             INSERT INTO reserva (cancha_id, responsable, fecha, hora_inicio, hora_fin, estado,
                                  version, created_at, updated_at)
             SELECT 1, 'R', date('2026-01-01', '+' || (row_number() OVER () - 1) || ' days'), a.n, b.n,
                    iif(a.n % 90 = 0, 'cancelada', 'activa'), 3, 'creada', 'cambiada'
             FROM m a JOIN m b ON b.n > a.n;
             DELETE FROM reserva WHERE id = 5;",
        )
        .unwrap();
        c
    }

    fn sin_precio(c: &rusqlite::Connection) -> String {
        c.query_row(
            "SELECT group_concat(concat_ws('|', id, cancha_id, serie_id, responsable, fecha, hora_inicio,
                    hora_fin, observaciones, estado, version, created_at, updated_at), char(10)) FROM reserva",
            [],
            |r| r.get(0),
        )
        .unwrap()
    }

    #[test]
    fn migrar_pone_precio_a_lo_guardado_y_no_cambia_nada_mas() {
        let mut c = primera_entrega();
        let antes = sin_precio(&c);
        migrar(&mut c, None).unwrap();
        assert_eq!(sin_precio(&c), antes);

        let ids: Vec<i64> = c
            .prepare("SELECT id FROM reserva")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(ids.len(), 36 * 37 / 2 - 1);
        for id in ids {
            let r = repositorio::buscar(&c, id).unwrap();
            // The SQL of the migration and the program agree on every time.
            assert_eq!(r.precio, tarifa::precio(r.inicio, r.fin), "{r:?}");
        }
        let pagos: i64 = c
            .query_row("SELECT COUNT(*) FROM pagos", [], |r| r.get(0))
            .unwrap();
        assert_eq!(pagos, 0, "no payment is made up");

        // Running it again does nothing.
        c.execute_batch("UPDATE reserva SET precio_total = 100 WHERE id = 1")
            .unwrap();
        migrar(&mut c, None).unwrap();
        assert_eq!(
            repositorio::buscar(&c, 1).unwrap().precio.to_string(),
            "S/1"
        );
    }

    /// Upgrades a database of the second delivery, with prices and payments.
    #[test]
    fn migrar_desde_la_segunda_entrega_no_cambia_reservas_ni_pagos() {
        let mut c = primera_entrega();
        c.execute_batch(MIGRACIONES[2]).unwrap();
        c.pragma_update(None, "user_version", 3).unwrap();
        c.execute_batch(
            "INSERT INTO pagos (reserva_id, monto, metodo_pago, fecha_pago, observacion)
             SELECT id, 1000, 'yape', fecha || 'T10:00:00-05:00', 'nota' FROM reserva
             WHERE estado = 'activa'",
        )
        .unwrap();
        let todo = |c: &rusqlite::Connection| -> (String, String, String) {
            c.query_row(
                "SELECT (SELECT group_concat(concat_ws('|', id, precio_total)) FROM reserva),
                        (SELECT group_concat(concat_ws('|', id, reserva_id, monto, metodo_pago, fecha_pago, observacion)) FROM pagos),
                        (SELECT group_concat(sql) FROM (SELECT sql FROM sqlite_schema WHERE type = 'trigger'
                             AND tbl_name IN ('reserva', 'pagos') ORDER BY name))",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap()
        };
        let antes = (sin_precio(&c), todo(&c));
        migrar(&mut c, None).unwrap();
        assert_eq!((sin_precio(&c), todo(&c)), antes);
        // Nobody is taken as attended, and nothing is left of the closings.
        let inventado: i64 = c
            .query_row(
                "SELECT (SELECT COUNT(atendida_at) FROM reserva) + (SELECT COUNT(*) FROM sqlite_schema WHERE name LIKE '%cierre%')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(inventado, 0);
    }
}
