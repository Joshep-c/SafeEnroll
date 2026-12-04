---
name: pdd-ship
description: >-
  Prepara una entrega de SafeEnroll con CI reproducible, evidencia de Verus
  y pruebas vinculadas a los contratos aprobados.
---

# pdd-ship

Adaptación local del flujo de Microsoft Research y GitHub Next. Lee
[la matriz de intención](../../docs/pdd-plan.md) y la versión aprobada de
[los contratos](../../docs/contratos-verus.md). Ejecuta los mismos comandos que
CI sobre el commit de entrega con el entorno fijado.

1. Exige en CI una verificación exitosa del núcleo de producción y las pruebas
   del adaptador. Comprueba que un fallo de Verus o de una prueba falla el job.
2. Registra para cada obligación el símbolo, el comando, su resultado, el
   alcance probado, las observaciones empíricas y las hipótesis pendientes.
   Incluye la revisión de mutantes y un escenario de concurrencia reproducible.
3. Verifica instalación, arranque y uso del prototipo con el README. Conserva
   los commits por tarea y entrega los artefactos autorizados. Cualquier push
   requiere autorización.
