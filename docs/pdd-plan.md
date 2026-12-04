# SafeEnroll · Artefacto de intención del MVP

**Estado:** D1–D10 aprobadas por el solicitante en la instrucción de inicio. El 4 de diciembre de 2026 el solicitante aprobó los [contratos Verus P01–P12 y la frontera de confianza](contratos-verus.md). Se puede implementar y verificar contra esa revisión. Cualquier cambio de alcance de P10 o un reemplazo de su mecanismo verificable por una sección crítica confiada requiere una nueva decisión. El [diagnóstico inicial](diagnostico.md) registra la investigación del kit oficial y la procedencia del horario.

SafeEnroll usa una adaptación local mediante Codex del flujo publicado por [Microsoft Research](https://www.microsoft.com/en-us/research/blog/formally-verifying-agent-written-full-stack-web-apps-with-pdd-kit/) y [GitHub Next](https://githubnext.com/projects/pdd-kit/), con [Verus](https://verus-lang.github.io/verus/guide/) para verificar el mismo código de dominio que ejecutará el servidor Axum.

## Intención y alcance

Estudiantes ficticios seleccionan grupos de talleres extracurriculares de la UNSA y reciben una confirmación o el motivo del rechazo. Cuando varias solicitudes compiten por cupos o por las restricciones de un estudiante, cada resultado corresponde a una transición secuencial válida. La demostración incluye consultas de catálogo y matrículas y un laboratorio aislado que ejecuta escenarios de concurrencia con datos sintéticos. El período 2026-III es histórico y la operación es demostrativa. Padrón, cupos y resultados del laboratorio no representan datos institucionales.

| ID | Decisión aprobada |
| --- | --- |
| D1 | Padrón sintético con códigos estables y únicos. Rechazar códigos inexistentes. |
| D2 | Una matrícula activa por estudiante, taller y período, incluso si los grupos difieren. |
| D3 | Cupo configurable por grupo, con 30 como valor sintético predeterminado. La primera operación válida que se aplica atómicamente obtiene el último cupo. El orden FIFO queda fuera del contrato. |
| D4 | Comparar todos los bloques semanales del mismo día, incluidos los virtuales con horario. Usar intervalos semiabiertos y permitir que un bloque empiece al terminar otro. |
| D5 | Permitir distintos talleres compatibles, sin tope total inicial. |
| D6 | Repetir el resultado definitivo ante igualdad de clave, estudiante, período y contenido. La misma clave con otro contenido en su ámbito produce conflicto. Mantener el registro durante la ejecución del proceso y distinguirlo del estado de matrículas. |
| D7 | Conservar 287 grupos y 574 sesiones del PDF 2026-III con nombres, horarios y ambientes originales. Marcar como observado y deshabilitar para matrícula a Vóley C-2. |
| D8 | Una instancia con estado en memoria y catálogo inmutable desde el arranque. |
| D9 | Solo altas. Cancelaciones y cambios de grupo quedan fuera del MVP. |
| D10 | Selección manual de estudiantes ficticios en la demostración. La selección no autentica a una persona. El prototipo se ejecuta en loopback con datos sintéticos. |

La ventana de matrícula que se consideró durante el diagnóstico no forma parte de la demostración histórica. La validez de una solicitud se decide sobre el período cargado, el padrón, el grupo y las restricciones aprobadas. Estos criterios no se usan como precondiciones que impidan especificar las respuestas de rechazo.

## Grafo de tareas y responsabilidades

| Tarea | Depende de | Responsable y salida |
| --- | --- | --- |
| T1 · Configuración | — | Verificación. Versionar Rust y Verus. Ejecutar un control que pasa y otro que falla por la aserción indicada, y comprobar el arranque HTTP base. |
| T2 · Catálogo y padrón | D1, D3, D7 | Integración. Extraer filas y sesiones con procedencia, validar datos y preparar códigos ficticios. |
| T3 · Intención y contratos | D1–D10 | Formal y revisor. Definir P01–P12, traducción formal, TCB, pruebas y mutaciones. Orquestación registra la aprobación humana. |
| T4 · Núcleo secuencial y aritmética | T1, T3 aprobada | Implementación y formal. Verificar horarios, capacidad, unicidad y transición completa, incluido el registro de idempotencia. |
| T5 · Servicio concurrente verificable | T4 | Formal. Probar preservación del invariante y refinamiento para el protocolo compartido. Si el mecanismo verificable no alcanza el objetivo, devolver la frontera de confianza a aprobación. |
| T6 · API e interfaz | T2, T5 | Integración. Usar el servicio verificado, validar cuerpos y catálogo, habilitar consulta y matrícula. |
| T7 · Experimento y mutaciones | T5, T6 para E2E | Verificación. Ejecutar escenarios controlados, comparar resultados y clasificar mutantes sin cambiar contratos. |
| T8 · Entrega y CI | T4–T7 | Entrega y revisor. Registrar evidencias, verificar el arranque documentado y configurar CI para impedir entregas con verificación fallida. |

En la primera iteración se separan los commits de plan, datos y configuración. Los commits de implementación, demostraciones y entrega siguen el orden de las dependencias.

## Mapa de intención y matriz de trazabilidad

Las rutas de implementación son destinos previstos. Los símbolos del contrato son los del borrador formal. Se registrarán rutas reales, revisión Git, comando y resultado cuando exista evidencia. Las obligaciones del MVP están pendientes de demostración.

| Obligación | Intención y decisiones | Contrato propuesto | Implementación prevista | Evidencia prevista |
| --- | --- | --- | --- | --- |
| P01 · Capacidad | D3. Confirmadas ≤ cupo del grupo. | Invariante global y preservación por alta | Núcleo de dominio | Verus, E1, E2, M1 |
| P02 · Disponibilidad | D3. Disponibles = cupo − confirmadas. | Consulta exacta y total sobre grupos existentes | Núcleo y consulta API | Verus, E1, E2, M2 |
| P03 · Unicidad | D2. Un estudiante solo toma un grupo del mismo taller y período. | Unicidad compuesta y transición | Núcleo de dominio | Verus, E3, M3 |
| P04 · Cruces | D4, D5. Ningún par de grupos del mismo estudiante tiene sesiones superpuestas. | Predicado de solapamiento y cuantificación sobre sesiones | Núcleo de dominio | Verus, E4, M4 |
| P05 · Aceptación | D1–D7. La solicitud nueva elegible crea exactamente una matrícula. | Éxito si y solo si se cumplen las condiciones en el estado de decisión | Núcleo de dominio | Verus, E1, M5 |
| P06 · Rechazo | D1–D7. Cada impedimento tiene resultado explícito. | Decisión total para una solicitud bien formada | Núcleo de dominio y traducción HTTP | Verus, E1, E4, E6, M6 |
| P07 · Atomicidad del estado | D6, D8, D9. Un rechazo no modifica matrículas. | Efectos separados sobre matrículas y registro | Núcleo y servicio | Verus, E5, M6 |
| P08 · Idempotencia | D6. Misma solicitud devuelve el resultado ya registrado. | Ámbito de clave, comparación de contenido y efectos exactos | Núcleo de dominio | Verus, E5, M7 |
| P09 · Consistencia | D3, D6–D9. Lecturas coherentes y estado inicial válido. | Invariantes del estado, transición y snapshot | Núcleo y servicio | Verus, E2, E7, M2 |
| P10 · Concurrencia | D3, D6, D8. Resultados compatibles con el orden secuencial y el tiempo real. | Refinamiento de historiales con puntos de linealización | Servicio concurrente sobre núcleo verificado | Verus del protocolo en el alcance aprobado, E2–E5 |
| P11 · Aritmética | D3, D4. Rango de horas, cupos y cálculo exacto. | Conversión válida y ausencia de desbordamiento | Carga validada y núcleo | Verus del núcleo, E6, M2 |
| P12 · Integridad referencial | D1, D2, D7. Matrículas referencian estudiantes y grupos cargados. | Referencias y correspondencia grupo, taller y período | Núcleo, validación de arranque | Verus del núcleo, E6, M6 |

## Pruebas empíricas y mutaciones

| Prueba | Escenario |
| --- | --- |
| E1 | Alta válida, repetición de alta sin la clave original, capacidad exacta, sobredemanda y saldo. |
| E2 | Último cupo y cargas de 100 y 1000 solicitudes con inicio coordinado por barrera en una sola instancia. Estado inicial reproducible y padrón suficiente. Registrar si la corrida de 1000 queda pendiente. |
| E3 | Mismo estudiante al mismo grupo y a dos grupos distintos del mismo taller. Ejecutar ambos casos en simultáneo con distintas claves. |
| E4 | Cruce por una sola sesión (grupos 15 y 17), cruces exactos y parciales, una sesión contenida, adyacencia (grupos 1 y 199), distinto día y bloques virtuales. Coordinar con una barrera las solicitudes simultáneas a talleres diferentes que se cruzan. |
| E5 | Repetición de altas y rechazos, cambio de contenido con la misma clave, claves iguales en ámbitos distintos y dos solicitudes coordinadas por barrera con la misma identidad y clave. Verificar que matrícula y resultado son observables como un solo efecto. |
| E6 | Carga del PDF transformado y del padrón, grupo 281 deshabilitado, identidad o grupo inexistente y datos HTTP mal formados. Comprobar respuestas y conservación del saldo. |
| E7 | Arranque con estado vacío, lectura durante contención y reinicio del prototipo. El catálogo vuelve a su estado inicial y las escrituras de la ejecución previa dejan de estar disponibles. |

El laboratorio previsto ejecuta el servicio protegido y un comparador de referencia aislado con estado sintético por corrida, sin reutilizar las matrículas del flujo normal. Registrar por cada brazo la versión, escenario, número de solicitudes, sincronización, confirmadas, rechazadas, cupo configurado, ocupación y disponibilidad iniciales y finales, violaciones y tiempo. La ejecución es evidencia empírica incluso cuando el experimento coincide con la propiedad formal.

| Mutación | Desviación que debe detectar un contrato |
| --- | --- |
| M1 | Admitir cuando la cantidad ya llegó al cupo. |
| M2 | Devolver una disponibilidad distinta de la capacidad menos la ocupación. |
| M3 | Aplicar unicidad por grupo en vez de por taller y período. |
| M4 | Omitir una sesión o tratar los extremos contiguos como superpuestos. |
| M5 | Rechazar toda solicitud nueva elegible. |
| M6 | Aceptar una referencia inexistente o abrir una plaza al rechazar. |
| M7 | Sobrescribir la primera resolución ante un conflicto de clave. |
| M8 | Publicar una matrícula sin su resolución original en el registro. |
| M9 | Devolver disponibilidad y matrículas tomadas de instantes distintos en una misma consulta. |
| M10 | Truncar los minutos antes de compararlos. |

Ejecutar las mutaciones en copias aisladas contra los contratos aprobados. Un mutante que compila pero viola una obligación y es rechazado se clasifica como detectado. Un mutante que verifica se registra como superviviente y requiere análisis de equivalencia o de brecha. Un fallo de preparación, importación o compilación ajeno a la obligación se registra como inválido. M8 se dirige a P07–P09, M9 a P09–P10 y M10 a P04 y P11.

## Workflows reutilizables

Los tres puntos de entrada están versionados como skills locales de Codex. Se pueden cargar por ruta desde este checkout. `pdd-plan` pide aprobación del contrato y de la frontera tras dos revisiones. `pdd-prove` verifica el núcleo de producción, los supuestos comprobables y las mutaciones. `pdd-ship` hace que los comandos de verificación y pruebas sean exigibles en CI y entrega evidencia reproducible.

- [pdd-plan](../skills/pdd-plan/SKILL.md)
- [pdd-prove](../skills/pdd-prove/SKILL.md)
- [pdd-ship](../skills/pdd-ship/SKILL.md)

Las revisiones de traducción de este borrador cubrieron fidelidad al negocio y no vacuidad. La revisión funcional precisó los errores de formato y la visualización del grupo observado. La revisión formal identificó la relación pendiente entre la publicación real del lock y el historial abstracto de P10.
