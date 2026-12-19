# `std.regex`

El wrapper actual declara `Regex` con métodos estáticos; no declara un tipo
`regex` instanciable ni los métodos `find_all`/`split` descritos en versiones
anteriores de esta página.

## API

```by
re := Regex.compile("[0-9]+")
if re != 0:
    found := Regex.is_match(re, "abc123")
    first := Regex.find(re, "abc123")
    updated := Regex.replace(re, "abc123", "X")
    Regex.free(re)
```

Firmas: `compile(&str) -> i64`, `is_match(i64, &str) -> bool`,
`find(i64, &str) -> str`, `replace(i64, &str, &str) -> str` y `free(i64)`.
`compile` devuelve `0` con patrón inválido; `find` devuelve `""` sin
coincidencia o ante handle inválido; `replace` devuelve cadena vacía ante
handle inválido. El handle es opaco aunque se represente como entero y debe
liberarse exactamente una vez con `Regex.free` (`free(0)` es seguro).

## Límites que deben resolverse

- `find_all` y `split` no aparecen en el wrapper actual.
- El handle sigue siendo un `i64` opaco, por lo que el compilador no impide
  usarlo después de liberarlo ni liberarlo dos veces.
- E2E cubre patrón inválido, no-match, grupos, reemplazo, UTF-8 y liberación;
  faltan pruebas de concurrencia, patrones grandes y errores de asignación.

El módulo no ofrece actualmente un handle ownership-safe; no copiar ejemplos
anteriores que usen `regex("...")`, `re.find_all()` o `re.split()`.
