# Pattern matching

El parser tiene patrones literales, identificadores, wildcard, rangos, OR,
guards, variantes enum y pruebas `is`. El checker exige exhaustividad en
`match` de sentencia y expresión: verifica `bool`, `Option`, `Result`/`T!` y
enums declarados, y exige un patrón catch-all para dominios abiertos como
enteros y strings. Los brazos con guard no cuentan como cobertura; los brazos
duplicados o posteriores a completar el dominio se reportan como inalcanzables.
La verificación es por variante, no prueba la exhaustividad de subpatrones de
payloads. Ver la [matriz de conformidad](../../../tests/SYNTAX_CHECKLIST.md).
Aunque el parser reconoce patrones de tupla y `is Type`, el checker los rechaza
por ahora porque aún no tienen lowering con semántica correcta.

```by
match value:
    0: print("zero")
    1 | 2: print("one or two")
    _: print("other")
```

Como expresión:

```by
label = match value:
    0: "zero"
    _: "other"
```

Enum con payload:

```by
enum Token:
    Number(i32)
    End

match token:
    Token.Number(n): print(n.to_str())
    Token.End: print("end")
```

La ausencia opcional se escribe `none`, no `None`:

```by
match maybe_value:
    some(value): print(value.to_str())
    none: print("missing")
```

En dominios abiertos se requiere `_` o un patrón identificador para cubrir los
valores restantes. Para dominios finitos, se pueden enumerar sus casos sin
fallback; por ejemplo, `true` y `false`, ambas variantes de `Option`/`Result`, o
todas las variantes de un enum.

## Guardas de patrones identificadores

El binding de un patrón identificador está disponible al evaluar su guarda y
dentro del cuerpo del brazo:

```by
fn describe(n: i32) str:
    match n:
        value if value < 0: "negative"
        0: "zero"
        value if value < 10: "small"
        _: "large"
```

`tests/syntax_comprehensive.by` ejecuta este ejemplo con valores negativos,
cero, dentro del rango y tras fallar la guarda. El lowering crea el binding
antes de evaluar la guarda; no debe reutilizar una variable homónima de otro
bloque o brazo. `tests/syntax/76_match_exhaustiveness.by` cubre dominios finitos,
guards con fallback, coincidencias por OR en sentencia y expresión, y valores
Option/Result recibidos como parámetros; las pruebas semánticas comprueban enum
incompleto, guard que no cuenta como cobertura, booleano incompleto y patrón
duplicado. Las interacciones profundas entre subpatrones de payloads y
ownership todavía requieren cobertura adicional.
