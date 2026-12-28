use chrono::{DateTime, FixedOffset, NaiveDate};

use crate::{
    dinero::Centimos,
    pagos::modelo::{Metodo, Pago},
    reservas::modelo::{Estado, Reserva},
};

/// Figures of one date, as they are now or as they were when it was closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resumen {
    // Payments registered on the date, of any booking.
    pub efectivo: Centimos,
    pub yape: Centimos,
    pub transferencia: Centimos,
    // Bookings for the date. Cancelled ones add neither value nor balance.
    pub atendidas: i64,
    pub canceladas: i64,
    /// Active, and nobody marked them as attended.
    pub por_atender: i64,
    pub valor: Centimos,
    pub saldo: Centimos,
}

impl Resumen {
    /// Total received: always the sum of the methods.
    pub fn recaudado(&self) -> Centimos {
        self.efectivo + self.yape + self.transferencia
    }

    pub fn por_metodo(&self, metodo: Metodo) -> Centimos {
        match metodo {
            Metodo::Efectivo => self.efectivo,
            Metodo::Yape => self.yape,
            Metodo::Transferencia => self.transferencia,
        }
    }

    /// Bookings that keep their time.
    pub fn programadas(&self) -> i64 {
        self.atendidas + self.por_atender
    }

    /// Paid for the bookings of the date, on whatever day it was.
    pub fn pagado(&self) -> Centimos {
        self.valor - self.saldo
    }

    /// The figures as text, for a form to send back what the user reviewed.
    pub fn huella(&self) -> String {
        let importes = [
            self.efectivo,
            self.yape,
            self.transferencia,
            self.valor,
            self.saldo,
        ]
        .map(|i| i.valor().to_string());
        let cantidades = [self.atendidas, self.canceladas, self.por_atender].map(|n| n.to_string());
        [importes.join("-"), cantidades.join("-")].join("-")
    }
}

/// The photograph of a closed date. It is never changed or deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cierre {
    pub fecha: NaiveDate,
    pub resumen: Resumen,
    /// Last payment that existed, 0 when there was none.
    pub ultimo_pago: i64,
    pub cerrado: DateTime<FixedOffset>,
}

/// What changed on a date after closing it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Posteriores {
    pub ahora: Resumen,
    /// Payments received on the date, or for its bookings on a later day.
    pub pagos: Vec<Movimiento>,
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

impl Deuda {
    /// Of bookings already read. Cancelled ones owe nothing.
    pub fn de(reservas: &[Reserva]) -> Self {
        let saldos = reservas
            .iter()
            .filter(|r| r.estado == Estado::Activa)
            .map(Reserva::saldo)
            .filter(|saldo| *saldo > Centimos::CERO);
        Self {
            cantidad: saldos.clone().map(|_| 1).sum(),
            saldo: saldos.sum(),
        }
    }
}
