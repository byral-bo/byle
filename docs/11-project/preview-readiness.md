# Preparación del preview 0.x.x

> Lista activa para preparar una primera versión preview utilizable. Un
> elemento marcado indica evidencia concreta en el commit indicado; no afirma
> que todo el lenguaje esté completo ni libre de bugs. La cobertura detallada
> por feature sigue en [`tests/SYNTAX_CHECKLIST.md`](../../tests/SYNTAX_CHECKLIST.md).

## Alcance acordado

- Primera plataforma objetivo: macOS ARM64. Linux y Windows se validarán en una
  etapa posterior antes de ofrecer bundles para esos targets.
- El preview documentará límites conocidos. No se declarará estabilidad 1.0.
- La evidencia de cada checkpoint se registra abajo; consulta `git log` para
  los commits ya publicados en `main`.

## Puerta de salida

### Lenguaje y sintaxis

- [x] `::` requiere al menos una base; acepta solo una clase padre al inicio,
  seguida de cero o más contracts, o una lista compuesta solo por contracts.
- [x] Rechazar bases repetidas, coma final, dos clases padre, clase después de
  un contract y nombres de base inválidos.
- [x] Documentar y probar el límite actual: no se admiten argumentos genéricos
  en clases padre ni contracts base (`Parent<T>`, `Contract<T>`); tampoco se
  admiten declaraciones `contract Name<T>`.
- [x] Parser/AST preservan `Parent<T>`, `Contract<T>` y parámetros genéricos de
  contracts; el formatter conserva su sintaxis. Todavía se rechazan en
  semántica.
- [ ] Resolver semánticamente aridad, constraints, sustitución de argumentos y
  compatibilidad de overrides/contracts genéricos.
- [ ] Especializar en MIR/codegen campos, métodos y constructores heredados,
  layout y limpieza de valores propietarios.
- [ ] Seguir el diseño propuesto en
  [`RFC-0006`](../10-design/rfc/0006-generic-class-bases.md); cualquier ajuste
  a la sintaxis normativa se revisa contra el diseño de `::` ya aceptado.
- [ ] Probar bases genéricas reenviadas y concretas (`Parent<T>`, `Parent<i32>`),
  argumentos anidados, generic contracts, herencia multinivel, imports y
  diagnósticos de aridad/constraints/final/ciclos; agregar casos nativos y
  WASM donde se genere comportamiento distinto.
- [ ] Si el soporte end-to-end no entra en el primer preview, declarar el
  límite como exclusión de alcance, mantener el rechazo temprano y probar los
  ejemplos alternativos. No aceptar la sintaxis a medias.
- [ ] Revisar las brechas P0/P1 de sintaxis y semántica en la
  [matriz de conformidad](../../tests/SYNTAX_CHECKLIST.md) y clasificar cada
  una como: corregir para preview, o limitación aceptada y documentada.

### Calidad del compilador en macOS ARM64

- [x] Suite nativa E2E: `scripts/test-by.sh ./target/release/by` — 300 PASS,
  0 FAIL en el árbol de `298f6cb`.
- [x] Pruebas focalizadas de parser/frontend y semántica: 97 + 72 PASS; Clippy
  estricto del crate frontend pasó.
- [x] Enlaces Markdown (252 archivos) y `git diff --check` pasaron.
- [ ] Ejecutar `scripts/pre-release-check.sh` sobre el candidato final; registrar
  por separado workspace, Clippy estricto, auditoría, cleanup instrumentado,
  E2E, WASM smoke y build ARM64.
- [ ] Construir dos bundles ARM64 aislados del mismo candidato, comparar sus
  hashes y probar el bundle extraído desde un directorio limpio.
- [ ] Hacer instalación y smoke test en una cuenta/ruta limpia de macOS ARM64;
  registrar versión de macOS, Xcode/LLVM y advertencias del linker.

### Documentación y distribución

- [ ] Confirmar que README, guía de inicio, referencia sintáctica, stdlib,
  instalación y notas de versión describan exactamente el subconjunto probado.
- [ ] Preparar notas de preview con sintaxis soportada, gaps importantes,
  targets probados, instalación, comandos `new/add/check/test/build/run` y
  cómo reportar bugs.
- [ ] Verificar el flujo de release draft, checksums e instalación antes de
  publicar un tag; no publicar mientras falle una puerta anterior.
- [ ] Fijar el número de versión `0.x.x` y el alcance de distribución ARM64.

## Decisión pendiente: bases genéricas

La sintaxis genérica de tipos y clases ya existe, pero eso no implica que una
clase pueda heredar de una instancia genérica. En `298f6cb`, `ClassDecl` guarda
el padre como `Option<String>` y `ContractDecl` no declara parámetros de tipo;
el parser previo también consumía las bases como identificadores simples. Por
tanto, la evidencia del repositorio anterior a este commit no muestra que
`Parent<T>` o `Contract<T>` en `::` hayan funcionado. Puede que se esté
recordando el uso de clases genéricas como `Box<T>` fuera de la lista de bases.

Para implementar bases genéricas correctamente hay que preservar el tipo base
en AST/HIR, resolver argumentos y constraints, sustituir tipos heredados en
miembros/constructores, validar contratos genéricos y llevar la especialización
a MIR/codegen. No se debe levantar el rechazo del parser antes de completar
esas fases y probar herencia directa/multinivel, especialización concreta y
reenviada, contratos, imports y diagnósticos negativos.

## Registro de ejecuciones

| Fecha | Commit | Plataforma | Resultado | Comando / notas |
|---|---|---|---|---|
| 2026-12-18 | árbol de trabajo revisado | macOS ARM64 | Parcial: compilación, workspace, Clippy, E2E y docs pasan; gate pre-release, allocator, reproducibilidad de bundles e instalación limpia pendientes | `cargo build --release --bin by --locked`; `cargo test --workspace --locked --quiet` (436 PASS); `cargo clippy --workspace --locked -- -D warnings`; `scripts/test-by.sh ./target/release/by` (301 PASS, 0 FAIL); `python3 scripts/check-markdown-links.py` (254 archivos); `cargo fmt --all -- --check`; `git diff --check`. Aviso conocido del linker Homebrew `libunwind`. |
