# testing — aserciones de runtime

`std.testing` exporta la clase final `Assert`; solo aporta aserciones, no
registra/discover casos ni proporciona fixtures. Por separado, el comando
`by test` busca funciones `#[test]` en `tests/` y las ejecuta. Los E2E de este
repositorio se integran con `scripts/test-by.sh`.

```by
use std.testing.{Assert}

fn main():
    Assert.true(2 + 2 == 4)
    Assert.eq(42, 42)
    Assert.ne(1, 2)
    Assert.str_eq("byle", "byle")
```

## API implementada

| Método | Firma | Comportamiento |
|---|---|---|
| `Assert.true(cond)` | `bool -> void` | Aborta si la condición es falsa. |
| `Assert.eq(a, b)` | `i64, i64 -> void` | Aborta si los enteros difieren. |
| `Assert.ne(a, b)` | `i64, i64 -> void` | Aborta si los enteros son iguales. |
| `Assert.str_eq(a, b)` | `&str, &str -> void` | Aborta si las cadenas difieren. |

Las tres comparaciones delegan al runtime nativo `by_assert*`; ante fallo
terminan el proceso, no devuelven un valor de error recuperable. `eq`/`ne`
reciben `i64`, por lo que no son genéricas y no comparan strings. Para strings
se debe usar `str_eq`. No existen `is_true`, `is_false`, `gt`, `lt`, `gte`,
`lte`, `near` ni la sintaxis `assert.eq(...)` que aparece en ejemplos antiguos.

El compilador también reconoce, sin importar `std.testing`, los builtins
`assert(cond)`, `assert_eq(i64, i64)`, `assert_ne(i64, i64)` y
`assert_str(&str, &str)`. Delegan a las mismas aserciones nativas; los nombres
con guion bajo no son métodos de `Assert`.

La cobertura E2E actual está en [`tests/std_testing.by`](../../tests/std_testing.by)
y el fallo deliberado en
[`tests/runtime-fail/testing_assert_false.by`](../../tests/runtime-fail/testing_assert_false.by).
