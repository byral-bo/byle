# FFI y ABI

El parser reconoce `extern fn`, `@link` y `ptr`. El backend/runtime dispone de
bindings nativos usados por el compilador y `std/`, pero eso no constituye una
interfaz FFI estable para cualquier C ABI.

```by
@link "c"
extern fn puts(text: ptr) i32
```

El usuario debe verificar en el target: tamaño y signedness de enteros,
layout/alineación de structs, ownership de strings/buffers, convención de
llamadas, símbolos de link y liberación de memoria. `str` Byle no debe
asumirse equivalente a `char*` C sin conversión documentada.

El runtime nativo exporta `by_alloc(i64) -> ptr` y `by_free(ptr) -> i32`;
`by_free` devuelve `0` para el puntero nulo o una liberación aceptada, y `-1`
si no puede validar/liberar el bloque. El puntero debe proceder de una
asignación compatible del runtime y liberarse una sola vez. El runtime WASM
usa direcciones de 32 bits y `by_concat(ptr, i32, ptr, i32) -> ptr`; no se deben
intercambiar punteros entre targets ni asumir que toda la stdlib está portada.

WASM sigue experimental. La evidencia y las limitaciones actuales están en
[`docs/06-compiler/wasm.md`](../../06-compiler/wasm.md) y
[`tests/wasm_smoke.by`](../../../tests/wasm_smoke.by); esto no constituye una
promesa de ABI C estable.

`unsafe` existe sintácticamente; la seguridad/enforcement de llamadas extern y
operaciones con `ptr` debe probarse. No afirmar que toda llamada FFI requiere
un bloque `unsafe` hasta que typechecker lo haga cumplir consistentemente.

Las declaraciones de `@link` y `extern fn` se incluyen en
[`docs/15-byle-syntax-reference.md`](../../15-byle-syntax-reference.md).
