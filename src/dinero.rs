//! Amounts of money: whole cents of sol, never floating point.

use std::{fmt, iter::Sum, ops::Add, ops::Sub};

use tokio_rusqlite::rusqlite::{
    self,
    types::{FromSql, FromSqlResult, ToSql, ToSqlOutput, ValueRef},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Centimos(i64);

/// Longest whole part accepted when reading an amount.
const MAX_DIGITOS: usize = 6;

impl Centimos {
    pub const CERO: Self = Self(0);

    pub const fn new(centimos: i64) -> Self {
        Self(centimos)
    }

    pub const fn valor(self) -> i64 {
        self.0
    }

    /// Reads soles as a person writes them: `40`, `40.5`, `40,50`, `-3`.
    /// `None` when it is not an amount or has fractions of a cent.
    pub fn leer(texto: &str) -> Option<Self> {
        let texto = texto.trim();
        let (signo, texto) = match texto.strip_prefix('-') {
            Some(resto) => (-1, resto),
            None => (1, texto),
        };
        let (soles, centimos) = texto.split_once(['.', ',']).unwrap_or((texto, "0"));
        let digitos = |t: &str, max: usize| {
            (1..=max).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_digit())
        };
        if !digitos(soles, MAX_DIGITOS) || !digitos(centimos, 2) {
            return None;
        }
        let decenas = if centimos.len() == 1 { 10 } else { 1 };
        let total = soles.parse::<i64>().ok()? * 100 + centimos.parse::<i64>().ok()? * decenas;
        Some(Self(signo * total))
    }

    /// As it is typed in a form: `40` or `39.50`.
    pub fn numero(self) -> String {
        let signo = if self.0 < 0 { "-" } else { "" };
        match (self.0.abs() / 100, self.0.abs() % 100) {
            (soles, 0) => format!("{signo}{soles}"),
            (soles, centimos) => format!("{signo}{soles}.{centimos:02}"),
        }
    }
}

/// `S/40`, `S/39.50`, `S/10,900`: to be read, never to fill a form.
impl fmt::Display for Centimos {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let numero = self.numero();
        let (signo, numero) = numero
            .strip_prefix('-')
            .map_or(("", &*numero), |resto| ("-", resto));
        let (soles, centimos) = numero.split_at(numero.find('.').unwrap_or(numero.len()));
        write!(f, "S/{signo}")?;
        for (i, digito) in soles.chars().enumerate() {
            if i > 0 && (soles.len() - i).is_multiple_of(3) {
                f.write_str(",")?;
            }
            write!(f, "{digito}")?;
        }
        f.write_str(centimos)
    }
}

impl Add for Centimos {
    type Output = Self;
    fn add(self, otro: Self) -> Self {
        Self(self.0 + otro.0)
    }
}

impl Sub for Centimos {
    type Output = Self;
    fn sub(self, otro: Self) -> Self {
        Self(self.0 - otro.0)
    }
}

impl Sum for Centimos {
    fn sum<I: Iterator<Item = Self>>(importes: I) -> Self {
        importes.fold(Self::CERO, Add::add)
    }
}

impl FromSql for Centimos {
    fn column_result(valor: ValueRef<'_>) -> FromSqlResult<Self> {
        i64::column_result(valor).map(Self)
    }
}

impl ToSql for Centimos {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        self.0.to_sql()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lee_importes_como_se_escriben_y_rechaza_los_ambiguos() {
        for (texto, centimos) in [
            ("40", 4000),
            (" 40.5 ", 4050),
            ("40,50", 4050),
            ("0.05", 5),
            ("0", 0),
            ("-3", -300),
            ("999999.99", 99_999_999),
        ] {
            assert_eq!(Centimos::leer(texto), Some(Centimos(centimos)), "{texto:?}");
        }
        for malo in [
            "", "-", ".", "40.", ".5", "1,000", "10.555", "1e3", "+4", "--4", "4 0", "S/40",
            "1000000", "٤",
        ] {
            assert_eq!(Centimos::leer(malo), None, "{malo:?}");
        }
    }

    #[test]
    fn muestra_los_centimos_solo_cuando_los_hay() {
        assert_eq!(Centimos(4000).to_string(), "S/40");
        assert_eq!(Centimos(3950).to_string(), "S/39.50");
        assert_eq!(Centimos(5).to_string(), "S/0.05");
        assert_eq!(Centimos::CERO.to_string(), "S/0");
        assert_eq!(Centimos(99_999).to_string(), "S/999.99");
        assert_eq!(Centimos(100_000).to_string(), "S/1,000");
        assert_eq!(Centimos(123_456_789).to_string(), "S/1,234,567.89");
        assert_eq!(Centimos(-1_090_050).to_string(), "S/-10,900.50");
        // What goes into a form has to be readable by `leer`.
        assert_eq!(Centimos(100_000).numero(), "1000");
    }
}
