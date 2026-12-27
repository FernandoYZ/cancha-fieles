//! `cancha-fieles usuario ...`: the only way to create, change or remove
//! users, for whoever has access to the computer.

use std::io::{self, IsTerminal};

use tokio_rusqlite::Connection;

use super::{clave, repositorio};
use crate::tiempo;

const MINIMO_CLAVE: usize = 8;
const MAXIMO_NOMBRE: usize = 40;

const USO: &str = "Uso:
  cancha-fieles                           inicia el sistema
  cancha-fieles usuario listar            muestra los usuarios
  cancha-fieles usuario guardar NOMBRE    crea un usuario o cambia su clave
  cancha-fieles usuario quitar NOMBRE     quita un usuario";

/// Messages are for the person at the console, so they are in Spanish.
#[derive(Debug, thiserror::Error)]
pub enum ConsolaError {
    #[error("{USO}")]
    Uso,
    #[error("El nombre debe tener entre 1 y {MAXIMO_NOMBRE} caracteres.")]
    Nombre,
    #[error("La clave debe tener al menos {MINIMO_CLAVE} caracteres.")]
    ClaveCorta,
    #[error("Las claves no coinciden. No se guardó nada.")]
    ClavesDistintas,
    #[error("No existe el usuario {0}.")]
    NoExiste(String),
    #[error("No se pudo leer la clave: {0}")]
    Lectura(#[from] io::Error),
    #[error("Base de datos: {0}")]
    Base(#[from] tokio_rusqlite::Error),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Orden {
    Listar,
    Guardar(String),
    Quitar(String),
}

impl Orden {
    /// Reads the arguments after the program name.
    ///
    /// # Errors
    ///
    /// Fails with the usage text, or when the user name is not valid.
    pub fn leer(argumentos: &[String]) -> Result<Self, ConsolaError> {
        let partes: Vec<&str> = argumentos.iter().map(String::as_str).collect();
        match partes[..] {
            ["usuario", "listar"] => Ok(Self::Listar),
            ["usuario", "guardar", nombre] => Ok(Self::Guardar(validar_nombre(nombre)?)),
            ["usuario", "quitar", nombre] => Ok(Self::Quitar(validar_nombre(nombre)?)),
            _ => Err(ConsolaError::Uso),
        }
    }

    /// Runs the order and returns the text to show.
    ///
    /// # Errors
    ///
    /// Fails when the password is not accepted, the user to remove does not
    /// exist or the database cannot be written.
    pub async fn ejecutar(self, db: &Connection) -> Result<String, ConsolaError> {
        match self {
            Self::Listar => {
                let nombres = db.call(|c| repositorio::nombres(c)).await?;
                Ok(if nombres.is_empty() {
                    "Todavía no hay usuarios.".to_owned()
                } else {
                    nombres.join("\n")
                })
            }
            Self::Guardar(nombre) => {
                let clave = pedir_clave()?;
                guardar(db, &nombre, &clave).await
            }
            Self::Quitar(nombre) => {
                let buscado = nombre.clone();
                if db.call(move |c| repositorio::quitar(c, &buscado)).await? {
                    Ok(format!("Se quitó el usuario {nombre}."))
                } else {
                    Err(ConsolaError::NoExiste(nombre))
                }
            }
        }
    }
}

/// # Errors
///
/// Fails when the database cannot be read.
pub async fn hay_usuarios(db: &Connection) -> Result<bool, tokio_rusqlite::Error> {
    Ok(!db.call(|c| repositorio::nombres(c)).await?.is_empty())
}

/// Creates a user or changes their password, which closes their sessions.
///
/// # Errors
///
/// Fails when the name or the password is not accepted, or the database
/// cannot be written.
pub async fn guardar(db: &Connection, nombre: &str, clave: &str) -> Result<String, ConsolaError> {
    let nombre = validar_nombre(nombre)?;
    if clave.chars().count() < MINIMO_CLAVE {
        return Err(ConsolaError::ClaveCorta);
    }
    let hash = clave::cifrar(clave);
    let (buscado, ahora) = (nombre.clone(), tiempo::ahora());
    let existia = db
        .call(move |c| {
            let existia = repositorio::por_nombre(c, &buscado)?.is_some();
            repositorio::guardar(c, &buscado, &hash, ahora)?;
            Ok::<_, tokio_rusqlite::rusqlite::Error>(existia)
        })
        .await?;
    Ok(if existia {
        format!("Se cambió la clave de {nombre}.")
    } else {
        format!("Se creó el usuario {nombre}.")
    })
}

fn validar_nombre(nombre: &str) -> Result<String, ConsolaError> {
    let nombre = nombre.trim();
    if (1..=MAXIMO_NOMBRE).contains(&nombre.chars().count()) {
        Ok(nombre.to_owned())
    } else {
        Err(ConsolaError::Nombre)
    }
}

/// Asked twice without showing it; from a pipe, one line is read.
fn pedir_clave() -> Result<String, ConsolaError> {
    if !io::stdin().is_terminal() {
        let mut linea = String::new();
        io::stdin().read_line(&mut linea)?;
        return Ok(linea.trim_end_matches(['\r', '\n']).to_owned());
    }
    let clave = rpassword::prompt_password("Clave (no se ve al escribir): ")?;
    if rpassword::prompt_password("Repite la clave: ")? != clave {
        return Err(ConsolaError::ClavesDistintas);
    }
    Ok(clave)
}

#[cfg(test)]
mod tests {
    use super::{ConsolaError, Orden};

    fn leer(texto: &str) -> Result<Orden, ConsolaError> {
        Orden::leer(&texto.split(' ').map(str::to_owned).collect::<Vec<_>>())
    }

    #[test]
    fn reconoce_las_ordenes_y_explica_el_uso_en_las_demas() {
        assert_eq!(leer("usuario listar").unwrap(), Orden::Listar);
        assert_eq!(
            leer("usuario guardar ana").unwrap(),
            Orden::Guardar("ana".into())
        );
        assert_eq!(
            leer("usuario quitar ana").unwrap(),
            Orden::Quitar("ana".into())
        );
        for otra in ["usuario", "usuario guardar", "usuario quitar a b", "ayuda"] {
            assert!(matches!(leer(otra), Err(ConsolaError::Uso)), "{otra}");
        }
        let largo = format!("usuario guardar {}", "a".repeat(41));
        assert!(matches!(leer(&largo), Err(ConsolaError::Nombre)));
    }
}
