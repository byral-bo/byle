# Sistema de tipos: estado comprobado

Esta página resume el sistema implementado, no una promesa de ortogonalidad
completa. La referencia de sintaxis principal está en
[`docs/15-byle-syntax-reference.md`](../15-byle-syntax-reference.md); la
evidencia y las brechas están en
[`tests/SYNTAX_CHECKLIST.md`](../../tests/SYNTAX_CHECKLIST.md).

## Tipos y formas reconocidos

El compilador incluye enteros `i8`–`i64` y `u8`–`u64`, `f32`, `f64`, `bool`,
`char`, `str`, `void`, `ptr` y el tipo integrado `bytes`. `never` no está
implementado como tipo divergente.

| Forma | Significado/estado |
|---|---|
| `[T]` | Lista dinámica canónica; `{T}` y `list<T>` son alias de sintaxis heredados. |
| `[T, N]` | Array fijo reconocido; verificar backend, tamaño y elementos por caso. |
| `{K: V}` | Diccionario. |
| `set<T>`, `queue<T>`, `stack<T>`, `deque<T>`, `linked_list<T>`, `chan<T>` | Tipos compuestos; integración y cobertura varían por módulo. |
| `&T`, `^T`, `^&T` | Formas de préstamo y binding mutable; no se garantiza que sean combinables con todo tipo. |
| `T?` | Opcional; `none` es ausencia. |
| `T!` | Resultado fallible; actualmente `Result<T, str>`. |
| `Result<T, E>` | Exige dos argumentos y `E = str`; otros errores se rechazan. |
| `box<T>`, `(T, U)`, `fn(...) R` | Reconocidos en partes del parser/pipeline; no asumir soporte uniforme en runtime/ABI. |

Que una forma aparezca en AST o parser no prueba que typechecker, lowering,
backend y runtime soporten todas sus combinaciones.

## Clasificación MIR de ownership

El clasificador `is_move_type` rastrea como Move `str`, listas, diccionarios,
sets, queues, stacks, deques, linked lists, boxes y channels. Escalares y
punteros raw no son Move en ese análisis. `bytes`, arrays fijos, slices y
structs por valor están fuera de la clasificación general; esto no implica
clonación ni destrucción recursiva de campos. `Result` necesita manejo
condicional por discriminante y su lifecycle aún tiene brechas.

No inferir que todo valor fuera de Move es semánticamente `Copy` seguro, ni
que todo Move se libera correctamente en cualquier salida. Ver
[ownership](../03-language/types/ownership.md) y
[destrucción](../03-language/memory/drop.md).

## Tipos opcionales y fallibles

`none` y `null` son distintos: `none` corresponde a `T?`; `null` representa un
puntero nulo para `ptr`. `None` no es un literal del lenguaje. `expr!` propaga
el error de un resultado compatible; no desenvuelve opcionales. `Result<T, E>`
usa `str` como único tipo de error admitido. La limpieza de un `Result`
heap-owning descartado sin `match` todavía no está modelada.
