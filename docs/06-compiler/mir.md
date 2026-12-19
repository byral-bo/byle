# MIR (Mid-Level Intermediate Representation)

MIR es la representación intermedia tipada que usa Byle entre el AST/HIR y los
backends. Su definición vigente está en
[`crates/byc_mir/src/mir/mod.rs`](../../crates/byc_mir/src/mir/mod.rs); este
documento explica el propósito y no sustituye las definiciones del código.

## Pipeline

El driver sigue este orden para producir MIR listo para backend:

```text
parseo → análisis semántico → desugaring HIR → lowering MIR
       → optimizaciones MIR → BorrowAnalysis → backend
```

La secuencia se implementa en
[`crates/byc_driver/src/pipeline/mod.rs`](../../crates/byc_driver/src/pipeline/mod.rs).
MIR usa funciones compuestas por bloques básicos; cada bloque contiene
instrucciones y termina en `Return`, `Br`, `CondBr` o `Unreachable`.

## Tipos e instrucciones

`MirType` incluye enteros con y sin signo, `f32`/`f64`, `bool`, `char`, `str`,
`void`, punteros, arrays, listas, structs, diccionarios, sets, colas, stacks,
deques, linked lists, slices, cajas, canales y `bytes`.

`MirInst` representa asignación/locales (`Alloca`, `Load`, `Store`), operaciones
aritméticas y casts, llamadas directas e indirectas, acceso a campos/arrays,
offsets y stores por puntero, `Memcpy`, direcciones de función, slices y
operaciones async. `DropIfOwned` es un marcador interno que solo consume
`BorrowAnalysis`; no es una instrucción de runtime ni debe llegar a SSA o LLVM.

No todas estas formas implican las mismas reglas de ownership. La clasificación
real está en [`is_move_type`](../../crates/byc_mir/src/mir/mod.rs); el análisis
de aliases, movimientos y liberación se describe en
[`borrow-analysis.md`](borrow-analysis.md). La conversión SSA es una etapa del
backend y rechaza marcadores de ownership no resueltos.

## Ejemplo

Fuente Byle:

```by
fn add(a: i32, b: i32) i32:
    return a + b
```

Esquema conceptual del MIR (los identificadores locales y temporales concretos
pueden variar según optimizaciones):

```text
entry:
  %a = load param[0]
  %b = load param[1]
  %sum = add %a, %b
  ret %sum
```

El volcado real puede inspeccionarse con `by mir <archivo.by>`.

## Evidencia y alcance

Los tests de `crates/byc_mir/` comprueban optimizaciones y ownership MIR. Los
programas E2E de `tests/syntax/` y `scripts/test-by.sh` verifican el pipeline
completo para los casos cubiertos; no implican que todas las combinaciones MIR
o targets estén verificadas.

## Relacionados

- [`borrow-analysis.md`](borrow-analysis.md)
- [`ssa.md`](ssa.md)
- [`codegen.md`](codegen.md)
