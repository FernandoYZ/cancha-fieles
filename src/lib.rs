//! Local web system to book three sports courts: one binary, one SQLite file,
//! pages rendered on the server and updated in place with HTMX.

pub mod acceso;
pub mod app;
mod assets;
pub mod config;
pub mod db;
pub mod dinero;
mod error;
pub mod ingresos;
pub mod pagos;
mod plantillas;
mod programacion;
pub mod reservas;
pub mod respaldo;
pub mod tiempo;
