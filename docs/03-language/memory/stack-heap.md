# Stack y heap

Byle usa valores locales y temporales en memoria de función, mientras que
varios tipos representan datos alojados dinámicamente mediante un handle o
puntero. Esta descripción es conceptual: el layout exacto depende del backend
y ABI, y un tipo reconocido no garantiza por sí solo ownership o destrucción
correctos.

## Representación observada en MIR/runtime

| Categoría | Representación habitual | Límite relevante |
|---|---|---|
| Escalares (`i32`, `f64`, `bool`, etc.) | Valor local | Anchos y ABI los determina el tipo/backend. |
| `[T, N]` y structs por valor | Agregado local | No tienen destructor recursivo general. |
| `str` | Puntero/handle a bytes; algunos literales son estáticos | Los valores heap-owned usan el allocator del runtime; no liberar literales estáticos. |
| Lista, dict y otras colecciones | Handle a estructura dinámica del runtime | Cada familia tiene destructor propio y cobertura distinta. |
| `ptr` | Puntero raw | Copy en el análisis; no lleva ownership ni seguridad de validez. |

La elección de stack/heap no debe deducirse solo de la sintaxis. En particular,
`bytes` tiene API de memoria manual y `Result<T, str>` almacena su payload en
un agregado etiquetado; su destrucción completa aún tiene casos no resueltos.

## Allocator

El runtime nativo implementa `by_alloc`/`by_free` sobre el allocator de Rust y
usa headers propios para las asignaciones gestionadas por Byle. Las estructuras
de colección pueden realizar asignaciones internas adicionales. No asumir
layout C estable, tamaño exacto de un handle ni compatibilidad con `free(3)`.
Para FFI, utiliza las funciones documentadas del runtime y respeta sus
contratos de seguridad.

Ver también [move](move.md), [destrucción](drop.md),
[ownership](../types/ownership.md) y las pruebas de
[runtime/FFI](../../../tests/SYNTAX_CHECKLIST.md).
