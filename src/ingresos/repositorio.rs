//! SQL of the income. Totals are added by SQLite, always from `pagos` and
//! `reserva`; nothing here is stored.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use tokio_rusqlite::rusqlite::{self, Connection, Row, types::Type};

use super::modelo::{Deuda, Dia, Ingresos, Movimiento, Recibido};
use crate::{
    dinero::Centimos,
    pagos::{modelo::Metodo, repositorio::pago},
    tiempo,
};

fn leer_fecha(fila: &Row<'_>, columna: usize) -> rusqlite::Result<NaiveDate> {
    fila.get_ref(columna)?
        .as_str()?
        .parse()
        .map_err(|e| rusqlite::Error::FromSqlConversionFailure(columna, Type::Text, Box::new(e)))
}

/// Payments belong to the date their Lima timestamp starts with, so some dates
/// are the text range from the first one to the day after the last.
fn limites(desde: NaiveDate, hasta: NaiveDate) -> [String; 2] {
    [desde.to_string(), tiempo::sumar_dias(hasta, 1).to_string()]
}

/// What was received between two dates, both included.
pub fn ingresos(c: &Connection, desde: NaiveDate, hasta: NaiveDate) -> rusqlite::Result<Ingresos> {
    let mut metodos = Metodo::TODOS.map(|m| (m, Centimos::CERO));
    let mut por_dia: BTreeMap<NaiveDate, BTreeMap<i64, Centimos>> = BTreeMap::new();
    let mut por_cancha: BTreeMap<i64, Centimos> = BTreeMap::new();

    let mut consulta = c.prepare_cached(
        "SELECT substr(p.fecha_pago, 1, 10) AS dia, r.cancha_id, p.metodo_pago, SUM(p.monto)
         FROM pagos p JOIN reserva r ON r.id = p.reserva_id
         WHERE p.fecha_pago >= ?1 AND p.fecha_pago < ?2
         GROUP BY dia, r.cancha_id, p.metodo_pago",
    )?;
    let mut filas = consulta.query(limites(desde, hasta))?;
    while let Some(fila) = filas.next()? {
        let (dia, cancha) = (leer_fecha(fila, 0)?, fila.get(1)?);
        let clave: String = fila.get(2)?;
        let monto: Centimos = fila.get(3)?;
        let metodo = metodos
            .iter_mut()
            .find(|(m, _)| m.clave() == clave)
            .ok_or_else(|| {
                let error = format!("method {clave:?}").into();
                rusqlite::Error::FromSqlConversionFailure(2, Type::Text, error)
            })?;
        metodo.1 = metodo.1 + monto;
        for suma in [
            por_cancha.entry(cancha).or_default(),
            por_dia.entry(dia).or_default().entry(cancha).or_default(),
        ] {
            *suma = *suma + monto;
        }
    }

    // A court out of use only shows up when it has money in these dates.
    let canchas: Vec<(i64, String)> = c
        .prepare_cached("SELECT id, nombre, estado = 'activa' FROM cancha ORDER BY id")?
        .query_map([], |f| Ok((f.get(0)?, f.get(1)?, f.get::<_, bool>(2)?)))?
        .filter_map(|fila| match fila {
            Ok((id, nombre, activa)) => {
                (activa || por_cancha.contains_key(&id)).then_some(Ok((id, nombre)))
            }
            Err(e) => Some(Err(e)),
        })
        .collect::<Result<_, _>>()?;
    let de = |sumas: &BTreeMap<i64, Centimos>, id: i64| sumas.get(&id).copied().unwrap_or_default();
    Ok(Ingresos {
        metodos,
        dias: por_dia
            .into_iter()
            .map(|(fecha, sumas)| Dia {
                fecha,
                canchas: canchas.iter().map(|(id, _)| de(&sumas, *id)).collect(),
            })
            .collect(),
        canchas: canchas
            .iter()
            .map(|(id, cancha)| Recibido {
                cancha: cancha.clone(),
                total: de(&por_cancha, *id),
            })
            .collect(),
    })
}

/// Payments registered on a date, oldest first.
pub fn pagos_del_dia(c: &Connection, dia: NaiveDate) -> rusqlite::Result<Vec<Movimiento>> {
    c.prepare_cached(
        "SELECT p.id, p.monto, p.metodo_pago, p.fecha_pago, p.observacion,
                r.id, r.responsable, c.nombre, r.fecha
         FROM pagos p JOIN reserva r ON r.id = p.reserva_id JOIN cancha c ON c.id = r.cancha_id
         WHERE p.fecha_pago >= ?1 AND p.fecha_pago < ?2 ORDER BY p.id",
    )?
    .query_map(limites(dia, dia), |fila| {
        Ok(Movimiento {
            pago: pago(fila)?,
            reserva_id: fila.get(5)?,
            responsable: fila.get(6)?,
            cancha: fila.get(7)?,
            fecha_reserva: leer_fecha(fila, 8)?,
        })
    })?
    .collect()
}

/// What the active bookings between two dates, both included, still owe.
pub fn deuda(c: &Connection, desde: NaiveDate, hasta: NaiveDate) -> rusqlite::Result<Deuda> {
    c.prepare_cached(
        "SELECT COUNT(*), COALESCE(SUM(saldo), 0)
         FROM (SELECT r.precio_total
                      - (SELECT COALESCE(SUM(p.monto), 0) FROM pagos p WHERE p.reserva_id = r.id) AS saldo
               FROM reserva r WHERE r.estado = 'activa' AND r.fecha BETWEEN ?1 AND ?2)
         WHERE saldo > 0",
    )?
    .query_row([desde.to_string(), hasta.to_string()], |f| {
        Ok(Deuda {
            cantidad: f.get(0)?,
            saldo: f.get(1)?,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn los_pagos_por_fecha_usan_el_indice() {
        let db = crate::db::en_memoria().await.unwrap();
        db.call(|c| {
            let plan: String = c.query_row(
                "EXPLAIN QUERY PLAN SELECT SUM(monto) FROM pagos
                 WHERE fecha_pago >= '2026-12-27' AND fecha_pago < '2026-12-28'",
                [],
                |f| f.get(3),
            )?;
            assert!(plan.contains("ix_pagos_fecha"), "{plan}");
            Ok::<_, rusqlite::Error>(())
        })
        .await
        .unwrap();
    }
}
