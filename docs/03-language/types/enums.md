# Enums

El AST/parser representa enums como variantes etiquetadas, cada una con cero o
más tipos payload. Su layout ABI, exhaustividad y garantías de pattern matching
deben validarse con el backend y tests; no asumir representación C estable.

```by
enum Color:
    Red
    Green
    Blue

enum Message:
    Text(str)
    Pair(i32, i32)
```

Construcción y matching:

```by
color = Color.Green
message = Message.Pair(10, 20)

match message:
    Message.Text(text): print(text)
    Message.Pair(x, y): print((x + y).to_str())
```

Las variantes llevan nombre cualificado `Enum.Variant`. El runtime representa
el enum como discriminante más un slot `i64` por cada posición payload máxima
de sus variantes; cada construcción y patrón usa el orden posicional. Esta
representación ABI no está congelada. `tests/syntax/34_enum_multiple_payloads.by`
ejecuta construcción y matching de dos payloads, mientras
`tests/syntax_comprehensive.by` ejercita una variante de tres payloads.
Los payloads de agregado (por ejemplo, clases/structs) y la destrucción
recursiva de payloads dueños siguen sin estar verificados; ver
[destrucción](../memory/drop.md).

El parser también admite nombres de payload (`Variant(name: Type)`), pero
conserva los tipos posicionales; no se promete acceso nominal a esos campos.
Enums genéricos, move/clone y exhaustividad del match requieren más cobertura.


Para ausencia opcional usar `none`; no declarar un enum `Optional.None` y
presentarlo como equivalente a `T?` sin interop implementada.
