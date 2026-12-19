# Resultados fallibles

La sintaxis postfix `T!` marca una operación que puede fallar. `ok(value)` y
`error(message)` son constructores intrínsecos; el payload de error tiene
representación/runtime que debe permanecer consistente.

```by
fn divide(a: i32, b: i32) i32!:
    if b == 0:
        return error("division by zero")
    return ok(a / b)

fn main():
    match divide(12, 3):
        ok(value): print(value.to_str())
        error(message): print(message)
```

La representación actualmente admitida es `Result<T, str>`: `error(message)`
requiere `str`, y `ok(value)` debe concordar con el payload `T` de la función.
La forma postfix `T!` es la sintaxis habitual para ese resultado; no permite
elegir otro tipo de error. Por ejemplo, `Result<i32, i64>` no es válido.

`T` puede ser un struct de usuario. Al construir `ok(struct_value)`, el valor
se transfiere al payload del resultado; al extraerlo en un brazo `ok(value)`,
el struct conserva sus campos y ownership. La prueba
[`44_partial_struct_propagation.by`](../../../tests/syntax/44_partial_struct_propagation.by)
verifica tanto el éxito con un campo `str` como la propagación de un error en
un inicializador posterior. La prueba E2E comprueba comportamiento y cleanup,
pero no instrumenta asignaciones del wrapper de transporte.

En un `match` de `Result`, `ok(value)` identifica el discriminante de éxito y
`error(message)` el de error. En los casos probados, los payloads heap-owning
`str` y `[i32]` se liberan al terminar el brazo si siguen siendo propiedad del
brazo, y se transfieren si el brazo los devuelve. La E2E de
[`22_result_propagation.by`](../../../tests/syntax/22_result_propagation.by)
cubre esos casos y la propagación de éxito/error numérico en varios niveles.
La fixture
[`60_large_enum_result_payload.by`](../../../tests/syntax/60_large_enum_result_payload.by)
verifica el transporte de un enum con nueve payloads `str` propietarios a
través de `Result`; MIR calcula el almacenamiento según el máximo de slots del
enum e invalida el discriminante de la copia fuente tras transferir el
ownership. El E2E repite el flujo diez veces. Esto no demuestra limpieza
completa para todas las combinaciones de enums propietarios ni paridad
equivalente en WASM.
Hay negativos E2E para payloads incompatibles en
[`15_result_error_payload_type.by`](../../../tests/negative/15_result_error_payload_type.by)
y [`16_result_success_payload_type.by`](../../../tests/negative/16_result_success_payload_type.by).
La propagación `expr!` está comprobada en funciones fallibles y retorna el
payload de error hacia el llamador; no equivale a desenvolver opcionales ni a
capturar errores. Al descartar directamente un `Result` sin inspeccionarlo, el
MIR ahora conserva el discriminante y libera el payload activo mediante el
destructor correspondiente. E2E comprueba tanto un error `str` como un éxito
`[i32]` descartados, incluyendo resultados almacenados en una variable, en
[`26_result_discard_cleanup.by`](../../../tests/syntax/26_result_discard_cleanup.by).
La suite no cubre aún todas las combinaciones de tipos ni todos los caminos de
salida temprana. En WASM, el helper de descarte solo implementa actualmente
payloads `str` y `[T]`; no asumir paridad de destrucción con el runtime nativo.

Para ausencia de valor usar `T?`/`none`, no `T!`.
