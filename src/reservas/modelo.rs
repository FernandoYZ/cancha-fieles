use chrono::NaiveDate;

use super::tarifa;
use crate::{dinero::Centimos, pagos::modelo::EstadoPago};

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
    /// Someone confirmed that the group came. Independent of the payments.
    pub atendida: bool,
    pub version: i64,
    /// Agreed when the time was booked; later rates do not change it.
    pub precio: Centimos,
    /// Sum of its payments.
    pub pagado: Centimos,
}

impl Reserva {
    pub fn saldo(&self) -> Centimos {
        self.precio - self.pagado
    }

    pub fn estado_pago(&self) -> EstadoPago {
        EstadoPago::de(self.precio, self.pagado)
    }

    /// Price if it moved to that date and time: computed again only when one
    /// of them changes.
    pub fn precio_en(&self, fecha: NaiveDate, inicio: u16, fin: u16) -> Centimos {
        if (fecha, inicio, fin) == (self.fecha, self.inicio, self.fin) {
            self.precio
        } else {
            tarifa::precio(inicio, fin)
        }
    }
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
