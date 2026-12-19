# Operadores

La tabla distingue las formas léxicas de la precedencia y asociatividad que
implementa `parse_binary`. La existencia de un token no garantiza soporte
semántico para todos los tipos o targets.

| Grupo | Formas reconocidas |
|---|---|
| Aritmética | `+`, `-`, `*`, `/`, `%`, `**` |
| Aritmética de porcentaje | `+%`, `-%`, `*%` |
| Comparación | `==`, `!=`, `<`, `>`, `<=`, `>=` |
| Lógica | `and`, `or`, `not` (alias léxico de `!`) |
| Bitwise | `&`, `|`, `^`, `~`, `<<`, `>>` |
| Asignación | `=`, `+=`, `-=`, `*=`, `/=`, `%=` |
| Bitwise con asignación | `&=`, `|=`, `^=`, `<<=`, `>>=` |
| Rango | `..`, `..=`, `..<` |
| Tipo / propagación | `is`, `as`, `?`, `?.`, `??`, postfix `!` |

`^T` expresa mutabilidad en un tipo; `^` entre expresiones es XOR. `&T` y
`^&T` expresan préstamos en tipos, mientras que `&` también es bitwise AND en
expresiones. El significado depende del contexto sintáctico.

`!` puede ser negación prefija y propagación postfix para tipos fallibles. No
debe confundirse `T!` con `T?` ni con unwrap de optional.

Para `i8`…`i64` y `u8`…`u64`, `+`, `-` y `*` conservan los N bits bajos del
resultado (aritmética módulo `2^N`): `127 + 1` en `i8` produce `-128`, y
`255 + 1` en `u8` produce `0`. Los operandos deben tener el tipo indicado;
pueden anotarse así:

```by
max_signed: i8 = 127
one_signed: i8 = 1
wrapped_signed: i8 = max_signed + one_signed
```

Esta regla no implica que división por cero, casts fuera de rango o punto
flotante también envuelvan.

`+%`, `-%` y `*%` son operadores de porcentaje, no variantes de wrapping:
`x +% p` calcula `x + (x * p / 100)`, `x -% p` calcula `x - (x * p / 100)`,
y `x *% p` calcula `x * p / 100`. La implementación actual usa helpers `i64`;
los rangos, truncamiento y overflow intermedio deben considerarse conforme a
esa representación.

## Sobrecarga

El lowering busca métodos `op_add`, `op_sub`, `op_mul`, `op_div`, `op_mod`,
`op_eq`, `op_ne`, `op_lt`, `op_gt`, `op_le`, `op_ge`, `op_neg`, `op_not`,
`op_index` y `op_index_set` en clases definidas por el usuario. La fixture 88
verifica estas rutas binarias, unarias y de indexación en una clase genérica
concreta; la resolución heredada sigue sin estar verificada. Los otros nombres
que aparecen en documentos históricos no deben considerarse implementados sin
una prueba de ejecución. Ver
[operator overloading](../syntax/operator-overloading.md).

## Precedencia y asociatividad

Las filas van de menor a mayor precedencia. Los operadores de una fila
comparten nivel.

| Nivel | Operadores | Asociatividad |
|---:|---|---|
| 1 | `=`, `+=`, `-=`, `*=`, `/=`, `%=`, `&=`, `|=`, `^=`, `<<=`, `>>=` | Derecha |
| 2 | ternario `? :`, rangos `..`, `..=`, `..<`, `or` | Ternario a derecha; operadores binarios a izquierda |
| 3 | `??`, `and` | Izquierda |
| 4 | `==`, `!=` | Izquierda |
| 5 | `<`, `>`, `<=`, `>=`, `is` | Izquierda |
| 6 | bitwise `|` | Izquierda |
| 7 | bitwise `^` | Izquierda |
| 8 | bitwise `&` | Izquierda |
| 9 | `<<`, `>>` | Izquierda |
| 10 | `+`, `-`, `+%`, `-%` | Izquierda |
| 11 | `*`, `/`, `%`, `*%` | Izquierda |
| 12 | `**` | Derecha |
| 13 | `as` | Izquierda |

Los prefijos `-`, `!`/`not` y `~` se analizan antes de los operadores
binarios. Por eso `-a ** b` se agrupa como `(-a) ** b`. Acceso a miembros,
llamadas, indexación y propagación postfix `!` se analizan en la expresión
primaria/postfix. El postfix `?` propaga errores; `condition ? yes : no` es el
ternario del nivel 2.

La prueba del parser fija los grupos y asociatividades. La fixture
`tests/syntax/87_compound_assignments.by` ejecuta las diez asignaciones
compuestas y verifica que `2 ** 3 ** 2` produce `512`.
