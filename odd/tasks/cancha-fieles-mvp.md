# Cancha Fieles, primera entrega
Objetivo: sistema web local para separar horarios en tres canchas. Rama `feat/primera-entrega`; entrega `ask-on-risk`; pruebas con `cargo test`.

## Specs
- S1 Programación semanal: "Visualizar las tres canchas", navegar semanas, siete días, "intervalos de 30 minutos", libres y ocupados distinguibles, sin aspecto de hoja de cálculo (L4), "sin depender exclusivamente del color", detalle al seleccionar.
- S2 Separación: cancha, fecha, inicio, fin, responsable, observaciones opcionales. "No permitir superposición de reservas en una misma cancha"; distintas canchas sí. Validar "tanto en el servidor como en la base de datos", "dentro de una transacción".
- S3 Repetición semanal hasta una fecha (decisión del usuario, L2): una reserva por fecha, todas o ninguna; cancelar una fecha o "esa y las siguientes".
- S4 Modificación: "volver a validar la disponibilidad".
- S5 Cancelación: "No eliminar físicamente el registro"; las canceladas "deben dejar de bloquear los horarios".
- S6 "HTMX desde el inicio", sin "navegación SPA artesanal"; sensación de app nativa; "tanto laptop pero más en celular"; indicadores de carga, errores integrados, transiciones discretas.
- S7 SQLite con SQL directo, migraciones versionadas, claves foráneas, CHECK; zona `America/Lima`; copias de seguridad; apagado correcto.
- S8 Pruebas de la sección 9 del pedido y documentación para instalar y ejecutar.
- Fuera de alcance: sección 4 del pedido (pagos, caja, WhatsApp, autenticación compleja, reportes, etc.).

Supuestos (no confirmados): horario de 6:00 a 24:00; noche desde las 18:00, según los colores del Excel; no se crean separaciones en fechas pasadas.

## Tasks
- [x] T1 Base: configuración, SQLite, migraciones, respaldos, dominio y repositorio (S2-S5, S7), inline
- [x] T2 Web: rutas, vistas Maud, HTMX, estilos (S1-S6), inline
- [x] T3 Pruebas HTTP, recorrido en navegador, documentación (S8), inline
- [x] T4 Rediseño visual sin aspecto de hoja de cálculo (S1, S6), inline

## Log
- L8 (2026-12-27) Pedido: "hazlo" (cargar los grupos fijos del Excel). Cargados en `datos/canchas.db` (fuera de git): 36 series, 1872 separaciones, del 2026-12-28 al 2027-12-25, sin cruces. La fecha final (un año) es un supuesto por confirmar con el cliente, igual que los feriados y la "U" de 5:00 a 6:00 pm en la cancha 3.
- L7 (2026-12-27) "en si el negocio se llama Cancha de los Fieles"; "sí, cámbialo así". Nombre visible "Cancha de los Fieles", ícono "Los Fieles"; el proyecto sigue como `cancha-fieles`.
- L6 (2026-12-27) Pedido: "Pero, tampoco tanto JAJA, se pierde, no se ve cuál es la cancha 1, 2 o 3 JAJA". Se agrega un color por cancha.
- L5 (2026-12-27) Pedido: "Me gusta bastante, el cliente me dice que está mejor, solo que mejor sea un fondo blanco en vez de que tenga una forma de una cancha, lo demás si está bien". Reabre y cierra T4.
- L4 (2026-12-27) Pedido: "Bro, ¿puedes mejorar el diseño sin que parezca un Excel? La funcionalidad muy buena, la UX y la UI puede mejorar". Evidencia: 35 pruebas y recorrido en Chromium 23/23, revisado a 320, 360, 768 y 1366 px.
- L3 (2026-12-27) Evidencia: 35 pruebas (10 unitarias, 25 HTTP) y clippy sin avisos; recorrido en Chromium 22/22 (celular 360 px, tablet, laptop 1366 px y sin JavaScript). Las pruebas se escribieron después del código: proyecto nuevo, sin comportamiento previo que fijar. No probado en un teléfono físico ni en Safari. RDD desactivado por el usuario: sin revisión nativa.
- L2 (2026-12-27) A la pregunta sobre horarios fijos del Excel, el usuario eligió "Repetir por semanas (Recommended)".
- L1 (2026-12-27) Pedido original, textual:

