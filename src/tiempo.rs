//! Dates and times as the business uses them: Lima time, weeks from Monday
//! and a day split into 30-minute slots.

use chrono::{DateTime, Datelike, FixedOffset, NaiveDate, TimeDelta, Timelike, Utc};

/// Minutes in one slot of the schedule.
pub const INTERVALO: u16 = 30;
/// The schedule goes from 6:00 to midnight (minutes since midnight).
pub const APERTURA: u16 = 6 * 60;
pub const CIERRE: u16 = 24 * 60;
/// Night slots start at 18:00 (the blue rows of the original spreadsheet).
pub const NOCHE: u16 = 18 * 60;

const DIAS: [&str; 7] = [
    "lunes",
    "martes",
    "miércoles",
    "jueves",
    "viernes",
    "sábado",
    "domingo",
];
const DIAS_CORTOS: [&str; 7] = ["lun", "mar", "mié", "jue", "vie", "sáb", "dom"];
const MESES: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];

/// Current time in Lima, whatever the time zone of the computer. Peru has no
/// daylight saving time, so the offset is fixed.
pub fn ahora() -> DateTime<FixedOffset> {
    let lima = FixedOffset::west_opt(5 * 60 * 60).expect("5 hours is a valid offset");
    Utc::now().with_timezone(&lima)
}

/// Strict `YYYY-MM-DD`.
pub fn leer_fecha(texto: &str) -> Option<NaiveDate> {
    let fecha = NaiveDate::parse_from_str(texto, "%Y-%m-%d").ok()?;
    // chrono also accepts `2026-1-9`; only the stored format is valid here.
    (fecha.to_string() == texto).then_some(fecha)
}

/// The date in an address, or `otra` when it is missing, wrong or absurd.
pub fn leer_fecha_o(texto: &str, otra: NaiveDate) -> NaiveDate {
    leer_fecha(texto)
        .filter(|f| (2000..=2100).contains(&f.year()))
        .unwrap_or(otra)
}

/// Strict `HH:MM`, from `00:00` to `24:00`, to minutes since midnight.
pub fn leer_hora(texto: &str) -> Option<u16> {
    let (horas, minutos) = texto.split_once(':')?;
    let dos_digitos = |t: &str| t.len() == 2 && t.bytes().all(|b| b.is_ascii_digit());
    if !dos_digitos(horas) || !dos_digitos(minutos) {
        return None;
    }
    let (horas, minutos): (u16, u16) = (horas.parse().ok()?, minutos.parse().ok()?);
    let total = horas * 60 + minutos;
    (minutos < 60 && total <= CIERRE).then_some(total)
}

/// `HH:MM`, the inverse of [`leer_hora`].
pub fn hora_iso(minutos: u16) -> String {
    format!("{:02}:{:02}", minutos / 60, minutos % 60)
}

/// `9:00 am`, `12:30 pm`; midnight is `12:00 am`.
pub fn hora(minutos: u16) -> String {
    let horas = minutos / 60 % 24;
    let sufijo = if horas < 12 { "am" } else { "pm" };
    let doce = if horas.is_multiple_of(12) {
        12
    } else {
        horas % 12
    };
    format!("{doce}:{:02} {sufijo}", minutos % 60)
}

/// `9:00 a 10:30 am`, or `11:30 am a 12:30 pm` when it crosses noon.
pub fn rango(inicio: u16, fin: u16) -> String {
    let (desde, hasta) = (hora(inicio), hora(fin));
    // Midnight as the end reads better with both suffixes: `10:00 pm a 12:00 am`.
    let desde = match desde.split_once(' ') {
        Some((corta, sufijo)) if hasta.ends_with(sufijo) && fin < CIERRE => corta,
        _ => &desde,
    };
    format!("{desde} a {hasta}")
}

/// `30 min`, `2 h`, `3 h 30 min`.
pub fn duracion(minutos: u16) -> String {
    match (minutos / 60, minutos % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// Start of every slot between two times.
pub fn intervalos(desde: u16, hasta: u16) -> impl Iterator<Item = u16> {
    (desde..hasta).step_by(usize::from(INTERVALO))
}

/// Minutes since midnight, rounded down to 5: the precision of the line that
/// marks the current time.
pub fn minuto_actual(ahora: &DateTime<FixedOffset>) -> u16 {
    let minutos =
        u16::try_from(ahora.hour() * 60 + ahora.minute()).expect("a day has 1440 minutes");
    minutos - minutos % 5
}

pub fn lunes_de(fecha: NaiveDate) -> NaiveDate {
    sumar_dias(fecha, -i64::from(fecha.weekday().num_days_from_monday()))
}

/// Saturates at the calendar limits of `chrono` instead of panicking.
pub fn sumar_dias(fecha: NaiveDate, dias: i64) -> NaiveDate {
    fecha
        .checked_add_signed(TimeDelta::days(dias))
        .unwrap_or(fecha)
}

fn indice(fecha: NaiveDate) -> usize {
    fecha.weekday().num_days_from_monday() as usize
}

/// `lunes`.
pub fn dia(fecha: NaiveDate) -> &'static str {
    DIAS[indice(fecha)]
}

/// `lun`.
pub fn dia_corto(fecha: NaiveDate) -> &'static str {
    DIAS_CORTOS[indice(fecha)]
}

