//! The booking form as the browser sends it, and its validation.

use chrono::NaiveDate;
use serde::Deserialize;

use super::{
    modelo::{DatosReserva, Reserva},
    tarifa,
};
use crate::{
    dinero::Centimos,
    pagos::modelo::{Metodo, NuevoPago, leer_importe},
    tiempo::{self, APERTURA, CIERRE, INTERVALO},
};

const MAX_RESPONSABLE: usize = 80;
const MAX_OBSERVACIONES: usize = 500;
/// A weekly repetition covers at most one year.
const MAX_SEMANAS: i64 = 52;
/// Bookings further away than this are taken as a typing mistake in the year.
const MAX_DIAS_ADELANTE: i64 = 2 * 365;

/// Value of the payment method when a new booking is not paid yet.
pub(super) const SIN_PAGO: &str = "no";

/// Raw text of every field, so a rejected form is shown again as it was typed.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Formulario {
    pub cancha_id: String,
    pub fecha: String,
    pub hora_inicio: String,
    pub hora_fin: String,
    pub responsable: String,
    pub observaciones: String,
    /// Checkbox: present only when checked.
    pub repetir: Option<String>,
    pub repetir_hasta: String,
    /// Version of the booking being edited.
    pub version: String,
    /// New price on screen when the changes were sent, in cents. Only
    /// compared with the computed one, never stored.
    pub precio_visto: String,
    /// Payment received while booking: a method, or [`SIN_PAGO`].
    pub pago_metodo: String,
    pub pago_importe: String,
}

/// One message per field, plus one for the whole form.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Errores {
    pub general: Vec<String>,
    pub cancha: Option<&'static str>,
    pub fecha: Option<&'static str>,
    pub horario: Option<&'static str>,
    pub responsable: Option<&'static str>,
    pub observaciones: Option<&'static str>,
    pub repetir: Option<&'static str>,
    pub pago_metodo: Option<&'static str>,
    pub pago_importe: Option<String>,
}

impl Errores {
    pub fn general(mensaje: impl Into<String>) -> Self {
        Self {
            general: vec![mensaje.into()],
            ..Self::default()
        }
    }

    fn vacio(&self) -> bool {
        *self == Self::default()
    }
}

/// What the form says about the price of the time chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cotizacion {
    /// `None` until the time is valid.
    pub precio: Option<Centimos>,
    /// Current price and total paid, when changing a booking.
    pub actual: Option<(Centimos, Centimos)>,
}

/// A valid new booking and the dates it takes (one, or one per week).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NuevaReserva {
    pub datos: DatosReserva,
    pub fechas: Vec<NaiveDate>,
    /// Received with the booking; it counts for the first date.
    pub pago: Option<NuevoPago>,
}

impl Formulario {
    pub fn desde_reserva(r: &Reserva) -> Self {
        Self {
            cancha_id: r.cancha_id.to_string(),
            fecha: r.fecha.to_string(),
            hora_inicio: tiempo::hora_iso(r.inicio),
            hora_fin: tiempo::hora_iso(r.fin),
            responsable: r.responsable.clone(),
            observaciones: r.observaciones.clone(),
            version: r.version.to_string(),
            ..Self::default()
        }
    }

    /// Price of the time in the form; `actual` is the booking being changed.
    pub fn cotizar(&self, actual: Option<&Reserva>) -> Cotizacion {
        let horario = leer_horario(&self.hora_inicio, &self.hora_fin).ok();
        Cotizacion {
            precio: horario.map(|(inicio, fin)| match actual {
                // Without a valid date yet, only the time decides.
                Some(r) => {
                    let fecha = tiempo::leer_fecha(&self.fecha).unwrap_or(r.fecha);
                    r.precio_en(fecha, inicio, fin)
                }
                None => tarifa::precio(inicio, fin),
            }),
            actual: actual.map(|r| (r.precio, r.pagado)),
        }
    }

    /// Validates a new booking, including its weekly repetition.
    ///
    /// # Errors
    ///
    /// Returns every problem found, by field.
    pub fn validar_nueva(&self, hoy: NaiveDate) -> Result<NuevaReserva, Box<Errores>> {
        let datos = self.validar(hoy, None);
        let fechas = match tiempo::leer_fecha(&self.fecha) {
            Some(desde) if self.repetir.is_some() => semanas(desde, &self.repetir_hasta),
            Some(unica) => Ok(vec![unica]),
            // The date itself is already reported by `validar`.
            None => Ok(Vec::new()),
        };
        let pago = self.leer_pago();
        match (datos, fechas, pago) {
            (Ok(datos), Ok(fechas), Ok(pago)) => Ok(NuevaReserva {
                datos,
                fechas,
                pago,
            }),
            (datos, fechas, pago) => {
                let mut errores = datos.err().unwrap_or_default();
                errores.repetir = fechas.err();
                if let Err((metodo, importe)) = pago {
                    errores.pago_metodo = metodo;
                    errores.pago_importe = importe;
                }
                Err(errores)
            }
        }
    }

