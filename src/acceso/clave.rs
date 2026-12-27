//! Argon2id password hashes in PHC format.

use std::sync::LazyLock;

use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};

/// Verified when the user does not exist, so both failures take the same time.
pub(super) static SENUELO: LazyLock<String> = LazyLock::new(|| cifrar(""));

pub(super) fn cifrar(clave: &str) -> String {
    let mut sal = [0; 16];
    getrandom::fill(&mut sal).expect("operating system random generator");
    let sal = SaltString::encode_b64(&sal).expect("16 bytes is a valid salt length");
    Argon2::default()
        .hash_password(clave.as_bytes(), &sal)
        .expect("default Argon2 parameters are valid")
        .to_string()
}

pub(super) fn verificar(clave: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|hash| {
        Argon2::default()
            .verify_password(clave.as_bytes(), &hash)
            .is_ok()
    })
}

#[cfg(test)]
mod tests {
    use super::{cifrar, verificar};

    #[test]
    fn solo_la_misma_clave_coincide_y_el_hash_no_se_repite() {
        let hash = cifrar("secreta");
        assert!(hash.starts_with("$argon2id$"), "{hash}");
        assert!(verificar("secreta", &hash));
        assert!(!verificar("Secreta", &hash));
        assert!(!verificar("", &hash));
        assert!(!verificar("secreta", "secreta"), "not a hash");
        assert_ne!(hash, cifrar("secreta"), "random salt");
    }
}
