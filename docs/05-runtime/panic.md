# Abortos del runtime

El runtime contiene dos mecanismos concretos que terminan el proceso:

- `byc_runtime::panic::by_panic(&str)` imprime `BYLE PANIC: ...` en stderr y
  llama `std::process::abort()`. Es una función Rust del crate, no una API `.by`
  ni un símbolo C exportado.
- `by_assert`, `by_assert_eq`, `by_assert_ne` y `by_assert_str_eq` son símbolos
  C usados por `std.testing.Assert`. Si falla una condición, imprimen
  `BYLE ASSERT FAILED: ...` y abortan. La prueba
  [`testing_assert_false.by`](../../tests/runtime-fail/testing_assert_false.by)
  valida el caso.

Un aborto no es un error recuperable `T!`, no ejecuta cleanup del proceso y no
promete stack trace portable. No se debe inferir de estos mecanismos que toda
división por cero, indexación fuera de límites o desreferencia nula tenga un
diagnóstico Byle uniforme: esos casos deben verificarse individualmente para
cada operación/backend.

Para fallos esperados devuelve `error(message)` desde una función `T!` y usa
`match` o propagación `!`; reserva abortos para invariantes que no deberían
fallar durante la operación normal.
