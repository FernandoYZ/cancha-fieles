//! SQL for courts and bookings. Every write checks availability and saves
//! inside one `IMMEDIATE` transaction; triggers repeat the check in SQLite.

use chrono::{DateTime, FixedOffset, NaiveDate, SecondsFormat};
use tokio_rusqlite::rusqlite::{
    self, Connection, OptionalExtension, Row, Transaction, TransactionBehavior, params, types::Type,
};

use super::{
    formulario::NuevaReserva,
    modelo::{Alcance, Cancha, Cruce, DatosReserva, Estado, Reserva},
    tarifa,
};
use crate::{dinero::Centimos, pagos};

#[derive(Debug, thiserror::Error)]
pub enum ReservaError {
    #[error("the time is already taken")]
    Ocupado(Vec<Cruce>),
    #[error("the court does not exist or is inactive")]
    CanchaNoDisponible,
    #[error("booking not found")]
    NoEncontrada,
    #[error("the booking is cancelled")]
    Cancelada,
    #[error("the booking is marked as attended")]
    Atendida,
    #[error("the date of the booking has not come yet")]
    Futura,
    #[error("the booking changed since it was read")]
    Desactualizada,
    #[error("the payments are larger than the new price")]
    Excedente { precio: Centimos, pagado: Centimos },
    #[error("the price changes and the user has not seen it")]
    PrecioSinConfirmar { antes: Centimos, ahora: Centimos },
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
}

const COLUMNAS: &str = "r.id, r.cancha_id, c.nombre, r.serie_id, r.responsable, r.fecha,
    r.hora_inicio, r.hora_fin, r.observaciones, r.estado, r.version, r.precio_total,
    (SELECT COALESCE(SUM(p.monto), 0) FROM pagos p WHERE p.reserva_id = r.id),
    r.atendida_at IS NOT NULL";

fn fecha(fila: &Row<'_>, columna: usize) -> rusqlite::Result<NaiveDate> {
    let texto: String = fila.get(columna)?;
    texto.parse().map_err(|e: chrono::ParseError| {
        rusqlite::Error::FromSqlConversionFailure(columna, Type::Text, Box::new(e))
    })
}

fn reserva(fila: &Row<'_>) -> rusqlite::Result<Reserva> {
    Ok(Reserva {
        id: fila.get(0)?,
        cancha_id: fila.get(1)?,
        cancha: fila.get(2)?,
        serie_id: fila.get(3)?,
        responsable: fila.get(4)?,
        fecha: fecha(fila, 5)?,
        inicio: fila.get(6)?,
        fin: fila.get(7)?,
        observaciones: fila.get(8)?,
        // The CHECK constraint allows only these two values.
        estado: if fila.get_ref(9)?.as_str()? == "activa" {
            Estado::Activa
        } else {
            Estado::Cancelada
        },
        version: fila.get(10)?,
        precio: fila.get(11)?,
        pagado: fila.get(12)?,
        atendida: fila.get(13)?,
    })
}

pub fn canchas_activas(c: &Connection) -> rusqlite::Result<Vec<Cancha>> {
    c.prepare_cached("SELECT id, nombre FROM cancha WHERE estado = 'activa' ORDER BY id")?
        .query_map([], |fila| {
            Ok(Cancha {
                id: fila.get(0)?,
                nombre: fila.get(1)?,
            })
        })?
        .collect()
}

