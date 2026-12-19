# Patrones de diseño

Esta página contiene esquemas, no una garantía de que todas las APIs
mencionadas existan. Los ejemplos deben validarse con `by check`/`by run`
antes de copiarse a código de producción.

## Manejo explícito de resultados

```by
fn calculate() i32!:
    return ok(42)

fn main():
    match calculate():
        ok(value): print(value.to_str())
        error(message): print(message)
```

## Salida temprana

```by
fn require_id(id: i32) i32!:
    if id < 0:
        return error("invalid id")
    return ok(id)
```

El comportamiento de `guard` y el narrowing de optionals debe probarse por
separado; no presentar ejemplos no ejecutados como sintaxis garantizada.

## Opcionales

La ausencia canónica es `none`:

```by
name: str? = none
display = name ?? "anonymous"
```

## Colecciones, clases y async

Para las APIs concretas consultar [colecciones](collections.md),
[clases](../types/structs.md) y [concurrencia](../concurrency/README.md).
`final class` impide heredar de una clase final. Los ejemplos de async/closures y builders se consideran ilustrativos
hasta quedar cubiertos por E2E.
