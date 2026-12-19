# Variables, mutabilidad y constantes

La forma normativa está en la [referencia del lenguaje](../../15-byle-syntax-reference.md).

## Declaración

```by
count: i32 = 10
inferred = 20
label = "Byle"
MAX_ITEMS := 100
```

Las variables son inmutables por defecto. `:=` declara una constante. No se
usan `let`, `var`, `mut` ni `const name = value` para variables ordinarias.

## Mutabilidad

```by
count: ^i32 = 10
count += 1

items: ^[str] = ["one"]
items.push("two")
```

`^T` marca un binding mutable. En expresiones `^` también es XOR, así que el
contexto importa. La mutabilidad del binding no debe confundirse con la
mutabilidad interna de una referencia compartida.

## Préstamos

```by
fn length(text: &str) i32:
    return text.len()

fn replace_text(text: ^&str):
    text = "updated"

message: ^str = "hello"
size = length(&message)
replace_text(&message)
```

La sintaxis de tipos distingue `&T` y `^&T`. El enforcement completo de aliasing
y lifetimes sigue sujeto a pruebas; no asumir que cada préstamo inválido se
rechaza hoy.

## Opcionales y fallibles

```by
maybe: i32? = none
result: i32! = ok(42)
```

`?` y `!` son postfix de tipo y expresan conceptos distintos. La
compatibilidad de todas sus combinaciones con mutabilidad/borrowing debe
probarse; `none` es la forma canónica de ausencia.

## Copy, move y clone

Los escalares numéricos y booleanos suelen ser Copy; `str` y contenedores
suelen mover ownership al asignarse. `clone()` solicita una copia explícita
cuando existe para el tipo. La tabla exacta por tipo se mantiene en
[ownership](../types/ownership.md); las reglas no se deducen solo de si un
binding es `^` o inmutable.

## Destructuring y scope

```by
pair = (7, "seven")
(number, word) = pair

if true:
    local_value = 1
```

El RHS de una asignación por tupla debe tener tipo tupla y coincidir en aridad;
un escalar o una aridad distinta genera diagnóstico. La asignación a bindings
mutables y campos también conserva su tipo, con las conversiones aceptadas por
el typechecker. E2E verifica estos casos en `tests/syntax/53_mutable_assignment_type.by`,
`tests/syntax/54_tuple_destructure_reassignment.by` y las negativas
`tests/negative/53_tuple_destructure_scalar.by`–
`tests/negative/60_list_element_assignment_type_mismatch.by`. Shadowing,
destructuring de listas y ámbitos complejos en branches/loops aún requieren una
matriz más amplia.
