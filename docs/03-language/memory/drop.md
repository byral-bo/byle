# Destrucción y liberación de recursos

El compilador inserta destructores nativos para locales Move que el análisis
considera todavía vivos al retornar de una función. El análisis está en
`crates/byc_mir/src/borrow_analysis/mod.rs`; no es todavía un sistema general
de `Drop` recursivo para todos los tipos ni una garantía de liberación al final
de cada bloque léxico.

## Cobertura actual

- Las familias Move soportadas reciben el destructor correspondiente al
  runtime (por ejemplo, `by_free` para `str` y `by_list_free` para listas) al
  salir por los retornos cubiertos.
- Los payloads heap-owning de `Result` inspeccionados en `match` se liberan al
  terminar el brazo si siguen siendo propiedad de este; retornarlos transfiere
  el ownership. Las regresiones están en
  [`22_result_propagation.by`](../../../tests/syntax/22_result_propagation.by)
  y en los tests unitarios de `byc_mir`.
- Al descartar un `Result` sin `match`, el runtime nativo lee su discriminante
  y libera el payload activo para las familias con destructor. E2E cubre el
  error `str` y el éxito `[i32]` tanto directamente como mediante una variable:
  [`26_result_discard_cleanup.by`](../../../tests/syntax/26_result_discard_cleanup.by).
  El helper WASM soporta actualmente solo `str` y listas.
- El análisis MIR ahora genera cleanup recursivo para campos propietarios
  directos y agregados anidados conocidos de structs/clases. Sin embargo,
  `tests/syntax/32_aggregate_move_return.by` solo comprueba acceso y
  transferencia de ownership, no observa directamente que cada recurso se
  libere exactamente una vez. La misma prueba de agregado anidado falla en el
  smoke WASM (`-5`), así que esta ruta todavía no está validada en WASM. La
  inicialización parcial, campos enum dentro de agregados y reemplazo de campos
  no están cubiertos; no asumir garantía completa para esos casos.
  `tests/negative/19_use_after_move_into_struct_field.by` confirma que el
  origen deja de poder usarse después de transferirlo al campo.
- El MIR conserva ahora los tipos de payload por variante. Al salir del scope
  del enum propietario, el análisis consulta el discriminante y libera solo
  los payloads directos cuyo tipo tiene destructor nativo (incluidos `str`,
  listas y las demás familias cubiertas por `by_enum_drop_payload`). Los
  patrones leen payloads sin tomar el ownership del enum. El E2E
  `tests/syntax/33_owning_enum_payload.by` comprueba que un `str` retornado
  dentro del enum sigue legible tras transferir el enum a otro local, que su
  cleanup no causa doble liberación y que un payload entero de otra variante no
  se interpreta como puntero propietario. El mismo caso prueba cleanup en
  retorno temprano y retorno normal.
  Payloads que son structs/classes propietarios, limpieza de agregados anidados
  y reemplazo parcial siguen sin cobertura. El helper WASM despacha actualmente
  solo `str` y listas; otros payloads propietarios enumerados compilan pero no
  se liberan en WASM hasta completar la paridad de runtime. No asumir que esta
  implementación resuelve esos casos.
- Si un valor ya no se usa después de una unión y solo permanece vivo por una
  de las aristas, se libera en esa arista. Para predecessors condicionales el
  análisis inserta un trampoline, evitando ejecutar el destructor en la rama
  que movió el valor. Lo cubren `tests/syntax/30_branch_move_join_cleanup.by`
  y una prueba estructural MIR. Aliases y aggregates complejos siguen fuera de
  esta garantía acotada.
- `bytes` y punteros raw requieren la API de liberación que corresponda; no
  pasar un handle arbitrario a `by_free`.

El orden de destrucción no constituye hoy una garantía normativa de orden
LIFO. No dependas de él para coordinar recursos. Las limitaciones y pruebas
pendientes se mantienen en la
[matriz de conformidad](../../../tests/SYNTAX_CHECKLIST.md).
