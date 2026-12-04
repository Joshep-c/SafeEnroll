---
name: pdd-plan
description: >-
  Formaliza o revisa la intención, decisiones, contratos Verus y frontera de
  confianza de SafeEnroll antes de implementar cambios de matrícula.
---

# pdd-plan

Adaptación local del flujo de Microsoft Research y GitHub Next. Lee
[la intención](../../docs/pdd-plan.md) y
[los contratos](../../docs/contratos-verus.md). Sigue la evidencia de cada
requisito hasta una obligación con identificador estable. Conserva las decisiones
aprobadas cuando un cambio afecte solo al mecanismo de implementación.

1. Expón cada elección pendiente en lenguaje funcional y explica qué resultado
   cambia. Mantén la correspondencia con los contratos y el límite de prueba.
2. Revisa la traducción formal desde dos perspectivas. Una comprueba fidelidad al
   negocio con ejemplos de entrada y salida. La otra busca vacuidad, estados
   inalcanzables, carreras no modeladas y supuestos que oculten la propiedad.
3. Registra el alcance exacto aprobado por la persona. Antes de cambiar la lógica
   de dominio exige aprobación de los contratos y supuestos que la rigen.
   Continúa con las tareas independientes del grafo cuando puedan completarse.
