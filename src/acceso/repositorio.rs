use chrono::{DateTime, FixedOffset};
use tokio_rusqlite::rusqlite::{self, Connection, OptionalExtension, Row};

#[derive(Debug, Clone)]
pub(crate) struct Usuario {
    pub(super) id: i64,
    pub(super) nombre: String,
    /// Hash of the password.
    pub(super) clave: String,
}

fn leer(fila: &Row<'_>) -> rusqlite::Result<Usuario> {
    Ok(Usuario {
        id: fila.get("id")?,
        nombre: fila.get("nombre")?,
        clave: fila.get("clave")?,
    })
}

pub(super) fn por_id(c: &Connection, id: i64) -> rusqlite::Result<Option<Usuario>> {
    c.prepare_cached("SELECT id, nombre, clave FROM usuario WHERE id = ?1")?
        .query_row([id], leer)
        .optional()
}

/// The column ignores case: "Ana" and "ana" are the same user.
pub(super) fn por_nombre(c: &Connection, nombre: &str) -> rusqlite::Result<Option<Usuario>> {
    c.prepare_cached("SELECT id, nombre, clave FROM usuario WHERE nombre = ?1")?
        .query_row([nombre], leer)
        .optional()
}

pub(super) fn nombres(c: &Connection) -> rusqlite::Result<Vec<String>> {
    c.prepare("SELECT nombre FROM usuario ORDER BY nombre")?
        .query_map([], |fila| fila.get(0))?
        .collect()
}

/// Creates the user, or changes the password of an existing one.
pub(super) fn guardar(
    c: &Connection,
    nombre: &str,
    hash: &str,
    ahora: DateTime<FixedOffset>,
) -> rusqlite::Result<()> {
    c.execute(
        "INSERT INTO usuario (nombre, clave, created_at, updated_at) VALUES (?1, ?2, ?3, ?3)
         ON CONFLICT (nombre) DO UPDATE SET clave = excluded.clave, updated_at = excluded.updated_at",
        (nombre, hash, ahora.to_rfc3339()),
    )?;
    Ok(())
}

/// `false` when there was no such user.
pub(super) fn quitar(c: &Connection, nombre: &str) -> rusqlite::Result<bool> {
    Ok(c.execute("DELETE FROM usuario WHERE nombre = ?1", [nombre])? > 0)
}
