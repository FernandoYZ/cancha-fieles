# Login de Cancha de los Fieles
Objetivo: entrar con usuario y clave, como en `cnsv-kiosco`. Rama `feat/login`; pruebas con `cargo test`.

## Specs
- S1 "Solo será usuarios y claves, como cnsv-kiosco": sin roles ni permisos.
- S2 Toda pantalla y todo cambio exige sesión, salvo `/login`, `/logout`, `/salud` y `/public`. Una petición HTMX sin sesión lleva a `/login`.
- S3 Como en el kiosco: Argon2id; sesión de 24 horas en cookie firmada, `HttpOnly` y `SameSite=Lax`; reiniciar cierra las sesiones; "Usuario o contraseña incorrectos" sin revelar si el usuario existe; 5 fallos en 15 minutos por IP; salir solo por POST.
- S4 Supuestos: los usuarios se administran por consola (`usuario listar|guardar|quitar`); clave de 8 caracteres o más; quitar un usuario o cambiar su clave cierra sus sesiones.

## Tasks
- [x] T1 Usuarios, sesión, límite de intentos, consola y pantallas (S1-S4), inline

## Log
- L1 (2026-12-27) "ahora toca agregar un login. Solo será usuarios y claves, como cnsv-kiosco".
- Riesgo: ítem 2 (seguridad) e ítem 1 (migración aditiva de la base). Evidencia: 50 pruebas (16 unitarias, 34 HTTP); al quitar la protección fallan 4; la migración sobre una copia de la base real conserva las 1872 separaciones; recorrido en Chromium.
