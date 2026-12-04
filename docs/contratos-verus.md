# Contratos de matrícula para revisión

**Estado pendiente de aprobación humana.** D1–D10 ya están aprobadas. Este documento propone los contratos y la frontera de confianza del MVP. Los bloques de especificación son borradores de revisión. Sus demostraciones, la integración y los ensayos quedan pendientes.

## Dominio y proyección de estado

El servicio administra un padrón sintético y un catálogo histórico por período. El código estudiantil y los identificadores de período, taller y grupo son opacos. Un grupo se identifica por `(período, grupo)` y apunta a un taller del mismo período. El nombre publicado, la numeración del PDF y el ambiente quedan disponibles para consulta y trazabilidad. El cupo se configura por grupo y se identifica como sintético, con 30 como valor predeterminado. El grupo observado Vóley C-2 permanece visible en el catálogo y deshabilitado para el alta.

Cada sesión tiene día de la semana, inicio y fin en minutos locales de Lima. Un bloque válido satisface `0 ≤ inicio < fin ≤ 1440`. El valor 1440 representa exclusivamente el fin del día y solo se admite como extremo final. El cargador histórico usa horas publicadas de 00:00 a 23:59. La comparación incluye todos los bloques, presenciales o virtuales con hora. El catálogo publicado permanece fijo en la ejecución. Su validación comprueba identificadores únicos, referencia del grupo al taller y período, representación del cupo, colección de sesiones válida con al menos un bloque y ausencia de solapamiento entre dos índices distintos de sesiones de un mismo grupo habilitado. Una discrepancia del catálogo se registra antes de abrir el servicio.

El estado mutable tiene dos proyecciones independientes.

| Proyección | Modelo matemático | Fuente de verdad |
| --- | --- | --- |
| Matrículas `M` | Mapa finito `(estudiante, período, taller) ↦ grupo` | Cada entrada es una matrícula activa. La matrícula tiene un identificador estable derivado de esa clave y el resultado de alta identifica el mismo grupo almacenado. |
| Idempotencia `H` | Mapa finito `(estudiante, período, clave) ↦ (contenido, resultado definitivo)` | Registra el resultado original de cada operación nueva dentro de la ejecución. Una huella opcional del contenido requeriría demostrar igualdad exacta o resolver sus colisiones. |

`ocupadas(M,p,g)` es el cardinal de las entradas de `M` cuyo período es `p` y cuyo grupo es `g`. `disponibles(M,p,g) = cupo(p,g) − ocupadas(M,p,g)`. Ambas cantidades se derivan de `M`. La disponibilidad expresa saldo aritmético. El resultado de consulta también expone la habilitación y la interfaz indica que el grupo observado no admite matrículas aunque tenga saldo. Los reinicios crean una nueva ejecución con `M = ∅` y `H = ∅`. Como D9 excluye cancelaciones, una matrícula confirmada permanece en `M` durante esa ejecución.

El predicado compara sesiones bien formadas.

```text
cruce_sesión(a,b) ≔
  a.día = b.día ∧ a.inicio < b.fin ∧ b.inicio < a.fin

cruce_grupo(g,h) ≔
  ∃ a ∈ sesiones(g), b ∈ sesiones(h). cruce_sesión(a,b)
```

El cuantificador cubre todos los pares y permite comparar sesiones de un mismo grupo. La comprobación de matrículas se aplica al mismo estudiante y período activo del catálogo. La igualdad de un extremo con el otro queda permitida, como en `[15:47, 16:54)` y `[16:54, 18:01)` del horario.

## Precondiciones y transición exacta

El contrato acepta toda petición de dominio `q = (estudiante, período, clave, grupo)`. Construir este tipo exige una clave no vacía, tanto desde HTTP como desde el laboratorio. Las precondiciones describen un catálogo estructuralmente válido y un estado que satisface `Inv(C,M,H)`. Estudiante registrado, período conocido, grupo existente y habilitado, unicidad, compatibilidad horaria y cupo se comprueban dentro de la transición. El adaptador HTTP es responsable de parsear el mensaje. Un cuerpo ilegible o con campos desconocidos o ausentes, o una clave vacía, es un error de formato previo al núcleo, sin efectos en `M` ni `H`.

Para una solicitud de dominio, `k(q) = (estudiante, período, clave)`. El único campo de contenido variable dentro de ese alcance es `grupo`. La igualdad compara el contenido representado por el tipo de petición y admite reordenamiento de campos del JSON sin cambiar el contenido. Si se agregan campos que cambian la intención de matrícula, pasan a formar parte del contenido comparado.

