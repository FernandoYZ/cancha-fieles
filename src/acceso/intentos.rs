//! Failed-login limit per device address: 5 failures in 15 minutes.

use std::{
    collections::HashMap,
    net::IpAddr,
    sync::Arc,
    time::{Duration, Instant},
};

use tokio::sync::{Mutex, MutexGuard};

const MAXIMO: usize = 5;
const VENTANA: Duration = Duration::from_secs(15 * 60);

#[derive(Debug, Clone, Default)]
pub(super) struct Intentos(Arc<Mutex<Registro>>);

impl Intentos {
    /// Waits for the turn to log in. Holding it until the result is recorded
    /// keeps simultaneous attempts from all passing the check first.
    pub(super) async fn turno(&self) -> MutexGuard<'_, Registro> {
        self.0.lock().await
    }
}

/// Recent failures of each address: when, and for which user name.
#[derive(Debug, Default)]
pub(super) struct Registro(HashMap<IpAddr, Vec<(Instant, String)>>);

impl Registro {
    pub(super) fn bloqueada(&mut self, ip: IpAddr, ahora: Instant) -> bool {
        self.0.retain(|_, fallos| {
            fallos.retain(|(t, _)| ahora.duration_since(*t) < VENTANA);
            !fallos.is_empty()
        });
        self.0.get(&ip).is_some_and(|f| f.len() >= MAXIMO)
    }

    pub(super) fn fallo(&mut self, ip: IpAddr, usuario: &str, ahora: Instant) {
        let fallos = self.0.entry(ip).or_default();
        fallos.push((ahora, usuario.to_lowercase()));
    }

    /// Forgets the failures for this user only: logging in with one's own
    /// account must not allow more guesses against another.
    pub(super) fn exito(&mut self, ip: IpAddr, usuario: &str) {
        let usuario = usuario.to_lowercase();
        if let Some(fallos) = self.0.get_mut(&ip) {
            fallos.retain(|(_, nombre)| *nombre != usuario);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{net::IpAddr, time::Instant};

    use super::{MAXIMO, Registro, VENTANA};

    #[test]
    fn bloquea_por_direccion_hasta_que_pasan_15_minutos() {
        let (a, b) = (IpAddr::from([10, 0, 0, 1]), IpAddr::from([10, 0, 0, 2]));
        let ahora = Instant::now();
        let mut registro = Registro::default();
        for _ in 0..MAXIMO {
            assert!(!registro.bloqueada(a, ahora));
            registro.fallo(a, "ana", ahora);
        }
        assert!(registro.bloqueada(a, ahora));
        assert!(!registro.bloqueada(b, ahora), "other device");
        assert!(!registro.bloqueada(a, ahora + VENTANA));
    }

    #[test]
    fn entrar_solo_olvida_los_fallos_del_mismo_usuario() {
        let ip = IpAddr::from([10, 0, 0, 1]);
        let ahora = Instant::now();
        let mut registro = Registro::default();
        for _ in 0..MAXIMO {
            registro.fallo(ip, "Ana", ahora);
        }
        registro.exito(ip, "luis");
        assert!(registro.bloqueada(ip, ahora));
        registro.exito(ip, "ana");
        assert!(!registro.bloqueada(ip, ahora));
    }
}
