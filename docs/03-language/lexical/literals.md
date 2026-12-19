# Literales

```by
integer = 42
hex = 0x2A
binary = 0b101010
float = 3.14
enabled = true
disabled = false
letter = 'B'
text = "Byle"
missing: i32? = none
```

Los strings admiten escapes e interpolación en las formas implementadas por el
parser. Consultar [interpolación](../syntax/string-interpolation.md) para sus
restricciones.

## Ausencia y punteros

`none` representa ausencia opcional y debe usarse con `T?`. `null` es un
literal distinto de puntero nulo (`ptr`), no una segunda forma de `none`:

```by
missing: i32? = none
pointer: ptr = null
```

El typechecker acepta la primera forma y rechaza `null` en un opcional.
`None` con mayúscula no es el literal canónico.

Los enteros se infieren como `i32` cuando caben y como `i64` para valores que
exceden ese rango, según las reglas actuales de tipos. Los casts a tipos más
estrechos tienen reglas propias y no se deben confundir con la aritmética.

La suma, resta y multiplicación de enteros de ancho fijo son modulares: el
resultado conserva los N bits bajos, módulo `2^N`. Por ejemplo:

```by
max_signed: i8 = 127
one_signed: i8 = 1
wrapped_signed: i8 = max_signed + one_signed  # -128
max_unsigned: u8 = 255
one_unsigned: u8 = 1
wrapped_unsigned: u8 = max_unsigned + one_unsigned  # 0
```

No hay panic ni detección automática de overflow para estas operaciones.
División por cero y overflow de punto flotante son reglas distintas.
