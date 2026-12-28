# Cancha de los Fieles

Sistema web local para separar horarios en tres canchas. Un solo programa, una base SQLite, sin internet ni servicios externos. Se usa desde la laptop donde corre y desde cualquier celular conectado al mismo Wi-Fi.

## Ejecutar

Requisito para compilar: Rust 1.100.1 (`rust-toolchain.toml` lo selecciona) y un compilador de C para SQLite.

```bash
cargo build --release
./target/release/cancha-fieles
```

Al iniciar, el programa crea la base si no existe y muestra las direcciones:

```
listening on http://localhost:3300
from a phone on the same Wi-Fi: http://192.168.1.20:3300
```

Si el celular no abre la página, permite el puerto 3300 en el firewall de la laptop. Conviene reservar una IP fija para la laptop en el router, así la dirección no cambia.

Para entrar hace falta un usuario. Créalo antes del primer uso (ver [Usuarios](#usuarios)).

El ejecutable es autónomo: incluye estilos, fuentes y scripts. Los datos se guardan en `datos/`, dentro de la carpeta desde la que se ejecuta.

## Usuarios

Se administran desde la terminal de la laptop, en la carpeta del proyecto. Se puede hacer con el sistema abierto.

```bash
./target/release/cancha-fieles usuario guardar NOMBRE   # crea el usuario o cambia su clave
./target/release/cancha-fieles usuario listar
./target/release/cancha-fieles usuario quitar NOMBRE
```

- La clave se pide dos veces, no se ve al escribirla y necesita 8 caracteres o más.
- Todos los usuarios pueden hacer lo mismo. No hay roles.
- La sesión dura 24 horas. Reiniciar el programa las cierra todas.
- Cambiar la clave de un usuario, o quitarlo, cierra sus sesiones en el momento.
- Cinco intentos fallidos bloquean ese dispositivo por 15 minutos.

**Seguridad:** en la red local el sistema usa `http`, así que las claves viajan sin cifrar por el Wi-Fi. Usa una red privada, no la de clientes, una clave que no se use en otro lado, y no publiques el puerto en internet.

### Agregar al celular

Abre la dirección y elige "Agregar a pantalla de inicio". En iPhone se abre a pantalla completa. En Android, por usar `http` en la red local, Chrome crea un acceso directo que conserva la barra del navegador; para instalarla como app haría falta HTTPS.

## Configuración

Variables de entorno, todas opcionales:

| Variable | Valor por defecto | Uso |
|---|---|---|
| `CANCHA_DIRECCION` | `0.0.0.0:3300` | `127.0.0.1:3300` limita el acceso a la laptop |
| `CANCHA_PROXY` | `false` | `true` si se publica detrás de un proxy HTTPS en la misma máquina |
| `CANCHA_BASE` | `datos/canchas.db` | Archivo SQLite |
| `CANCHA_RESPALDOS` | `datos/respaldos` | Carpeta de copias |
| `RUST_LOG` | `info` | Nivel de registro |

## Copias de seguridad

El programa guarda una copia por día (`canchas-AAAA-MM-DD.db`) y conserva las últimas 30. También copia la base antes de cada migración. Están en el mismo disco: copia la carpeta a un USB o a la nube con regularidad.

Para restaurar, detén el programa (Ctrl+C), mueve a otra carpeta `canchas.db`, `canchas.db-wal` y `canchas.db-shm`, y copia el respaldo elegido como `datos/canchas.db`.

## Reglas

- Horario de 6:00 am a 12:00 am, en bloques de 30 minutos. La noche empieza a las 6:00 pm.
- Dos separaciones activas no pueden cruzarse en la misma cancha.
- No se crean separaciones en fechas pasadas.
- La repetición semanal crea una separación por fecha, hasta un año. Si una sola está ocupada, no se registra ninguna y se muestran los cruces.
- Modificar cambia solo esa fecha. Cancelar permite elegir esa fecha, o esa y las siguientes.
- Cancelar conserva el registro, con sus pagos, y libera el horario.
- Si dos personas editan la misma separación, la segunda recibe un aviso y no pisa el cambio.

## Precios

| Horario | Por hora | Por bloque de 30 minutos |
|---|---|---|
| Hasta las 6:00 pm | S/40 | S/20 |
| Desde las 6:00 pm | S/50 | S/25 |

- Cuenta el horario reservado, no el momento en que se registra. Si cruza las 6:00 pm, cada tramo paga su tarifa: de 5:00 a 7:00 pm son S/90.
- El precio se guarda en cada separación. Cambiar la tarifa más adelante no lo modifica.
- Las tarifas están fijas en `src/reservas/tarifa.rs`. No hay pantalla para cambiarlas.
- Al modificar fecha u horario, el precio se recalcula y se muestra antes de guardar. Cambiar solo la cancha, el responsable o las observaciones lo conserva.

## Pagos

Si el cliente paga al separar, marca el método en "¿Ya pagó?" y escribe el importe: se guarda todo junto. Para un pago posterior, toca la separación y elige "Registrar pago": importe, método (efectivo, Yape o transferencia) y una observación opcional. El encargado registra a mano lo que recibió; el sistema no consulta a Yape ni a los bancos.

- Se aceptan varios pagos por separación, hasta completar el precio. Nunca por encima del saldo.
- **Pendiente** es sin pagos, **parcial** es pagado en parte y **pagado** es completo. En la programación, cada separación lleva una etiqueta con lo que falta pagar: roja si no pagó nada, amarilla si pagó una parte y verde cuando está pagada.
- Los pagos no se editan ni se borran.
- Si un horario nuevo cuesta menos que lo ya pagado, no se guarda.
- Una separación cancelada conserva sus pagos y no admite más. Aparece al final de la vista de su día, en "Canceladas con pagos". El sistema no da ese dinero por devuelto.

### Limitaciones conocidas

- Un pago mal registrado no se puede corregir desde el sistema. Conviene anotarlo en las observaciones de la separación.
- No hay devoluciones: tampoco se puede pasar a un horario más barato que lo pagado.
- En la repetición semanal, cada fecha tiene su precio y sus pagos. No hay un pago único para toda la serie: el que se registra al separar queda en la primera fecha.
- No queda guardado qué usuario registró cada pago.
- En la vista de semana, los bloques de 30 minutos solo muestran el color y el símbolo; lo que falta pagar está en la vista de día y en el detalle.

## Cierre diario

La entrada "Cierre" muestra una fecha y deja tres cosas separadas:

- **Total recibido:** los pagos registrados ese día, de cualquier separación, por método. Un adelanto del sábado cuenta el sábado, aunque se juegue el domingo.
- **Separaciones para este día:** cuántas hay programadas, atendidas, por atender y canceladas, cuánto valen, cuánto se pagó de ellas en cualquier fecha y cuánto falta. Las canceladas no suman valor ni saldo; si tuvieron pagos, ese dinero sigue contando como recibido en su día.
- **Pendientes de cobro:** los de esa fecha y, aparte, los de fechas anteriores. Al tocarlos se abre la lista con precio, pagado y saldo.

**Atendida** se marca a mano, con un toque en la lista del cierre o desde el detalle, a partir de la fecha de la separación. No depende de la hora ni del pago. La marca se puede quitar. Una atendida no se cancela sin quitar antes la marca, y moverla a otra fecha la quita.

**Cerrar jornada** guarda una fotografía de las cifras, después de mostrarlas para confirmar. Se puede cerrar hoy o una fecha pasada, una sola vez. El cierre no se edita ni se borra, y no bloquea nada: se puede seguir cobrando y modificando. Si después hay pagos o cambios de esa fecha, el cierre conserva sus cifras y avisa qué cambió.

**Historial** lista los cierres por mes. Cada uno indica si tuvo movimientos posteriores.

### Límites del cierre

- No se puede reabrir ni repetir. Conviene cerrar al terminar el día.
- No es un arqueo de caja: no compara con el dinero contado ni con Yape o los bancos.
- La lista de pendientes anteriores muestra los 100 más recientes; el total los cuenta todos.
- No queda guardado qué usuario cerró.

## Migraciones

El programa actualiza la base al iniciar, después de guardar una copia `antes-de-migrar-NNN.db` en la carpeta de respaldos. Cada migración se aplica completa o no se aplica, y una sola vez.

| Migración | Contenido |
|---|---|
| `001_inicial.sql` | Canchas y separaciones |
| `002_usuarios.sql` | Usuarios |
| `003_pagos.sql` | Precio de cada separación e historial de pagos |
| `004_cierres.sql` | Marca de atendida, cierres diarios e índices por fecha |

La 003 calcula el precio de las separaciones que ya existían, incluidas las canceladas, según su horario. No cambia ningún otro dato y no crea pagos. La 004 solo agrega: ninguna separación anterior queda como atendida. Una versión anterior del programa no abre una base ya migrada.

## Publicar en internet

En un VPS con HTTPS, con un solo comando: [deploy/README.md](deploy/README.md).

## Desarrollo

```bash
cargo run          # en modo debug, CSS y JS se leen del disco
cargo test
cargo clippy --all-targets -- -D warnings
```

Las pruebas usan bases temporales, nunca `datos/`. Cubren tarifas, pagos, solicitudes simultáneas, cambios de horario con pagos, cancelaciones, reglas de la base, las migraciones desde las entregas anteriores y los cierres (día de cada pago, medianoche de Lima, fotografía, movimientos posteriores y reinicio). Lo que depende del navegador (panel, precio en vivo, tamaños de pantalla) se revisa a mano.

| Ruta | Contenido |
|---|---|
| `migrations/` | Esquema SQL versionado con `PRAGMA user_version` |
| `src/app.rs` | Rutas, cabeceras y estado |
| `src/acceso/` | Usuarios, ingreso, sesiones y órdenes de consola |
| `src/reservas/` | Validación, tarifa, SQL, handlers y vistas del panel |
| `src/pagos/` | Registro e historial de pagos, saldo y estado |
| `src/cierre/` | Resumen del día, cierres, historial y pendientes de cobro |
| `src/dinero.rs` | Importes en céntimos enteros |
| `src/programacion/` | Vista de día y de semana |
| `src/plantillas/` | Documento base y datos de la petición HTMX |
| `src/tiempo.rs` | Fechas, horas y zona `America/Lima` |
| `public/` | CSS, JavaScript, fuente e íconos, sin paso de compilación |
| `tests/http/` | Pruebas de la aplicación completa por HTTP |

Decisiones y propuestas futuras: [docs/decisiones.md](docs/decisiones.md).

Terceros: [htmx](https://htmx.org) 2.0.11 (0BSD) y la fuente [Archivo](https://github.com/Omnibus-Type/Archivo) (OFL 1.1).
