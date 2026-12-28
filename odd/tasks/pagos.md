# Segunda entrega: tarifas e historial de pagos
Objetivo: saber cuánto cuesta cada separación, cuánto se pagó y cuánto falta. Rama `feat/pagos`; entrega `ask-on-risk`; pruebas con `cargo test`.

## Specs
- S1 Tarifa: "Desde el inicio de la jornada hasta las 18:00: S/40 por hora", "Desde las 18:00 en adelante: S/50 por hora", dividida si cruza las 18:00 ("17:30–18:30: S/45"). "única función de dominio", enteros en céntimos. El precio se guarda en la reserva y "no cambie cuando se modifique la tarifa general".
- S2 Pagos: varios por reserva, con importe, método ("Efectivo", "Yape", "Transferencia"), fecha y hora, observación opcional. Mayor que cero; el acumulado no supera el precio; nunca en canceladas ni inexistentes; en transacción; consistente "ante solicitudes simultáneas". "no deben poder editarse ni eliminarse silenciosamente".
- S3 Estado calculado, nunca guardado: Pendiente, Parcial, Pagado; saldo = `precio_total - total_pagado`.
- S4 Programación: saldo pendiente (L5; antes, el precio) e indicador de estado en los horarios ocupados, sin sobrecargar la semana. Detalle: precio, pagado, saldo, estado e historial cronológico.
- S5 Registrar pago por HTMX: muestra el saldo antes; después actualiza historial, totales, estado y programación sin recargar la página.
- S6 Modificar con pagos: recalcula si cambia fecha u horario, "Mostrar el importe actualizado antes de confirmar", conserva los pagos; si superan el nuevo precio, "impedir guardar y solicitar resolver explícitamente el excedente".
- S7 Cancelar con pagos: conserva el historial, no lo da por devuelto y "Mostrar que la reserva cancelada tiene movimientos de pago asociados".
- S8 Migración nueva y aditiva: precio de las reservas existentes según su horario, sin inventar pagos ni alterar ids.
- S9 Pruebas de la sección 11 y documentación de la 12. Exclusiones: sección 13.

Supuestos: tabla `pagos` con los nombres de columna del pedido; la de reservas sigue siendo `reserva`. Se aceptan pagos de fechas pasadas. Cambiar solo cancha, responsable u observaciones no recalcula el precio.

## Tasks
- [x] T1 Dominio y datos: dinero, tarifa, migración 003, repositorio de pagos (S1-S3, S6-S8), inline
- [x] T2 Pantallas: detalle, registro, programación, edición y cancelación (S3-S7), inline
- [x] T3 Recorrido en navegador, documentación y verificación independiente (S9), inline y verificador

Riesgo: ítem 1 (migración de datos guardados e importes que no se pueden reconstruir).

## Log
- L5 (2026-12-27) Pedido: "Me gusta, pero prefiero que muestre el monto que queda pendiente por pagar, el input para el monto está permitiendo escribir otros caracteres cuando solo debe permitir números, recuerda que en su mayoría será manejado por celular". La programación muestra el saldo en vez del precio (cambia S4; el precio queda en el detalle) y el importe solo admite dígitos y hasta dos decimales.
- L4 (2026-12-27) Pedido: "Mira, he visto que para registrar pago tengo que registrar y nuevamente hacer clic, ¿no puede ser directo en el mismo registro? A primera vista no sé si está pendiente de pago o no, tengo que dar clic para saber si me pagó o no. Esto para mejorar la UX y faciliad de uso". Pago opcional al separar, en la misma transacción, y etiqueta de color en la programación. Evidencia: 4 pruebas en rojo antes; 79 en verde; Chromium 39/39 y 23/23. Riesgo: ítem 1, cubierto por las reglas de la base ya verificadas (el pago pasa por los mismos triggers).
- L3 (2026-12-27) Verificación independiente: sin forma de romper importes ni migración (60 rondas de pagos, cambios y cancelaciones simultáneas). Corregido: precio en bloques de 30 minutos (vista de día), "Todo el saldo" y precio en páginas directas, documentación de migraciones y pruebas, `INSERT OR REPLACE` sobre pagos. Aceptado: en la semana, 30 minutos solo muestra el círculo; una cancelada no muestra saldo.
- L2 (2026-12-27) Evidencia: 16 pruebas HTTP en rojo antes de implementar; 75 en verde (20 unitarias, 55 HTTP); recorridos en Chromium 34/34 y 23/23; la migración sobre una copia de la base real conserva las 1872 separaciones. Fallas previas corregidas: guardar desde una dirección directa no respondía, y "Volver" al cancelar reemplazaba la programación.
- L1 (2026-12-27) Pedido: "Ya bueno, en la segunda entrega vas agregar pagos, esta es la 2da entrega", textual:

