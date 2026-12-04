# Diagnóstico inicial de SafeEnroll

Fecha de corte: 4 de diciembre de 2026 (America/Lima).

## Entorno y Git

| Comprobación | Resultado inicial |
| --- | --- |
| Espacio de trabajo | `E:\TAIS\SafeEnroll`. Al comienzo solo existía `.git`. |
| Git | 2.49.0.windows.1. Rama `main` sin commits y con seguimiento configurado para `origin/main`, cuya referencia local figuraba como ausente. Índice inicial vacío. Identidad de commit configurada. El estado del servidor remoto queda sin verificar. |
| Host | Windows x64, compilación 26300. PowerShell 7.6.9. Visual Studio 2022 Community detectado por `vswhere` con herramientas VC++ x86/x64. |
| Rust y verificación | `rustup`, `rustc`, `cargo`, `verus`, `cargo-verus` y `z3` sin resolver en PATH. Queda pendiente validar el toolchain con una prueba mínima. |
| GitHub y JavaScript | Node.js 22.16.0, npm 11.17.0 y `npx` disponibles. Ejecutable de GitHub CLI detectado, con acceso denegado a su configuración. Se detectó el shim de Copilot de VS Code. |
| Linux y contenedores | Docker CLI 28.5.1 sin conexión al motor en esta sesión. `wsl --list --quiet` devolvió un error de sesión, por lo que se desconoce el estado de las distribuciones. |
| PDF | Poppler disponible para metadatos y renderizado, y Python con `pdfplumber` disponible en el runtime de Codex. |

## PDD Kit oficial

Microsoft Research y GitHub Next presentan PDD Kit como un prototipo de investigación integrado en Chopin. El flujo publicado usa `pdd-plan` para resolver decisiones y aprobar intención, especificaciones y componentes de confianza, `pdd-prove` para probar con Verus, ensayar los componentes de confianza, revisar brechas y comprobar los contratos con mutaciones, y `pdd-ship` para incorporar esas verificaciones a CI y dejar constancia de la evidencia en la entrega. [Microsoft Research](https://www.microsoft.com/en-us/research/blog/formally-verifying-agent-written-full-stack-web-apps-with-pdd-kit/), [GitHub Next](https://githubnext.com/projects/pdd-kit/).

La búsqueda en las fuentes oficiales y en la documentación del repositorio público de Chopin no identificó un repositorio oficial del kit, un paquete, una distribución, una guía de instalación ni una instancia accesible para ejecutarlo desde este entorno. El código público de Chopin y sus flujos de planificación propios tienen su propia instalación. El README documenta Bun, Docker con Compose, una GitHub App y un repositorio de prueba con permisos suficientes, entre otros requisitos. La disponibilidad de Chopin no acredita la disponibilidad del PDD Kit. [Proyecto Chopin](https://githubnext.com/projects/chopin/), [README oficial de Chopin](https://github.com/githubnext/chopin#run-locally).

El repositorio de terceros `itai-gendler/pdd-kit` y su CLI `pdd-toolkit` tienen un flujo propio basado en un modelo de producto y `pdd-map`. Quedaron fuera de la instalación. [Documentación del proyecto de terceros](https://github.com/itai-gendler/pdd-kit/blob/main/docs/from-your-repo.md).

Esta fase adapta manualmente el flujo publicado de `pdd-plan`. La compatibilidad local del kit oficial sigue sin verificar. Si se habilita acceso oficial, se puede incorporar el artefacto de intención y registrar la procedencia y versión del kit empleado.

## Compatibilidad prevista del stack

Rust y Verus son la ruta de verificación de las fuentes oficiales. El ejemplo publicado usa Axum en el servidor. Para SafeEnroll se propone un núcleo Rust verificable y una integración real con Axum. La cobertura formal de la integración dependerá del soporte de la versión fijada y del límite aprobado. [Microsoft Research](https://www.microsoft.com/en-us/research/blog/formally-verifying-agent-written-full-stack-web-apps-with-pdd-kit/), [Axum](https://github.com/tokio-rs/axum).

Verus ofrece binarios para Windows x64 y Ubuntu x64 y requiere la versión concreta de Rust que indica cada release. Windows nativo es candidato para el primer ensayo por las herramientas VC++ detectadas. Antes de fijar versiones para el proyecto, comprobar `rustc -Vv`, `cargo -V`, `verus --version` y ejecutar un ejemplo mínimo aceptado y otro deliberadamente rechazado. Registrar release de Verus, toolchain, plataforma y resultados. [Guía oficial de instalación](https://github.com/verus-lang/verus/blob/main/INSTALL.md), [releases oficiales](https://github.com/verus-lang/verus/releases).

## Horario UPACDR–UNSA 2026-III

Archivo analizado: `HORARIOS TALLERES EXTRACURRICULARES 2026-III env.pdf`, ubicado en Descargas. SHA-256: `c77388227e83bbb5af979c6390541f2a8afd84870debc5d0c9b1a8dde986986c`. Se extrajo el texto de las 22 páginas y se contrastaron visualmente la cabecera y casos representativos. El conteo encontró 287 entradas numeradas del 1 al 287, sin saltos ni duplicados en la numeración, y 574 bloques horarios. Los días publicados van de lunes a sábado. Las columnas son número, taller, día, entrada, salida y ambiente. La portada anuncia el inicio el 5 de octubre. La fecha corresponde al horario publicado para el período 2026-III. El documento carece de cupos, fechas de matrícula, fecha de fin, feriados y reglas de elegibilidad.

| Evidencia | Implicación para el modelo |
| --- | --- |
| N.º 8, Ajedrez A-4, pp. 1–2. El grupo continúa en la página siguiente. | Conservar la relación grupo–sesión al cruzar páginas y conservar la procedencia por bloque. |
| N.º 15, Ajedrez A11, p. 2. Lunes 07:30–08:37 y jueves 12:20–13:27. | Modelar día y horas por sesión. |
| N.º 93, Danza Folklórica A10, p. 8. Puertas 21 y 25 según el día. | Asociar el ambiente a cada sesión. |
| N.º 58 y 60, Canto A-7 y A-9, p. 5. Días y horas iguales. | Conservar grupos distintos y validar sus identificadores con la fuente académica. |
| N.º 2, Acondicionamiento Físico A-2, p. 1, y n.º 51, Calistenia A-2, p. 5. Ambos martes y jueves 09:15–10:22. | Caso de cruce real entre dos talleres. Las etiquetas A-2 se repiten entre talleres. |
| N.º 15, Ajedrez A11, y n.º 17, Atletismo A-1, p. 2. Coinciden el lunes 07:30–08:37 y tienen la otra sesión en días distintos. | Caso de cruce causado por una sola sesión de cada grupo. |
| N.º 56 y 62, Canto A-5 y A11, pp. 5–6. El primero acaba y el segundo empieza a las 16:54 en los mismos días. | Caso de intervalos contiguos para decidir la política de extremos independientemente de la unicidad del taller. |
| N.º 281, Vóley C-2, p. 22. Lunes 03:40–04:47 y martes 15:37–16:44. | Solicitar confirmación a la coordinación antes de publicar ese grupo. Conservar el valor original y registrar cualquier corrección con respaldo y procedencia. |

El número de fila, el código impreso y la página son referencias de origen. Los identificadores de aplicación y la admisión de grupos dependen de las decisiones documentadas en el [borrador de intención](pdd-plan.md). El conteo comprueba la estructura global del PDF. Queda pendiente validar cada grupo cuando se prepare el catálogo utilizable.