| Orden | Condición | Resultado | Estado posterior |
| --- | --- | --- | --- |
| 1 | `k ∈ dom(H)` y el contenido coincide | Resultado definitivo guardado, incluido un rechazo | `M' = M`, `H' = H` |
| 2 | `k ∈ dom(H)` y el contenido difiere | `ClaveReutilizada` | `M' = M`, `H' = H` |
| 3 | Clave nueva y estudiante ausente | `EstudianteDesconocido` | `M' = M`, `H' = H ∪ {k ↦ (contenido, resultado)}` |
| 4 | Clave nueva y período ausente | `PeríodoDesconocido` | Igual que en 3 |
| 5 | Clave nueva y grupo ausente en el período solicitado | `GrupoDesconocido` | Igual que en 3 |
| 6 | Clave nueva y grupo deshabilitado | `GrupoDeshabilitado` | Igual que en 3 |
| 7 | Clave nueva y el estudiante ya tiene una matrícula activa para el taller y período | `TallerYaMatriculado` | Igual que en 3 |
| 8 | Clave nueva y cruce con alguna matrícula del estudiante en el mismo período | `CruceDeHorario` | Igual que en 3 |
| 9 | Clave nueva y `ocupadas(M,p,g) = cupo(p,g)` | `SinCupo` | Igual que en 3 |
| 10 | Clave nueva y ninguna condición previa aplica | `Confirmada` con la identidad de la nueva matrícula | `M' = M ∪ {(estudiante,p,taller(g)) ↦ g}` y `H' = H ∪ {k ↦ (contenido, resultado)}` |

La primera condición aplicable determina el resultado. El conflicto de clave conserva el registro original. La referencia a un estudiante o grupo desconocido puede quedar en `H` como rechazo, con la integridad referencial garantizada para las matrículas y los resultados confirmados. La ausencia de una respuesta por desconexión deja el resultado incierto para el cliente. Un reintento durante la misma ejecución y con los mismos datos recupera un resultado registrado o resuelve la primera transición si aún falta el registro.

## Invariante y obligaciones

`Inv(C,M,H)` combina la validez estructural de `C` con los invariantes de (M,H). La validez inicial parte de un catálogo validado y mapas vacíos. La validez se preserva tras cada operación, incluidos los rechazos y reintentos.

| ID | Intención y formulación | Contrato o demostración prevista | Evidencia de integración prevista |
| --- | --- | --- | --- |
| P01 | D3. Para cada grupo, `ocupadas ≤ cupo`. Un alta suma uno al grupo elegido y deja igual la ocupación de los restantes. | `inv`, `enroll` y lema de inserción y cardinalidad. | Capacidad exacta, sobredemanda y competencia por la última plaza. |
| P02 | D3. Para cada grupo, `0 ≤ disponibles ≤ cupo`. | `available` devuelve exactamente la diferencia matemática, con P01 como cota. | Estados vacío, parcialmente ocupado y lleno. |
| P03 | D2, D5. Una clave `(estudiante, período, taller)` representa a lo sumo una matrícula. La representación concreta carece de entradas duplicadas que colapsen en su vista de mapa. | `inv`, representación y rechazo en `enroll`. | Mismo grupo y grupos distintos del mismo taller, incluidas solicitudes concurrentes. |
| P04 | D4–D5. Para cada par de matrículas distintas del mismo estudiante y período, `¬cruce_grupo`. | `overlap` y `groups_overlap` equivalen a `cruce_sesión` y `cruce_grupo`. `enroll` preserva la propiedad. | Cruces total, parcial, anidado y en un solo bloque. Igualdad de extremos y días distintos. |
| P05 | D1–D7. Una solicitud nueva que satisface todas las reglas produce `Confirmada` y el alta exacta. | Postcondición de `enroll` en ambos sentidos para solicitudes nuevas. | Alta válida en un estado vacío y alta válida concurrente con solicitudes inválidas. |
| P06 | D1–D7. Una solicitud inválida produce el rechazo determinado por la tabla. | Igualdad del resultado concreto con `step` y cobertura de todas las ramas. | Cada motivo y al menos un caso con varias razones aplicables. |
| P07 | D6, D8. Para cualquier rechazo, `M' = M`. | Condición de marco explícita en `enroll`. | Comparar instantáneas antes y después de rechazos y conflictos de clave. |
| P08 | D6, D8. Una clave conocida conserva ambos mapas. Una clave nueva registra exactamente una entrada con el resultado observado. | Postcondición exacta de `H`, incluida coherencia entre resultado y contenido. | Repeticiones de éxito y rechazo, contenido distinto con la misma clave y reintento tras perder la respuesta. |
| P09 | D1–D9. La vista es fiel a la representación y todo éxito registrado en `H` apunta a su alta en `M`. Cada alta en `M` tiene un único registro de éxito original en `H`. | `inv`, vista de representación, `enroll` y `snapshot`. | Cruzar disponibilidad, resultados y altas tras escenarios integrados. |
| P10 | D2–D6, D8. Aplicaciones de altas y consultas agregadas concurrentes refinan la transición secuencial y las lecturas en instantánea. | Exclusión, transición, publicación y lema de refinamiento de historiales descrito abajo. | Historiales registrados con barrera, carrera por el último cupo y dos altas incompatibles del mismo estudiante. |
| P11 | D3–D4. Cálculos e índices producen valores matemáticos representables, incluidos cupos, ocupación, posiciones y minutos. | Precondiciones justificadas de tipos y lemas de límites para conversiones y aritmética de máquina. Medidas para recorridos finitos. | Límites de entradas, cupo cero y horas frontera. |
| P12 | D1, D7–D8. Cada alta referencia al estudiante, período, taller y grupo válidos. El grupo está habilitado y pertenece al taller del período de su clave. | Precondición validada del catálogo, `inv` y `enroll`. | Padrón desconocido, período equivocado y grupo observado deshabilitado. |

