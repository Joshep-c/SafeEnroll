# Resultados técnicos de SafeEnroll

SafeEnroll es un prototipo local para matrículas concurrentes en talleres extracurriculares UNSA. El problema abordado es que solicitudes simultáneas pueden sobrepasar cupos, duplicar una matrícula o aceptar horarios incompatibles. La solución ejecuta una transición secuencial verificada bajo un candado compartido y conecta ese mismo núcleo con Axum. Las matrículas se mantienen en memoria y se pierden al reiniciar.

El catálogo reconstruido de 2026-III contiene 287 grupos y 574 sesiones. Es una fuente histórica, no una convocatoria vigente. Los códigos de estudiantes y las capacidades son sintéticos; la aplicación no autentica personas ni representa un sistema institucional.

## Arquitectura y herramientas

- `crates/domain/src/lib.rs`: tipos, especificación ejecutable, validaciones y transición formal de matrícula.
- `crates/domain/src/concurrent.rs`: almacén encapsulado en `vstd::rwlock::RwLock`, historial fantasma de eventos y consultas por instantánea.
- `src/service.rs` y `src/main.rs`: servicio de aplicación y rutas Axum/Tokio que invocan el crate verificado.
- `src/catalog.rs`: validación y carga del catálogo y padrón local.
- `src/lab.rs`: experimentos aislados y comparador vulnerable, con estado nuevo por corrida.
- `web/`: interfaz de catálogo, matrícula, consultas y laboratorio.
- `verification/concurrency/`: pruebas de precedencia y ensayo del límite de publicación de `RwLock`.

El entorno observado fue Windows x64: Rustup 1.29.3; Rust/Cargo 1.100.0 `x86_64-pc-windows-msvc`; Verus `0.2026.11.29.f823b28`; Z3 4.16.0; Visual Studio 2022 con herramientas VC++ x64; Axum/Tokio fijados en `Cargo.lock`; Chromium 158.0.8127.109 y Playwright 1.64.1 para la inspección del navegador. El toolchain verificado está en [evidencia-toolchain.md](evidencia-toolchain.md). No se reinstalaron las herramientas locales.

## Aplicación de PDD

`pdd-plan` formalizó el problema, el [grafo de tareas](pdd-plan.md), las decisiones D1–D10 y los requisitos antes de implementar. `pdd-prove` convirtió la intención en los contratos P01–P12, obtuvo aprobación humana y trabajó sobre el mismo núcleo que integra Axum. Incluyó controles positivos y negativos, pruebas, experimentos y mutaciones. `pdd-ship` reúne la compilación y pruebas en [CI](publicacion.md), guarda evidencia local y configura un workflow reproducible.

