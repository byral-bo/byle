# `std.json` — estado actual

> **Parcial.** Parseo y serialización aceptan cualquier valor JSON, incluidos
> objetos y arrays anidados. El wrapper permite leerlos, pero todavía no
> modificarlos ni serializar clases. La documentación anterior prometía
> `to_str`, `from_str<T>`, listas y clases, pero esos símbolos no existen en
> `std/json.by`. La API disponible es un handle opaco e inmutable.

La clase `Json` usa handles propios de `serde_json::Value`. Los builtins globales
históricos `json_parse`/`json_stringify` usan el ABI anterior de diccionarios
`str → i64`; no se deben mezclar ambos tipos de handle.

Importa los métodos explícitamente:

```by
use std.json.{Json}

fn main() i32:
    document = Json.parse("{\"count\":7}")
    if document == 0:
        return 1

    compact = Json.stringify(document)
    pretty = Json.pretty(document)
    if compact != "{\"count\":7}":
        Json.free(document)
        return 2
    Json.free(document)
    return 0
```

## API disponible

| Método | Comportamiento comprobado |
|---|---|
| `Json.parse(text)` | Devuelve un handle no nulo para cualquier valor JSON válido —objeto, array, string, número, booleano o `null`—; devuelve `0` ante JSON inválido. |
| `Json.stringify(handle)` | Serializa el valor como JSON compacto. |
| `Json.pretty(handle)` | Serializa el valor con indentación. |
| `Json.kind(handle)` | Devuelve el tipo: 0 null, 1 bool, 2 i64, 3 u64, 4 f64, 5 string, 6 array, 7 object; `-1` indica handle nulo. |
| `Json.len(handle)` | Cuenta miembros/elementos de objetos y arrays; `-1` para otros tipos. |
| `Json.get(handle, key)` | Devuelve un handle nuevo para el miembro; `0` si la clave falta o el valor no es objeto. Un JSON `null` presente tiene handle no nulo y `kind == 0`. |
| `Json.at(handle, index)` | Devuelve un handle nuevo para el elemento; `0` si el índice es negativo/fuera de rango o no es array. |
| `Json.as_i64(handle)` / `Json.as_u64(handle)` | Lee un entero representable; revisar `kind` para distinguir cero válido de valor incompatible. |
| `Json.as_f64(handle)` | Lee un número como `f64`; revisar `kind` antes de usarlo. |
| `Json.as_bool(handle)` | Devuelve 0/1 para booleanos y `-1` para otro tipo. |
| `Json.as_str(handle)` | Devuelve una copia Byle del string; un tipo distinto produce `""`. Revisar `kind`. Las cadenas con `\u0000` no se pueden representar en el ABI `str` actual. |
| `Json.free(handle)` | Libera un handle opaco devuelto por `parse`, `get` o `at`; llamar una vez por cada handle cuando ya no se use. No es un handle de `std.dict`. |

La suite `tests/std_json.by` cubre parseo, serialización compacta/pretty,
liberación de handles raíz y derivados, acceso a objetos/arrays anidados,
lectura de strings, enteros, fracciones, booleanos y `null`, índices inválidos,
el límite `i64::MIN`, round-trip y rechazo de sintaxis inválida. Las pruebas
Rust de runtime comparan round-trip de valores anidados, raíces de distintos
tipos, límites numéricos y claves escapadas; una prueba directa del ABI cubre
los getters tipados, los accesos por clave/índice, los casos inválidos y la
liberación de cada handle derivado, incluso después de liberar el handle raíz.

## Límites conocidos

- No hay mutación de valores JSON ni conversiones automáticas a/des de clases,
  enums o listas. Los handles derivados son clones independientes y cada uno
  requiere su propio `Json.free`.
- Los handles JSON tienen destructor propio (`Json.free`) y no deben liberarse
  con `by_dict_free`; los strings resultantes siguen la gestión de memoria del
  runtime.

Para usar JSON como modelo de datos desde Byle todavía se necesitan APIs para
inspeccionar/modificar objetos, arrays y escalares, además de conversiones
tipadas. No inferir esas capacidades por el hecho de que el parser acepte
valores JSON generales.
