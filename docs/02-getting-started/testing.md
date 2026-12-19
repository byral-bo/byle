# Pruebas de proyecto

El comando `by test` busca los archivos `.by` directamente dentro de
`tests/` de un proyecto con `by.toml`. En cada archivo ejecuta las funciones
declaradas en el nivel superior con `#[test]`, una por proceso. Las funciones
de prueba no pueden recibir parámetros. La búsqueda no es recursiva.

```text
my-project/
├── by.toml
├── src/
│   └── main.by
└── tests/
    └── test_math.by
```

```by
use std.testing.{Assert}

#[test]
fn addition():
    Assert.eq(2 + 2, 4)

#[test]
fn text_equality():
    Assert.str_eq("hello", "hello")
```

Desde la raíz del proyecto:

```sh
by test
by test --release
```

Una aserción fallida aborta ese proceso y hace que el caso se marque como
fallido. La biblioteca `std.testing` ofrece únicamente estos métodos:

| Método | Firma | Uso |
|---|---|---|
| `Assert.true(cond)` | `bool -> void` | Comprueba una condición. |
| `Assert.eq(a, b)` | `i64, i64 -> void` | Comprueba igualdad de enteros. |
| `Assert.ne(a, b)` | `i64, i64 -> void` | Comprueba desigualdad de enteros. |
| `Assert.str_eq(a, b)` | `&str, &str -> void` | Comprueba igualdad de strings. |

No existen aquí comparadores genéricos, fixtures ni setup/teardown. Para el
contrato exacto de las aserciones, consulta
[`std.testing`](../04-standard-library/testing.md).

También están disponibles sin importación los builtins `assert(cond)`,
`assert_eq(a, b)`, `assert_ne(a, b)` y `assert_str(a, b)`; sus comparaciones
numéricas son de `i64` y el último builtin compara strings.
