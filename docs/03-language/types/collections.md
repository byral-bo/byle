# Tipos de colecciones

Esta página sustituye tablas históricas que presentaban todas las operaciones
como verificadas. La sintaxis completa está en
[collections syntax](../syntax/collections.md). “Reconocido” significa que hay
representación en AST/typechecker; no implica cobertura de runtime completa.

| Tipo | Forma canónica | Representación/estado |
|---|---|---|
| Lista dinámica | `[T]` | Tipo `List`; `{T}` y `list<T>` son formas heredadas normalizadas al mismo nodo AST. |
| Array fijo | `[T, N]` | AST `Array`; el backend y límites requieren pruebas por tipo. |
| Slice | `&[T]` | Tipo `Slice`; E2E existente cubre algunos usos básicos. |
| Diccionario | `{K: V}` | AST/type `Dict`; probar claves/valores, ausencia y errores. |
| Set | `set<T>` o `set{...}` | Tipo y runtime; no garantiza todas las operaciones/métodos. |
| Queue | `queue<T>` | Tipo/runtime disponible; cobertura de integración por ampliar. |
| Stack | `stack<T>` | Tipo/runtime disponible; cobertura de integración por ampliar. |
| Deque | `deque<T>` | Tipo/runtime disponible; cobertura de integración por ampliar. |
| Linked list | `linked_list<T>` | Tipo/runtime disponible; cobertura de integración por ampliar. |
| Tuple | `(T, U, ...)` | Representada como `tuple` genérica en el AST. |
| Channel | `chan<T>` | Integración runtime de concurrencia; revisar lifecycle y cierre. |
| Bytes | `bytes` | Tipo integrado; API de `std.bytes` separada. |

## Convenciones

- `[T]` es la lista dinámica recomendada; no confundirla con `[T, N]`.
- `{K: V}` es diccionario. `{T}` como lista es legado y causa ambigüedad visual.
- `^T` indica binding mutable; `&T` y `^&T` son préstamos. Son dimensiones
  distintas del tipo de colección.
- Los métodos disponibles deben documentarse desde las funciones realmente
  conectadas en codegen/runtime y acompañarse de tests de ejecución.
- La asignación `items[index] = value` usa `by_list_set_owned` para elementos
  propietarios con destructor directo conocido (string, lista, diccionario y
  contenedores runtime). El helper consume el valor entrante; si el índice no
  existe, lo destruye para evitar fugas. La E2E
  `tests/syntax/47_owned_list_element_replacement.by` verifica la sustitución
  de un string y su lectura posterior. `push` e `insert` transfieren handles
  propietarios y el lowering de la lista emite cleanup tipado al destruirla.
  Los descriptores de drop recursivos permiten listas anidadas cuyos elementos
  terminan en handles propietarios conocidos; `tests/syntax/48_nested_owned_list_cleanup.by`
  y el smoke WASM cubren sustitución, acceso indexado y lectura mediante un
  alias local prestado en cadenas que terminan en `str`. El análisis MIR
  conserva el origen prestado a través de casts, asignaciones y recargas locales
  para no liberar el alias como un segundo propietario. Rechaza usarlo después
  de reemplazar o retirar el elemento que lo originó; las fixtures
  `tests/negative/47_borrowed_collection_alias_invalidation.by` y
  `tests/negative/48_borrowed_alias_invalidation_across_branch.by` cubren uso
  posterior en el mismo bloque y tras una rama; fixtures negativas 49 y 50
  cubren la invalidación de alias de elementos y su propagación recursiva.
  `tests/syntax/49_borrowed_alias_ends_before_mutation.by` comprueba el alias
  muerto, y `tests/syntax/50_borrowed_nested_container_mutation.by` confirma
  que mutar la lista interna no invalida el alias a esa lista. La fixture
  `tests/syntax/51_borrowed_alias_other_slot_mutation.by` comprueba que una
  sustitución de índice constante distinto mantiene válido el alias. Los
  borrados con `remove_at` invalidan cualquier alias vivo porque desplazan
  elementos; `tests/negative/61_borrowed_alias_remove_other_index.by` comprueba
  el rechazo aunque se quite otro índice, y
  `tests/syntax/55_borrowed_alias_dead_before_remove.by` permite el borrado
  cuando el alias ya no se usa. Los índices dinámicos y joins con reasignaciones de alias se tratan
  conservadoramente; `tests/negative/52_borrowed_alias_branch_reassignment.by`
  comprueba que una rama no oculte el origen anterior del alias. La fixture positiva `tests/syntax/52_borrowed_alias_sequential_reassignment.by` comprueba que reasignar en secuencia permite mutar después el slot anterior. Joins
  complejos y mutaciones indirectas siguen pendientes. El runtime
  WASM no tiene destructores para todos los contenedores y los elementos
  agregados siguen pendientes; no asumir que el ownership de listas está
  resuelto en general.
  `List.clear()` preserva el handle y destruye elementos con drop kind conocido:
  `tests/syntax/56_owned_list_clear.by` ejecuta clear, comprueba la longitud y
  reutiliza la lista; los tests del runtime cuentan exactamente una liberación
  por elemento string y limpian recursivamente listas anidadas. WASM implementa
  el ABI de `by_list_clear` y el smoke ejecuta la limpieza de listas escalares y
  de strings. La limpieza WASM de kinds de contenedor no soportados conserva la
  semántica lógica de longitud cero, pero no garantiza destruir esos payloads.
  `pop()`, `pop_first()` y `remove_at(index)` devuelven `Option<T>` y transfieren
  el elemento dentro de `Some`; una lista vacía o un índice inválido devuelve
  `none`. `remove_at` requiere índice entero; las otras operaciones no aceptan
  argumentos. La fixture `tests/syntax/57_owned_list_removal_transfer.by` cubre
  ausencia, límites, el valor cero, inferencia, strings y listas anidadas; los
  runtimes nativo/WASM prueban la transferencia y el smoke WASM las ejecuta.
- Guardar un elemento prestado leído desde otra posición de la misma lista se
  rechaza actualmente tanto con `[]=` como con `.set()`:
  `tests/negative/45_borrowed_list_element_reinsert.by` y
  `tests/negative/46_borrowed_list_element_set.by`.
  Hace falta un modelo de préstamo/retención para permitir esa operación sin
  invalidar el nuevo elemento al destruir el anterior.

## Cobertura necesaria por colección

Agregar pruebas de: construcción vacía y con elementos; inferencia y anotación;
indexación y bounds; mutaciones; `none`/ausencia; iteración; claves inválidas;
move/copy/clone; asignación de elementos compuestos; crecimiento/reallocación;
limpieza y uso después de `pop`/`remove`. Ejecutarlas bajo sanitización cuando
esté disponible y en macOS ARM además de las matrices CI.