> Vas a ser un sistema similar a cnsv-kiosco, si es posible revisa en memoria cómo está, pero desde ya me han dicho que se quiere sensacion de app nativa como si fuera SPA, pero en realidad es un monolito tengo este prompt 
> 
> <pasted_content id="eac3">
> # Prompt maestro — Sistema local de separación de canchas
> 
> Actúa como un **Senior Software Engineer especializado en Rust, Axum, SQLite, Maud y HTMX**. Tu objetivo es diseñar e implementar un sistema web local para gestionar la separación de cupos en canchas deportivas.
> 
> No quiero una arquitectura sobredimensionada ni una demostración técnica. Quiero un producto pequeño, funcional, mantenible y con una experiencia de usuario fluida.
> 
> # 1. Contexto previo obligatorio
> 
> Antes de escribir código, revisa la memoria y el contexto disponible del proyecto `cnsv-kiosco`.
> 
> Debes identificar y analizar especialmente:
> 
> - Arquitectura Rust + Axum + Maud.
> - Estrategia server-first.
> - Integración de HTMX.
> - JavaScript vanilla para interacciones puntuales.
> - Organización de archivos y módulos.
> - Persistencia SQLite.
> - Configuración de conexiones y manejo de transacciones.
> - Seguridad y validaciones.
> - Estrategia de renderizado parcial.
> - Experiencia de usuario y sensación de aplicación nativa.
> - Decisiones técnicas que funcionaron y errores que conviene evitar.
> 
> Si tienes acceso al repositorio `cnsv-kiosco`, inspecciónalo directamente. Si solo tienes contexto de conversaciones anteriores, utiliza esa información y no inventes detalles de implementación.
> 
> **Importante:** No copies indiscriminadamente el código de `cnsv-kiosco`. Reutiliza los patrones que tengan sentido para este proyecto.
> 
> # 2. Objetivo del sistema
> 
> Construir un sistema local para administrar la separación de horarios de tres canchas deportivas.
> 
> Actualmente, la administración se realiza mediante una hoja de cálculo de Excel que contiene:
> 
> - Cancha 1.
> - Cancha 2.
> - Cancha 3.
> - Días de lunes a domingo.
> - Horarios organizados en bloques de 30 minutos.
> - Nombres de personas, grupos o instituciones que ocupan determinados horarios.
> 
> El sistema debe digitalizar esta operación y permitir que el encargado consulte la disponibilidad y registre nuevas separaciones.
> 
> No es un ERP, no es una plataforma comercial de reservas y tampoco es una aplicación pública.
> 
> # 3. Alcance funcional: primera entrega exclusivamente
> 
> Implementar únicamente las siguientes funcionalidades.
> 
> ## 3.1. Visualización de programación
> 
> Crear una interfaz de programación semanal.
> 
> Características:
> 
> - Visualizar las tres canchas.
> - Navegar entre semanas.
> - Consultar los siete días.
> - Mostrar los horarios en intervalos de 30 minutos.
> - Diferenciar visualmente los horarios disponibles y ocupados.
> - Identificar claramente a la persona, grupo o institución que reservó.
> - Mostrar información de la reserva al seleccionarla.
> 
> La interfaz debe facilitar la identificación rápida de espacios disponibles.
> 
> ## 3.2. Separación de cupos
> 
> Permitir registrar una nueva separación.
> 
> Información mínima:
> 
> - Cancha.
> - Fecha.
> - Hora de inicio.
> - Hora de finalización.
> - Nombre del responsable o grupo.
> - Observaciones opcionales.
> 
> Validaciones:
> 
> - No permitir reservas con fechas inválidas.
> - No permitir una hora de finalización anterior o igual a la hora de inicio.
> - No permitir horarios que no respeten los intervalos de 30 minutos.
> - No permitir superposición de reservas en una misma cancha.
> - Permitir que diferentes canchas tengan reservas simultáneas.
> - Validar la disponibilidad tanto en el servidor como en la base de datos.
> 
> La comprobación de disponibilidad debe realizarse dentro de una transacción para evitar condiciones de carrera.
> 
> ## 3.3. Modificación de reservas
> 
> Permitir modificar los datos de una reserva existente.
> 
> Antes de guardar los cambios, volver a validar la disponibilidad.
> 
> No permitir que una modificación genere conflictos con otras reservas.
> 
> ## 3.4. Cancelación de reservas
> 
> Permitir cancelar una separación.
> 
> No eliminar físicamente el registro.
> 
> Utilizar un estado de cancelación para conservar la trazabilidad básica de las operaciones.
> 
> Las reservas canceladas deben dejar de bloquear los horarios.
> 
> # 4. Funcionalidades expresamente excluidas
> 
> NO implementar:
> 
> - Historial de pagos.
> - Registro de adelantos.
> - Saldos pendientes.
> - Registro de métodos de pago.
> - Cierre diario de caja.
> - Reportes financieros.
> - Estadísticas de recaudación.
> - Integración con WhatsApp.
> - Notificaciones externas.
> - Pasarelas de pago.
> - Autenticación compleja.
> - Gestión de empleados.
> - Aplicaciones móviles independientes.
> - API pública.
> - Multiempresa.
> - Funcionalidades de ERP.
> 
> Tampoco implementar módulos adicionales por iniciativa propia.
> 
> Si identificas oportunidades de mejora, documentarlas como propuestas futuras, sin desarrollarlas.
> 
> # 5. Stack tecnológico obligatorio
> 
> Utilizar:
> 
> **Backend**
> - Rust.
> - Axum.
> - Tokio.
> - Maud para renderizado HTML en el servidor.
> 
> **Frontend**
> - HTML semántico.
> - CSS.
> - HTMX desde el inicio.
> - JavaScript vanilla únicamente cuando sea necesario.
> 
> **Base de datos**
> - SQLite.
> - SQL directo.
> - Migraciones SQL versionadas.
> 
> **Herramientas disponibles en el entorno**
> 
> - Cargo 1.100.1.
> - SQLite 3.46.1.
> 
> Priorizar dependencias mantenidas, compatibles con el ecosistema actual de Rust y justificadas por una necesidad concreta.
> 
> No introducir frameworks frontend pesados.
> 
> No utilizar React, Vue, Angular, Svelte ni una SPA.
> 
> No utilizar ORM. Prefiero consultas SQL explícitas y controladas.
> 
> # 6. Arquitectura y experiencia de usuario
> 
> La arquitectura debe seguir un enfoque:
> 
> **Server-first + HTMX + Progressive Enhancement.**
> 
> El servidor es responsable del estado y del renderizado principal.
> 
> HTMX debe utilizarse desde el inicio para conseguir una experiencia fluida, similar a una aplicación nativa.
> 
> Quiero:
> 
> - Navegación sin recargas completas innecesarias.
> - Actualización parcial de componentes.
> - Formularios que se envíen mediante HTMX.
> - Modales o paneles para registrar y consultar reservas.
> - Actualización de la disponibilidad después de una operación.
> - Indicadores visuales de carga.
> - Transiciones discretas.
> - Manejo de errores integrado en la interfaz.
> - Diseño responsive para escritorio, tablet y móvil.
> 
> Evaluar el uso de HTMX para:
> 
> - Cambiar de semana.
> - Consultar información de una reserva.
> - Crear reservas.
> - Modificar reservas.
> - Cancelar reservas.
> - Actualizar la programación.
> 
> Utilizar los encabezados y mecanismos de HTMX correctamente.
> 
> No implementar navegación SPA artesanal.
> 
> El JavaScript debe mantenerse pequeño, organizado y justificado.
> 
> # 7. Base de datos
> 
> Diseñar un esquema SQLite pequeño y normalizado.
> 
> Como mínimo, contemplar:
> 
> **cancha**
> - id.
> - nombre.
> - estado.
> 
> **reserva**
> - id.
> - cancha_id.
> - responsable.
> - fecha.
> - hora_inicio.
> - hora_fin.
> - observaciones.
> - estado.
> - created_at.
> - updated_at.
> 
> Puedes proponer ajustes si existe una justificación técnica.
> 
> Consideraciones:
> 
> - Claves foráneas habilitadas.
> - Restricciones CHECK donde corresponda.
> - Índices para consultas habituales.
> - Manejo correcto de transacciones.
> - Protección frente a reservas superpuestas.
> - Migraciones SQL versionadas.
> - Fechas y horas almacenadas con un formato consistente.
> 
> La zona horaria de operación es `America/Lima`.
> 
> No crear tablas para pagos, clientes con información innecesaria, usuarios o módulos que no formen parte del alcance.
> 
> # 8. Interfaz visual
> 
> Tomar como referencia conceptual una hoja de cálculo semanal.
> 
> No quiero reproducir literalmente Excel.
> 
> Quiero una interfaz moderna, limpia y funcional.
> 
> Elementos principales:
> 
> - Encabezado con nombre del sistema.
> - Selector de semana.
> - Navegación entre semanas.
> - Identificación de las tres canchas.
> - Matriz de disponibilidad.
> - Identificación visual de horarios ocupados.
> - Acción para crear una separación.
> - Vista de detalles de una reserva.
> 
> Utilizar una paleta sobria.
> 
> Diferenciar disponibilidad y ocupación sin depender exclusivamente del color.
> 
> Evitar:
> 
> - Paneles administrativos innecesarios.
> - Gráficos decorativos.
> - Tarjetas excesivas.
> - Animaciones pesadas.
> - Interfaces recargadas.
> 
> Priorizar la velocidad de interacción y la legibilidad.
> 
> # 9. Calidad y pruebas
> 
> Implementar pruebas para:
> 
> - Creación de reservas.
> - Modificación de reservas.
> - Cancelación.
> - Detección de superposiciones.
> - Reservas simultáneas en diferentes canchas.
> - Límites de los intervalos de 30 minutos.
> - Validaciones de fechas y horas.
> - Persistencia después de reiniciar el servidor.
> 
> También verificar:
> 
> - Consultas SQL.
> - Restricciones de integridad.
> - Manejo de errores.
> - Respuestas HTMX.
> - Comportamiento responsive.
> 
> No considerar terminada una funcionalidad únicamente porque compila.
> 
> # 10. Rendimiento y despliegue
> 
> El sistema debe funcionar localmente.
> 
> No implementar infraestructura cloud ni dependencias externas de servicios.
> 
> Considerar:
> 
> - Bajo consumo de RAM.
> - Inicio rápido.
> - Binario compilado.
> - SQLite local.
> - Configuración sencilla.
> - Copias de seguridad de la base de datos.
> - Manejo correcto del apagado del servidor.
> 
> No asumir que el sistema necesita un VPS.
> 
> # 11. Forma de trabajo
> 
> Trabaja por etapas.
> 
> **Etapa 1 — Investigación y planificación**
> 
> 1. Inspecciona `cnsv-kiosco`.
> 2. Identifica sus patrones arquitectónicos.
> 3. Propón la arquitectura del nuevo proyecto.
> 4. Define la estructura de directorios.
> 5. Diseña el esquema SQL.
> 6. Identifica riesgos técnicos.
> 7. Presenta un plan de implementación.
> 
> **Etapa 2 — Implementación**
> 
> Implementa el sistema por funcionalidades, manteniendo el proyecto compilable.
> 
> No generes toda la aplicación en un único archivo.
> 
> Mantén una separación razonable entre:
> 
> - Rutas.
> - Controladores o handlers.
> - Lógica de negocio.
> - Persistencia.
> - Modelos.
> - Plantillas Maud.
> - Componentes HTMX.
> - Estilos.
> - JavaScript.
> 
> Evita abstraer innecesariamente.
> 
> **Etapa 3 — Validación**
> 
> 1. Ejecuta las pruebas.
> 2. Corrige errores.
> 3. Verifica los flujos completos.
> 4. Comprueba la persistencia.
> 5. Revisa la experiencia de usuario.
> 6. Documenta cómo ejecutar el proyecto.
> 
> # 12. Criterios de aceptación
> 
> La primera entrega estará terminada cuando:
> 
> - Se puedan visualizar las tres canchas.
> - Se pueda consultar una semana completa.
> - Se puedan registrar separaciones.
> - Se pueda modificar una separación.
> - Se pueda cancelar una separación.
> - No existan reservas superpuestas en una misma cancha.
> - Los horarios disponibles se actualicen correctamente.
> - Los cambios persistan en SQLite.
> - HTMX funcione correctamente.
> - La interfaz sea responsive.
> - El proyecto compile y las pruebas pasen.
> - Exista documentación para instalar y ejecutar.
> 
> # 13. Instrucción final
> 
> Piensa como un ingeniero que debe entregar un producto pequeño a un cliente real.
> 
> No busques impresionar con complejidad técnica.
> 
> Busca resolver el problema con la menor cantidad de piezas posibles, sin comprometer la integridad de los datos ni la experiencia de usuario.
> 
> **Primero analiza `cnsv-kiosco`, después planifica y finalmente implementa.**
> 
> No agregues funcionalidades fuera del alcance de esta primera entrega.
> 
> Si encuentras decisiones funcionales ambiguas que afectan la arquitectura o el modelo de datos, documenta las dudas y solicita aclaración antes de asumir comportamientos que puedan comprometer el producto.
> </pasted_content id="eac3">
> 
>  Igual guiate de como se avanza ahora @cancha_vista_excel.jpeg será usado tanto laptop pero más en celular
