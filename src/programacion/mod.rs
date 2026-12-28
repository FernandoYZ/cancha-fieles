//! Schedule screen: one day with the three courts, or the whole week.

pub(crate) mod handler;
pub(crate) mod vista;

use chrono::NaiveDate;

use crate::reservas::modelo::{Cancha, Reserva};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Vista {
    Dia,
    Semana,
}

impl Vista {
    pub(crate) fn leer(texto: &str) -> Option<Self> {
        match texto {
            "dia" => Some(Self::Dia),
            "semana" => Some(Self::Semana),
            _ => None,
        }
    }

    /// Until the user chooses: phones start on the day, larger screens on the week.
    fn por_dispositivo(movil: bool) -> Self {
        if movil { Self::Dia } else { Self::Semana }
    }

    pub(super) fn clave(self) -> &'static str {
        match self {
            Self::Dia => "dia",
            Self::Semana => "semana",
        }
    }
}

/// Address of the schedule on a date.
pub(crate) fn url(vista: Vista, fecha: NaiveDate) -> String {
    format!("/?vista={}&fecha={fecha}", vista.clave())
}

/// Everything the schedule needs to be drawn.
#[derive(Debug)]
struct Programa {
    vista: Vista,
    /// Selected day; the week view shows the week it belongs to.
    fecha: NaiveDate,
    hoy: NaiveDate,
    /// Current time, minutes since midnight.
    ahora: u16,
    canchas: Vec<Cancha>,
    /// Active bookings in view, by date, court and time.
    reservas: Vec<Reserva>,
    /// Day view only: cancelled bookings that keep payments.
    canceladas: Vec<Reserva>,
    /// Changes whenever this screen may look different.
    revision: String,
}
