use chrono::{Datelike, Months, NaiveDate};
use serde::Deserialize;

use crate::{
    dinero::Centimos,
    pagos::modelo::{Metodo, Pago},
    tiempo,
};

/// Address of the income screen.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Consulta {
    /// `semana`, `mes`, `fechas`, or a day when it is anything else.
    ver: String,
    /// Any date of the day, week or month.
    fecha: String,
    /// Only for `fechas`.
    desde: String,
    hasta: String,
    /// Revision already on screen, sent by the automatic refresh.
    pub(super) rev: String,
}

/// Dates the income is added over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Periodo {
    Dia(NaiveDate),
    /// Its Monday.
    Semana(NaiveDate),
    /// Its first day.
    Mes(NaiveDate),
    /// Both included, in order.
    Fechas(NaiveDate, NaiveDate),
}

impl Periodo {
    /// Missing or wrong dates become today.
    pub(crate) fn leer(consulta: &Consulta, hoy: NaiveDate) -> Self {
        let fecha = tiempo::leer_fecha_o(&consulta.fecha, hoy);
        match consulta.ver.as_str() {
            "semana" => Self::semana(fecha),
            "mes" => Self::mes(fecha),
            "fechas" => {
                let desde = tiempo::leer_fecha_o(&consulta.desde, hoy);
                let hasta = tiempo::leer_fecha_o(&consulta.hasta, hoy);
                Self::Fechas(desde.min(hasta), desde.max(hasta))
            }
            _ => Self::Dia(fecha),
        }
    }

    pub(super) fn semana(fecha: NaiveDate) -> Self {
        Self::Semana(tiempo::lunes_de(fecha))
    }

    pub(super) fn mes(fecha: NaiveDate) -> Self {
        Self::Mes(fecha.with_day(1).expect("every month has a first day"))
    }

    pub(super) fn desde(self) -> NaiveDate {
        match self {
            Self::Dia(f) | Self::Semana(f) | Self::Mes(f) | Self::Fechas(f, _) => f,
        }
    }

    /// Last date, included.
    pub(super) fn hasta(self) -> NaiveDate {
        match self {
            Self::Dia(f) | Self::Fechas(_, f) => f,
            Self::Semana(lunes) => tiempo::sumar_dias(lunes, 6),
            Self::Mes(primero) => tiempo::sumar_dias(primero + Months::new(1), -1),
        }
    }

    /// Date to keep when changing to another period: today if it is inside.
    pub(super) fn referencia(self, hoy: NaiveDate) -> NaiveDate {
        if (self.desde()..=self.hasta()).contains(&hoy) {
            hoy
        } else {
            self.desde()
        }
    }

    pub(crate) fn url(self) -> String {
        match self {
            Self::Dia(f) => format!("/ingresos?ver=dia&fecha={f}"),
            Self::Semana(f) => format!("/ingresos?ver=semana&fecha={f}"),
            Self::Mes(f) => format!("/ingresos?ver=mes&fecha={f}"),
            Self::Fechas(desde, hasta) => {
                format!("/ingresos?ver=fechas&desde={desde}&hasta={hasta}")
            }
        }
    }
}

/// Money received over some dates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ingresos {
    /// Courts in use, and any other with money in these dates.
    pub canchas: Vec<Recibido>,
    /// In the order of [`Metodo::TODOS`].
    pub metodos: [(Metodo, Centimos); 3],
    /// Only the days with payments, oldest first.
    pub dias: Vec<Dia>,
}

impl Ingresos {
    pub fn total(&self) -> Centimos {
        self.canchas.iter().map(|c| c.total).sum()
    }
}

/// What came in for one court.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recibido {
    pub cancha: String,
    pub total: Centimos,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dia {
    pub fecha: NaiveDate,
    /// In the order of [`Ingresos::canchas`].
    pub canchas: Vec<Centimos>,
}

impl Dia {
    pub fn total(&self) -> Centimos {
        self.canchas.iter().copied().sum()
    }
}

/// A payment next to the booking it belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Movimiento {
    pub pago: Pago,
    pub reserva_id: i64,
    pub responsable: String,
    pub cancha: String,
    pub fecha_reserva: NaiveDate,
}

/// Bookings with a balance, and how much they owe together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Deuda {
    pub cantidad: i64,
    pub saldo: Centimos,
}
