//! SQL of the daily closing. Totals are added by SQLite, always from `pagos`
//! and `reserva`; `cierres_diarios` only keeps what was seen when closing.

use chrono::{DateTime, FixedOffset, NaiveDate, SecondsFormat};
use tokio_rusqlite::rusqlite::{
    self, Connection, OptionalExtension, Row, TransactionBehavior, params, types::Type,
};

use super::modelo::{Cierre, Deuda, Movimiento, Posteriores, Resumen};
use crate::{pagos::repositorio::pago, tiempo};

#[derive(Debug, thiserror::Error)]
pub enum CierreError {
    #[error("the date is already closed")]
    YaCerrada,
    #[error("the date has not come yet")]
    Futura,
    #[error("the figures changed since they were reviewed")]
    Desactualizado,
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
}

fn leer<T>(
    fila: &Row<'_>,
    columna: usize,
    f: fn(&str) -> chrono::ParseResult<T>,
) -> rusqlite::Result<T> {
    f(fila.get_ref(columna)?.as_str()?)
        .map_err(|e| rusqlite::Error::FromSqlConversionFailure(columna, Type::Text, Box::new(e)))
}

/// The figures of a date as they are now.
///
/// A payment belongs to the date its Lima timestamp starts with, so a day is
/// the text range from its date to the next one.
pub fn resumen(c: &Connection, dia: NaiveDate) -> rusqlite::Result<Resumen> {
    let (efectivo, yape, transferencia) = c
        .prepare_cached(
            "SELECT COALESCE(SUM(monto) FILTER (WHERE metodo_pago = 'efectivo'), 0),
                    COALESCE(SUM(monto) FILTER (WHERE metodo_pago = 'yape'), 0),
                    COALESCE(SUM(monto) FILTER (WHERE metodo_pago = 'transferencia'), 0)
             FROM pagos WHERE fecha_pago >= ?1 AND fecha_pago < ?2",
        )?
        .query_row(
            params![dia.to_string(), tiempo::sumar_dias(dia, 1).to_string()],
            |f| Ok((f.get(0)?, f.get(1)?, f.get(2)?)),
        )?;
    c.prepare_cached(
        "SELECT COUNT(*) FILTER (WHERE atendida),
                COUNT(*) FILTER (WHERE NOT activa),
                COUNT(*) FILTER (WHERE activa AND NOT atendida),
                COALESCE(SUM(precio) FILTER (WHERE activa), 0),
                COALESCE(SUM(precio - pagado) FILTER (WHERE activa), 0)
         FROM (SELECT r.estado = 'activa' AS activa, r.atendida_at IS NOT NULL AS atendida,
                      r.precio_total AS precio,
                      (SELECT COALESCE(SUM(p.monto), 0) FROM pagos p WHERE p.reserva_id = r.id) AS pagado
               FROM reserva r WHERE r.fecha = ?1)",
    )?
    .query_row([dia.to_string()], |f| {
        Ok(Resumen {
            efectivo,
            yape,
            transferencia,
            atendidas: f.get(0)?,
            canceladas: f.get(1)?,
            por_atender: f.get(2)?,
            valor: f.get(3)?,
            saldo: f.get(4)?,
        })
    })
}

const MOVIMIENTO: &str = "SELECT p.id, p.monto, p.metodo_pago, p.fecha_pago, p.observacion,
           r.id, r.responsable, c.nombre, r.fecha
    FROM pagos p JOIN reserva r ON r.id = p.reserva_id JOIN cancha c ON c.id = r.cancha_id";

fn movimiento(fila: &Row<'_>) -> rusqlite::Result<Movimiento> {
    Ok(Movimiento {
        pago: pago(fila)?,
        reserva_id: fila.get(5)?,
        responsable: fila.get(6)?,
        cancha: fila.get(7)?,
        fecha_reserva: leer(fila, 8, str::parse)?,
    })
}

/// Payments registered on a date, oldest first. With `cierre`, only those its
/// photograph includes, so the list adds up to the total next to it.
pub fn pagos_del_dia(
    c: &Connection,
    dia: NaiveDate,
    cierre: Option<&Cierre>,
) -> rusqlite::Result<Vec<Movimiento>> {
    c.prepare_cached(&format!(
        "{MOVIMIENTO} WHERE p.fecha_pago >= ?1 AND p.fecha_pago < ?2 AND p.id <= ?3 ORDER BY p.id"
    ))?
    .query_map(
        params![
            dia.to_string(),
            tiempo::sumar_dias(dia, 1).to_string(),
            cierre.map_or(i64::MAX, |c| c.ultimo_pago)
        ],
        movimiento,
    )?
    .collect()
}

/// What the active bookings before a date still owe.
pub fn deuda_anterior(c: &Connection, dia: NaiveDate) -> rusqlite::Result<Deuda> {
    c.prepare_cached(
        "SELECT COUNT(*), COALESCE(SUM(saldo), 0)
         FROM (SELECT r.precio_total
                      - (SELECT COALESCE(SUM(p.monto), 0) FROM pagos p WHERE p.reserva_id = r.id) AS saldo
               FROM reserva r WHERE r.estado = 'activa' AND r.fecha < ?1)
         WHERE saldo > 0",
    )?
    .query_row([dia.to_string()], |f| {
        Ok(Deuda {
            cantidad: f.get(0)?,
            saldo: f.get(1)?,
        })
    })
}

