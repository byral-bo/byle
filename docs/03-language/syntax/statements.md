# Sentencias y control de flujo

El parser implementa bloques indentados y reconoce `if`, `while`, `for`,
`match`, `return`, `break`, `continue`, `defer`, `guard` y `unsafe`. Para
semántica y estado de pruebas ver
[referencia del lenguaje](../../15-byle-syntax-reference.md) y
[matriz de conformidad](../../../tests/SYNTAX_CHECKLIST.md).

## Condicional y loops

```by
if count > 0:
    print("positive")
elif count < 0:
    print("negative")
else:
    print("zero")

while count < 10:
    count += 1

for index in 0..10:
    print(index.to_str())
```

Los loops `for` sobre listas usan la lista sin transferirla. Sets, diccionarios
y strings se convierten a una lista temporal: sets producen elementos,
diccionarios producen claves y strings producen bytes UTF-8 como enteros (no
caracteres Unicode). E2E cubre diccionarios, sets y strings ASCII; Unicode,
aliasing de claves y cleanup temprano todavía requieren pruebas específicas.
La semántica de consumo/borrow durante loops varía con el tipo.
El `for ... else` y los bindings en condiciones no deben suponerse plenamente
conformes sin tests de resultado.

## Match

```by
match status:
    0: print("ok")
    _: print("other")
```

Ver [pattern matching](pattern-matching.md). El checker exige exhaustividad
para dominios finitos y un fallback para dominios abiertos; también rechaza
brazos duplicados o inalcanzables tras cubrir todos los casos.

## Salida y cleanup

```by
fn read_value() i32:
    resource = acquire()
    defer release(resource)
    return 1
```

`defer call(...)` registra la llamada en el bloque léxico actual; se ejecuta al
salir normalmente de ese bloque y las llamadas se ejecutan en orden LIFO. En
`return`, el valor se evalúa antes del cleanup; `!`, `break` y `continue`
ejecutan los defers de los bloques que abandonan. Un bloque de loop vuelve a
registrar y ejecutar sus defers en cada iteración. Las fixtures
[`75_defer_return_order.by`](../../../tests/syntax/75_defer_return_order.by)
y [`77_defer_loop_scope.by`](../../../tests/syntax/77_defer_loop_scope.by)
cubren orden, salida normal, retorno (incluido retorno a través de loops
anidados), propagación de error y salidas de loops anidados.
La interacción con panic, closures y cleanup de recursos arbitrarios sigue
requiriendo cobertura; `defer` no establece por sí solo garantías generales de
RAII ni seguridad de memoria.

## `guard` y `unsafe`

`guard` expresa una salida temprana en sintaxis. Probar que cada rama realmente
sale del scope y que los bindings tienen el tipo esperado. `unsafe` delimita
sintaxis, no hace que punteros sean automáticamente válidos o memory-safe;
revisar [punteros](../types/pointers.md) y FFI.
