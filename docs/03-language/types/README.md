# Sistema de tipos

La lista de formas aceptadas y sus limitaciones está en la
[referencia principal](../../15-byle-syntax-reference.md). Este índice no
declara todas las combinaciones como completamente implementadas.

| Documento | Contenido |
|---|---|
| [primitivos](primitive-types.md) | Enteros, flotantes, booleanos, caracteres, strings y punteros |
| [compuestos](compound-types.md) | Arrays, listas, tuplas, diccionarios, sets y slices |
| [colecciones](collections.md) | Operaciones y semántica de contenedores |
| [structs y clases](structs.md) | Campos, métodos, herencia y propiedades |
| [enums](enums.md) | Variantes y payloads |
| [generics](generics.md) | Tipos y funciones genéricas; restricciones conocidas |
| [contracts](traits.md) | Contratos e implementación parcial |
| [ownership](ownership.md) | Move, copy y préstamos |
| [pointers](pointers.md) | `ptr`, FFI y unsafe |
| [lifetimes](lifetimes.md) | Estado y límites; no confundir propuesta con checker completo |
| [reflection](reflection.md) | Estado de introspección |

No se considera cerrado un tipo hasta que sus conversiones, inferencia,
compatibilidad, almacenamiento MIR/LLVM y operaciones runtime estén cubiertos.
