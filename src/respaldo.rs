//! Daily copies of the database, made while the server runs.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

use tokio_rusqlite::{Connection, rusqlite};

use crate::{db::MigracionError, tiempo};

const PREFIJO: &str = "canchas-";
/// Daily copies kept; older ones are deleted.
const CONSERVAR: usize = 30;
/// How often to check whether today's copy exists (the laptop may sleep).
const REVISION: Duration = Duration::from_secs(60 * 60);

/// Makes today's copy at startup and then once per day.
pub fn programar(db: Connection, carpeta: PathBuf) {
    tokio::spawn(async move {
        let mut reloj = tokio::time::interval(REVISION);
        loop {
            reloj.tick().await;
            let carpeta = carpeta.clone();
            let nombre = format!("{PREFIJO}{}.db", tiempo::ahora().date_naive());
            let resultado = db
                .call(move |c| {
                    copiar(c, &carpeta, &nombre)?;
                    depurar(&carpeta, CONSERVAR)?;
                    Ok::<_, MigracionError>(())
                })
                .await;
            if let Err(err) = resultado {
                tracing::error!(error = %err, "daily backup failed");
            }
        }
    });
}

/// Copies the database to `carpeta/nombre` unless that copy already exists.
/// `VACUUM INTO` gives a consistent file even with the server in use.
pub(crate) fn copiar(
    c: &rusqlite::Connection,
    carpeta: &Path,
    nombre: &str,
) -> Result<(), MigracionError> {
    let destino = carpeta.join(nombre);
    if destino.exists() {
        return Ok(());
    }
    fs::create_dir_all(carpeta)?;
    // Written under another name, so an interrupted copy never looks complete.
    let temporal = destino.with_extension("tmp");
    if let Err(err) = fs::remove_file(&temporal)
        && err.kind() != io::ErrorKind::NotFound
    {
        return Err(err.into());
    }
    c.execute("VACUUM INTO ?1", [temporal.to_string_lossy()])?;
    fs::rename(&temporal, &destino)?;
    tracing::info!(path = %destino.display(), "database copied");
    Ok(())
}

fn depurar(carpeta: &Path, conservar: usize) -> io::Result<()> {
    let mut copias: Vec<PathBuf> = fs::read_dir(carpeta)?
        .filter_map(|entrada| Some(entrada.ok()?.path()))
        .filter(|ruta| {
            ruta.extension().is_some_and(|e| e == "db")
                && ruta
                    .file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with(PREFIJO))
        })
        .collect();
    // ISO dates: name order is date order.
    copias.sort();
    let sobrantes = copias.len().saturating_sub(conservar);
    for ruta in &copias[..sobrantes] {
        fs::remove_file(ruta)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conserva_solo_las_copias_mas_recientes_y_no_toca_otros_archivos() {
        let carpeta = std::env::temp_dir().join(format!("canchas-depurar-{}", std::process::id()));
        fs::create_dir_all(&carpeta).unwrap();
        for nombre in [
            "canchas-2026-12-25.db",
            "canchas-2026-12-27.db",
            "canchas-2026-12-26.db",
            "antes-de-migrar-001.db",
        ] {
            fs::write(carpeta.join(nombre), "").unwrap();
        }
        depurar(&carpeta, 2).unwrap();
        let mut quedan: Vec<_> = fs::read_dir(&carpeta)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        quedan.sort();
        fs::remove_dir_all(&carpeta).unwrap();
        assert_eq!(
            quedan,
            [
                "antes-de-migrar-001.db",
                "canchas-2026-12-26.db",
                "canchas-2026-12-27.db"
            ]
        );
    }
}
