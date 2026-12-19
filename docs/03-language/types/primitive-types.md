# Tipos primitivos y valores literales

La tabla describe tipos presentes en el sistema semántico, no una promesa de
que todas las operaciones numéricas estén implementadas para todos ellos.

| Tipo | Estado en el sistema de tipos | Nota |
|---|---|---|
| `i8`, `i16`, `i32`, `i64` | Reconocidos | `i32` es el tipo usual de enteros pequeños; suma, resta y multiplicación envuelven módulo `2^N`. |
| `u8`, `u16`, `u32`, `u64` | Reconocidos | Suma, resta y multiplicación envuelven módulo `2^N`; los casts se validan por separado. |
| `f32`, `f64` | Reconocidos | `f64` es el tipo usual de literales flotantes. |
| `bool` | Reconocido | Literales `true` y `false`. |
| `char` | Reconocido | El parser conserva el code point Unicode; interpolación y conversión UTF-8 están E2E-probadas en nativo y WASM. Indexado/iteración Unicode general aún requieren validación. |
| `str` | Reconocido | String administrado por runtime; no es un C string. |
| `ptr` | Reconocido | Puntero raw para FFI/unsafe. |
| `void` | Reconocido | Retorno sin valor. |
| `bytes` | AST/runtime | Tipo integrado con operaciones en `std.bytes`. |
| `never` | **No implementado como tipo divergente** | Aparece en documentación previa; no hay variante `Never` en el tipo semántico. |

## Literales

```by
small = 42                  # entero inferido
large = 3000000000          # entero inferido como i64
hex = 0x2A
binary = 0b101010
fraction = 3.14
enabled = true
letter = 'B'
message = "hello"
```

El lexer no acepta separadores `_` dentro de literales numéricos; escribe los
dígitos sin separadores. Los enteros se infieren como `i32` cuando caben y como
`i64` cuando superan ese rango. Los casts a tipos más estrechos y sus límites
deben verificarse por separado. La suma, resta y multiplicación enteras
conservan los N bits bajos del resultado; por ejemplo, para operandos `i8`,
`127 + 1` produce `-128`, y para operandos `u8`, `255 + 1` produce `0`. La regla
no se extiende a división por cero, casts fuera de rango ni overflow de punto
flotante.

## Opcionales y null

```by
maybe_count: i32? = none
```

`none` representa ausencia opcional; `null` es un literal de puntero nulo
distinto. El typechecker rechaza `null` usado como valor opcional. `None` con
mayúscula no es la forma canónica.

## Conversiones

```by
wide = 42 as i64
```

`as` es un cast explícito. Revisar el comportamiento de narrowing, signedness,
flotantes, punteros y overflow; no asumir que los casts de pérdida de
información generan error.

## Tipos que no son primitivos

`uuid`, `datetime`, `duration`, `date`, `time`, `decimal`, `url`, `regex`,
`big_int`, `json`, `path` y `file` no deben listarse como primitivos del
lenguaje solo porque aparezcan en el runtime, en módulos estándar o en ejemplos.
Son tipos/API de biblioteca cuando así los declara el módulo correspondiente.

## Ownership resumido

Los tipos escalares suelen ser Copy; `str` y contenedores suelen requerir
ownership explícito. La clasificación exacta está en
[ownership](ownership.md) y necesita tests por cada familia de tipos. Evitar
usar una tabla general como garantía hasta completar esa matriz.
