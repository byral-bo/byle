# Copy semantics

Los valores escalares y los punteros raw se usan por valor y no se incluyen en
el seguimiento Move de `byc_mir`. La clasificación no se define por “caber en
ocho bytes”: el tamaño, la representación y el ownership son propiedades
distintas.

## Clasificación actual del análisis MIR

| Familia | Tratamiento general |
|---|---|
| Enteros, flotantes, `bool`, `char`, `ptr` | No Move; se pueden reutilizar como valores. |
| `str`, listas, dict, set, queue, stack, deque, linked list, box, channel | Move; se rastrea el consumo y la limpieza de valores vivos en retornos cubiertos. |
| `bytes` | Fuera del Move genérico; usa gestión manual mediante su API específica. |
| Slices, arrays fijos y structs | Fuera del Move genérico; no inferir que sus campos pointer-backed se clonan o destruyen recursivamente. |
| `Result<T, str>` | Agregado etiquetado con ownership condicional del payload; el descarte nativo limpia los payloads activos con destructor y E2E cubre `str`/`[i32]`; matriz completa y paridad WASM pendientes. |

La fuente de la clasificación es `is_move_type` en
`crates/byc_mir/src/mir/mod.rs`; las reglas del análisis y excepciones están
descritas en [move](move.md) y [ownership](../types/ownership.md).

## Clonación explícita

```by
original = "Byle"
copy = original.clone()
```

El lowering integrado de `clone()` está cubierto para `str`, lista y
diccionario. No se garantiza clonación profunda de elementos compuestos ni
que cualquier tipo tenga `clone()` automáticamente. La prueba de comportamiento
está en [`25_clone_semantics.by`](../../../tests/syntax/25_clone_semantics.by).
