//! Static files of `public/`, embedded into the release binary.
//!
//! Pages link them through [`url`], which adds a content hash
//! (`/public/css/app.css?v=1a2b3c4d`). Those requests are cached for a year:
//! when the file changes, so does the URL.

use axum::{
    extract::{Path, RawQuery},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "public/"]
struct Archivos;

fn hash_corto(hash: &[u8; 32]) -> String {
    hash[..4].iter().map(|b| format!("{b:02x}")).collect()
}

/// Versioned URL of a file inside `public/` (for example `css/app.css`).
pub(crate) fn url(ruta: &str) -> String {
    match Archivos::get(ruta) {
        Some(archivo) => format!(
            "/public/{ruta}?v={}",
            hash_corto(&archivo.metadata.sha256_hash())
        ),
        None => format!("/public/{ruta}"),
    }
}

/// `GET /public/{*ruta}`
pub(crate) async fn servir(
    Path(ruta): Path<String>,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
) -> Response {
    let Some(archivo) = Archivos::get(&ruta) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let etag = format!("\"{}\"", hash_corto(&archivo.metadata.sha256_hash()));
    let cache = if query.is_some_and(|q| q.starts_with("v=")) {
        "public, max-age=31536000, immutable"
    } else {
        "public, max-age=3600"
    };
    let sin_cambios = headers
        .get(header::IF_NONE_MATCH)
        .is_some_and(|valor| valor.as_bytes() == etag.as_bytes());
    let comunes = [
        (header::ETAG, etag),
        (header::CACHE_CONTROL, cache.to_owned()),
    ];
    if sin_cambios {
        return (StatusCode::NOT_MODIFIED, comunes).into_response();
    }
    let tipo = archivo.metadata.mimetype().to_owned();
    (comunes, [(header::CONTENT_TYPE, tipo)], archivo.data).into_response()
}