    /// Payment received while booking. The errors are those of the method and
    /// of the amount.
    fn leer_pago(&self) -> Result<Option<NuevoPago>, (Option<&'static str>, Option<String>)> {
        let sin_marcar = self.pago_metodo.is_empty() && self.pago_importe.trim().is_empty();
        if self.pago_metodo == SIN_PAGO || sin_marcar {
            return Ok(None);
        }
        let metodo = Metodo::leer(&self.pago_metodo).ok_or("Elige el método de pago.");
        let monto = leer_importe(&self.pago_importe)
            .map_err(str::to_owned)
            .and_then(|monto| match self.cotizar(None).precio {
                Some(precio) if monto > precio => {
                    Err(format!("El importe supera el precio, {precio}."))
                }
                _ => Ok(monto),
            });
        match (metodo, monto) {
            (Ok(metodo), Ok(monto)) => Ok(Some(NuevoPago {
                monto,
                metodo,
                observacion: String::new(),
            })),
            (metodo, monto) => Err((metodo.err(), monto.err())),
        }
    }

    /// Validates the changes to a booking. It may keep a past date, but not
    /// move to one.
    ///
    /// # Errors
    ///
    /// Returns every problem found, by field.
    pub fn validar_cambio(
        &self,
        hoy: NaiveDate,
        fecha_actual: NaiveDate,
    ) -> Result<DatosReserva, Box<Errores>> {
        self.validar(hoy, Some(fecha_actual))
    }

    fn validar(
        &self,
        hoy: NaiveDate,
        fecha_actual: Option<NaiveDate>,
    ) -> Result<DatosReserva, Box<Errores>> {
        let mut e = Errores::default();

        let cancha_id = self.cancha_id.parse::<i64>().ok();
        if cancha_id.is_none() {
            e.cancha = Some("Elige una cancha.");
        }

        let fecha = tiempo::leer_fecha(&self.fecha);
        e.fecha = match fecha {
            None => Some("Escribe una fecha válida."),
            Some(f) if Some(f) == fecha_actual => None,
            Some(f) if f < hoy => Some("Esa fecha ya pasó. Elige hoy o un día posterior."),
            Some(f) if f > tiempo::sumar_dias(hoy, MAX_DIAS_ADELANTE) => {
                Some("La fecha está a más de dos años. Revisa el año.")
            }
            Some(_) => None,
        };

        let horario = leer_horario(&self.hora_inicio, &self.hora_fin);
        e.horario = horario.err();

        let responsable = self.responsable.trim();
        if responsable.is_empty() {
            e.responsable = Some("Escribe el nombre de la persona o del grupo.");
        } else if responsable.chars().count() > MAX_RESPONSABLE {
            e.responsable = Some("El nombre admite hasta 80 caracteres.");
        }
        let observaciones = self.observaciones.trim();
        if observaciones.chars().count() > MAX_OBSERVACIONES {
            e.observaciones = Some("Las observaciones admiten hasta 500 caracteres.");
        }

        match (cancha_id, fecha, horario) {
            (Some(cancha_id), Some(fecha), Ok((inicio, fin))) if e.vacio() => Ok(DatosReserva {
                cancha_id,
                fecha,
                inicio,
                fin,
                responsable: responsable.to_owned(),
                observaciones: observaciones.to_owned(),
            }),
            _ => Err(Box::new(e)),
        }
    }
}

fn leer_horario(inicio: &str, fin: &str) -> Result<(u16, u16), &'static str> {
    let (Some(inicio), Some(fin)) = (tiempo::leer_hora(inicio), tiempo::leer_hora(fin)) else {
        return Err("Elige la hora de inicio y la de fin.");
    };
    if inicio % INTERVALO != 0 || fin % INTERVALO != 0 {
        return Err("Las horas van de 30 en 30 minutos.");
    }
    if fin <= inicio {
        return Err("La hora de fin debe ser posterior a la de inicio.");
    }
    if inicio < APERTURA || fin > CIERRE {
        return Err("El horario va de 6:00 am a 12:00 am.");
    }
    Ok((inicio, fin))
}