/// Active bookings between two dates, both included, in time order.
pub fn activas_entre(
    c: &Connection,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> rusqlite::Result<Vec<Reserva>> {
    c.prepare_cached(&format!(
        "SELECT {COLUMNAS} FROM reserva r JOIN cancha c ON c.id = r.cancha_id
         WHERE r.estado = 'activa' AND r.fecha BETWEEN ?1 AND ?2
         ORDER BY r.fecha, r.cancha_id, r.hora_inicio"
    ))?
    .query_map(params![desde.to_string(), hasta.to_string()], reserva)?
    .collect()
}

/// Cancelled bookings of a date that keep payments in their history.
pub fn canceladas_con_pagos(c: &Connection, dia: NaiveDate) -> rusqlite::Result<Vec<Reserva>> {
    c.prepare_cached(&format!(
        "SELECT {COLUMNAS} FROM reserva r JOIN cancha c ON c.id = r.cancha_id
         WHERE r.estado = 'cancelada' AND r.fecha = ?1
           AND EXISTS (SELECT 1 FROM pagos p WHERE p.reserva_id = r.id)
         ORDER BY r.hora_inicio, r.cancha_id"
    ))?
    .query_map([dia.to_string()], reserva)?
    .collect()
}

/// Every booking of a date, cancelled ones included, in time order.
pub fn del_dia(c: &Connection, dia: NaiveDate) -> rusqlite::Result<Vec<Reserva>> {
    c.prepare_cached(&format!(
        "SELECT {COLUMNAS} FROM reserva r JOIN cancha c ON c.id = r.cancha_id
         WHERE r.fecha = ?1 ORDER BY r.hora_inicio, r.cancha_id, r.id"
    ))?
    .query_map([dia.to_string()], reserva)?
    .collect()
}

/// Active bookings with a balance between two dates, both included: the most
/// recent ones first, `limite` at most.
pub fn con_saldo(
    c: &Connection,
    desde: NaiveDate,
    hasta: NaiveDate,
    limite: u32,
) -> rusqlite::Result<Vec<Reserva>> {
    c.prepare_cached(&format!(
        "SELECT {COLUMNAS} FROM reserva r JOIN cancha c ON c.id = r.cancha_id
         WHERE r.estado = 'activa' AND r.fecha BETWEEN ?1 AND ?2
           AND r.precio_total > (SELECT COALESCE(SUM(p.monto), 0) FROM pagos p WHERE p.reserva_id = r.id)
         ORDER BY r.fecha DESC, r.hora_inicio, r.cancha_id LIMIT ?3"
    ))?
    .query_map(params![desde.to_string(), hasta.to_string(), limite], reserva)?
    .collect()
}

/// # Errors
///
/// `NoEncontrada` when no booking has that id. Cancelled ones are returned.
pub fn buscar(c: &Connection, id: i64) -> Result<Reserva, ReservaError> {
    c.prepare_cached(&format!(
        "SELECT {COLUMNAS} FROM reserva r JOIN cancha c ON c.id = r.cancha_id WHERE r.id = ?1"
    ))?
    .query_row([id], reserva)
    .optional()?
    .ok_or(ReservaError::NoEncontrada)
}

/// Last date and number of active bookings from this one on, itself
/// included, when it repeats every week. Later ones already attended do not
/// count: cancelling the series leaves them as they are.
pub fn siguientes(c: &Connection, r: &Reserva) -> rusqlite::Result<Option<(i64, NaiveDate)>> {
    let Some(serie) = r.serie_id else {
        return Ok(None);
    };
    c.query_row(
        "SELECT COUNT(*), COALESCE(MAX(fecha), ?2) FROM reserva
         WHERE serie_id = ?1 AND fecha >= ?2 AND estado = 'activa'
           AND (atendida_at IS NULL OR id = ?3)",
        params![serie, r.fecha.to_string(), r.id],
        |fila| Ok(Some((fila.get(0)?, fecha(fila, 1)?))),
    )
}

/// How many of the bookings counted by [`siguientes`] have payments.
pub fn siguientes_con_pagos(c: &Connection, r: &Reserva) -> rusqlite::Result<i64> {
    c.query_row(
        "SELECT COUNT(*) FROM reserva r
         WHERE serie_id = ?1 AND fecha >= ?2 AND estado = 'activa' AND atendida_at IS NULL
           AND EXISTS (SELECT 1 FROM pagos p WHERE p.reserva_id = r.id)",
        params![r.serie_id, r.fecha.to_string()],
        |fila| fila.get(0),
    )
}

/// Start of the first booking after `inicio` on that court and date.
pub fn proximo_inicio(
    c: &Connection,
    cancha_id: i64,
    dia: NaiveDate,
    inicio: u16,
) -> rusqlite::Result<Option<u16>> {
    c.query_row(
        "SELECT MIN(hora_inicio) FROM reserva
         WHERE estado = 'activa' AND fecha = ?1 AND cancha_id = ?2 AND hora_inicio > ?3",
        params![dia.to_string(), cancha_id, inicio],
        |fila| fila.get(0),
    )
}

/// Saves one booking per date: all of them, or none if any is taken. A payment
/// received at the same time goes to the first one.
/// Returns the id of the first one.
///
/// # Errors
///
/// `Ocupado` lists every booking in the way.
pub fn crear(
    c: &mut Connection,
    nueva: &NuevaReserva,
    ahora: DateTime<FixedOffset>,
) -> Result<i64, ReservaError> {
    let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let d = &nueva.datos;
    exigir_cancha(&tx, d.cancha_id)?;
    exigir_libre(&tx, d, &nueva.fechas, None)?;

    let repite = nueva.fechas.len() > 1;
    let precio = tarifa::precio(d.inicio, d.fin);
    let mut primera = None;
    for dia in &nueva.fechas {
        tx.prepare_cached(
            "INSERT INTO reserva (cancha_id, serie_id, responsable, fecha, hora_inicio, hora_fin,
                                  observaciones, created_at, updated_at, precio_total)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, ?9)",
        )?
        .execute(params![
            d.cancha_id,
            primera.filter(|_| repite),
            d.responsable,
            dia.to_string(),
            d.inicio,
            d.fin,
            d.observaciones,
            marca(ahora),
            precio
        ])?;
        if primera.is_none() {
            let id = tx.last_insert_rowid();
            if repite {
                tx.execute("UPDATE reserva SET serie_id = id WHERE id = ?1", [id])?;
            }
            primera = Some(id);
        }
    }
    let primera = primera.expect("a validated booking has at least one date");
    if let Some(pago) = &nueva.pago {
        pagos::repositorio::guardar(&tx, primera, pago, ahora)?;
    }
    tx.commit()?;
    Ok(primera)
}