`Inv` incluye la identidad y unicidad de claves de las representaciones concretas, la correspondencia entre `M` y `H` de P09, la ausencia de cruces de P04, la capacidad de P01 y las referencias de P12. La asociación de un resultado de éxito con una matrícula también exige que `H[k].contenido.grupo` coincida con esa matrícula. Las reglas se evalúan sobre el estado protegido en el punto de decisión.

## Contratos Verus propuestos

Las vistas `@` proyectan los mismos tipos que ejecutará la aplicación. `step` es la especificación total definida por la tabla anterior. La capa HTTP llamará el artefacto compilado a partir del crate verificado, que contendrá las funciones ejecutables de la transición y el acceso a almacenamiento. Los nombres siguientes identifican obligaciones de revisión y se fijarán a símbolos reales al implementar.

```rust,ignore
exec fn init(catalog: &Catalog) -> (state: State)
    requires catalog_ok(catalog@)
    ensures state@ == empty_state(), inv(catalog@, state@);

exec fn overlap(a: &Session, b: &Session) -> (result: bool)
    requires session_ok(a@), session_ok(b@)
    ensures result <==> session_overlap(a@, b@);

exec fn groups_overlap(a: &Group, b: &Group) -> (result: bool)
    requires sessions_ok(a@), sessions_ok(b@)
    ensures result <==> group_overlap(a@, b@);

exec fn available(catalog: &Catalog, state: &State, group: &GroupKey)
    -> (seats: u32)
    requires inv(catalog@, state@), known_group(catalog@, group@)
    ensures seats as int == available_spec(catalog@, state@.enrollments, group@);

exec fn enroll(catalog: &Catalog, state: &mut State, request: &Request)
    -> (outcome: Outcome)
    requires inv(catalog@, state@)
    ensures
        inv(catalog@, final(state)@),
        (final(state)@, outcome@) == step(catalog@, old(state)@, request@),
        is_rejected(outcome@) ==> final(state)@.enrollments == old(state)@.enrollments,
        is_new_key(old(state)@, request@) ==>
            (is_confirmed(outcome@) <==>
                admissible(catalog@, old(state)@.enrollments, request@));
```

