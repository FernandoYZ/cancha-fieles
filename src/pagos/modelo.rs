use chrono::{DateTime, FixedOffset};

use crate::dinero::Centimos;

/// A payment as it was registered. It is never changed or deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pago {
    pub id: i64,
    pub monto: Centimos,
    pub metodo: Metodo,
    pub fecha: DateTime<FixedOffset>,
    pub observacion: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Metodo {
    Efectivo,
    Yape,
    Transferencia,
}

impl Metodo {
    pub const TODOS: [Self; 3] = [Self::Efectivo, Self::Yape, Self::Transferencia];

    /// Value stored in the database and sent by the form.
    pub fn clave(self) -> &'static str {
        match self {
            Self::Efectivo => "efectivo",
            Self::Yape => "yape",
            Self::Transferencia => "transferencia",
        }
    }

    pub fn leer(clave: &str) -> Option<Self> {
        Self::TODOS.into_iter().find(|m| m.clave() == clave)
    }

    pub fn nombre(self) -> &'static str {
        match self {
            Self::Efectivo => "Efectivo",
            Self::Yape => "Yape",
            Self::Transferencia => "Transferencia",
        }
    }
}

/// How much of the price is covered. Computed, never stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoPago {
    Pendiente,
    Parcial,
    Pagado,
}

impl EstadoPago {
    pub fn de(precio: Centimos, pagado: Centimos) -> Self {
        if pagado == Centimos::CERO {
            Self::Pendiente
        } else if pagado < precio {
            Self::Parcial
        } else {
            Self::Pagado
        }
    }

    pub fn nombre(self) -> &'static str {
        match self {
            Self::Pendiente => "Pendiente",
            Self::Parcial => "Parcial",
            Self::Pagado => "Pagado",
        }
    }

    /// CSS class, and the word inside a sentence.
    pub fn clave(self) -> &'static str {
        match self {
            Self::Pendiente => "pendiente",
            Self::Parcial => "parcial",
            Self::Pagado => "pagado",
        }
    }
}

/// Reads the amount of a payment. The error is the text for the user.
///
/// # Errors
///
/// When it is not an amount, or not a positive one.
pub fn leer_importe(texto: &str) -> Result<Centimos, &'static str> {
    match Centimos::leer(texto) {
        None => Err("Escribe el importe en soles, por ejemplo 40 o 40.50."),
        Some(monto) if monto <= Centimos::CERO => Err("El importe debe ser mayor que cero."),
        Some(monto) => Ok(monto),
    }
}

/// Payment data already validated, except against the balance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NuevoPago {
    pub monto: Centimos,
    pub metodo: Metodo,
    pub observacion: String,
}
