//! Daily closing: what was received on a date, how its bookings stand, and a
//! photograph of both when someone closes it.
//!
//! Money received belongs to the day of each payment; prices and balances, to
//! the date of the booking. The two are never added together.

pub(crate) mod handler;
pub mod modelo;
pub mod repositorio;
mod vista;

use chrono::{Datelike, NaiveDate};

/// Address of the closing of a date.
pub(crate) fn url(fecha: NaiveDate) -> String {
    format!("/cierre?fecha={fecha}")
}

/// Address of the closings of the month a date belongs to.
fn url_historial(mes: NaiveDate) -> String {
    format!("/cierre/historial?mes={}-{:02}", mes.year(), mes.month())
}
