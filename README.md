# SafeEnroll

**Matrículas seguras ante solicitudes concurrentes para talleres extracurriculares de la UNSA.** SafeEnroll es un prototipo local que comprueba las reglas de matrícula con [Verus](https://github.com/verus-lang/verus) y conecta el núcleo verificado con una API [Axum](https://github.com/tokio-rs/axum) y una interfaz web.

> **Demostración académica:** usa el horario histórico 2026-III, estudiantes ficticios y cupos sintéticos. No autentica estudiantes, no persiste matrículas y no debe usarse para una convocatoria real.

## Vista previa

| Catálogo | Matrícula y última plaza |
| --- | --- |
| <img src="verification/results/browser/01-catalogo.png" alt="Catálogo de talleres SafeEnroll" width="480"> | <img src="verification/results/browser/02-matricula.png" alt="Matrícula y consulta en SafeEnroll" width="480"> |

| Rechazo por falta de cupo | Laboratorio concurrente | Vista móvil |
| --- | --- | --- |
| <img src="verification/results/browser/03-sin-cupo.png" alt="Grupo sin cupo disponible" width="320"> | <img src="verification/results/browser/04-laboratorio.png" alt="Comparación del laboratorio de concurrencia" width="320"> | <img src="verification/results/browser/05-movil.png" alt="Interfaz SafeEnroll en pantalla móvil" width="220"> |

Las [cinco capturas](verification/results/browser/) corresponden a una ejecución de navegador con Chromium 158.0.8127.109 y Playwright 1.64.1. La [evidencia JSON](verification/results/browser/ejecucion.json) registra los escenarios, el hash del ejecutable y cero errores de consola.

## Qué puedes probar

- Explorar 287 grupos y 574 sesiones del catálogo histórico de talleres 2026-III.
- Consultar disponibilidad, elegir un estudiante ficticio y matricularlo.
- Ver rechazos por cupo agotado, duplicidad, cruce horario o referencias inválidas.
- Consultar las matrículas del estudiante y observar el comportamiento de reintentos idempotentes.
- Ejecutar un laboratorio concurrente aislado y compararlo con una referencia vulnerable a sobrecupos.

La aplicación sirve en `http://127.0.0.1:3000/`. Su API local incluye `GET /healthz`, `GET /api/catalog`, `GET /api/students`, `GET /api/students/{student}/enrollments`, `POST /api/enrollments` y `POST /api/lab/run`.

## Stack

| Área | Tecnología fijada o utilizada |
| --- | --- |
| Lenguaje y compilación | Rust 1.100.0, Cargo 1.100.0, edición 2024 |
| Verificación | Verus 0.2026.11.29.f823b28, `vstd`, Z3 4.16.0 y Cargo-Verus |
| Servidor | Axum 0.8.9, Tokio 1.54.1, Serde; versiones exactas en `Cargo.lock` |
| Concurrencia | `vstd::rwlock::RwLock`; el núcleo mantiene un modelo de transición secuencial y un historial fantasma |
| Interfaz | HTML, CSS y JavaScript sin framework |
| Pruebas de navegador | Chromium 158.0.8127.109 y Playwright 1.64.1 para la ejecución registrada |
| CI | GitHub Actions en Ubuntu 24.04, con evidencia guardada como artefacto |

## Instalación

Requisitos: Git y PowerShell 7. En Windows se requiere Visual Studio 2022 con las herramientas C++ x64. En Linux x64 se requiere un compilador nativo y `unzip`. El repositorio fija las versiones en `rust-toolchain.toml`; el bootstrap guarda Rust y Verus dentro de `.tools/` y valida el hash SHA-256 del archivo de Verus descargado.

Desde la raíz del repositorio, en PowerShell 7:

```powershell
# Ejecutar una vez en un checkout que todavía no tenga el toolchain local.
./scripts/toolchain/bootstrap.ps1

# Cargar el Rust y Verus de este repositorio en la sesión actual.
. ./scripts/toolchain/env.ps1

# Comprobar que Verus acepta el caso correcto y rechaza el control incorrecto.
./scripts/toolchain/smoke.ps1

# Descargar dependencias fijadas si no están en la caché local.
cargo fetch --locked
```

Si el toolchain ya está disponible en `.tools/`, omite el bootstrap para evitar descargas innecesarias. Para las versiones detectadas y el resultado del smoke check, consulta [evidencia del toolchain](docs/evidencia-toolchain.md).

## Ejecutar la aplicación

Después de cargar el entorno:

```powershell
. ./scripts/toolchain/env.ps1
cargo verus build --locked
cargo run --locked
```

Abre `http://127.0.0.1:3000/`. La aplicación se enlaza a loopback. Reiniciar el proceso borra matrículas y claves de reintento porque el estado vive en memoria.

Las capacidades predeterminadas son sintéticas. Puedes establecer cupos por ID de grupo antes de arrancar el servidor:

```powershell
$env:SAFEENROLL_CAPACITIES = '{"1":1,"2":60}'
cargo run --locked
```

El catálogo y el padrón son datos locales versionados; su procedencia y preparación están explicadas en [data/README.md](data/README.md). El grupo 281, Vóley C-2, conserva la etiqueta de observado y está deshabilitado para matrícula.

## Verificación y pruebas

Verificar el crate de dominio y compilar la aplicación, ejecutar las pruebas automatizadas y correr los controles de Verus:

```powershell
. ./scripts/toolchain/env.ps1
cargo verus build --locked --offline
cargo test --workspace --locked --offline
verus verification/concurrency/precedence.rs
verus verification/concurrency/publication_hook.rs
verus --cfg rwlock_negative verification/concurrency/publication_hook.rs
```

El último comando debe fallar con el diagnóstico esperado sobre `release_write`; ese rechazo prueba el límite actual de P10. Para ejecutar la suite de cierre (smoke, build, pruebas, controles de concurrencia y mutaciones):

```powershell
pwsh -NoProfile -File scripts/ci.ps1
```

Para los escenarios concurrentes, inicia la aplicación en una terminal y, desde otra, ejecuta:

```powershell
./scripts/experiments.ps1
```

Para comprobar que los contratos detectan regresiones intencionales, ejecuta las mutaciones sobre copias aisladas bajo `.tools/`:

```powershell
./scripts/mutations.ps1
```

Resultados registrados: [11 pruebas automatizadas](docs/evidencia-pdd.md), [10 experimentos](verification/results/experiments-windows.json), [7 mutaciones detectadas](verification/results/mutations-windows.json) y [revisión de navegador](verification/results/browser/ejecucion.json). La [guía de publicación](docs/publicacion.md) explica el workflow y la recuperación del artefacto de CI.

## Estado de las garantías

Las decisiones aprobadas D1–D10 y los contratos P01–P12 están en [plan PDD](docs/pdd-plan.md) y [contratos Verus](docs/contratos-verus.md). Verus reportó 56 verificaciones del crate SafeEnroll y 2.357 de `vstd`, con cero errores. **P10 permanece parcial:** el historial interno y el lema de precedencia se verifican, pero falta demostrar mecánicamente la relación entre la publicación interna de `RwLock` y los intervalos externos de invocación y respuesta. Las pruebas de carga no sustituyen esa demostración. Consulta el [Gap Review](docs/gap-review.md) y los [resultados técnicos](docs/resultados-finales.md) para la matriz, los límites y la evidencia completa.

El proceso no ofrece persistencia, autenticación institucional, equidad FIFO, garantías de progreso ni disponibilidad de producción. El PDD Kit oficial de Microsoft Research y GitHub Next no se instaló ni se afirma haber ejecutado; este repositorio usa workflows locales inspirados en PDD: [pdd-plan](skills/pdd-plan/SKILL.md), [pdd-prove](skills/pdd-prove/SKILL.md) y [pdd-ship](skills/pdd-ship/SKILL.md).

## Contribuir

Antes de modificar el núcleo, lee el plan y los contratos aprobados. Ejecuta el flujo local de `pdd-prove`; no cambies poscondiciones ni supuestos para conseguir una verificación exitosa. Para cerrar el trabajo, sigue [pdd-ship](skills/pdd-ship/SKILL.md). Cambios y evidencias se describen con más detalle en [docs/resultados-finales.md](docs/resultados-finales.md).