La metodología local es una adaptación inspirada en los flujos publicados por [Microsoft Research](https://www.microsoft.com/en-us/research/blog/formally-verifying-agent-written-full-stack-web-apps-with-pdd-kit/) y [GitHub Next](https://githubnext.com/projects/pdd-kit/). **No se instaló ni se afirma haber ejecutado el PDD Kit oficial**: la investigación no encontró una distribución pública instalable. Las skills `skills/pdd-plan`, `skills/pdd-prove` y `skills/pdd-ship` son workflows locales de este repositorio.

Las decisiones aprobadas abarcan: padrón ficticio y rechazo de desconocidos (D1); unicidad por estudiante/taller/período (D2); cupo por grupo, predeterminado sintético 30 y sin FIFO (D3); comparación semiabierta de todas las sesiones y compatibilidad en extremos (D4); talleres distintos compatibles sin tope inicial (D5); idempotencia por clave, ámbito y contenido, conservando el primer resultado (D6); catálogo histórico y Vóley C-2 deshabilitado (D7); catálogo fijo y proceso en memoria (D8); solo altas (D9); selección manual ficticia y loopback (D10). El contrato aprobado conserva el blob Git `d796eb84e58c9f98f55048cdeaab52d8af1112cd` del commit `936755a`.

## Trazabilidad de P01–P12

La demostración del núcleo corresponde a `cargo verus build --locked --offline`: Verus informó 2.357 verificaciones de `vstd` y 56 del crate SafeEnroll, con cero errores. La fila “formal” se refiere a obligaciones verificadas del núcleo, no al cierre de toda la integración ni a una demostración completa de P10.

| Requisito | Contrato | Código principal | Evidencia formal | Evidencia empírica | Estado y límite |
| --- | --- | --- | --- | --- | --- |
| No exceder el cupo | P01 | `valid_records`, `occupied_push`, `step` en `crates/domain/src/lib.rs` | Límite y preservación por transición | 30/100 y 30/1.000 con capacidad 30; último cupo | Verificado en el núcleo; pruebas no prueban toda ejecución posible por sí solas. |
| Saldo exacto y no negativo | P02 | `available`, `occupied` | Saldo igual a capacidad menos ocupación, dado el invariante | Consultas y saldo en experimentos | Verificado en el núcleo y observado en integración. |
| Una matrícula del taller | P03 | `duplicate`, `admissions_compatible` | Unicidad compuesta | Mismo grupo y grupos distintos del mismo taller | Verificado; idempotencia devuelve resolución registrada. |
| Sin cruce de horarios | P04 | `groups_overlap`, `schedule_conflicts` | Cuantificación sobre pares de sesiones e intervalos semiabiertos | Cruce rechazado; sesiones contiguas aceptadas | Verificado en el núcleo; carga del horario se valida en Rust. |
| Aceptar petición admisible | P05 | `admissible`, `evaluate_new`, `enroll` | Correspondencia de éxito y testigo `available_first_enrollment` | Alta normal desde UI y tests | Verificado en el dominio con los supuestos explícitos del contrato. |
| Rechazar según precedencia | P06 | `evaluate`, `evaluate_new`, `step`; `src/service.rs` | Resultado total y orden fijado en el contrato | Tests de API y controles negativos de mutaciones | Núcleo verificado; la traducción HTTP se prueba empíricamente. |
| No alterar matrículas al rechazar | P07 | `step`, secuencia `admissions` | Postcondición preserva matrículas; puede añadirse el resultado idempotente | Tests de rechazo y mutante que modifica estado | Verificado en el núcleo. |
| Reintento idempotente | P08 | `find_record`, `step`, `EnrollmentStore::enroll` | Se conserva resolución de clave ya conocida | Tests de retry/conflicto; mutante detectado | Verificado; pérdida efectiva de una respuesta de red no se simuló. |
| Estado y snapshot coherentes | P09 | `State::invariant`, `Snapshot::matches_observation`, `snapshot` | Proyecciones ligadas a un mismo estado adquirido | Lectura integrada y pruebas de snapshot | Verificado para la vista protegida; no incluye durabilidad. |
| Orden linealizable externo | P10 | `concurrent.rs`, historial fantasma, `precedence.rs` | Historial secuencial y lema de precedencia verificados por separado | Contención y corridas con barrera | **Parcial**: falta derivar mecánicamente los intervalos externos desde la publicación interna de `release_write`. Ver [análisis y ensayo](../verification/concurrency/README.md). |
| Aritmética e índices seguros | P11 | `available`, `count_occupied`, `overlap`; `src/catalog.rs` | Cálculos tipados y obligaciones del núcleo | Parser y casos de horas/rango | Núcleo verificado; conversión de entradas se comprueba con tests Rust. |
| Referencias válidas | P12 | `Catalog::new`, `valid_record`; cargador | Dominio limitado a entidades validadas y persistencia de validez | Carga, padrón y pruebas de catálogo | Núcleo verificado; procedencia semántica del PDF se contrasta fuera de Verus. |

La [revisión de brechas](gap-review.md) conserva clasificación, vacuidad/supuestos revisados y límites. Las verificaciones formales no implican garantías de progreso, FIFO, ausencia de interbloqueo o durabilidad. No se debilitaron contratos ni se amplió la frontera de confianza para cerrar una prueba.

## Resultados reproducibles

| Clase | Comando/evidencia | Resultado observado |
| --- | --- | --- |
| Smoke Verus | `pwsh -NoProfile -File scripts/toolchain/smoke.ps1` | Positivo: 1 verificada, 0 errores. Negativo: 0 verificadas, 1 error en la aserción intencional `negative.rs:5`. |
| Compilación verificada | `cargo verus build --locked --offline` | `vstd`: 2.357 verificadas; SafeEnroll: 56 verificadas; 0 errores; app compilada. |
| Pruebas automatizadas | `cargo test --workspace --locked --offline` | 11 aprobadas, 0 fallidas. |
| CI local integral | `pwsh -NoProfile -File scripts/ci.ps1` | Exit 0 en el commit `f78753d6b1386d0517487ed05176c1c249acea62`: smoke, build, precedencia, hook, rechazo esperado de hook, tests, sintaxis JS y 7 mutaciones. Evidencia en `.tools/ci-evidence/e625bd74-8375-4f61-9e2d-f24a86d37bfa/`. |
| Experimentos | `./scripts/experiments.ps1` con servidor disponible | 10 escenarios: cupo exacto 30/30; sobredemanda 30/100 y 30/1.000; último cupo 1 de 2; duplicado, grupos del taller y cruce rechazados; contiguos aceptados; reintento con dos éxitos y una matrícula. Ninguna violación protegida observada. [JSON](../verification/results/experiments-windows.json). |
| Mutation Check | `./scripts/mutations.ps1` | 7/7 detectados formalmente, 0 supervivientes, todos los mutantes compilaron; las obligaciones incumplidas incluyen postcondiciones. No se ejecutaron mutaciones pendientes del plan. [JSON](../verification/results/mutations-windows.json). |
| Navegador | `node scripts/browser-check.cjs` | Chromium 158.0.8127.109, Playwright 1.64.1; catálogo, matrícula en pestañas concurrentes, último cupo, duplicidad, cruce, laboratorio aislado y 390 px; cero errores de consola. [Registro](../verification/results/browser/ejecucion.json). |

Las corridas del laboratorio contrastan una implementación protegida con un control de referencia que usa un mecanismo distinto. Sus tiempos no aíslan el coste del candado. El brazo de referencia llegó a 100 confirmaciones con 30 cupos y mostró sobrecupo; SafeEnroll acabó en 30. El [JSON](../verification/results/experiments-windows.json) contiene valores por escenario y brazo.

Cinco capturas verificables: [catálogo](../verification/results/browser/01-catalogo.png), [matrícula](../verification/results/browser/02-matricula.png), [sin cupo](../verification/results/browser/03-sin-cupo.png), [laboratorio](../verification/results/browser/04-laboratorio.png) y [móvil](../verification/results/browser/05-movil.png). El archivo de ejecución consigna cero errores de consola y el SHA-256 del ejecutable probado (`4deab9404fd835300bbd5cdf2f3b70801056e2ef6680b6e77a50366f3561f65d`). Las correcciones de icono, etiqueta singular, actualización de estado y escala compartida se verificaron en la ejecución registrada. Reproducción de navegador en Windows, con puerto 3000 libre:

```powershell
npm install --prefix .tools/browser --no-save playwright@1.64.1
$env:SAFEENROLL_PLAYWRIGHT = (Resolve-Path .tools/browser/node_modules/playwright).Path
$env:SAFEENROLL_BROWSER = 'C:/Program Files/Google/Chrome/Application/chrome.exe'
node scripts/browser-check.cjs
```

## Entrega y limitaciones

El [guion de demostración de tres minutos](demo.md) prioriza evidencias precomputadas. La [guía de CI y publicación](publicacion.md) detalla la verificación local y el envío remoto. CI pasó localmente en Windows y GitHub Actions pasó en Ubuntu 24.04 para `d41762545c7290a619e2f802818bdaae4b436b0b`, corrida [47380985134](https://github.com/Joshep-c/SafeEnroll/actions/runs/47380985134). Se conservaron ambos conjuntos de evidencias. El commit posterior solo actualiza este informe con el resultado remoto.

La aplicación no guarda matrículas entre reinicios, no integra padrón o identidad institucionales y no certifica disponibilidad de producción. P10 continúa parcial. No se afirma rendimiento comparativo, equidad FIFO, progreso ni escalabilidad de múltiples instancias. El PDD Kit oficial no se ejecutó; esta entrega documenta una adaptación local.

| Commit | Aporte |
| --- | --- |
| `936755a` | Aprobación P01–P12 y frontera. |
| `b57878b` | Catálogo y padrón sintético. |
| `f6f05ae` | Toolchain fijado y controles. |
| `ebe3d68`, `ff87260` | Núcleo/verificación concurrente e integración Axum. |
| `f2d59df` | Interfaz. |
| `c2dd8fd` | Experimentos y siete mutaciones. |
| `2971d24` | CI inicial. |
| `77d0531`, `2e738cc` | Navegador, capturas y relación con ejecutable. |
| `1a6de81` | Ensayo P10 y Gap Review. |
| `ef2dd43` | Componentes Verus fijados y CI local completo con artefactos. |
| `2213fcc` | Publicación condicionada a autorización y exclusión de secretos locales. |
| `f78753d` | Informe consolidado, matriz de trazabilidad y guion de demostración. |
| `e5bba60` | README de entrada con instalación, stack, verificación y capturas. |
| `c18511e`, `168e6fa`, `d417625` | Correcciones de bootstrap Linux descubiertas y cerradas en GitHub Actions. |
