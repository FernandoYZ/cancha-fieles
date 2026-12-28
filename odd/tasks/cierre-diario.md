# Tercera entrega: cierre diario y control de recaudación
Objetivo: saber cuánto se recibió cada día, qué falta cobrar y dejar una fotografía del día al cerrarlo. Rama `feat/cierre-diario`; entrega `ask-on-risk`; pruebas con `cargo test`.

## Specs
- S1 Resumen por fecha: "Total recaudado", programadas, valor económico, atendidas, canceladas, "pendientes de atención" y saldo pendiente. "Diferenciar claramente importes reservados, importes cobrados e importes pendientes."
- S2 Recaudación por método, "según la fecha efectiva de registro del pago" (sábado S/30, domingo S/70). "Total recaudado = efectivo + Yape + transferencia", con consultas SQL agregadas e índices por fecha, en céntimos.
- S3 Pendientes de cobro: responsable, cancha, fecha, horario, precio, pagado, saldo y estado de pago; los de la fecha y los "acumulados de fechas anteriores, claramente diferenciados".
- S4 Atendida es un estado operativo explícito: "No inferir que una reserva fue atendida solamente porque su horario ya pasó." Puede estar atendida y con saldo.
- S5 a S7 (cierre, movimientos posteriores e historial): retirados por el pedido L4.
- S8 Migración versionada y aditiva; HTMX en las operaciones de la sección 11; responsive; día local de `America/Lima`.
- S9 Pruebas de la sección 13 y documentación. Exclusiones: sección 14. Guía visual: la página de cierre de `cnsv-kiosco`.
- S10 Ingresos (reemplaza al cierre): "el ingreso que hay por cancha, durnate el día, si es posible en un rango que ella decida (semanal o durante el mes)", "la ganacia que hay por cada cancha y de manera general", "simple y funcional para que sea fácil de usar".

Supuestos: las canceladas se cuentan por la fecha de la separación y no suman saldo ni valor. Sus pagos sí cuentan como recibidos en su fecha. Solo se cierra hoy o una fecha pasada. Solo se marca atendida desde su fecha.

## Tasks
- [x] T1 Datos: migración 004, marca de atendida, consultas y cierre (S1-S6, S8), inline
- [x] T2 Pantallas: cierre diario, pendientes, confirmación e historial (S1-S8), inline
- [x] T3 Recorrido en navegador y documentación (S9), inline; la verificación independiente del cierre ya no aplica
- [x] T4 Página de ingresos por cancha y período, sin cierre; migración 005 (S10), inline

Riesgo: ítem 1 (migración sobre datos reales y cierres que no se pueden reconstruir).

## Log
- L5 (2026-12-28) Evidencia: 98 pruebas en verde (22 unitarias, 76 HTTP), clippy limpio. Migración 004 a 005 ensayada sobre una copia de la base local: 1875 separaciones y 3 pagos idénticos, integridad correcta, 0 cierres guardados. Recorrido en Chromium a 360, 1024 y 1440 px sin errores de consola. Supuesto: "ganancia" es dinero recibido; no hay gastos en el sistema. Sin subir ni desplegar.
- L4 (2026-12-28) Pedido, textual:

  > vamos a mejorar lo que es el cierre, según el cliente no es que haya un cierre diario, al final solo lo usará un solo usuario, sería una acción innecesaria tener un boton que diga "Cerrar Jornada" si solo lo usará valeria. Ella quiere saber el ingreso que hay por cancha, durnate el día, si es posible en un rango que ella decida (semanal o durante el mes) pero tampoco tan complicado, simple y funcional para que sea fácil de usar. Obviamente la ganacia que hay por cada cancha y de manera general. Hay que corregir la página de cierre o cambiarle de nombre. Creo que se detuvo

