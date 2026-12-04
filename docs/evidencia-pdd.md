# Evidencia de verificación de SafeEnroll

La operación de matrícula de Axum llama al `EnrollmentStore` del crate `safeenroll-domain`. La transición usa una secuencia concreta de resultados. Las matrículas activas son la proyección de las confirmaciones y el registro de idempotencia es la proyección por clave. El catálogo que construye el servidor debe pasar `Catalog::new`.

## Trazabilidad formal

`cargo verus build --locked --offline` compiló el ejecutable tras verificar vstd (2357 verificaciones, 0 errores) y el crate de SafeEnroll (56 verificaciones, 0 errores). `verus --crate-type lib crates/domain/src/lib.rs` reprodujo las 56 verificaciones del núcleo con la distribución fijada. El [lema de precedencia](../verification/concurrency/precedence.rs) verificó por separado con 1 verificación y 0 errores.

| Obligación | Comprobación | Alcance |
| --- | --- | --- |
| P01 | `occupied`, `occupied_push`, `valid_records` | Preservación del límite por grupo al aplicar la transición. |
| P02 | `available` | La disponibilidad es exactamente la capacidad menos la ocupación y se mantiene no negativa. |
| P03 | `already_enrolled`, `admissions_compatible`, `append_preserves_invariants` | Una matrícula activa por estudiante, período y taller. |
| P04 | `groups_overlap`, `schedule_conflicts`, `admissions_compatible` | Todos los pares de sesiones y extremos semiabiertos. |
| P05 | `enroll`, `admissible`, `available_first_enrollment` | Bicondicional de alta válida y caso testigo de admisión. |
| P06 | `evaluate`, `evaluate_new`, `step` | Coincidencia con la tabla de rechazos y su precedencia. |
| P07 | `enroll`, `admissions` | Igualdad de matrículas antes y después de rechazar. |
| P08 | `step`, `find_record`, `enroll` | Repetir devuelve la resolución original. Cambiar grupo con la misma clave no sobrescribe el registro. |
| P09 | `State::invariant`, `Snapshot::matches_observation` | Consistencia de las proyecciones y lectura desde un solo estado adquirido. |
| P10 | `valid_event`, `valid_history`, `append_event`, [lema de precedencia](../verification/concurrency/README.md) | **Parcial.** El cuerpo de cada operación publica un evento que satisface `step` o el contrato de lectura junto con el estado real. El lema de orden requiere premisas acerca de los intervalos de las llamadas que la interfaz de `RwLock` todavía no permite derivar mecánicamente. |
| P11 | `count_occupied`, `available`, `overlap` | Aritmética e índices del núcleo dentro del dominio tipado. Los bytes y las horas del JSON se comprueban al cargar. |
| P12 | `Catalog::new`, `valid_record` | Validez del catálogo recibido por el núcleo e integridad de las altas. Los nombres y ambientes del PDF se contrastan mediante el extractor y sus pruebas empíricas. |

El límite de confianza aprobado se conserva. Para cerrar P10 se puede extender la especificación verificada de `RwLock` con un evento asociado a la devolución del permiso de escritura y componerlo con el protocolo actual. Otra vía es verificar una sección crítica exclusiva construida con las primitivas de `vstd` que sí exponen actualizaciones fantasma atómicas. Un cambio que introduzca un mecanismo de confianza o reduzca la obligación requiere aprobación.

## Experimentos

[Resultados JSON](../verification/results/experiments-windows.json) obtenidos en Windows x64 el 4 de diciembre de 2026 al ejecutar `scripts/experiments.ps1` contra el binario local de depuración. El binario se construyó en este espacio de trabajo con Cargo 1.100.0, `Cargo.lock` y el catálogo histórico versionado. Se registró una ejecución por fila.

| Escenario | Solicitudes | Aceptadas | Rechazadas | Ocupación final | Ocupación de referencia |
| --- | ---: | ---: | ---: | ---: | ---: |
| Normal | 1 | 1 | 0 | 1 | 1 |
| Capacidad exacta | 30 | 30 | 0 | 30 | 30 |
| Sobredemanda | 100 | 30 | 70 | 30 | 100 |
| Sobredemanda | 1000 | 30 | 970 | 30 | 1000 |
| Último cupo, con una matrícula inicial | 2 | 1 | 1 | 2 | 3 |
| Matrícula duplicada | 2 | 1 | 1 | 1 | 2 |
| Dos grupos del mismo taller | 2 | 1 | 1 | 1 | 2 |
| Cruce horario | 2 | 1 | 1 | 1 | 2 |
| Horarios contiguos | 2 | 2 | 0 | 2 | 2 |
| Repetición idempotente | 2 | 2 | 0 | 1 | 2 |

SafeEnroll conservó los invariantes comprobados en las diez ejecuciones. En el último caso hubo dos respuestas de éxito y una sola matrícula. Los tiempos del JSON describen esas ejecuciones. El modelo de ejecución de los dos brazos es diferente y esos tiempos no aíslan el coste del candado.

## Cobertura de integración

`cargo test --workspace --locked --offline` pasó 11 pruebas, con catálogo y padrón, archivos estáticos, rechazo de JSON con campos ajenos, idempotencia, conflicto de clave, bloqueo de Vóley C-2, disponibilidad y aislamiento del laboratorio. `cargo clippy --workspace --all-targets --locked --offline` terminó con avisos de estilo y campos fantasma.

El ensayo manual contra el binario compilado por Cargo-Verus confirmó una matrícula antes de reiniciar y cero al volver a iniciar. La clave utilizada en el proceso anterior volvió a estar disponible en el nuevo proceso. La pérdida real de una respuesta requiere un ensayo específico. La suite usa el router real. La [inspección en Chromium](resultados-finales.md#resultados-reproducibles) complementa estas pruebas.

## Mutaciones

`scripts/mutations.ps1` compiló siete mutantes aislados y Verus rechazó los siete por postcondiciones incumplidas. La preparación comprueba que cada edición tenga un único anclaje y clasifica por separado los fallos de compilación. Los contratos y el código del checkout se mantuvieron intactos. Los diagnósticos resumidos están en los [resultados de mutaciones](../verification/results/mutations-windows.json). Las mutaciones adicionales de saldo, instantánea y conversión registradas en el plan quedan pendientes.

El [workflow de GitHub Actions](../.github/workflows/verification.yml) ejecuta los controles, la compilación con Cargo-Verus, el lema, pruebas y las siete mutaciones. La ejecución local se realizó en Windows. El bootstrap fija Rust 1.100.0 con `rustc-dev` y `llvm-tools`, y prepara el `PATH` nativo para que Cargo encuentre `cargo-verus` en runners Linux. El job de Ubuntu 24.04 pasó en el commit `d41762545c7290a619e2f802818bdaae4b436b0b`, corrida [47380985134](https://github.com/Joshep-c/SafeEnroll/actions/runs/47380985134): bootstrap, descarga, verificación, 11 pruebas, 7 mutaciones y artefacto de evidencia. Los intentos previos fallaron por inicialización de entorno y por el código de salida residual del control negativo esperado; ambos problemas se corrigieron antes del resultado exitoso.
