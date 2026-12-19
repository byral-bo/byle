# Fallos fatales y aserciones

Un fallo fatal termina el proceso y no puede recuperarse dentro del programa.
No debe confundirse con `T!`, que representa un error retornado y propagable.

## Aserciones

`std.testing` ofrece aserciones que abortan cuando su condición no se cumple:

```by
use std.testing.{Assert}

fn main():
    Assert.true(2 + 2 == 4)
    Assert.eq(42, 42)
    Assert.ne(1, 2)
    Assert.str_eq("byle", "byle")
```

La prueba intencional de fallo es
[`tests/runtime-fail/testing_assert_false.by`](../../../tests/runtime-fail/testing_assert_false.by).
`by test` interpreta la terminación no exitosa como una prueba fallida.

## Fallos de runtime

El runtime tiene comprobaciones para operaciones inválidas, por ejemplo
desreferenciar un valor opcional ausente con `unwrap()` o fallar una aserción.
El mensaje y el código de salida dependen de la operación; no se promete una
traza de stack portable. Consulta las pruebas negativas de runtime antes de
depender de un diagnóstico exacto.

Para errores esperados usa retornos `T!` y maneja `ok(...)`/`error(...)` o
propaga con `!`; no uses un aborto como mecanismo normal de control de flujo.
La sintaxis y límites de `T!` están en [Result](result.md).
