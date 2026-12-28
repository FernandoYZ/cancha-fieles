# Decisiones

## Tomado de `cnsv-kiosco`

- Axum, Maud y SQLite con una sola conexión en WAL y transacciones `IMMEDIATE`.
- Módulos por funcionalidad, sin ORM ni traits de repositorio.
- Ingreso con usuario y clave: Argon2id, sesión de 24 horas en una cookie firmada, límite de 5 fallos en 15 minutos.
- Archivos embebidos con URL según su contenido, respuestas dinámicas `no-store`, copias diarias con `VACUUM INTO` y apagado ordenado.

## Distinto de `cnsv-kiosco`

| Tema | Kiosco | Aquí |
|---|---|---|
| Navegación | Router propio en `app.js` (unas 820 líneas) | HTMX; `app.js` solo cubre panel, avisos, scroll, gestos y la hora tocada |
| Estilos | Tailwind | CSS directo, sin herramientas |
| Edición simultánea | La última gana | Columna `version`: se avisa y no se pisa |
| Usuarios | Se editan en la base | Orden `cancha-fieles usuario` |
| Permisos | `puede_editar` | Ninguno: todos pueden lo mismo |
| Cambio de clave | Las sesiones siguen | Cierra las sesiones: el hash forma parte de la firma |
| CSRF | Token en cada formulario | Cabecera `Origin` y cookie `SameSite=Lax` |
| IP del límite de intentos | `X-Forwarded-For`, por el proxy | Igual con `CANCHA_PROXY=true`; en la red local, la de la conexión, porque la cabecera se puede falsificar |
| Zona horaria | La del sistema operativo | Lima fija (UTC-5, sin horario de verano) |

## Modelo de datos

- **Horas en minutos desde medianoche** (`360` = 6:00 am, `1440` = 12:00 am del cierre). Los bloques y los cruces son comparaciones de enteros, y el cierre no necesita pasar al día siguiente.
- **Cruces en dos niveles:** el servidor consulta dentro de la transacción para explicar qué está ocupado; los triggers de SQLite rechazan cualquier otro camino.
- **Repetición sin tabla de reglas:** una fila por fecha, unidas por `serie_id`. La disponibilidad se calcula igual para todas.

## Precios y pagos

- **Céntimos enteros** (`S/40` = `4000`) en la base y en el programa, sin punto flotante.
- **El precio se guarda; el saldo y el estado no.** Se calculan siempre con la suma de `pagos`, así no pueden quedar desactualizados.
- **La migración 003 repite la tarifa en SQL** para poner precio a las separaciones que ya existían. Es una foto de la tarifa de esa versión: no se edita si la tarifa cambia. Una prueba compara todos los horarios posibles con `tarifa::precio`.
- **Reglas en dos niveles**, como los cruces: el servidor valida dentro de la transacción para explicar el problema, y los triggers rechazan pagos por encima del precio, pagos en canceladas y cualquier edición o borrado de un pago.
- **Pago enviado dos veces:** el formulario lleva cuántos pagos tenía el historial (`pagos_vistos`). Si ya hay otro, se muestra el saldo actual y se pide revisar. Importa porque un pago duplicado no se podría borrar.
- **Precio visto antes de guardar:** al modificar, el formulario lleva el precio que estaba en pantalla (`precio_visto`). Solo se compara con el calculado; nunca se guarda lo que manda el navegador.
- **El estado de pago es una etiqueta clara sobre la tarjeta**, no un color de tarjeta: ese color ya identifica la cancha. El símbolo y la palabra acompañan al color. Antes era solo un círculo y no se distinguía sin abrir la separación.
- **Las canceladas con pagos se listan al final de su día.** Sin eso no habría forma de llegar a ellas.
- **Una cancelada no muestra saldo:** el negocio no definió si se sigue debiendo.

## Cierre diario

- **La recaudación sale de `pagos` por `fecha_pago`**, nunca por la fecha de la separación. Todas las marcas de tiempo llevan la hora de Lima (`-05:00`), así que un día es el rango de texto entre su fecha y la siguiente, y usa un índice.
- **"Atendida" es una columna (`atendida_at`), no un tercer `estado`.** Una atendida sigue ocupando su horario y aceptando pagos, igual que cualquier activa. Un estado nuevo obligaba a reconstruir la tabla con datos reales y a cambiar cada consulta y trigger que pregunta por `activa`.
- **La fotografía no es una fuente de datos:** solo se muestra y se compara. Los triggers rechazan editarla, borrarla o repetir la fecha.
- **Dos columnas más que las pedidas:** `valor_reservas`, para conservar todas las cifras que se vieron al confirmar, y `ultimo_pago_id`, para saber con exactitud qué pagos llegaron después. La hora tiene precisión de segundos y no alcanza.
- **Los movimientos posteriores se calculan** al comparar la fotografía con las cifras actuales y buscar pagos con id mayor. No hay registro de auditoría: dos cambios que se compensan exactamente y no son pagos no se notan.
- **Cifras vistas antes de cerrar:** la confirmación lleva las cifras en pantalla (`visto`), como `pagos_vistos`. Si algo cambió, se muestran las nuevas y se pide confirmar otra vez, porque un cierre no se puede corregir.
- **Las canceladas cuentan en la fecha de la separación**, no en el día en que se cancelaron: ese día no se guarda.
- **Del kiosco** se tomó la estructura: selector de día, tarjetas de cifras y listas en dos columnas. Sin su botón de imprimir, que no se pidió.

## Interfaz

- **Fondo blanco, sin celdas.** Solo una línea tenue por hora, la noche con un tinte leve y las separaciones como tarjetas de color. Antes cada cancha se dibujaba como una cancha de fútbol; el cliente prefirió el fondo blanco.
- **Un color por cancha** (verde, azul, naranja) en la franja con su nombre, el marco, sus separaciones y el formulario. El nombre siempre acompaña al color.
- **El tiempo libre es un solo enlace por tramo**, no uno por cada media hora. `app.js` convierte el punto tocado en la hora de inicio; sin JavaScript se propone el comienzo del tramo.
- **En el celular, la vista y "Separar" están abajo**, al alcance del pulgar. La fecha ocupa el lugar del nombre del sistema, que queda en el ícono.

## Propuestas futuras (no implementadas)

- Anular un pago mal registrado, con motivo y sin borrarlo.
- Devoluciones, cuando el negocio defina su política.
- Guardar qué usuario registró, modificó o canceló cada separación, y cada pago.
- Modificar una serie completa. Hoy se cancela desde una fecha y se crea otra.
- Sugerir responsables ya usados al escribir.
- Pantalla para cambiar nombres de canchas u horario de atención.
- Reabrir un cierre, con motivo y conservando el anterior.
- Copia automática fuera del servidor.
