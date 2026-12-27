//! Session token: `user.expiry.signature`, with nothing stored on the server.

use std::{fmt, sync::Arc};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, Mac};
use sha2::Sha256;

pub(super) const COOKIE: &str = "cancha_sesion";
pub(super) const DURACION_SEGUNDOS: i64 = 24 * 60 * 60;

/// Token as it came in the cookie, not trusted until [`Llave::valida`].
pub(super) struct Token {
    pub(super) id_usuario: i64,
    vence: i64,
    firma: Vec<u8>,
}

impl Token {
    pub(super) fn leer(texto: &str) -> Option<Self> {
        let mut partes = texto.splitn(3, '.');
        Some(Self {
            id_usuario: partes.next()?.parse().ok()?,
            vence: partes.next()?.parse().ok()?,
            firma: URL_SAFE_NO_PAD.decode(partes.next()?).ok()?,
        })
    }
}

/// Signing key, different on each start of the server.
#[derive(Clone)]
pub(super) struct Llave(Arc<[u8; 32]>);

impl fmt::Debug for Llave {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Llave(..)")
    }
}

impl Llave {
    pub(super) fn aleatoria() -> Self {
        let mut bytes = [0; 32];
        getrandom::fill(&mut bytes).expect("operating system random generator");
        Self(Arc::new(bytes))
    }

    /// The password hash is part of what is signed, so a new password
    /// invalidates the sessions opened with the old one.
    fn mac(&self, id_usuario: i64, vence: i64, hash: &str) -> Hmac<Sha256> {
        let mut mac = Hmac::<Sha256>::new_from_slice(self.0.as_slice())
            .expect("HMAC accepts keys of any length");
        mac.update(format!("{id_usuario}.{vence}.{hash}").as_bytes());
        mac
    }

    /// Token valid for [`DURACION_SEGUNDOS`] from `ahora` (Unix seconds).
    pub(super) fn firmar(&self, id_usuario: i64, hash: &str, ahora: i64) -> String {
        let vence = ahora + DURACION_SEGUNDOS;
        let firma = self.mac(id_usuario, vence, hash).finalize().into_bytes();
        format!("{id_usuario}.{vence}.{}", URL_SAFE_NO_PAD.encode(firma))
    }

    pub(super) fn valida(&self, token: &Token, hash: &str, ahora: i64) -> bool {
        ahora < token.vence
            && self
                .mac(token.id_usuario, token.vence, hash)
                .verify_slice(&token.firma)
                .is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::{DURACION_SEGUNDOS, Llave, Token};

    const AHORA: i64 = 1_800_000_000;

    fn valida(llave: &Llave, texto: &str, hash: &str, ahora: i64) -> bool {
        Token::leer(texto).is_some_and(|t| llave.valida(&t, hash, ahora))
    }

    #[test]
    fn la_sesion_vale_hasta_que_vence_o_cambia_la_clave() {
        let llave = Llave::aleatoria();
        let texto = llave.firmar(7, "hash", AHORA);
        assert!(valida(&llave, &texto, "hash", AHORA));
        assert!(valida(
            &llave,
            &texto,
            "hash",
            AHORA + DURACION_SEGUNDOS - 1
        ));
        assert!(!valida(&llave, &texto, "hash", AHORA + DURACION_SEGUNDOS));
        assert!(!valida(&llave, &texto, "otro", AHORA), "new password");
        assert!(
            !valida(&Llave::aleatoria(), &texto, "hash", AHORA),
            "restart"
        );
    }

    #[test]
    fn un_token_alterado_se_rechaza() {
        let llave = Llave::aleatoria();
        let texto = llave.firmar(7, "hash", AHORA);
        let (_, resto) = texto.split_once('.').unwrap();
        assert!(
            !valida(&llave, &format!("8.{resto}"), "hash", AHORA),
            "user"
        );
        let firma = texto.rsplit('.').next().unwrap();
        let eterno = format!("7.9999999999.{firma}");
        assert!(!valida(&llave, &eterno, "hash", AHORA), "expiry");
        for basura in ["", "7", "7.1", "7.9999999999.", "a.b.c", "..."] {
            assert!(!valida(&llave, basura, "hash", AHORA), "{basura}");
        }
    }
}
