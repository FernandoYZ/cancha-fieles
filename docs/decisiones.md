# Decisiones

## Tomado de `cnsv-kiosco`

- Axum, Maud y SQLite con una sola conexión en WAL y transacciones `IMMEDIATE`.
- Módulos por funcionalidad, sin ORM ni traits de repositorio.
- Archivos embebidos con URL según su contenido, respuestas dinámicas `no-store`, copias diarias con `VACUUM INTO` y apagado ordenado.

## Distinto de `cnsv-kiosco`

| Tema | Kiosco | Aquí |
|---|---|---|
| Navegación | Router propio en `app.js` (unas 820 líneas) | HTMX; `app.js` solo cubre panel, avisos, scroll, gestos y la hora tocada |
| Estilos | Tailwind | CSS directo, sin herramientas |
| Edición simultánea | La última gana | Columna `version`: se avisa y no se pisa |
| Zona horaria | La del sistema operativo | Lima fija (UTC-5, sin horario de verano) |

## Modelo de datos

- **Horas en minutos desde medianoche** (`360` = 6:00 am, `1440` = 12:00 am del cierre). Los bloques y los cruces son comparaciones de enteros, y el cierre no necesita pasar al día siguiente.
- **Cruces en dos niveles:** el servidor consulta dentro de la transacción para explicar qué está ocupado; los triggers de SQLite rechazan cualquier otro camino.
- **Repetición sin tabla de reglas:** una fila por fecha, unidas por `serie_id`. La disponibilidad se calcula igual para todas.

## Interfaz

- **Fondo blanco, sin celdas.** Solo una línea tenue por hora, la noche con un tinte leve y las separaciones como tarjetas de color. Antes cada cancha se dibujaba como una cancha de fútbol; el cliente prefirió el fondo blanco.
- **Un color por cancha** (verde, azul, naranja) en la franja con su nombre, el marco, sus separaciones y el formulario. El nombre siempre acompaña al color.
- **El tiempo libre es un solo enlace por tramo**, no uno por cada media hora. `app.js` convierte el punto tocado en la hora de inicio; sin JavaScript se propone el comienzo del tramo.
- **En el celular, la vista y "Separar" están abajo**, al alcance del pulgar. La fecha ocupa el lugar del nombre del sistema, que queda en el ícono.

## Propuestas futuras (no implementadas)

- PIN de acceso, si el Wi-Fi se comparte con clientes.
- HTTPS local, para instalarla como app en Android.
- Modificar una serie completa. Hoy se cancela desde una fecha y se crea otra.
- Sugerir responsables ya usados al escribir.
- Pantalla para cambiar nombres de canchas u horario de atención.
- Copia automática fuera de la laptop.
