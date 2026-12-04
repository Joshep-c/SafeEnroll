# SafeEnroll

Prototipo de matrícula concurrente para talleres extracurriculares de la UNSA. Usa el horario histórico 2026-III, un padrón ficticio y cupos sintéticos. Las matrículas viven en memoria durante la ejecución. La selección de un estudiante de demostración no ofrece autenticación institucional.

## Estado del repositorio

El [plan](docs/pdd-plan.md) registra D1–D10 y vincula los requisitos con P01–P12. Los [contratos y la frontera de confianza](docs/contratos-verus.md) están aprobados. El [registro del toolchain](docs/evidencia-toolchain.md) documenta los controles de Verus y la [evidencia PDD](docs/evidencia-pdd.md) describe qué se verificó y qué queda abierto en P10.

Los [resultados finales](docs/resultados-finales.md) reúnen las pruebas, las capturas y las instrucciones de publicación. El [guion](docs/demo.md) permite grabar una demostración de tres minutos.

## Entorno y ejecución

Se requiere PowerShell 7, Windows x64 con Visual Studio y las herramientas VC++ x64, o Linux x64 con compilador nativo y `unzip`. Si el checkout aún carece de las herramientas, el script de instalación descarga Rust y Verus en `.tools/` y comprueba la integridad de las descargas.

```powershell
./scripts/toolchain/bootstrap.ps1  # Solo si faltan las herramientas locales
. ./scripts/toolchain/env.ps1
./scripts/toolchain/smoke.ps1
cargo verus build --locked
cargo test --workspace --locked
cargo run --locked
```

La aplicación usa `http://127.0.0.1:3000/`. Reiniciar el proceso reinicia las matrículas y las resoluciones idempotentes. Para cambiar capacidades antes del arranque configura `SAFEENROLL_CAPACITIES` como un objeto JSON de identificadores de grupo a cupos sintéticos, por ejemplo `{"1":0,"2":60}`. El [extractor del catálogo](data/README.md) reproduce el horario y el padrón desde el PDF histórico.

## Arquitectura

- `crates/domain` contiene la transición de matrícula, la especificación secuencial, el catálogo validado y el servicio compartido con `vstd::RwLock`. El lock protege tanto la matrícula como las consultas en instantánea.
- `src` contiene el adaptador Axum/Tokio y el laboratorio. Este crea un servicio independiente por ejecución y compara sus resultados con un control de referencia en memoria.
- `web` contiene la interfaz de catálogo, matrícula y experimentos. Usa la API local para leer el estado y mostrar los resultados observados.

Con el servidor en ejecución, `./scripts/experiments.ps1` ejecuta la serie de experimentos y devuelve los resultados en JSON. `./scripts/mutations.ps1` comprueba la línea base y cambia únicamente copias aisladas bajo `.tools/`.

## Desarrollo

El repositorio adapta los flujos publicados por [Microsoft Research](https://www.microsoft.com/en-us/research/blog/formally-verifying-agent-written-full-stack-web-apps-with-pdd-kit/) y [GitHub Next](https://githubnext.com/projects/pdd-kit/). Para trabajar con Codex, abre la skill de la fase correspondiente.

- [pdd-plan](skills/pdd-plan/SKILL.md) para intención, contratos y aprobación.
- [pdd-prove](skills/pdd-prove/SKILL.md) para verificación del código ejecutable, pruebas y mutaciones.
- [pdd-ship](skills/pdd-ship/SKILL.md) para comprobaciones de CI y evidencia reproducible.
