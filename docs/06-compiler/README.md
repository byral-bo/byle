# Compilador Byle

Documentación del compilador Rust que procesa programas `.by`. El código es la
fuente de verdad para el comportamiento actual; las páginas de diseño no
convierten características experimentales en garantías.

## Empezar

| Necesidad | Documento |
|---|---|
| Pipeline y límites arquitectónicos vigentes | [architecture-current.md](architecture-current.md) |
| Atajos y comandos de inspección | [pipeline.md](pipeline.md) |
| Lexer y parser | [lexer.md](lexer.md), [parser.md](parser.md), [ast.md](ast.md) |
| HIR y análisis semántico | [hir.md](hir.md), [semantic.md](semantic.md) |
| MIR, optimización y ownership | [mir.md](mir.md), [optimizer.md](optimizer.md), [borrow-analysis.md](borrow-analysis.md) |
| SSA y backend LLVM | [ssa.md](ssa.md), [codegen.md](codegen.md), [backend.md](backend.md) |
| Linking y diagnósticos | [linker.md](linker.md), [diagnostics.md](diagnostics.md) |
| Target WASM | [wasm.md](wasm.md) |

## Estado de las páginas

Las páginas explicativas pueden describir mecanismos sin certificar todas sus
combinaciones. `incremental.md` documenta una propuesta/diseño, no compilación
incremental implementada. SSA está conectado al backend, pero es experimental
y usa fallback para funciones no convertidas. Para el nivel de verificación
por característica y target, usa la
[matriz de conformidad](../../tests/SYNTAX_CHECKLIST.md).
