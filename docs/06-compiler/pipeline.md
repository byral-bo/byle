# Pipeline de compilación

El pipeline vigente se coordina en
[`crates/byc_driver/src/pipeline/mod.rs`](../../crates/byc_driver/src/pipeline/mod.rs).
El detalle arquitectónico y el mapa de crates están en
[architecture-current.md](architecture-current.md).

## Fases principales

1. **Entrada y frontend:** el driver puede inyectar el prelude nativo; el
   lexer produce tokens y el parser construye el programa.
2. **Imports y HIR:** se resuelven imports y se desazucara el AST a HIR.
3. **Semántica:** `SemanticAnalyzer` revisa declaraciones, scopes y tipos.
4. **MIR:** `Lowerer` genera MIR y `Optimizer` aplica optimizaciones MIR.
5. **Ownership:** `BorrowAnalysis` detecta errores de movimiento/préstamo y
   añade cleanup en los casos implementados.
6. **Build:** el backend convierte MIR a LLVM IR, emite un objeto y lo enlaza
   con las bibliotecas requeridas por el target.

`by check` ejecuta análisis semántico, lowering MIR, optimización MIR y
validación de ownership, pero no genera ni enlaza un ejecutable. El build
detiene codegen si quedan errores semánticos o de movimiento.

El backend llama a `compile_with_ssa`: la conversión SSA es experimental y
puede dejar funciones en el flujo no-SSA. El pipeline no debe documentarse
como si cada función pasara necesariamente por SSA.

## Targets y runtime

El build nativo usa LLVM y el runtime Rust nativo. WASM usa un runtime separado;
su cobertura no se deduce de pruebas nativas. El modo freestanding omite el
runtime suministrado y requiere que el target provea las implementaciones
externas necesarias.

El CLI también soporta el flujo experimental `.byx` de `byc_ui`; no es otra
etapa del compilador `.by`.

## Inspección

```sh
by parse file.by
by check file.by
by mir file.by
by build file.by
```

Para cada característica, usa pruebas de parser, semántica y ejecución
apropiadas. Una prueba de `parse` o `check` por sí sola no demuestra el
comportamiento del binario.
