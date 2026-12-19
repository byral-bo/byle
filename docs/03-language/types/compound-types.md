# Tipos compuestos

Las formas canónicas y gaps se documentan en
[referencia del lenguaje](../../15-byle-syntax-reference.md). Este documento
evita atribuir garantías runtime a formas reconocidas solo por el parser.

## Array fijo `[T, N]`

```by
values: [i32, 3] = [10, 20, 30]
first = values[0]
```

El tipo AST almacena un tamaño `usize`; el parser espera actualmente una
expresión literal entera y convierte expresiones no literales a tamaño cero.
Por tanto, tamaños simbólicos/constantes no están garantizados. Bounds,
arrays anidados, repetición e inicialización deben tener pruebas de backend.

## Lista `[T]`

```by
values: ^[i32] = [1, 2, 3]
values.push(4)
```

`{T}` y `list<T>` también se reconocen por compatibilidad y se normalizan al
mismo nodo AST que `[T]`, la forma canónica recomendada. La literal de colección y el tipo deben verificarse con
el mismo tipo de elemento.

## Dict, tuple y slice

```by
scores: {str: i32} = {"ana": 10}
pair = (7, "seven")
view: &[i32] = values[0..2]
```

El AST tiene variantes separadas para dict, slice y arrays, mientras las
tuplas se representan como `Generic("tuple", ...)`. Sus layout, Copy/Move y
reglas de acceso no se deben inferir por esa forma de representación.

## Compuestos genéricos

`set<T>`, `queue<T>`, `stack<T>`, `deque<T>`, `linked_list<T>` y `chan<T>` son
formas conocidas por parser/type system. Probar parsing anidado, compatibilidad
de tipos, lowering, llamadas runtime y lifecycle para cada uno. `bytes` es un
tipo integrado distinto, no una colección genérica en la sintaxis.
