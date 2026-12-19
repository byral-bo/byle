# Análisis de ownership y préstamos

El análisis se implementa en
[`crates/byc_mir/src/borrow_analysis/mod.rs`](../../crates/byc_mir/src/borrow_analysis/mod.rs)
y opera sobre MIR después del lowering y la optimización, antes de generar
código. Comprueba usos después de movimiento, mantiene estado de préstamos y
añade liberaciones nativas cuando el ownership local sigue vivo al retornar de
una función. Un `Alloca` solo reserva un slot: la propiedad comienza cuando una
instrucción lo inicializa (incluidas las escrituras a campos de un `Result`).
Por eso los slots sin inicializar no reciben destructores.

## Clasificación MIR

`is_move_type` determina qué locales participan en el seguimiento de moves.
Actualmente incluye `str`, listas, diccionarios, sets, queues, stacks, deques,
linked lists, `box<T>` y canales. Los escalares y punteros son Copy. Arrays,
structs y `bytes` no se clasifican como Move en esta implementación; `bytes`
usa gestión manual mediante su API específica. Esta clasificación describe el
comportamiento del análisis actual, no una garantía general de seguridad de
memoria.

## Flujo

1. El análisis obtiene los tipos/nombres de locales, parámetros y alias creados
   por `Load`; propaga qué valores siguen vivos entre bloques y usa la
   intersección en bloques de unión.
2. Procesa instrucciones para detectar lecturas o moves de valores ya
   consumidos. Las llamadas conocen los modos de parámetros de funciones Byle;
   las funciones runtime/extern se tratan como préstamos y también se comprueba
   que sus argumentos sigan vivos, excepto en operaciones ABI con transferencia
   explícita de ownership.
3. Al retornar, inserta `by_free` o el destructor correspondiente para valores
   vivos elegibles. Omite parámetros prestados, alias de carga, literales
   estáticos, valores prestados desde colecciones y valores reconocidos como
   transferidos al retorno. Los parámetros `^name` sí son propiedad del callee
   y se destruyen si no escapan ni se transfieren de nuevo.
4. `DropIfOwned` es un marcador MIR interno para el final de un brazo
   `Result.Err`. Si el payload todavía pertenece al brazo, el análisis lo
   reemplaza por su liberación; si fue movido o transferido al retorno, no lo
   libera. SSA y LLVM rechazan explícitamente cualquier marcador que no haya
   sido resuelto.

Los tipos de structs se representan por valor en MIR y no tienen todavía un
protocolo general de destrucción recursiva de campos. El `Result` especializado
sí limpia el payload activo al descartarse: el runtime nativo selecciona el
destructor según el discriminante, y WASM soporta actualmente `str` y listas.
La matriz de payloads y las combinaciones de ownership anidado aún requieren
cobertura; ver [`tests/SYNTAX_CHECKLIST.md`](../../tests/SYNTAX_CHECKLIST.md).
El análisis de préstamos y escapes tampoco constituye una prueba formal de
memory safety.

## Evidencia

- Tests unitarios MIR de cleanup de clones descartados, cleanup de payload
  `Result.Err` consumido y no liberar prematuramente un payload propagado:
  `crates/byc_mir/src/borrow_analysis/mod.rs`.
- E2E de `Result` y propagación en `tests/syntax/22_result_propagation.by`;
  la suite nativa se ejecuta mediante `scripts/test-by.sh`.
- `tests/negative/18_branch_dependent_use_after_move.by` verifica que un runtime
  read tras un move condicional es rechazado; `tests/syntax_comprehensive.by`
  prueba bindings de identificador en guardas de `match` para varias rutas.

## Secuencia del pipeline

```text
AST tipado → MIR lowering → optimizaciones MIR → BorrowAnalysis
           → generación nativa / conversión SSA según el backend
```

El pipeline está en
[`crates/byc_driver/src/pipeline/mod.rs`](../../crates/byc_driver/src/pipeline/mod.rs).
