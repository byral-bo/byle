# Ownership, move, copy y borrowing

El lenguaje usa `^T` para binding mutable, `&T` para préstamo inmutable y
`^&T` para préstamo mutable. El compilador contiene análisis de borrowing y
tests para casos seleccionados; no debe considerarse un borrow checker
completo ni equivalente a Rust hasta cerrar los casos de esta página y la
[matriz de conformidad](../../../tests/SYNTAX_CHECKLIST.md).

## Modelo implementado y límites

- El análisis MIR trata escalares, `bool`, `char` y `ptr` como no-Move, y
  rastrea Move para `str`, listas, dict, set, queue, stack, deque, linked list,
  box y channel. La clasificación está en `is_move_type`.
- `bytes`, arrays fijos, slices y structs por valor están fuera de esa
  clasificación general. Esto no equivale a clonación o destrucción recursiva
  de sus campos.
- `Result<T, str>` requiere reglas de ownership por discriminante. Los brazos
  `match` cubiertos tienen limpieza de payload; el descarte también limpia el
  payload activo. E2E cubre `str` y `[i32]` en el runtime nativo; otros payloads
  y la paridad WASM (limitada a `str` y listas) aún requieren cobertura.
- `clone()` tiene lowering integrado cubierto para `str`, listas y diccionarios;
  la copia de listas no clona recursivamente sus elementos. Ver
  [clone](../memory/clone.md).
- Los préstamos tienen análisis y tests seleccionados, pero no se afirma
  seguridad completa frente a moves, aliasing o referencias colgantes.
  Los negativos 34/35 confirman exclusión para dos `^&T` y para `&T` combinado
  con `^&T` sobre el mismo local dentro de una llamada; la E2E 40 confirma que
  dos `&T` escalares pueden coexistir. No se han probado de forma general
  aliasing entre sentencias, joins/loops, escapes ni subobjetos. El negativo
  `tests/negative/62_borrowed_alias_loop_backedge.by` comprueba que el análisis
  detecta un alias que se vuelve a leer al inicio de la siguiente iteración
  después de invalidarlo al final de la anterior; no cubre todos los ciclos ni
  sus combinaciones con escapes y joins.

Ejemplo esperado:

```by
number = 42
number_copy = number

text = "hello"
text_copy = text.clone()

fn inspect(value: &str):
    print(value)

inspect(&text)
```

No copiar estos ejemplos como prueba de todas las garantías: añadir tests
positivos y negativos con el driver para cada regla.

## Matriz Copy/Move

La tabla anterior refleja la clasificación MIR actual, no la semántica
completa de todas las asignaciones, escapes ni estructuras anidadas. Los
arrays fijos y slices no se clasifican como Move; sus elementos pointer-backed
requieren cobertura específica antes de prometer ownership seguro.

## Préstamos y seguridad

La sintaxis `^&x` y `&x` debe pasar por pruebas de:

1. múltiples préstamos inmutables;
2. exclusión de préstamo mutable con otros préstamos;
3. asignación a través de préstamo mutable;
4. préstamo de campos y elementos de colección;
5. retornos/escape de referencias y referencias a temporales;
6. duración del préstamo a través de branches, loops y `defer`;
7. move parcial de structs/enums y uso posterior de campos;
8. liberación exactly-once y seguridad de clone.

La documentación histórica afirmaba que no se pueden devolver referencias;
eso no debe considerarse regla hasta verificar AST, typechecker y backend. En
ausencia de pruebas, preferir retornos owned y no depender de referencias
escapadas.

## Terminología

“Mutable variable” (`^T`) no significa “mutable reference” (`^&T`). La
mutabilidad de una colección, la del binding y la del préstamo son conceptos
separados. El operador `^` en expresiones también representa XOR.