/// Same weekday, every week, up to and including `hasta`.
fn semanas(desde: NaiveDate, hasta: &str) -> Result<Vec<NaiveDate>, &'static str> {
    let Some(hasta) = tiempo::leer_fecha(hasta) else {
        return Err("Escribe hasta qué fecha se repite.");
    };
    let cantidad = (hasta - desde).num_days().div_euclid(7);
    if cantidad < 1 {
        return Err("Para repetir, elige una fecha al menos una semana después.");
    }
    if cantidad > MAX_SEMANAS {
        return Err("La repetición cubre como máximo un año.");
    }
    Ok((0..=cantidad)
        .map(|semana| tiempo::sumar_dias(desde, semana * 7))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fecha(texto: &str) -> NaiveDate {
        tiempo::leer_fecha(texto).unwrap()
    }

    fn valido() -> Formulario {
        Formulario {
            cancha_id: "1".into(),
            fecha: "2026-12-28".into(),
            hora_inicio: "09:00".into(),
            hora_fin: "10:30".into(),
            responsable: "  CRISTAL ".into(),
            ..Formulario::default()
        }
    }

    fn validar(f: &Formulario) -> Result<NuevaReserva, Box<Errores>> {
        f.validar_nueva(fecha("2026-12-27"))
    }

    #[test]
    fn acepta_una_reserva_valida_y_recorta_espacios() {
        let nueva = validar(&valido()).unwrap();
        assert_eq!(nueva.datos.responsable, "CRISTAL");
        assert_eq!((nueva.datos.inicio, nueva.datos.fin), (540, 630));
        assert_eq!(nueva.fechas, [fecha("2026-12-28")]);
    }

    #[test]
    fn rechaza_horarios_invalidos() {
        for (inicio, fin) in [
            ("10:00", "10:00"),
            ("10:00", "09:30"),
            ("09:15", "10:00"),
            ("09:00", "10:10"),
            ("05:30", "07:00"),
            ("23:30", "24:30"),
            ("", "10:00"),
            ("nueve", "10:00"),
        ] {
            let f = Formulario {
                hora_inicio: inicio.into(),
                hora_fin: fin.into(),
                ..valido()
            };
            assert!(validar(&f).unwrap_err().horario.is_some(), "{inicio}-{fin}");
        }
        for (inicio, fin) in [("06:00", "06:30"), ("23:30", "24:00"), ("06:00", "24:00")] {
            let f = Formulario {
                hora_inicio: inicio.into(),
                hora_fin: fin.into(),
                ..valido()
            };
            assert!(validar(&f).is_ok(), "{inicio}-{fin}");
        }
    }

    #[test]
    fn rechaza_fechas_invalidas_pasadas_o_lejanas() {
        for mala in ["", "2027-02-29", "28/12/2026", "2026-12-26", "2062-12-28"] {
            let f = Formulario {
                fecha: mala.into(),
                ..valido()
            };
            assert!(validar(&f).unwrap_err().fecha.is_some(), "{mala:?}");
        }
        let hoy = Formulario {
            fecha: "2026-12-27".into(),
            ..valido()
        };
        assert!(validar(&hoy).is_ok());
    }

    #[test]
    fn un_cambio_puede_conservar_su_fecha_pasada_pero_no_ir_a_otra() {
        let f = Formulario {
            fecha: "2026-12-20".into(),
            ..valido()
        };
        let hoy = fecha("2026-12-27");
        assert!(f.validar_cambio(hoy, fecha("2026-12-20")).is_ok());
        assert!(f.validar_cambio(hoy, fecha("2026-12-19")).is_err());
    }

    #[test]
    fn informa_todos_los_errores_a_la_vez() {
        let errores = validar(&Formulario {
            responsable: "   ".into(),
            repetir: Some("on".into()),
            ..Formulario::default()
        })
        .unwrap_err();
        assert!(errores.cancha.is_some() && errores.fecha.is_some());
        assert!(errores.horario.is_some() && errores.responsable.is_some());
    }

    #[test]
    fn la_repeticion_genera_el_mismo_dia_de_cada_semana() {
        let repetir = |hasta: &str| {
            validar(&Formulario {
                repetir: Some("on".into()),
                repetir_hasta: hasta.into(),
                ..valido()
            })
        };
        // Until a Thursday: the last Monday before it.
        assert_eq!(
            repetir("2027-01-14").unwrap().fechas,
            ["2026-12-28", "2027-01-04", "2027-01-11"].map(fecha)
        );
        assert_eq!(repetir("2027-12-27").unwrap().fechas.len(), 53);
        for mala in ["", "2026-12-20", "2027-01-03", "2028-01-03"] {
            assert!(repetir(mala).unwrap_err().repetir.is_some(), "{mala:?}");
        }
    }
}