/// Changes one booking and keeps its payments. Another date takes away the
/// mark of attended, which was about the previous one. `version` is the one the user
/// was looking at, and `precio_visto` the new price shown before saving: it is
/// only compared, the price saved is always computed here.
///
/// # Errors
///
/// `Ocupado` when another booking has that time; `Desactualizada` when
/// someone else changed this one in the meantime; `Excedente` when more was
/// paid than the new price; `PrecioSinConfirmar` when it was not shown.
pub fn modificar(
    c: &mut Connection,
    id: i64,
    version: i64,
    precio_visto: Option<Centimos>,
    d: &DatosReserva,
    ahora: DateTime<FixedOffset>,
) -> Result<(), ReservaError> {
    let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let actual = buscar_activa(&tx, id)?;
    if actual.version != version {
        return Err(ReservaError::Desactualizada);
    }
    if actual.cancha_id != d.cancha_id {
        exigir_cancha(&tx, d.cancha_id)?;
    }
    exigir_libre(&tx, d, &[d.fecha], Some(id))?;
    let precio = actual.precio_en(d.fecha, d.inicio, d.fin);
    if actual.pagado > precio {
        return Err(ReservaError::Excedente {
            precio,
            pagado: actual.pagado,
        });
    }
    if precio != actual.precio && precio_visto != Some(precio) {
        return Err(ReservaError::PrecioSinConfirmar {
            antes: actual.precio,
            ahora: precio,
        });
    }
    tx.execute(
        "UPDATE reserva SET cancha_id = ?2, responsable = ?3, fecha = ?4, hora_inicio = ?5,
                hora_fin = ?6, observaciones = ?7, updated_at = ?8, precio_total = ?9, version = version + 1,
                atendida_at = CASE WHEN fecha = ?4 THEN atendida_at END
         WHERE id = ?1",
        params![
            id,
            d.cancha_id,
            d.responsable,
            d.fecha.to_string(),
            d.inicio,
            d.fin,
            d.observaciones,
            marca(ahora),
            precio
        ],
    )?;
    tx.commit()?;
    Ok(())
}

