use chrono::NaiveDate;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cancha {
    pub id: i64,
    pub nombre: String,
}

impl Cancha {
    /// CSS class with the color that identifies the court on every screen.
    /// It depends on the id, so it stays the same if another court is closed.
    pub(crate) fn color(&self) -> String {
        format!("color-{}", (self.id - 1).rem_euclid(3) + 1)
    }
}

/// A stored booking, active or cancelled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reserva {
    pub id: i64,
    pub cancha_id: i64,
    pub cancha: String,
    /// Shared by the bookings created together with a weekly repetition.
    pub serie_id: Option<i64>,
    pub responsable: String,
    pub fecha: NaiveDate,
    /// Minutes since midnight.
    pub inicio: u16,
    pub fin: u16,
    pub observaciones: String,
    pub estado: Estado,
    pub version: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Estado {
    Activa,
    Cancelada,
}

/// Booking data already validated (see `Formulario::validar`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatosReserva {
    pub cancha_id: i64,
    pub fecha: NaiveDate,
    pub inicio: u16,
    pub fin: u16,
    pub responsable: String,
    pub observaciones: String,
}

/// An existing booking that takes part of the requested time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cruce {
    pub responsable: String,
    pub fecha: NaiveDate,
    pub inicio: u16,
    pub fin: u16,
}

/// What a cancellation covers when the booking repeats every week.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alcance {
    SoloEsta,
    EstaYSiguientes,
}
