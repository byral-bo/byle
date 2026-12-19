# Option y Result (intrínsecos del lenguaje)

`std.result` no es actualmente una biblioteca con funciones o métodos: el
archivo `std/result.by` solo identifica estas construcciones como parte del
lenguaje. No hace falta importarlo para usar `T?`, `T!`, `some`, `none`, `ok`
ni `error`. Esta página describe la sintaxis y sus límites actuales, no una
API estándar completa.

## Opcionales: `T?`

Un opcional representa presencia (`some(value)`) o ausencia (`none`). El
compilador también acepta inicialización directa con el valor interno cuando
el tipo opcional está anotado.

```by
name: str? = some("Byle")
name = none

match name:
    some(value): println(value)
    none: println("sin nombre")
```

La prueba nativa de presencia y el valor por defecto se exponen hoy como
métodos bajados por el compilador:

```by
value: i32? = some(42)
present: bool = value.is_some()
missing: bool = value.is_none()
answer: i32 = value.unwrap_or(0)
```

`unwrap_or(default)` selecciona el payload si hay valor y `default` si hay
`none`. `unwrap()` devuelve el payload cuando hay `some`; para `none`, la
implementación aborta mediante la aserción del runtime. Evita `unwrap()` si la
ausencia es un resultado esperado y usa `match` o `unwrap_or`.

La forma `if binding = optional:` y el uso de `??` tienen reglas propias;
consúltese la [referencia de sintaxis](../15-byle-syntax-reference.md). No
confundir `none` con `null`: el primero representa ausencia opcional y el
segundo es un literal de puntero nulo.

## Resultados fallibles: `T!`

`T!` marca un retorno fallible. Las expresiones `ok(value)` y
`error(message)` construyen sus ramas, y `expr!` propaga el error desde una
función fallible.

```by
fn divide(a: i32, b: i32) i32!:
    if b == 0:
        return error("división por cero")
    return ok(a / b)

fn twice_divide(a: i32, b: i32) i32!:
    value = divide(a, b)!
    return ok(value * 2)
```

El manejo explícito puede hacerse con `match`:

```by
match divide(12, 3):
    ok(value): println(value.to_str())
    error(message): println(message)
```

El tipo de payload de `ok(value)` se conserva al bajar `T!`; por ejemplo,
`str!` y `[i32]!` permiten usar métodos de cadena y de lista en el patrón
`ok(value)`. La E2E
[`22_result_propagation.by`](../../tests/syntax/22_result_propagation.by)
comprueba esos casos junto con propagación numérica. Esto no implica que estén
verificados todos los tipos ni la gestión de ownership de cada payload.

No están implementados aquí los métodos `is_ok`, `is_error`, `unwrap`,
`unwrap_or` ni `unwrap_error`; tampoco deben atribuirse a `std.result`. El
payload de error de `T!` es actualmente `str`; no hay un tipo de error genérico
seleccionable por el usuario. La forma genérica explícita, cuando se usa, debe
ser `Result<T, str>`: el compilador exige dos argumentos y rechaza un segundo
tipo distinto de `str`. Sus garantías sobre todos los tipos de retorno aún
requieren especificación y pruebas exhaustivas. `T!` no
es sinónimo de opcional: usa `T?`/`none` para ausencia, y `T!`/`ok`/`error`
para éxito o fallo.

## Estado de verificación

Hay cobertura E2E de métodos Option (`some`/`none`, `unwrap`, `unwrap_or`) y
del fallo de `unwrap()` sobre `none`, y de Result con payloads `i32` y `str`,
éxito, error, `match` y propagación. Aún no hay una matriz exhaustiva que
certifique todos los tipos, retornos, asignaciones, propagación anidada,
movimientos/borrow ni limpieza de recursos.
La cobertura pendiente está registrada en
[`tests/SYNTAX_CHECKLIST.md`](../../tests/SYNTAX_CHECKLIST.md). No considerar
esta superficie lista para producción hasta cerrar esa matriz.
