# Principios de diseño y estado comprobado

Estos principios explican decisiones de diseño, no sustituyen la
[referencia normativa](../15-byle-syntax-reference.md) ni prueban que cada
garantía esté implementada.

## Lenguaje

Byle debe conservar una identidad propia: la legibilidad y el control de
recursos son objetivos de diseño, no compatibilidad con Python/Rust ni prueba
de garantías equivalentes. Las decisiones de sintaxis con impacto duradero
deben registrar la regla, alternativas, efectos de ownership/ABI y migración;
la arquitectura actual y el proceso de cambio se detallan en
[arquitectura](architecture.md) y en las skills del repositorio.

| Decisión | Sintaxis/estado |
|---|---|
| Declaraciones concisas | No se usan `let`/`var`; las variables son inmutables por defecto y `^T` marca un binding mutable. |
| Tipado estático | El compilador valida tipos; no afirmar ausencia total de coerciones sin revisar el contexto. |
| Move y préstamos | El análisis MIR rastrea determinadas familias heap; arrays, structs, `bytes`, lifetimes y limpieza recursiva tienen límites documentados. |
| Ausencia y punteros | `none` corresponde a `T?`; `null` es un literal distinto para `ptr`. |
| Errores | `T!`/`expr!`; actualmente `Result<T, str>`. El descarte nativo libera payloads activos con destructor; combinaciones no cubiertas y paridad WASM siguen abiertas. |
| Herencia | Herencia simple y conformidad a contracts se declaran con `::`. El dispatch contract está verificado solo para el subconjunto E2E descrito en la matriz. |

## Compilador y herramientas

El pipeline actual incluye lexer/parser, análisis semántico, lowering MIR,
análisis de ownership, backend LLVM y CLI `by`. La presencia de optimización,
SSA, LSP, formatter o gestor de paquetes no implica que todas sus funciones o
combinaciones tengan cobertura completa. Usa los comandos documentados en
[`AGENTS.md`](../../AGENTS.md) y evidencia por área en la
[matriz de conformidad](../../tests/SYNTAX_CHECKLIST.md).

## Ecosistema

Los tipos integrados, runtime, módulos `std/` y paquetes externos tienen
fronteras distintas. Consulta el
[inventario de la biblioteca estándar](../04-standard-library/README.md);
que una función runtime exista no garantiza que tenga wrapper estable o
cobertura de comportamiento.
