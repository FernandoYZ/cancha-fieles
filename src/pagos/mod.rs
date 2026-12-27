//! Payments of a booking: a history that only grows. Price, total paid,
//! balance and state are always computed from it.

pub(crate) mod handler;
pub mod modelo;
pub mod repositorio;
pub(crate) mod vista;
