# Sintaxis de colecciones

Formas centrales del parser; la forma canónica de lista es `[T]`. Ver
[referencia principal](../../15-byle-syntax-reference.md) y
[estado de tipos](../types/collections.md).

```by
# Lista dinámica
items: ^[i32] = [10, 20, 30]
items.push(40)
first = items[0]
items[0] = 99
count = items.len()

owned_names: ^[str] = ["temp".clone()]
owned_names.clear() # destruye los elementos propietarios soportados

# Retiran el elemento y transfieren su ownership al llamador.
last = items.pop()
first = items.pop_first()
removed = items.remove_at(1) # índice entero

# Array fijo: tamaño parte del tipo
fixed: [i32, 3] = [10, 20, 30]

# Diccionario
scores: ^{str: i32} = {"ana": 10}
scores["bob"] = 20
value = scores.get("ana")

# Set
ids: ^set<i32> = set{1, 2, 3}
ids.add(4)

# Tupla y slice
pair = (7, "seven")
view: &[i32] = fixed[0..2]
```

`{T}` y `list<T>` se aceptan por compatibilidad y se normalizan al mismo nodo
AST que `[T]`; `{K: V}` es diccionario. Preferir `[T]` para listas. No inferir que
cada método está disponible para cada colección por similitud de nombres.
`clear()` conserva el handle de la lista y vacía sus elementos. Para strings y
handles de contenedores con destructor soportado, el compilador destruye cada
elemento antes de vaciarla; el comportamiento se prueba en native y WASM para
strings y listas anidadas. La destrucción de elementos agregados y algunos
contenedores de WASM sigue incompleta.
`pop()`, `pop_first()` y `remove_at(index)` devuelven `Option<T>`: `Some(value)`
transfiere el ownership al llamador, y lista vacía o índice fuera de rango
devuelven `none`. Usa `unwrap()`, `unwrap_or(...)`, `is_some()` o `match` para
consumir el resultado. El índice de `remove_at` debe ser entero. Las tres
operaciones se ejecutan en nativo y WASM; véase
[`57_owned_list_removal_transfer.by`](../../../tests/syntax/57_owned_list_removal_transfer.by).

## Mutabilidad y borrowing

Un binding mutable usa `^T`; un préstamo inmutable usa `&T` y uno mutable
`^&T`. Las reglas de aliasing y lifetimes deben leerse junto con
[ownership](../types/ownership.md). Los ejemplos de loops mutables, slices y
colecciones anidadas deben añadirse a la suite E2E antes de declararlos
conformes.

## Semántica que aún requiere matriz de pruebas

Para listas, arrays, dicts, sets, queues, stacks, deques y linked lists, probar
por separado: creación vacía/no vacía, inferencia, lectura/escritura, límites,
iteración, move/copy, `clone`, mutación por préstamo, destrucción y errores de
tipo. La implementación del runtime por sí sola no prueba que sintaxis,
typechecker y backend estén conectados correctamente.