- L3 (2026-12-27) Pausa: el usuario apaga la laptop. La verificación independiente se detuvo sin informe: repetirla desde cero antes de dar T3 por terminada (migración 003 a 004, dinero por día, cierres y pagos simultáneos, fotografía inmutable, atendidas en series, pendientes, entradas hostiles, funciones anteriores). Ya hecho en T3: recorrido en navegador, documentación y ensayo de la migración sobre una copia de la base local (1875 separaciones idénticas, integridad correcta). RDD apagado. Sin subir ni desplegar.
- L2 (2026-12-27) Evidencia: 21 pruebas HTTP en rojo antes de implementar; 102 en verde (22 unitarias, 80 HTTP); clippy limpio; recorrido en Chromium 24/24 a 360, 1024, 1366 y 1600 px, sin errores de consola. Decisiones: `atendida_at` como columna, `valor_reservas` y `ultimo_pago_id` en el cierre, sin "Separar" en la pantalla de cierre.
- L1 (2026-12-27) Pedido, textual:

  > vas hacer el 3ro entregable
  >
  > # Tercera entrega — Cierre diario y control de recaudación
  >
  > Actúa como Senior Software Engineer especializado en Rust, Axum, Maud, HTMX y SQLite.
  >
  > Tu objetivo es ampliar el sistema existente de separación de canchas incorporando un módulo de cierre diario y control de recaudación.
  >
  > Esta es la tercera entrega de un proyecto que ya cuenta con:
  >
  > **Primera entrega**
  > - Visualización semanal de tres canchas.
  > - Separación de horarios.
  > - Modificación de reservas.
  > - Cancelación de reservas.
  > - Validación de disponibilidad.
  > - Intervalos de 30 minutos.
  >
  > **Segunda entrega**
  > - Tarifas de S/40 por hora hasta las 18:00.
  > - Tarifas de S/50 por hora desde las 18:00.
  > - Cálculo automático del precio.
  > - Registro de múltiples pagos por reserva.
  > - Métodos de pago: efectivo, Yape y transferencia.
  > - Historial de pagos.
  > - Cálculo de saldos pendientes.
  >
  > No debes rehacer estas funcionalidades. Debes ampliarlas de manera compatible.
  >
  > # 1. Investigación inicial
  >
  > Antes de implementar:
  >
  > 1. Inspecciona el proyecto completo.
  > 2. Revisa las migraciones existentes.
  > 3. Inspecciona las tablas de reservas y pagos.
  > 4. Revisa cómo se calcula el saldo pendiente.
  > 5. Revisa las operaciones de cancelación.
  > 6. Ejecuta las pruebas existentes.
  > 7. Identifica cómo se manejan las fechas y la zona horaria.
  > 8. Revisa la arquitectura HTMX y Maud.
  >
  > No asumir estructuras de datos que no hayas comprobado.
  >
  > Presenta un diagnóstico y un plan de implementación antes de modificar el proyecto.
  >
  > # 2. Objetivo
  >
  > Implementar un módulo sencillo que permita al encargado consultar y cerrar la actividad económica de cada jornada.
  >
  > Debe poder conocer:
  >
  > - Cuánto dinero recibió durante el día.
  > - Cuánto recibió en efectivo.
  > - Cuánto recibió por Yape.
  > - Cuánto recibió mediante transferencia.
  > - Cuántas reservas fueron atendidas.
  > - Cuántas reservas fueron canceladas.
  > - Cuánto dinero queda pendiente de cobro.
  > - Qué pagos fueron registrados durante esa jornada.
  >
  > No implementar contabilidad, facturación ni conciliación bancaria.
  >
  > # 3. Dashboard de cierre diario
  >
  > Crear una nueva sección denominada "Cierre diario".
  >
  > Debe permitir seleccionar una fecha y consultar los indicadores correspondientes.
  >
  > Mostrar:
  >
  > ## Resumen general
  >
  > - Total recaudado.
  > - Total de reservas programadas para ese día.
  > - Valor económico de las reservas del día.
  > - Cantidad de reservas atendidas.
  > - Cantidad de reservas canceladas.
  > - Cantidad de reservas pendientes de atención.
  > - Saldo pendiente de cobro de las reservas correspondientes a ese día.
  >
  > Diferenciar claramente importes reservados, importes cobrados e importes pendientes.
  >
  > No confundir el precio total de las reservas con la recaudación real.
  >
  > ## Recaudación por método de pago
  >
  > Mostrar:
  >
  > - Efectivo.
  > - Yape.
  > - Transferencia.
  > - Total recibido.
  >
  > El total debe coincidir con la suma de los pagos registrados en el período consultado.
  >
  > # 4. Regla fundamental: fecha del pago
  >
  > La recaudación debe agruparse según la fecha efectiva de registro del pago.
  >
  > Ejemplo:
  >
  > Una reserva fue creada el sábado y tiene un precio total de S/100.
  >
  > El sábado el cliente paga S/30 de adelanto.
  >
  > El domingo paga S/70 restantes.
  >
  > La recaudación debe reflejar:
  >
  > - Sábado: S/30.
  > - Domingo: S/70.
  >
  > No atribuir automáticamente todos los pagos a la fecha de la reserva.
  >
  > Esta regla es indispensable para que los cierres diarios sean correctos.
  >
  > # 5. Pendientes de cobro
  >
  > Incorporar una sección que permita identificar reservas con saldo pendiente.
  >
  > Mostrar:
  >
  > - Responsable.
  > - Cancha.
  > - Fecha de reserva.
  > - Horario.
  > - Precio total.
  > - Total pagado.
  > - Saldo pendiente.
  > - Estado de pago.
  >
  > Permitir consultar reservas pendientes correspondientes a la fecha seleccionada.
  >
  > También permitir consultar pendientes acumulados de fechas anteriores, claramente diferenciados de la actividad económica del día.
  >
  > No considerar el saldo pendiente como dinero recaudado.
  >
  > # 6. Estado de las reservas
  >
  > Utilizar los estados existentes de la primera entrega.
  >
  > Diferenciar:
  >
  > - Reservas atendidas.
  > - Reservas canceladas.
  > - Reservas pendientes de atención.
  >
  > No inventar estados nuevos sin necesidad.
  >
  > La cantidad de reservas atendidas debe basarse en el estado operativo de la reserva, no en su estado de pago.
  >
  > Una reserva puede estar atendida y todavía tener saldo pendiente.
  >
  > Si el sistema todavía no tiene una forma explícita de marcar una reserva como atendida, analiza cómo incorporar esa capacidad mediante una migración pequeña y justificada.
  >
  > No inferir que una reserva fue atendida solamente porque su horario ya pasó.
  >
  > # 7. Cierre diario
  >
  > Implementar la acción de cerrar una jornada.
  >
  > El encargado debe poder:
  >
  > 1. Seleccionar la fecha.
  > 2. Consultar el resumen.
  > 3. Revisar los pagos.
  > 4. Revisar las reservas y cancelaciones.
  > 5. Confirmar el cierre.
  >
  > Al confirmar, registrar un cierre asociado a la fecha.
  >
  > El cierre debe conservar una fotografía de los indicadores calculados en ese momento:
  >
  > - Fecha.
  > - Total recaudado.
  > - Total en efectivo.
  > - Total por Yape.
  > - Total por transferencia.
  > - Cantidad de reservas atendidas.
  > - Cantidad de reservas canceladas.
  > - Cantidad de reservas pendientes.
  > - Saldo pendiente asociado a las reservas de esa jornada.
  > - Fecha y hora de generación.
  >
  > El cierre no debe modificar reservas ni pagos.
  >
  > ## Reglas de cierre
  >
  > - No permitir dos cierres activos para la misma fecha.
  > - Permitir consultar un cierre anterior.
  > - No eliminar cierres silenciosamente.
  > - No modificar los movimientos históricos para hacer coincidir un cierre.
  > - Mostrar que un cierre representa la información registrada al momento de su generación.
  >
  > Una vez cerrado un día, los pagos nuevos o correcciones posteriores no deben alterar silenciosamente la fotografía del cierre.
  >
  > Si se detectan movimientos posteriores, mostrar una advertencia de que existen movimientos posteriores al cierre.
  >
  > No implementar un sistema complejo de reaperturas ni auditoría empresarial.
  >
  > # 8. Historial de cierres
  >
  > Crear una vista con los cierres realizados.
  >
  > Mostrar:
  >
  > - Fecha del cierre.
  > - Total recaudado.
  > - Efectivo.
  > - Yape.
  > - Transferencia.
  > - Cantidad de reservas atendidas.
  > - Estado del cierre.
  >
  > Permitir abrir un cierre para consultar su detalle.
  >
  > Incluir navegación por fechas.
  >
  > No implementar gráficos complejos ni estadísticas innecesarias.
  >
  > # 9. Persistencia
  >
  > Inspeccionar el modelo actual antes de modificarlo.
  >
  > Incorporar una tabla para los cierres diarios.
  >
  > Como mínimo:
  >
  > **cierres_diarios**
  > - id.
  > - fecha.
  > - total_recaudado.
  > - total_efectivo.
  > - total_yape.
  > - total_transferencia.
  > - cantidad_atendidas.
  > - cantidad_canceladas.
  > - cantidad_pendientes.
  > - saldo_pendiente.
  > - cerrado_at.
  >
  > Incorporar restricciones para impedir cierres duplicados por fecha.
  >
  > Si es necesario guardar información adicional para preservar la trazabilidad, justificarla.
  >
  > No duplicar tablas de pagos ni crear una segunda fuente de verdad para los movimientos económicos.
  >
  > Usar migraciones SQLite versionadas.
  >
  > No destruir información de las entregas anteriores.
  >
  > # 10. Consultas y cálculos
  >
  > La recaudación debe obtenerse desde la tabla de pagos existente.
  >
  > Utilizar consultas SQL agregadas.
  >
  > No cargar todos los pagos en memoria para después calcular los totales si puede resolverse directamente en SQLite.
  >
  > Utilizar índices adecuados para las consultas por fecha.
  >
  > Asegurar que:
  >
  > Total recaudado = efectivo + Yape + transferencia.
  >
  > El saldo pendiente se calcula a partir de los precios y pagos de las reservas, sin confundirlo con recaudación.
  >
  > Todos los importes deben manejarse mediante enteros en céntimos o una representación decimal segura.
  >
  > No utilizar punto flotante para cálculos monetarios.
  >
  > # 11. Interfaz
  >
  > Mantener el diseño actual.
  >
  > No rehacer la aplicación.
  >
  > Utilizar HTMX para:
  >
  > - Cambiar la fecha del resumen.
  > - Actualizar indicadores.
  > - Consultar el historial de pagos.
  > - Abrir cierres anteriores.
  > - Confirmar un cierre.
  > - Actualizar las vistas después de las operaciones.
  >
  > La interfaz debe ser sencilla y rápida.
  >
  > Mostrar claramente los totales y sus conceptos.
  >
  > No sobrecargar la pantalla con gráficos decorativos.
  >
  > Mantener el comportamiento responsive.
  >
  > # 12. Zona horaria
  >
  > La operación utiliza `America/Lima`.
  >
  > Revisar cómo se almacenan las fechas y horas actualmente.
  >
  > Evitar errores al determinar a qué día pertenece un pago.
  >
  > La agrupación diaria debe respetar la fecha local de operación.
  >
  > No depender de la zona horaria del navegador para calcular los cierres.
  >
  > # 13. Pruebas obligatorias
  >
  > Implementar pruebas para:
  >
  > ## Recaudación
  >
  > - Un pago en efectivo.
  > - Un pago por Yape.
  > - Un pago por transferencia.
  > - Varios pagos de una misma reserva.
  > - Pagos de distintas reservas.
  > - Pagos de reservas creadas en fechas anteriores.
  > - Pagos registrados después de la fecha de la reserva.
  >
  > ## Saldos
  >
  > - Reserva sin pagos.
  > - Reserva parcialmente pagada.
  > - Reserva completamente pagada.
  > - Varias reservas con saldos pendientes.
  > - Reservas canceladas con pagos anteriores.
  >
  > ## Cierres
  >
  > - Generación de un cierre.
  > - Cierre de un día sin movimientos.
  > - Rechazo de cierre duplicado.
  > - Consulta de cierres anteriores.
  > - Conservación de la fotografía histórica.
  > - Registro de pagos posteriores al cierre.
  > - Advertencia por movimientos posteriores.
  > - Consistencia de los importes.
  >
  > ## Integridad
  >
  > - Persistencia después de reiniciar el servidor.
  > - Migraciones.
  > - Consultas por fecha.
  > - Zona horaria.
  > - Operaciones simultáneas.
  >
  > # 14. Exclusiones
  >
  > NO implementar:
  >
  > - Facturación electrónica.
  > - SUNAT.
  > - Conciliación bancaria.
  > - Integraciones con Yape.
  > - Integraciones bancarias.
  > - Gestión de empleados.
  > - Nóminas.
  > - Contabilidad general.
  > - Balance financiero.
  > - Estado de resultados.
  > - Exportación contable.
  > - Cierre de caja físico con arqueo.
  > - Gestión de gastos.
  > - Devoluciones automatizadas.
  > - Gestión de múltiples establecimientos.
  > - Gráficos estadísticos avanzados.
  >
  > No desarrollar funcionalidades que no formen parte de este alcance.
  >
  > # 15. Proceso de implementación
  >
  > Trabajar en este orden:
  >
  > 1. Diagnóstico del proyecto.
  > 2. Revisión del modelo de reservas y pagos.
  > 3. Diseño de consultas de recaudación.
  > 4. Diseño de la persistencia de cierres.
  > 5. Implementación del dashboard.
  > 6. Implementación del cierre diario.
  > 7. Implementación del historial.
  > 8. Integración HTMX.
  > 9. Pruebas.
  > 10. Documentación.
  >
  > Mantener el proyecto compilable durante todo el proceso.
  >
  > Ejecutar las pruebas de las entregas anteriores y asegurar que continúen funcionando.
  >
  > No modificar innecesariamente los módulos de reservas y pagos.
  >
  > # 16. Criterios de aceptación
  >
  > La tercera entrega estará terminada cuando el encargado pueda:
  >
  > - Consultar cuánto dinero recibió en una fecha.
  > - Consultar la recaudación por método de pago.
  > - Identificar reservas atendidas y canceladas.
  > - Consultar los saldos pendientes.
  > - Generar un cierre diario.
  > - Consultar cierres anteriores.
  > - Detectar movimientos registrados después de un cierre.
  > - Mantener intactos los datos de las dos entregas anteriores.
  >
  > La solución debe continuar siendo un sistema pequeño, local, rápido y fácil de mantener.
  >
  > Prioriza la integridad de los datos, la simplicidad y la claridad de la información.
  >
  > No convertir el sistema en un ERP ni en un software contable.
  >
  >  pueedes guiarte la pagina de cierre como está en cnsv-kiosco, como guia
