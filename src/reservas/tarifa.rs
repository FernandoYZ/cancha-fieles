//! Price of a booking. This is the only place that knows the rates.

use crate::{
    dinero::Centimos,
    tiempo::{INTERVALO, NOCHE},
};

/// Per 30-minute slot: S/40 per hour until 18:00 and S/50 per hour afterwards.
const DIA: i64 = 20_00;
const NOCTURNA: i64 = 25_00;

/// Price of the time between two slots of the schedule, whatever the moment
/// it is booked. A booking across 18:00 pays each part at its own rate.
pub fn precio(inicio: u16, fin: u16) -> Centimos {
    let dia = fin.min(NOCHE).saturating_sub(inicio) / INTERVALO;
    let noche = fin.saturating_sub(inicio.max(NOCHE)) / INTERVALO;
    Centimos::new(i64::from(dia) * DIA + i64::from(noche) * NOCTURNA)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tiempo::leer_hora;

    #[test]
    fn cobra_cada_tramo_con_su_tarifa() {
        for (inicio, fin, soles) in [
            // Examples of the request.
            ("08:00", "09:00", 40),
            ("15:00", "17:00", 80),
            ("18:00", "19:00", 50),
            ("19:00", "21:00", 100),
            ("17:00", "19:00", 90),
            ("17:30", "18:30", 45),
            // Half hours on both sides of the change of rate.
            ("06:00", "06:30", 20),
            ("17:30", "18:00", 20),
            ("18:00", "18:30", 25),
            ("23:30", "24:00", 25),
            // Other lengths.
            ("09:00", "10:30", 60),
            ("15:00", "20:00", 220),
            ("06:00", "24:00", 780),
        ] {
            let (a, b) = (leer_hora(inicio).unwrap(), leer_hora(fin).unwrap());
            assert_eq!(precio(a, b), Centimos::new(soles * 100), "{inicio}-{fin}");
        }
    }
}
