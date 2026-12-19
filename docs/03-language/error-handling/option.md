# Opcionales

La notación de tipo es `T?`; el literal canónico de ausencia es `none`.

```by
name: str? = none

match name:
    some(value): print(value)
    none: print("missing")
```

El compilador baja `is_some()`, `is_none()`, `unwrap_or(default)` y `unwrap()`
para opcionales. `unwrap()` aborta si recibe `none`; usa `match` o
`unwrap_or(default)` si la ausencia es un resultado esperado. Hay E2E para
estas operaciones en `tests/syntax/21_option_methods.by` y para el aborto en
`tests/runtime-fail/option_unwrap_none.by`, pero la cobertura por tipos y
backend sigue incompleta. No asumir que `null` es opcional: es un literal
separado para punteros.

Para payloads struct propietarios, `some(value)` y la conversión directa
`T? = value` guardan el agregado en un wrapper de heap. `unwrap()`,
`unwrap_or`, `??` y `match some(value)` extraen el agregado y liberan el
wrapper. La fixture `tests/syntax/81_option_owned_aggregate_transfer.by`
ejecuta esos caminos con un struct que posee un `str`, además del descarte de
una Option local al salir de scope.

Una Option con payload no copiable no se puede copiar ni pasar por valor a una
función: ambas acciones se rechazan para evitar duplicar propiedad sin una
transferencia segura. La fixture negativa
`tests/negative/103_copy_owned_option.by` verifica estos diagnósticos. El paso
por referencia sigue sin estar verificado. La fixture
`tests/syntax/82_option_aggregate_field.by` cubre campos `Option<OwnedItem>` en
structs y clases, y `Option<Option<OwnedItem>>` en una variable local y un campo
de struct; extrae payloads y deja otros para la limpieza al salir de scope. La
script `scripts/test-allocator-cleanup.sh` instrumenta el runtime nativo y
comprueba balance de asignaciones/liberaciones para cinco casos: Option local,
campos de struct y clase, y Options anidadas locales y en campos. El DCE de MIR
preserva las stores de agregados hasta que BorrowAnalysis inserta la limpieza;
una prueba unitaria protege esa condición. La comprobación demuestra balance
total en estos casos, no liberación individual exactamente una vez ni todos los
caminos de control. No cubre todas las combinaciones genéricas. La fixture
negativa `tests/negative/104_copy_option_into_some.by` rechaza duplicar una
Option propietaria al anidar `some` con un identificador existente. No se debe
inferir de estas pruebas una garantía general de RAII.

Las listas usan `Option<T>` para `pop()`, `pop_first()` y `remove_at(index)`.
Devuelven `Some(value)` si se retiró un elemento y `none` ante lista vacía o
índice inválido. `remove_at` requiere un índice entero. La fixture
`tests/syntax/57_owned_list_removal_transfer.by` verifica esos casos, incluido
el valor entero cero como elemento presente y la extracción de strings y listas
anidadas. `tests/syntax/58_scalar_struct_list_cleanup.by` verifica que `clear()`
libera las asignaciones de respaldo de structs con campos escalares y que la
lista puede reutilizarse. `tests/syntax/59_owned_struct_list_cleanup.by` y el
smoke WASM también cubren structs con un campo `str` durante lectura,
reemplazo, `clear()` y reutilización. Otros tipos de campo, combinaciones
anidadas y enums siguen sin verificación general. La fixture
`tests/syntax/80_owned_aggregate_list_removal.by` verifica valores y campos tras
extraer un struct propietario con `pop()`, `pop_first()` y `remove_at()` en
nativo; no instrumenta liberación exacta de las asignaciones del agregado. En
WASM, `unwrap()` aborta con un trap si el resultado es `none`.

## Cobertura requerida

Probar `T?` para primitivos, strings, clases y colecciones; inferencia desde
`none`; return/assignment; matching; short-circuiting de `??`; interacción con
move/borrow; y programas negativos donde un valor no opcional se use como
opcional.
