# Evidencia de refinamiento concurrente

## Qué comprueba Verus

El almacén ejecutable adquiere un único `vstd::rwlock::RwLock` para cada alta o consulta. El valor protegido contiene el estado y un historial fantasma que el verificador borra al compilar. El predicado del candado exige que la secuencia empiece en el estado vacío, que cada evento empiece en el estado final del evento anterior y que la última publicación coincida con el estado protegido. [Implementación](../../crates/domain/src/concurrent.rs).

- Un alta ejecuta el `enroll` del dominio, que cumple `step`. La publicación agrega un evento con esa petición, los registros anterior y posterior y el resultado que devuelve el método. Esto incluye rechazos y repeticiones cuyo estado puede ser idéntico.
- Una consulta adquiere el mismo candado, proyecta el estado observado y devuelve datos propios. El contrato de la instantánea enlaza sus cupos y matrículas con esa única vista. Su evento conserva los registros antes y después de la consulta.
- Ambas operaciones comprueban que el historial previo se extiende en exactamente un evento antes de llamar a `release_write`. La posición del evento distingue invocaciones que llevan la misma clave de idempotencia.
- El lema de precedencia demuestra que un orden de publicaciones dentro de sus intervalos de llamada respeta el orden real entre llamadas no superpuestas. Una publicación con respuesta pendiente puede permanecer en el historial. [Lema](precedence.rs).

## Correspondencia con el candado real

En `vstd` 0.0.0-2026-11-29-0413, `acquire_write` retira de una `PCell` el valor mediante un permiso exclusivo ligado a esa instancia. `release_write` escribe el valor completo y vuelve a depositar el permiso al publicar `store(false)` de forma atómica. Por ello, la siguiente adquisición recibe juntos el estado y su historial. La aplicación mantiene privado el candado, comienza su operación antes de adquirirlo y devuelve el resultado después de la liberación. La publicación cae dentro de la llamada y el candado serializa su orden. Una llamada pendiente sin liberación no ha publicado un evento. [Fuente de la dependencia fijada](https://docs.rs/crate/vstd/0.0.0-2026-11-29-0413/source/rwlock.rs).

P10 tiene evidencia mecánica del historial secuencial publicado y del lema de precedencia. La correspondencia entre los intervalos de las llamadas públicas y el `store(false)` interno queda como argumento de composición revisado en el código. El contrato público de `release_write` exige el invariante del valor publicado y no expone un evento o callback para probar esa correspondencia dentro del cliente. Sigue pendiente el teorema mecánico que una todas estas premisas con los intervalos observables. La prueba tampoco garantiza progreso, ausencia de interbloqueo ni orden FIFO. [Contrato de `WriteHandle`](https://verus-lang.github.io/verus/verusdoc/vstd/rwlock/struct.WriteHandle.html).

## Ensayo de acceso al punto atómico

El control positivo de `publication_hook.rs` retiene el permiso de un `PAtomicU64` en un `AtomicInvariant`. Verus comprueba que el `store` y la extensión exacta de la secuencia fantasma se producen dentro del mismo bloque atómico. El control negativo intenta abrir el invariante cliente alrededor de `WriteHandle::release_write`. Verus rechaza esa llamada con `open_atomic_invariant cannot contain non-atomic operations`. El diagnóstico apunta a `handle.release_write(value)`. Aunque la implementación interna publica atómicamente, el cliente no puede usar toda la llamada como la instrucción atómica de su propio invariante. [Código del ensayo](publication_hook.rs), [Invariantes atómicos de Verus](https://verus-lang.github.io/verus/verusdoc/vstd/macro.open_atomic_invariant.html).

Una extensión upstream que exponga una actualización lógicamente atómica en el `store(false)` permitiría adjuntar el recurso de historial sin cambiar el punto acordado. Otra opción es verificar un candado exclusivo que transfiera el permiso de una `PCell` y actualice el historial en el mismo atómico de liberación. Esta última opción reutiliza las primitivas de `vstd`, pero cambia el mecanismo aprobado. El ensayo positivo verifica el patrón de actualización y todavía no demuestra ese candado completo. [Especificaciones atómicas](https://verus-lang.github.io/verus/guide/logatom-spec.html).

## Reproducción

```powershell
. ./scripts/toolchain/env.ps1
verus --crate-type lib --verify-module concurrent crates/domain/src/lib.rs
verus verification/concurrency/precedence.rs
verus verification/concurrency/publication_hook.rs
verus --cfg rwlock_negative verification/concurrency/publication_hook.rs
```

En Windows x64, Verus 0.2026.11.29.f823b28 verificó 10 obligaciones internas del módulo concurrente sin errores con el filtro de módulo. Los ensayos independientes de precedencia y publicación atómica verificaron una obligación cada uno sin errores. El control con `rwlock_negative` devolvió código 1 y el diagnóstico de atomicidad indicado arriba.