`old(state)` y `final(state)` refieren el estado a la entrada y salida del préstamo mutable. `admissible` comprueba padrón, grupo habilitado, período, unicidad, horario y cupo. Debe existir un testigo alcanzable con `inv(C,empty_state())`, un código del padrón y un grupo habilitado con cupo positivo para el que `admissible` sea verdadero. Se probarán postcondiciones exactas de éxito y rechazo y la terminación de los recorridos acotados del núcleo. Las aserciones aritméticas se resolverán con cotas de representación. La falta de recursos o la caída del proceso quedan fuera de los resultados definitivos del dominio. [Referencias mutables de Verus](https://verus-lang.github.io/verus/guide/mutable-references.html).

## Concurrencia y alcance de P10

La opción prioritaria es una única sección crítica global basada en `vstd::rwlock::RwLock<State, StateInvariant>`. El predicado se instancia con la proyección del catálogo inmutable. `acquire_write` entrega la propiedad exclusiva del valor con el invariante restablecido y `release_write` exige el invariante para publicar el valor nuevo. El lock incluye atómicos y una máquina de estados de recursos verificada en `vstd`. La documentación exige liberar cada handle explícitamente y aclara que la especificación no verifica la ausencia de interbloqueos. [API de RwLock](https://verus-lang.github.io/verus/verusdoc/vstd/rwlock/struct.RwLock.html), [código de rwlock](https://github.com/verus-lang/verus/blob/main/source/vstd/rwlock.rs).

El servicio adquiere una vez, aplica el núcleo a la vista que acaba de adquirir y libera una vez antes de devolver el resultado. El handle permanece dentro de una función síncrona y privada con salida de liberación común y sin operaciones de red ni `await`. Se revisarán todos los caminos de liberación y se verificará la ausencia de desenrollado donde las especificaciones de las dependencias lo permitan. Cada consulta de matrículas o disponibilidad que deba ser coherente toma una instantánea propia bajo el mismo lock y devuelve datos que ya no pueden cambiar. [Contratos de desenrollado en Verus](https://verus-lang.github.io/verus/guide/reference-unwind-sig.html).

Para formalizar P10 se modelará un historial finito de invocaciones y respuestas del objeto de servicio con identificadores de intento únicos, independientes de la clave idempotente. Cada llamada de matrícula que libera el escritor tiene su punto de linealización en esa publicación, incluidos rechazos y repeticiones. Cada lectura toma su punto durante la observación de la instantánea protegida. Esos puntos están dentro de las llamadas correspondientes y el orden de publicación respeta la precedencia de llamadas no superpuestas. Si una llamada queda pendiente con efecto ya publicado, puede completarse con su resultado. Una pendiente sin publicación puede omitirse. El orden resultante debe reproducir `step` y las lecturas de la secuencia, partiendo del estado inicial. Se propone demostrar la relación con la implementación mediante testigos o recursos fantasma vinculados a adquisición y publicación. La preservación del invariante global, por sí sola, deja abierta la correspondencia de historiales.

La API pública de `release_write` exige el invariante del valor publicado. La conexión de un evento de historial con el intercambio interno de permisos de `release_exc` y la publicación del escritor requiere un ensayo específico. El criterio de éxito es que el mismo protocolo que usa la aplicación justifique ese vínculo, por ejemplo mediante recursos fantasma asociados a la publicación. Si solo se obtiene preservación del invariante, P10 sigue pendiente. [Implementación de rwlock](https://github.com/verus-lang/verus/blob/f823b28/source/vstd/rwlock.rs).

La garantía es de seguridad para las llamadas del objeto en una ejecución. FIFO, ausencia de espera indefinida y progreso del planificador quedan fuera de P10. `vstd::thread::spawn` y `JoinHandle::join` permiten ensayar clientes con postcondiciones y son envoltorios sobre la biblioteca estándar. El ensayo verificará si el lock y el protocolo pueden conservar un testigo de refinamiento al integrar el crate, sin trasladar la prueba de Tokio a dichas primitivas. La guía de Verus también documenta especificaciones lógicamente atómicas que pueden orientar ese ensayo. [Módulo thread](https://verus-lang.github.io/verus/verusdoc/vstd/thread/index.html), [especificaciones atómicas](https://verus-lang.github.io/verus/guide/logatom-spec.html).

## Frontera de confianza para aprobar

| Componente | Supuesto o contrato | Comprobación prevista |
| --- | --- | --- |
| Verus, Rust, Z3, especificaciones y primitivas de `vstd` | Se confía en la corrección del toolchain y sus fronteras declaradas. Se fijarán versiones. Se usará el lock de `vstd` de la misma versión en verificación y ejecución. | Comprobación mínima aceptada y rechazada, inventario de supuestos externos requeridos y reproducción en CI. |
| Ingreso de datos | La extracción del PDF y el padrón son evidencias de origen. La capa de carga conserva identificadores y minutos. Se propone validar la forma estructural y construir el estado inicial mediante tipos y comprobaciones verificables. | Validación de 287 grupos y 574 sesiones, casos cruzados con el PDF y rechazo de entradas estructurales inválidas. |
| Axum y Tokio | El adaptador transporta fielmente estudiante, período, clave y grupo al objeto compartido. Envía el resultado devuelto tras liberar el lock. El planificador ejecuta el acceso síncrono de forma que no retenga el handle durante un `await`. El servidor comparte una sola instancia del objeto y la interfaz usa identidades sintéticas sin autenticación. | Pruebas con el router real, lecturas mientras se matricula, respuestas perdidas y reintentos. Comprobación de que disponibilidad y altas pasan por el mismo objeto. |
| Plataforma y recursos | La ejecución proporciona memoria y recursos suficientes para terminar cada operación analizada. La terminación del proceso separa historiales y descarta los datos en memoria de acuerdo con D8. | Pruebas acotadas de carga y de reinicio, con alcance explícito. |

La aprobación solicitada abarca la tabla de resultados y su precedencia, las consultas en instantánea, los contratos propuestos P01–P12 y la frontera anterior. D1–D10 sirven como base. Si el ensayo muestra que el lock de `vstd` no permite probar y ejecutar el protocolo propuesto en el mismo crate, se documentará la brecha y se pedirá una decisión humana antes de introducir una sección crítica de confianza o cambiar el alcance de P10.