> # Segunda entrega — Sistema de separación de canchas: tarifas e historial de pagos
>
> Actúa como un Senior Software Engineer especializado en Rust, Axum, Maud, HTMX y SQLite.
>
> Debes ampliar el sistema de separación de canchas desarrollado en la primera entrega.
>
> Esta es una evolución de un proyecto existente. NO debes crear otro proyecto desde cero ni reemplazar la arquitectura actual.
>
> ## 1. Contexto obligatorio
>
> Antes de implementar:
>
> 1. Inspecciona el código completo de la primera entrega.
> 2. Revisa la estructura del proyecto.
> 3. Identifica cómo están implementados los handlers, servicios, consultas SQL y componentes Maud.
> 4. Revisa cómo se utiliza HTMX.
> 5. Inspecciona las migraciones existentes.
> 6. Ejecuta las pruebas actuales.
> 7. Identifica posibles problemas antes de introducir cambios.
>
> También puedes consultar el contexto de `cnsv-kiosco` para mantener los patrones arquitectónicos que resultaron útiles.
>
> Conserva las decisiones técnicas existentes siempre que sean correctas.
>
> No hagas refactorizaciones generales que no sean necesarias para esta entrega.
>
> ## 2. Objetivo de esta entrega
>
> Incorporar dos capacidades:
>
> - Cálculo automático del precio de las reservas según el horario.
> - Registro e historial de múltiples pagos por reserva.
>
> El encargado debe poder conocer el precio total de una reserva, registrar adelantos, registrar pagos posteriores y consultar el saldo pendiente.
>
> No se busca desarrollar un sistema contable.
>
> ## 3. Tarifas de las canchas
>
> Las tarifas son:
>
> - Desde el inicio de la jornada hasta las 18:00: S/40 por hora.
> - Desde las 18:00 en adelante: S/50 por hora.
>
> Los horarios continúan organizándose en bloques de 30 minutos.
>
> Equivalencias:
>
> - Tarifa diurna: S/20 por cada 30 minutos.
> - Tarifa nocturna: S/25 por cada 30 minutos.
>
> ### Reglas de cálculo
>
> El cálculo depende del horario reservado, no de la hora en que se crea la reserva.
>
> Ejemplos:
>
> - 08:00–09:00: S/40.
> - 15:00–17:00: S/80.
> - 18:00–19:00: S/50.
> - 19:00–21:00: S/100.
> - 17:00–19:00: S/90.
> - 17:30–18:30: S/45.
>
> Si una reserva atraviesa las 18:00, dividir el cálculo entre los dos tramos tarifarios.
>
> Implementar el cálculo en una única función de dominio, sin duplicar fórmulas en los handlers o plantillas.
>
> Los importes deben manejarse mediante enteros en céntimos o una representación decimal segura. Nunca utilizar números de punto flotante para cálculos monetarios.
>
> ### Persistencia del precio
>
> El precio calculado debe almacenarse en la reserva.
>
> Es importante que el precio de una reserva histórica no cambie cuando se modifique la tarifa general.
>
> No implementar todavía una interfaz administrativa para configurar tarifas. Las dos tarifas son reglas fijas de esta entrega.
>
> Si posteriormente se requiere modificar los precios, deberá hacerse mediante una evolución explícita del sistema.
>
> ## 4. Historial de pagos
>
> Implementar un módulo de pagos asociado a cada reserva.
>
> Una reserva puede tener:
>
> - Ningún pago.
> - Un adelanto.
> - Varios pagos parciales.
> - Un pago final que complete el importe.
>
> Cada pago debe ser independiente y conservarse en el historial.
>
> ### Información de cada pago
>
> - Identificador.
> - Reserva asociada.
> - Importe.
> - Método de pago.
> - Fecha y hora de registro.
> - Observación opcional.
>
> ### Métodos de pago permitidos
>
> Implementar exclusivamente:
>
> - Efectivo.
> - Yape.
> - Transferencia.
>
> Utilizar valores internos consistentes para estos métodos.
>
> No implementar integración con aplicaciones bancarias, APIs de Yape, comprobantes automáticos ni validaciones externas.
>
> El encargado registra manualmente el dinero recibido.
>
> ### Validaciones
>
> - El importe debe ser mayor que cero.
> - No aceptar métodos de pago desconocidos.
> - No permitir que el importe acumulado supere el precio de la reserva.
> - No permitir pagos asociados a reservas inexistentes.
> - No permitir registrar pagos en reservas canceladas.
> - Validar los pagos dentro de transacciones.
> - Evitar inconsistencias ante solicitudes simultáneas.
>
> ## 5. Estado de pago
>
> Calcular el estado utilizando el precio total y la suma de los pagos registrados.
>
> Estados:
>
> - Pendiente: no se ha registrado ningún pago.
> - Parcial: el importe pagado es inferior al precio total.
> - Pagado: el importe pagado coincide con el precio total.
>
> El saldo pendiente se calcula mediante:
>
> `precio_total - total_pagado`
>
> No almacenar un estado independiente que pueda quedar desactualizado.
>
> La interfaz debe mostrar claramente:
>
> - Precio total.
> - Total pagado.
> - Saldo pendiente.
> - Estado de pago.
>
> ## 6. Interfaz de usuario
>
> Mantener el diseño y los componentes de la primera entrega.
>
> No rediseñar toda la aplicación.
>
> ### Programación semanal
>
> Incorporar el precio de la reserva en la visualización de los horarios ocupados.
>
> Mostrar un indicador visual del estado de pago:
>
> - Pendiente.
> - Parcial.
> - Pagado.
>
> No sobrecargar la matriz semanal. La información detallada debe aparecer al seleccionar una reserva.
>
> ### Detalle de reserva
>
> Al seleccionar una reserva, mostrar:
>
> - Cancha.
> - Fecha.
> - Horario.
> - Responsable.
> - Precio total.
> - Total pagado.
> - Saldo pendiente.
> - Estado de pago.
> - Historial de movimientos.
>
> ### Registrar pago
>
> Incorporar una acción para registrar un nuevo pago.
>
> Formulario:
>
> - Importe.
> - Método de pago.
> - Observación opcional.
>
> El importe debe permitir ingresar adelantos o completar el saldo restante.
>
> Mostrar el saldo pendiente antes de registrar el pago.
>
> Después de registrar:
>
> - Actualizar el historial.
> - Actualizar el total pagado.
> - Actualizar el saldo.
> - Actualizar el estado.
> - Reflejar los cambios sin recargar innecesariamente toda la página.
>
> Utilizar HTMX siguiendo los patrones existentes.
>
> ### Historial
>
> Mostrar los movimientos en orden cronológico.
>
> Cada movimiento debe indicar:
>
> - Fecha y hora.
> - Importe.
> - Método de pago.
> - Observación, cuando exista.
>
> Los pagos registrados no deben poder editarse ni eliminarse silenciosamente.
>
> Si existe un error de registro, conservar la trazabilidad y no sobrescribir movimientos.
>
> No desarrollar un módulo de devoluciones o conciliación en esta entrega.
>
> ## 7. Modificación de reservas con pagos existentes
>
> Una reserva puede modificarse desde la primera entrega.
>
> Ahora se debe considerar el impacto financiero de esa modificación.
>
> Si cambia la fecha, horario o duración:
>
> 1. Calcular el nuevo precio.
> 2. Compararlo con el precio anterior.
> 3. Mostrar el importe actualizado antes de confirmar.
> 4. Conservar todos los pagos existentes.
> 5. Calcular el nuevo saldo.
>
> Si los pagos acumulados superan el nuevo precio, impedir guardar y solicitar resolver explícitamente el excedente.
>
> Nunca eliminar pagos para hacer coincidir artificialmente los importes.
>
> ## 8. Cancelación de reservas
>
> Mantener la cancelación lógica de la primera entrega.
>
> Si una reserva tiene pagos registrados:
>
> - Conservar el historial.
> - No eliminar los movimientos.
> - No considerar automáticamente el importe pagado como devuelto.
> - Mostrar que la reserva cancelada tiene movimientos de pago asociados.
>
> No implementar políticas de devolución ni penalidades por cancelación porque todavía no han sido definidas por el negocio.
>
> ## 9. Base de datos y migraciones
>
> Extender el esquema SQLite existente mediante nuevas migraciones.
>
> Incorporar una tabla `pagos` con:
>
> - id.
> - reserva_id.
> - monto.
> - metodo_pago.
> - fecha_pago.
> - observacion.
>
> Actualizar `reservas` para incorporar el precio total si todavía no existe.
>
> Agregar:
>
> - Claves foráneas.
> - Restricciones CHECK.
> - Índices adecuados.
> - Integridad referencial.
> - Transacciones.
>
> No eliminar ni recrear las tablas existentes.
>
> ### Compatibilidad con datos anteriores
>
> Si existen reservas creadas durante la primera entrega:
>
> - Crear una migración que permita incorporar el precio total.
> - Calcular los precios de las reservas históricas utilizando sus horarios y la tarifa correspondiente, siempre que los datos sean suficientes.
> - No inventar pagos históricos.
> - No alterar identificadores ni eliminar reservas.
> - Verificar que la migración sea segura y repetible según la estrategia de migraciones del proyecto.
>
> ## 10. Arquitectura
>
> Mantener:
>
> - Rust.
> - Axum.
> - Tokio.
> - Maud.
> - HTMX.
> - JavaScript vanilla.
> - SQLite.
> - SQL directo.
>
> Mantener la separación existente entre:
>
> - Rutas.
> - Handlers.
> - Lógica de dominio.
> - Persistencia.
> - Plantillas.
> - Componentes visuales.
>
> La lógica de cálculo tarifario y validación financiera debe residir en el backend.
>
> No confiar en los valores monetarios enviados desde el navegador.
>
> El servidor debe calcular y validar todos los importes.
>
> ## 11. Pruebas obligatorias
>
> ### Tarifas
>
> Probar:
>
> - Una hora diurna.
> - Una hora nocturna.
> - Dos horas diurnas.
> - Dos horas nocturnas.
> - Reserva que comienza antes de las 18:00 y termina después.
> - Reserva que comienza exactamente a las 18:00.
> - Reservas de 30 minutos.
> - Diferentes duraciones.
>
> ### Pagos
>
> Probar:
>
> - Reserva sin pagos.
> - Registro de adelanto.
> - Registro de segundo pago.
> - Pago que completa el saldo.
> - Pago mediante efectivo.
> - Pago mediante Yape.
> - Pago mediante transferencia.
> - Rechazo de importe cero.
> - Rechazo de importe negativo.
> - Rechazo de pago superior al saldo.
> - Rechazo de pagos en reservas canceladas.
> - Consistencia ante solicitudes simultáneas.
>
> ### Integridad
>
> Probar:
>
> - Persistencia del historial.
> - Modificación de reserva con pagos existentes.
> - Cambio de precio por modificación de horario.
> - Protección frente a excedentes.
> - Conservación de pagos al cancelar una reserva.
> - Migración desde la primera entrega.
>
> ### Interfaz
>
> Verificar:
>
> - Actualización HTMX del historial.
> - Actualización del saldo.
> - Actualización del estado.
> - Visualización correcta de los métodos de pago.
> - Manejo de errores.
> - Diseño responsive.
>
> ## 12. Documentación
>
> Actualizar la documentación existente.
>
> Incluir:
>
> - Nuevas funcionalidades.
> - Reglas tarifarias.
> - Cálculo del precio.
> - Funcionamiento del historial.
> - Métodos de pago.
> - Migraciones.
> - Pruebas.
> - Limitaciones conocidas.
>
> No documentar funcionalidades que todavía no existen.
>
> ## 13. Exclusiones expresas
>
> No implementar:
>
> - Cierre diario de caja.
> - Reportes de recaudación.
> - Estadísticas financieras.
> - Exportaciones contables.
> - Integración con WhatsApp.
> - Integración bancaria.
> - Integración directa con Yape.
> - Comprobantes de pago.
> - Gestión de usuarios.
> - Nuevos módulos comerciales.
> - Configuración administrativa de tarifas.
> - Devoluciones automatizadas.
>
> Estas funcionalidades quedan fuera de la segunda entrega.
>
> ## 14. Proceso de trabajo
>
> Primero inspeccionar el proyecto y ejecutar las pruebas actuales.
>
> Después presentar:
>
> 1. Diagnóstico de la implementación existente.
> 2. Cambios necesarios en el modelo de datos.
> 3. Plan de migraciones.
> 4. Plan de implementación.
> 5. Riesgos identificados.
>
> Luego implementar por etapas.
>
> No hacer cambios destructivos sin justificarlos.
>
> Mantener el proyecto compilable y ejecutar pruebas después de cada bloque importante.
>
> No declarar terminada la entrega si existen pruebas fallidas o inconsistencias monetarias.
>
> ## 15. Criterio final
>
> El resultado debe permitir que el encargado administre las separaciones y conozca cuánto debe cobrar por cada cancha.
>
> Debe poder responder fácilmente:
>
> - ¿Cuánto cuesta esta reserva?
> - ¿Cuánto ha pagado el cliente?
> - ¿Cómo realizó sus pagos?
> - ¿Cuánto falta cobrar?
> - ¿La reserva está pagada o sigue pendiente?
>
> Prioriza simplicidad, integridad financiera, rendimiento y facilidad de mantenimiento.
>
> No conviertas este proyecto en un ERP ni agregues funcionalidades fuera de esta segunda entrega.
