//! SQL for payments. The balance is checked and the payment saved inside one
//! `IMMEDIATE` transaction; triggers repeat the check in SQLite.

use chrono::{DateTime, FixedOffset, SecondsFormat};
use tokio_rusqlite::rusqlite::{
    self, Connection, Row, Transaction, TransactionBehavior, params, types::Type,
};

use super::modelo::{Metodo, NuevoPago, Pago};
use crate::{
    dinero::Centimos,
    reservas::repositorio::{self as reservas, ReservaError},
};

#[derive(Debug, thiserror::Error)]
pub enum PagoError {
    #[error(transparent)]
    Reserva(#[from] ReservaError),
    #[error("the payment is larger than the balance")]
    SuperaSaldo(Centimos),
    #[error("the history changed since it was read")]
    Desactualizado,
}

impl From<rusqlite::Error> for PagoError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Reserva(error.into())
    }
}

/// Reads a payment from the first five columns: id, monto, metodo_pago,
/// fecha_pago and observacion.
pub(crate) fn pago(fila: &Row<'_>) -> rusqlite::Result<Pago> {
    let texto: String = fila.get(3)?;
    let fecha = DateTime::parse_from_rfc3339(&texto)
        .map_err(|e| rusqlite::Error::FromSqlConversionFailure(3, Type::Text, Box::new(e)))?;
    let clave: String = fila.get(2)?;
    let metodo = Metodo::leer(&clave).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(2, Type::Text, format!("method {clave:?}").into())
    })?;
    Ok(Pago {
        id: fila.get(0)?,
        monto: fila.get(1)?,
        metodo,
        fecha,
        observacion: fila.get(4)?,
    })
}

/// Payments of a booking, oldest first.
pub fn de_reserva(c: &Connection, reserva_id: i64) -> rusqlite::Result<Vec<Pago>> {
    c.prepare_cached(
        "SELECT id, monto, metodo_pago, fecha_pago, observacion FROM pagos
         WHERE reserva_id = ?1 ORDER BY id",
    )?
    .query_map([reserva_id], pago)?
    .collect()
}

/// Adds a payment. `vistos` is how many payments the user saw in the history:
/// if there is another one by now, this may be the same payment sent twice.
///
/// # Errors
///
/// `Desactualizado` when the history changed, `SuperaSaldo` with the balance
/// when the amount is larger, or `Reserva` when it is cancelled or missing.
pub fn registrar(
    c: &mut Connection,
    reserva_id: i64,
    vistos: Option<usize>,
    nuevo: &NuevoPago,
    ahora: DateTime<FixedOffset>,
) -> Result<(), PagoError> {
    let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let reserva = reservas::buscar_activa(&tx, reserva_id)?;
    if vistos != Some(de_reserva(&tx, reserva_id)?.len()) {
        return Err(PagoError::Desactualizado);
    }
    if nuevo.monto > reserva.saldo() {
        return Err(PagoError::SuperaSaldo(reserva.saldo()));
    }
    guardar(&tx, reserva_id, nuevo, ahora)?;
    tx.commit()?;
    Ok(())
}

/// Saves a payment already checked against the balance, inside the
/// transaction that checked it.
pub(crate) fn guardar(
    tx: &Transaction<'_>,
    reserva_id: i64,
    nuevo: &NuevoPago,
    ahora: DateTime<FixedOffset>,
) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT INTO pagos (reserva_id, monto, metodo_pago, fecha_pago, observacion)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            reserva_id,
            nuevo.monto,
            nuevo.metodo.clave(),
            ahora.to_rfc3339_opts(SecondsFormat::Secs, false),
            nuevo.observacion
        ],
    )?;
    Ok(())
}
