# Opcionales, errores y propagación

La sintaxis usa `T?` para ausencia opcional y `T!` para retorno fallible. El
operador postfix `!` propaga el error de un resultado fallible. No es
equivalente a Rust `?` en todos los detalles y no debe usarse para un optional
sin evidencia del tipo/operación.

```by
fn divide(a: i32, b: i32) i32!:
    if b == 0:
        return error("division by zero")
    return ok(a / b)

fn double_division(a: i32, b: i32) i32!:
    value = divide(a, b)!
    return ok(value * 2)
```

`ok(value)` y `error(message)` construyen ramas fallibles. El checker exige
que `error` reciba `str` y que el payload de `ok` coincida con el tipo de éxito
de `T!`; los negativos correspondientes son
[`15_result_error_payload_type.by`](../../../tests/negative/15_result_error_payload_type.by)
y [`16_result_success_payload_type.by`](../../../tests/negative/16_result_success_payload_type.by).
La fixture [`75_defer_return_order.by`](../../../tests/syntax/75_defer_return_order.by)
verifica que los `defer` se ejecutan al propagar un error y que la expresión
de retorno se evalúa antes del cleanup. La semántica por bloque y los exits de
loop se cubren en [`77_defer_loop_scope.by`](../../../tests/syntax/77_defer_loop_scope.by).
Aún faltan más casos de propagación
anidada, retornos implícitos y diagnósticos al propagar desde función no
fallible.

## Opcionales

```by
fn lookup(id: i32) str?:
    if id < 0:
        return none
    return "found"
```

El literal canónico de ausencia es `none`. `null` es un literal separado para
punteros y no es asignable a `T?`. El runtime nativo probado implementa
`unwrap`, `unwrap_or`, `is_some` e `is_none`; `unwrap()` aborta si recibe
`none`. Véanse los casos E2E en `tests/syntax/21_option_methods.by` y
`tests/runtime-fail/option_unwrap_none.by`. No extrapolar esta cobertura a
todos los tipos/backends: la matriz aún está incompleta.

## Null coalescing

El token `??` existe y se usa en algunas rutas. Probar evaluación lazy/eager,
precedencia, tipos y side effects antes de depender de esas propiedades.

## Diferencia entre ausencia y fallo

| Forma | Significado |
|---|---|
| `T?` | puede faltar un valor; `none` representa ausencia |
| `T!` | operación puede devolver error; `ok`/`error` representan resultado |

La interoperabilidad entre ambas clases y su representación ABI requiere
pruebas separadas. Ver [tipos de error](../error-handling/README.md).