const CIERRE: &str =
    "SELECT fecha, total_efectivo, total_yape, total_transferencia, cantidad_atendidas,
           cantidad_canceladas, cantidad_pendientes, valor_reservas, saldo_pendiente,
           ultimo_pago_id, cerrado_at
    FROM cierres_diarios";

fn cierre(fila: &Row<'_>) -> rusqlite::Result<Cierre> {
    Ok(Cierre {
        fecha: leer(fila, 0, str::parse)?,
        resumen: Resumen {
            efectivo: fila.get(1)?,
            yape: fila.get(2)?,
            transferencia: fila.get(3)?,
            atendidas: fila.get(4)?,
            canceladas: fila.get(5)?,
            por_atender: fila.get(6)?,
            valor: fila.get(7)?,
            saldo: fila.get(8)?,
        },
        ultimo_pago: fila.get(9)?,
        cerrado: leer(fila, 10, DateTime::parse_from_rfc3339)?,
    })
}

pub fn buscar(c: &Connection, dia: NaiveDate) -> rusqlite::Result<Option<Cierre>> {
    c.prepare_cached(&format!("{CIERRE} WHERE fecha = ?1"))?
        .query_row([dia.to_string()], cierre)
        .optional()
}

/// Closings between two dates, both included, latest first.
pub fn entre(c: &Connection, desde: NaiveDate, hasta: NaiveDate) -> rusqlite::Result<Vec<Cierre>> {
    c.prepare_cached(&format!(
        "{CIERRE} WHERE fecha BETWEEN ?1 AND ?2 ORDER BY fecha DESC"
    ))?
    .query_map([desde.to_string(), hasta.to_string()], cierre)?
    .collect()
}

/// What changed after a closing, `None` when its photograph is still the
/// current state.
pub fn posteriores(c: &Connection, cierre: &Cierre) -> rusqlite::Result<Option<Posteriores>> {
    let (dia, siguiente) = (cierre.fecha, tiempo::sumar_dias(cierre.fecha, 1));
    let ahora = resumen(c, dia)?;
    let pagos: Vec<Movimiento> = c
        .prepare_cached(&format!(
            "{MOVIMIENTO} WHERE p.id > ?3
               AND ((p.fecha_pago >= ?1 AND p.fecha_pago < ?2) OR r.fecha = ?1)
             ORDER BY p.id"
        ))?
        .query_map(
            params![dia.to_string(), siguiente.to_string(), cierre.ultimo_pago],
            movimiento,
        )?
        .collect::<Result<_, _>>()?;
    let hay = ahora != cierre.resumen || !pagos.is_empty();
    Ok(hay.then_some(Posteriores { ahora, pagos }))
}

/// Closes a date: keeps its figures as they are now. `visto` is the
/// [`Resumen::huella`] the user reviewed.
///
/// # Errors
///
/// `YaCerrada`, `Futura`, or `Desactualizado` when the figures are no longer
/// the ones reviewed.
pub fn cerrar(
    c: &mut Connection,
    dia: NaiveDate,
    visto: &str,
    ahora: DateTime<FixedOffset>,
) -> Result<(), CierreError> {
    if dia > ahora.date_naive() {
        return Err(CierreError::Futura);
    }
    let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if buscar(&tx, dia)?.is_some() {
        return Err(CierreError::YaCerrada);
    }
    let r = resumen(&tx, dia)?;
    if r.huella() != visto {
        return Err(CierreError::Desactualizado);
    }
    tx.execute(
        "INSERT INTO cierres_diarios (fecha, total_recaudado, total_efectivo, total_yape,
             total_transferencia, cantidad_atendidas, cantidad_canceladas, cantidad_pendientes,
             valor_reservas, saldo_pendiente, ultimo_pago_id, cerrado_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10,
                 (SELECT COALESCE(MAX(id), 0) FROM pagos), ?11)",
        params![
            dia.to_string(),
            r.recaudado(),
            r.efectivo,
            r.yape,
            r.transferencia,
            r.atendidas,
            r.canceladas,
            r.por_atender,
            r.valor,
            r.saldo,
            ahora.to_rfc3339_opts(SecondsFormat::Secs, false)
        ],
    )?;
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn las_consultas_por_fecha_usan_los_indices() {
        let db = crate::db::en_memoria().await.unwrap();
        db.call(|c| {
            for (consulta, indice) in [
                (
                    "SELECT SUM(monto) FROM pagos WHERE fecha_pago >= '2026-12-27' AND fecha_pago < '2026-12-28'",
                    "ix_pagos_fecha",
                ),
                (
                    "SELECT COUNT(*) FROM reserva WHERE fecha = '2026-12-27'",
                    "ix_reserva_fecha",
                ),
            ] {
                let plan: String = c.query_row(&format!("EXPLAIN QUERY PLAN {consulta}"), [], |f| f.get(3))?;
                assert!(plan.contains(indice), "{consulta}: {plan}");
            }
            Ok::<_, rusqlite::Error>(())
        })
        .await
        .unwrap();
    }
}
