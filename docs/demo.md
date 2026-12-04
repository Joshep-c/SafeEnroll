# Demostración de SafeEnroll en tres minutos

## Preparación fuera de cámara

Desde la raíz, con las herramientas instaladas:

```powershell
. ./scripts/toolchain/env.ps1
cargo verus build --locked --offline
./scripts/mutations.ps1
cargo run --locked --offline
```

Guarda la ruta `detalle` que el script muestra para el mutante `sobrecupo`. Abre su log en una terminal aparte. Abre la aplicación en `http://127.0.0.1:3000/` y ten listos el [contrato](contratos-verus.md), el [resumen técnico](resultados-finales.md) y la [evidencia de P10](../verification/concurrency/README.md). Usa una ejecución nueva del servidor y el código ficticio `DEMO-0001`.

| Tiempo | Qué mostrar | Qué decir |
| --- | --- | --- |
| 0:00–0:25 | Catálogo y cupos de un grupo. | Dos solicitudes pueden competir por la última plaza. También importa que una misma persona no pueda matricularse dos veces en el taller o elegir horarios superpuestos. |
| 0:25–0:50 | Tabla de la transición y contrato de `enroll`. | El contrato especifica cuándo confirmar, en qué orden se evalúan los rechazos y cómo se conserva el resultado de un reintento. La cantidad de verificaciones que reporta Verus no es la cantidad de requisitos. |
| 0:50–1:20 | Seleccionar `DEMO-0001`, buscar Acondicionamiento Físico, matricular en A-1 y abrir Matrículas. | Axum ejecuta el mismo núcleo que se compiló con Cargo-Verus. El horario del catálogo es histórico y los cupos y estudiantes son de demostración. |
| 1:20–2:00 | Laboratorio, opción «Último cupo». Ejecutar y señalar ambos brazos. | El laboratorio crea estado separado. En la ejecución documentada, SafeEnroll asignó una plaza y rechazó la otra solicitud. El control de referencia aceptó ambas. |
| 2:00–2:30 | Log del mutante `sobrecupo`. Mostrar el cambio `>=` por `>` y el error de postcondición. | El mutante compila. El verificador detecta que el resultado ya no coincide con la especificación original. Usa el log guardado para evitar una compilación durante el vídeo. |
| 2:30–2:55 | Resumen y estado de P10. | Las garantías del dominio se complementan con experimentos. P10 queda parcial si el vínculo entre la publicación del candado y los intervalos externos no está mecanizado. |

Para repetir la grabación, reinicia el servidor antes de matricular. Si una consulta o prueba tarda, muestra la [captura guardada del laboratorio](../verification/results/browser/04-laboratorio.png) y aclara que corresponde a una ejecución previa.
