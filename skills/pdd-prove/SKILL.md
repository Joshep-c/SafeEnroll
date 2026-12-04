---
name: pdd-prove
description: >-
  Implementa contratos aprobados de SafeEnroll y verifica el núcleo ejecutable,
  la integración concurrente y mutaciones de la implementación con Verus.
---

# pdd-prove

Adaptación local del flujo de Microsoft Research y GitHub Next. Emplea la
especificación aprobada en [los contratos](../../docs/contratos-verus.md) y el
orden de tareas de [la intención](../../docs/pdd-plan.md). Comprueba Rust y
Verus con el control positivo y negativo de `scripts/toolchain/smoke.ps1`.

1. Verifica el código ejecutable que empleará Axum. Revisa, desde la ruta de
   producción, qué símbolo adopta cada decisión y actualiza su vínculo de
   trazabilidad. Mantén las especificaciones constantes durante la prueba.
2. Comprueba que las rutas y las lecturas observables pasan por la frontera de
   sincronización aprobada. Ejecuta las pruebas de integración y concurrencia
   para las hipótesis externas. Etiqueta sus resultados como evidencia empírica.
3. Aplica cada mutación a una copia aislada de la implementación. Confirma que
   el original pasa y que el mutante compila hasta la fase pertinente.
   Una obligación detecta el mutante si la desviación hace fallar su prueba.
   Registra mutantes supervivientes, detectados e inválidos con el criterio
   de clasificación, el comando y el diagnóstico. Repite la comprobación
   contra el original.
4. Devuelve contradicciones, brechas o cambios de confianza a `pdd-plan`
   para revisión humana. Conserva el contrato aprobado durante ese proceso.
