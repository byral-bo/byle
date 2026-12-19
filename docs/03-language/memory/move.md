# Move semantics

En una transferencia de ownership, el valor de origen deja de ser propietario
del recurso. El análisis MIR usa la clasificación indicada abajo; no implica
que todo escape, préstamo, campo compuesto o salida de bloque tenga hoy una
regla completa. Consulta también [ownership](../types/ownership.md) y la
[matriz de conformidad](../../../tests/SYNTAX_CHECKLIST.md).

## Tipos rastreados actualmente como Move

`is_move_type` en `crates/byc_mir/src/mir/mod.rs` clasifica como Move:

| Familia | Tipos MIR |
|---|---|
| Texto | `str` |
| Colecciones heap | `[T]`, `{K: V}`, `set<T>`, `queue<T>`, `stack<T>`, `deque<T>`, `linked_list<T>` |
| Recursos | `box<T>`, `chan<T>` |

Escalares y punteros raw no se rastrean como Move. `bytes`, slices, arrays
fijos (`[T, N]`) y structs por valor tampoco forman parte de esta clasificación
general en la implementación actual. Eso no significa que copiar esos valores
sea siempre seguro: `bytes` usa gestión manual y structs/arrays pueden contener
datos pointer-backed cuyo lifecycle no se destruye recursivamente. La prueba
[`32_aggregate_move_return.by`](../../../tests/syntax/32_aggregate_move_return.by)
confirma la lectura de un `str` anidado después de retornar el agregado, pero
la inspección MIR confirma que falta destruir ese campo al final de vida; puede
haber fugas. `Result`
requiere tratamiento especial; la limpieza de un `Result` heap-owning
descartado sin `match` aún no está modelada.

## Transferencia y clonación

```by
original = "Byle"
independent = original.clone()
```

`clone()` crea una copia para los tipos y formas que tienen lowering
implementado; no asumir clonación recursiva de elementos ni soporte universal.
Las pruebas de valor para `str`, lista y diccionario están en
[`25_clone_semantics.by`](../../../tests/syntax/25_clone_semantics.by).

El uso después de move debe rechazarse para los caminos cubiertos por el
análisis. Los modos `&T` y `^&T` son préstamos y no transferencias ordinarias;
los parámetros `T` se prestan por defecto; `^name: T` transfiere ownership al
callee, que libera el valor al salir si no lo retorna ni lo vuelve a transferir.
Las llamadas runtime/extern prestan sus argumentos salvo operaciones ABI que
transfieren ownership explícitamente; aun así, el análisis comprueba que el
valor prestado siga vivo. Una lectura runtime tras un move condicional se
rechaza en [`18_branch_dependent_use_after_move.by`](../../../tests/negative/18_branch_dependent_use_after_move.by).
Si el valor ya no se usa tras la unión, el análisis inserta cleanup en la arista
propietaria; cuando el predecessor tiene varias salidas, crea un bloque
trampoline para ejecutar el destructor solo en esa arista. Lo cubren
[`30_branch_move_join_cleanup.by`](../../../tests/syntax/30_branch_move_join_cleanup.by)
y una prueba estructural MIR. La transferencia de aliases y aggregates
complejos sigue abierta, así que no debe generalizarse esta garantía. La
cobertura restante está enumerada en
[`SYNTAX_CHECKLIST.md`](../../../tests/SYNTAX_CHECKLIST.md).
