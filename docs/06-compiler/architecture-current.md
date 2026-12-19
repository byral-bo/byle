# Arquitectura actual del compilador

Esta página describe el código presente, no la arquitectura futura propuesta.
Para el estado de cada característica del lenguaje, consulta la
[matriz de conformidad](../../tests/SYNTAX_CHECKLIST.md).

## Flujo de compilación `.by`

```text
CLI `by`
  → Pipeline::check_source
      → prelude nativo (cuando corresponde)
      → lexer y parser
      → resolución de imports
      → AST → HIR (desugaring)
      → análisis semántico
  → Pipeline::mir_source
      → lowering a MIR
      → optimizaciones MIR
      → BorrowAnalysis (diagnósticos y cleanup)
  → backend
      → conversión SSA experimental (con funciones fallback)
      → LLVM IR y optimización LLVM
      → objeto
      → linker y runtime del target
```

El flujo se reparte entre [`Pipeline`](../../crates/byc_driver/src/pipeline/mod.rs)
y [`Codegen::compile_with_ssa`](../../crates/byc_backend/src/codegen/ssa.rs).
`by check` ejecuta las etapas de análisis y ownership sin emitir ni enlazar un
binario. El build revisa los diagnósticos semánticos y de movimiento antes de
codegen.

La conversión SSA está marcada experimental en el backend. El conversor puede
producir funciones SSA y funciones no-SSA; el codegen maneja ambas. No describas
SSA como una fase universal o como una garantía de optimización para todas las
funciones.

## Responsabilidades por crate

| Crate | Responsabilidad actual |
|---|---|
| `byc_core` | AST, tipos compartidos, símbolos, spans, source map y diagnósticos. |
| `byc_frontend` | Lexer, tokens y parser. |
| `byc_hir` | Transformaciones/desugaring del AST hacia HIR. |
| `byc_semantic` | Scopes, resolución semántica, tipos y contracts. |
| `byc_mir` | MIR, lowering, optimizador, BorrowAnalysis y conversión SSA. |
| `byc_backend` | Generación LLVM y linking. |
| `byc_driver` | Resolución de imports y coordinación del pipeline. |
| `byc_cli` | Ejecutable `by` y comandos de usuario. |
| `byc_runtime` | Runtime nativo Rust y funciones ABI enlazadas por programas Byle. |
| `byc_runtime_wasm` | Runtime para WASM; no implica paridad completa con el nativo. |
| `byc_tools` | LSP, formatter y herramientas de paquetes. |
| `byc_platform` | APIs de plataforma; su inventario no demuestra cobertura uniforme. |
| `byc_ui` | Compilador/runtime UI experimental, separado del flujo `.by` principal. |

Las dependencias entre crates se declaran en sus `Cargo.toml`. Antes de añadir
una dependencia entre capas, busca una solución en la capa propietaria o en
una interfaz compartida de `byc_core`; evita crear ciclos.

## Memoria y límites de seguridad

`BorrowAnalysis` trabaja sobre MIR y añade cleanup para los casos que reconoce.
No equivale a una implementación completa de ownership/lifetimes de Rust.
Clasificación Move, aliasing, escape y destrucción de agregados tienen límites
documentados en
[`borrow-analysis.md`](borrow-analysis.md) y
[`ownership.md`](../03-language/types/ownership.md).

El runtime nativo y el WASM tienen implementaciones distintas. Una prueba
nativa no demuestra comportamiento WASM; una prueba de balance agregado no
demuestra liberación exactamente una vez por cada puntero. Todo claim de
seguridad debe nombrar el tipo, flujo y target que realmente se probaron.

## Documentos: qué autoridad tiene cada uno

| Fuente | Uso |
|---|---|
| [`docs/15-byle-syntax-reference.md`](../15-byle-syntax-reference.md) | Referencia principal de sintaxis y estado conocido del compilador actual. |
| [`tests/SYNTAX_CHECKLIST.md`](../../tests/SYNTAX_CHECKLIST.md) | Evidencia automatizada y brechas conocidas. |
| Código bajo `crates/` | Comportamiento implementado actualmente; confirma allí cualquier afirmación técnica. |
| [`docs/09-specification/grammar.md`](../09-specification/grammar.md) | Resumen EBNF del parser; no implica semántica completa. |
| RFCs, ADRs, `NEED.md` y roadmaps | Propuestas, decisiones o dirección futura; no evidencia de implementación. |

## Comandos de orientación

```sh
by parse path/to/file.by
by check path/to/file.by
by mir path/to/file.by
by lsp
```

Para cambios de lenguaje, sigue el flujo desde lexer/parser hasta backend y
runtime según el alcance. Las pruebas nativas, negativas, de allocator y WASM
se eligen por el comportamiento tocado; no se presupone que una sola prueba
abarque todos los targets.