/// Marks bookings as cancelled, never deletes them. Returns how many.
///
/// # Errors
///
/// `Cancelada` when it already was, `Atendida` when the group already came.
pub fn cancelar(
    c: &mut Connection,
    id: i64,
    alcance: Alcance,
    ahora: DateTime<FixedOffset>,
) -> Result<usize, ReservaError> {
    let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let actual = buscar_cancelable(&tx, id)?;
    let serie = match alcance {
        Alcance::SoloEsta => None,
        Alcance::EstaYSiguientes => actual.serie_id,
    };
    let canceladas = tx.execute(
        "UPDATE reserva SET estado = 'cancelada', updated_at = ?2, version = version + 1
         WHERE estado = 'activa' AND atendida_at IS NULL AND (id = ?1 OR (serie_id = ?3 AND fecha >= ?4))",
        params![id, marca(ahora), serie, actual.fecha.to_string()],
    )?;
    tx.commit()?;
    Ok(canceladas)
}

/// Marks an active booking as attended, or takes the mark away. Doing it twice
/// changes nothing.
///
/// # Errors
///
/// `Futura` when its date has not come, `Cancelada` or `NoEncontrada`.
pub fn atender(
    c: &mut Connection,
    id: i64,
    atendida: bool,
    ahora: DateTime<FixedOffset>,
) -> Result<(), ReservaError> {
    let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let actual = buscar_activa(&tx, id)?;
    if atendida && actual.fecha > ahora.date_naive() {
        return Err(ReservaError::Futura);
    }
    if atendida != actual.atendida {
        tx.execute(
            "UPDATE reserva SET atendida_at = iif(?2, ?3, NULL), updated_at = ?3, version = version + 1
             WHERE id = ?1",
            params![id, atendida, marca(ahora)],
        )?;
        tx.commit()?;
    }
    Ok(())
}

fn marca(ahora: DateTime<FixedOffset>) -> String {
    ahora.to_rfc3339_opts(SecondsFormat::Secs, false)
}

/// # Errors
///
/// `NoEncontrada`, or `Cancelada` when it no longer accepts changes.
pub fn buscar_activa(c: &Connection, id: i64) -> Result<Reserva, ReservaError> {
    let r = buscar(c, id)?;
    match r.estado {
        Estado::Activa => Ok(r),
        Estado::Cancelada => Err(ReservaError::Cancelada),
    }
}

/// # Errors
///
/// Those of [`buscar_activa`], and `Atendida`: cancelling it would erase that
/// the group came.
pub fn buscar_cancelable(c: &Connection, id: i64) -> Result<Reserva, ReservaError> {
    let r = buscar_activa(c, id)?;
    if r.atendida {
        return Err(ReservaError::Atendida);
    }
    Ok(r)
}

fn exigir_cancha(tx: &Transaction<'_>, id: i64) -> Result<(), ReservaError> {
    let activa = tx
        .prepare_cached("SELECT 1 FROM cancha WHERE id = ?1 AND estado = 'activa'")?
        .exists([id])?;
    if activa {
        Ok(())
    } else {
        Err(ReservaError::CanchaNoDisponible)
    }
}

fn exigir_libre(
    tx: &Transaction<'_>,
    d: &DatosReserva,
    fechas: &[NaiveDate],
    excepto: Option<i64>,
) -> Result<(), ReservaError> {
    // Two ranges overlap when each one starts before the other ends.
    let mut consulta = tx.prepare_cached(
        "SELECT responsable, fecha, hora_inicio, hora_fin FROM reserva
         WHERE estado = 'activa' AND fecha = ?1 AND cancha_id = ?2
           AND hora_inicio < ?4 AND hora_fin > ?3 AND id IS NOT ?5
         ORDER BY hora_inicio",
    )?;
    let mut cruces = Vec::new();
    for dia in fechas {
        let filas = consulta.query_map(
            params![dia.to_string(), d.cancha_id, d.inicio, d.fin, excepto],
            |fila| {
                Ok(Cruce {
                    responsable: fila.get(0)?,
                    fecha: fecha(fila, 1)?,
                    inicio: fila.get(2)?,
                    fin: fila.get(3)?,
                })
            },
        )?;
        for cruce in filas {
            cruces.push(cruce?);
        }
    }
    if cruces.is_empty() {
        Ok(())
    } else {
        Err(ReservaError::Ocupado(cruces))
    }
}
