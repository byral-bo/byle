# Expresiones

El parser soporta literales, identificadores, operadores, llamadas, acceso a
propiedades e índices, colecciones, `if`, `match`, closures y expresiones
async en distintos niveles. La implementación y precedence deben medirse con
tests, no inferirse del inventario de tokens. Para combinaciones complejas,
usar paréntesis.

## Ejemplos de expresiones básicas

```by
sum = 2 + 3 * 4
negative = -sum
valid = not false
name = "Byle"
length = name.len()
```

## Colecciones

```by
items: [i32] = [1, 2, 3]
scores: {str: i32} = {"ana": 10}
ids = set{1, 2, 3}
pair = (1, "one")
```

`[T]` es la forma canónica de lista; `{T}` y `list<T>` son alias heredados
normalizados al mismo nodo AST. Ver [colecciones](collections.md).

## Asignación y expresiones condicionales

```by
count: ^i32 = 0
count += 1
label = if count > 0: "positive" else: "zero"
```

La aceptación de estas formas debe comprobarse con las pruebas de sintaxis y
E2E. Esta página no publica una tabla de precedencia independiente mientras
no se sincronice automáticamente con el parser.