pub fn mes(fecha: NaiveDate) -> &'static str {
    MESES[fecha.month0() as usize]
}

/// `lun 4 ene`.
pub fn fecha_corta(fecha: NaiveDate) -> String {
    format!("{} {} {}", dia_corto(fecha), fecha.day(), &mes(fecha)[..3])
}

/// `ene 2027`.
pub fn mes_corto(fecha: NaiveDate) -> String {
    format!("{} {}", &mes(fecha)[..3], fecha.year())
}

/// `lunes 4 de enero de 2027`.
pub fn fecha_larga(fecha: NaiveDate) -> String {
    format!(
        "{} {} de {} de {}",
        DIAS[indice(fecha)],
        fecha.day(),
        mes(fecha),
        fecha.year()
    )
}

/// `10:10 am`.
pub fn hora_de(m: &DateTime<FixedOffset>) -> String {
    hora(u16::try_from(m.hour() * 60 + m.minute()).expect("a day has 1440 minutes"))
}

/// `dom 27 dic 2026, 10:10 am`.
pub fn momento(m: &DateTime<FixedOffset>) -> String {
    let fecha = m.date_naive();
    format!("{} {}, {}", fecha_corta(fecha), fecha.year(), hora_de(m))
}

/// The week that starts on a Monday, as [`periodo`] writes it.
pub fn semana(lunes: NaiveDate) -> String {
    periodo(lunes, sumar_dias(lunes, 6))
}

/// `4 al 10 ene 2027`, `30 nov al 6 dic 2026`, `28 dic 2026 al 3 ene 2027`, or
/// `4 ene 2027` when both dates are the same.
pub fn periodo(desde: NaiveDate, hasta: NaiveDate) -> String {
    let fin = format!("{} {} {}", hasta.day(), &mes(hasta)[..3], hasta.year());
    if desde == hasta {
        return fin;
    }
    let mut inicio = desde.day().to_string();
    if (desde.year(), desde.month()) != (hasta.year(), hasta.month()) {
        inicio = format!("{inicio} {}", &mes(desde)[..3]);
    }
    if desde.year() != hasta.year() {
        inicio = format!("{inicio} {}", desde.year());
    }
    format!("{inicio} al {fin}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fecha(texto: &str) -> NaiveDate {
        leer_fecha(texto).unwrap()
    }

    #[test]
    fn solo_acepta_fechas_reales_en_formato_iso() {
        assert!(leer_fecha("2028-02-29").is_some());
        for mala in [
            "",
            "2026-02-29",
            "2026-13-01",
            "2026-1-9",
            "27/12/2026",
            " 2026-12-27",
        ] {
            assert_eq!(leer_fecha(mala), None, "{mala:?}");
        }
    }

    #[test]
    fn lee_y_escribe_horas_hasta_medianoche() {
        assert_eq!(leer_hora("06:00"), Some(360));
        assert_eq!(leer_hora("24:00"), Some(1440));
        assert_eq!(hora_iso(1440), "24:00");
        for mala in ["", "6:00", "24:30", "09:60", "+9:00", "09:00:00", "99:99"] {
            assert_eq!(leer_hora(mala), None, "{mala:?}");
        }
        assert_eq!(rango(540, 630), "9:00 a 10:30 am");
        assert_eq!(rango(690, 750), "11:30 am a 12:30 pm");
        assert_eq!(rango(1320, 1440), "10:00 pm a 12:00 am");
        assert_eq!(rango(360, 1440), "6:00 am a 12:00 am");
        assert_eq!(hora(1440), "12:00 am");
        let noche = DateTime::parse_from_rfc3339("2027-01-04T21:05:09-05:00").unwrap();
        assert_eq!(momento(&noche), "lun 4 ene 2027, 9:05 pm");
        assert_eq!(
            [30, 120, 210].map(duracion),
            ["30 min", "2 h", "3 h 30 min"]
        );
    }

    #[test]
    fn la_semana_va_de_lunes_a_domingo_y_nombra_ambos_meses() {
        assert_eq!(lunes_de(fecha("2026-12-27")), fecha("2026-12-21"));
        assert_eq!(lunes_de(fecha("2026-12-28")), fecha("2026-12-28"));
        assert_eq!(semana(fecha("2027-01-04")), "4 al 10 ene 2027");
        assert_eq!(semana(fecha("2026-11-30")), "30 nov al 6 dic 2026");
        assert_eq!(semana(fecha("2026-12-28")), "28 dic 2026 al 3 ene 2027");
        let dia = fecha("2026-12-28");
        assert_eq!(periodo(dia, dia), "28 dic 2026");
        assert_eq!(
            periodo(fecha("2025-12-01"), dia),
            "1 dic 2025 al 28 dic 2026"
        );
    }
}
