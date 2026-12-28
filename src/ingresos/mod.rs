//! Income: what was received for each court and in total over a day, a week, a
//! month or any dates, and what is still to be collected.
//!
//! Money received belongs to the day of each payment; balances, to the date of
//! the booking. The two are never added together.

pub(crate) mod handler;
pub mod modelo;
pub mod repositorio;
mod vista;

pub(crate) use modelo::{Consulta, Periodo};
