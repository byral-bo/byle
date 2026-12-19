# Análisis histórico de arquitectura del pipeline del compilador Byle

> **Snapshot histórico, no documentación normativa ni estado actual.** Este
> análisis describe el árbol del 2026-10-11 y sus cifras, rutas y conclusiones
> pueden haber cambiado. Para el estado verificado actual, consultar
> [`tests/SYNTAX_CHECKLIST.md`](tests/SYNTAX_CHECKLIST.md) y la referencia
> [`docs/15-byle-syntax-reference.md`](docs/15-byle-syntax-reference.md).

**Alcance:** pipeline front-to-back. Análisis de solo lectura, sin modificaciones.
**Commit analizado:** `bb2f828`, 2026-10-11.
**Método:** lectura directa de fuentes, `cargo metadata`, `grep`/`wc` sobre el árbol. Toda
afirmación cuantitativa es reproducible con los comandos citados en cada sección.

---

## Resumen ejecutivo

El pipeline nominal es **Lexer → Parser → AST → [desugar] → Semantic → MIR → Opt →
BorrowAnalysis → SSA → LLVM IR → .o → Linker**, orquestado casi por completo desde un
único archivo: `crates/byc_driver/src/pipeline/mod.rs` (1884 LOC, de las cuales **~663
líneas son un string literal** con el prelude en Byle incrustado, líneas 26–689).

Los hallazgos que más condicionan el diseño:

1. **No existe una representación HIR real.** `byc_hir::desugar` tiene firma
   `fn desugar(program: &Program) -> Program` (`crates/byc_hir/src/lib.rs:10`), y el crate
   no define ni un solo `struct`/`enum` propio. "HIR" es el **mismo** `byc_core::ast::Program`
   mutado. La frontera AST→HIR es, por tanto, nominal, no tipada.
2. **Los módulos se expanden por clonación de AST e inserción textual**, no por enlazado
   simbólico (`pipeline/mod.rs:802-1115`). No hay namespaces reales ni mangling por módulo.
3. **byc_ui no es un huérfano, pero su presencia en el pipeline está mal integrada.**
   Está excluido de `default-members` (`Cargo.toml:18-30`) pero CI usa `--workspace`
   (`.github/workflows/ci.yml:91,94`), que **sí** lo incluye. La conclusión habitual
   ("excluido ⇒ no se compila ni se testea") es **falsa** en este repositorio.
4. **`byc_driver::build` y `byc_driver::config` son stubs vacíos** (`build.rs:3-5`,
   `config.rs:3-7`): no hay compilación incremental ni caché de build, pese a que el
   struct `BuildSystem` los promete.
5. **Duplicación estructural severa** entre el prelude embebido y `std/`: 71 de las 125
   funciones `extern` del prelude se redeclaran en `std/*.by`.
6. `byc_mir` concentra el riesgo: `lower/expr.rs` son **8097 LOC** con ~1901 ramas.

---

## 1. Etapas del pipeline y puntos de entrada

| Crate | LOC (no-test) | Entry point público | Frontera de salida |
|---|---|---|---|
| `byc_core` | 3051 | `ast::Program`, `span::Span`, `diagnostic`, `source_map`, `types` | tipos compartidos |
| `byc_frontend` | 5207 | `Lexer::new`/`tokenize`, `Parser::new`/`parse` | `Vec<Token>` → `Program` |
| `byc_hir` | 630 | `desugar(&Program) -> Program` (`lib.rs:10`) | **el mismo** `Program` |
| `byc_semantic` | 5711 | `SemanticAnalyzer::analyze` (`analyzer/mod.rs:34`) | efectos sobre sí mismo; **no devuelve AST** |
| `byc_mir` | 20538 | `Lowerer::lower_program` (`lower/mod.rs:189`) | `MirModule` (`mir/mod.rs:297`) |
| `byc_backend` | 7740 | `Codegen::compile_with_ssa` (`codegen/ssa.rs:32`) | `inkwell::module::Module` |
| `byc_driver` | 1908 | `Pipeline::*` (`pipeline/mod.rs:707`) | binario / `.o` / `.ll` |
| `byc_cli` | 2581 | `main` (`main.rs:32`) | exit codes |

### 1.1 byc_frontend — lexer y parser

- Lexer: `Lexer::new(source: &str) -> Self` (`crates/byc_frontend/src/lexer/mod.rs:23`),
  `tokenize(&mut self) -> Vec<Token>` (`lexer/mod.rs:37`). 1203 LOC, ~269 ramas.
- Parser: `Parser::new(tokens: Vec<Token>) -> Self` (`parser/mod.rs:19`),
  `parse(&mut self) -> Result<Program, String>` (`parser/mod.rs:94`).
- Errores del parser son `String` plano, **no** `byc_core::diagnostic::Diagnostic`
  (contrasta con el checker, que sí usa `Diagnostic`). Esto rompe la uniformidad de
  diagnósticos aguas arriba.
- Descomposición: `decl.rs` (1095 LOC), `expr.rs` (899), `stmt.rs` (531), `type_parser.rs` (474).

### 1.2 byc_core — AST

`Program { declarations: Vec<Decl>, links: Vec<String>, span: Span }`
(`crates/byc_core/src/ast/mod.rs:738-742`). El modelo es plano: **todos** los ítems
—incluidos los importados— van a un único `Vec<Decl>`, sin anidamiento por módulo.

`Decl` es un enum con 10 variantes usadas en el pipeline: `Function`, `Variable`,
`Constant`, `Class`, `AbstractClass`, `Struct`, `Enum`, `Contract`, `TypeAlias`, más
`Use`/`Import`/`FromImport`/`Link`/`Expression` (ver el match exhaustivo en
`pipeline/mod.rs:1493-1509`).

### 1.3 byc_hir — desugaring (frontera nominal)

`pub fn desugar(program: &Program) -> Program` (`crates/byc_hir/src/lib.rs:10`).
El docstring afirma "into a cleaned-up HIR representation", pero **`byc_hir` no define
ningún tipo propio** (`grep 'pub struct\|pub enum'` sobre `lib.rs` → 0 resultados; el
crate entero son 630 LOC incluyendo tests desde la línea 504).

Transformaciones reales (verificadas en el cuerpo):
- `T?` → `Option<T>` y `T!` → `Result<T, str>` (`AstType::Optional`/`Error` → `Generic`).
- `final class` sin padre validado.
- Ambigüedad padre-vs-contrato: si `c.parent` es en realidad un contrato, se mueve a
  `c.contracts` y se limpia `parent` (`lib.rs:37-44`).

**Consecuencia:** al ser `Program -> Program`, la frontera AST→HIR no está enforced por
el sistema de tipos. Nada impide pasar un `Program` sin desugar a `Lowerer::lower_program`.
El `unreachable!("desugared in HIR")` en `crates/byc_mir/src/lower/expr.rs:7445`
demuestra que MIR *depende* de que el desugaring haya ocurrido, sin garantía de compilación.

### 1.4 byc_semantic — tipos, contratos, scopes

- `SemanticAnalyzer::analyze(&mut self, program: &Program)` (`analyzer/mod.rs:34`) es el
  orquestador; internamente: fase 1 registra contratos, fase 2 `type_checker.check_program`,
  fase 3 `contract_checker.check_all_classes` (`analyzer/mod.rs:35-69`).
- **Handoff por efectos secundarios.** `analyze` devuelve `()`. El resultado se consulta
  después con `has_errors()` (`analyzer/mod.rs:73`) y `emit_diagnostics()`
  (`analyzer/mod.rs:81`). No hay un AST anotado/tipado que cruce la frontera.
- Contratos **sí** reportan al reporter compartido: `check_all_classes(&self, classes,
  reporter: &mut DiagnosticReporter)` (`contracts.rs:129`), con códigos `E0009`, `E0022`,
  `E0001`. No hay reporter separado que pueda perderse.
- `borrow analysis` **no vive aquí**, sino en `byc_mir` (ver 1.5) — pese a que el nombre
  del crate sugiere que la propiedad semántica estaría en `byc_semantic`.
- Tamaño: `type_checker/mod.rs` 4184 LOC (~1164 ramas), 52 funciones, 43 `match`.

### 1.5 byc_mir — lowering, MIR, opt, borrow, SSA

- `Lowerer::new()` (`lower/mod.rs:162`), `lower_program(&Program) -> MirModule`
  (`lower/mod.rs:189`).
- `MirModule { functions, globals, links, enum_defs, aggregate_names }`
  (`crates/byc_mir/src/mir/mod.rs:297-305`). Este es el **único** boundary realmente
  tipado y distinto del pipeline.
- `Optimizer::optimize(&mut MirModule)` (`optimize/mod.rs:19`) — in-place.
- `BorrowAnalysis::run(&mut MirModule)` (`borrow_analysis/mod.rs:56`), errores vía
  `errors(&self) -> &[String]` (`borrow_analysis/mod.rs:52`). 3150 LOC, 51 funciones.
- `byc_mir::ssa::convert_module` se consume desde el backend
  (`crates/byc_backend/src/codegen/ssa.rs:34`), no desde el driver.

Orden real en `Pipeline::mir_source` (`pipeline/mod.rs:1155-1174`):
`check_source` → `lower_program` → `optimize` → `BorrowAnalysis::run`. Nótese que el
análisis de préstamos corre **después** de optimizar, sobre MIR ya transformado.

### 1.6 byc_backend — codegen LLVM y linker

- `Codegen::new` / `new_with_target` (`codegen/mod.rs:187, 212`),
  `compile_with_ssa(&mut self, mir_module: &MirModule) -> Result<(), String>`
  (`codegen/ssa.rs:32`). El entry point legacy `compile` existe en `ssa.rs:13`.
- Superficie de datos que cruza: `MirModule` → `inkwell::module::Module` (LLVM IR).
- Linker: `Linker::link(...)` (`linker/mod.rs:230`), `find_runtime_lib_for_target`
  (`linker/mod.rs:432`). Para `wasm32` busca literalmente `"libbyc_runtime_wasm.a"`
  (`linker/mod.rs:434`).
- Archivos: `runtime.rs` 2562 LOC (1 `fn` envolvente, código mayormente generado/declarativo),
  `function.rs` 1979, `ssa.rs` 1556, `expr.rs` 514.

### 1.7 byc_driver — orquestación

`pub struct Pipeline;` (unit struct, `pipeline/mod.rs:704-705`), todo `pub fn` estático.
Entradas públicas: `parse_source` (708), `check_source` (1120), `mir_source` (1155),
`build_source*` (1178–1275), `build_byx_source` (1280), `check_byx_source` (1316).

`_build_source` (`pipeline/mod.rs:1336-1420`) es el núcleo: `mir_source` → filtra
`move_errors` y `analyzer.has_errors()` → `Codegen` → dump `.ll` → `optimize_module` →
`emit_object` → `Linker::link`.

**Los seis wrappers `build_source*` son casi idénticos** (1180, 1197, 1214, 1231, 1249,
1267): mismo cuerpo, sólo cambian `artifact_dir`, `OptimizationLevel` y `target`. Es
duplicación mecánica de ~15 líneas × 6.

### 1.8 byc_cli

`fn main` (`crates/byc_cli/src/main.rs:32`) es un `match` de 22 brazos
(`main.rs:42-73`). El crate es un único archivo de 2581 LOC con 66 funciones.

---

## 2. Estructuras de datos que cruzan cada frontera

```
&str
  └─ Lexer::tokenize ─→ Vec<Token>              (byc_frontend::token::Token)
        └─ Parser::parse ─→ Program              (byc_core::ast::Program)  ← AST
              └─ desugar ─→ Program              (¡MISMO TIPO! sin nuevo struct)
                    └─ SemanticAnalyzer::analyze ─→ ()  (efectos; has_errors())
                          └─ Lowerer::lower_program ─→ MirModule   ← único boundary tipado
                                └─ Optimizer / BorrowAnalysis ─→ MirModule (in-place)
                                      └─ Codegen::compile_with_ssa ─→ inkwell Module
                                            └─ emit_object ─→ .o
                                                  └─ Linker::link ─→ binario
```

Puntos clave, con evidencia:

- **AST → HIR: no hay cambio de tipo.** `byc_hir/src/lib.rs:10` + ausencia total de
  declaraciones de tipo en el crate.
- **Semantic no produce artefacto.** `analyzer/mod.rs:34` retorna `()`. El driver conserva
  el `Program` *original* y adjunta el `SemanticAnalyzer` vivo en `CheckedOutput`
  (`pipeline/mod.rs:1480-1484`) y `MirOutput` (`1486-1490`), arrastrándolo a través de la
  compilación sólo para poder emitir diagnósticos tarde.
- **HIR → MIR: sí hay frontera real.** `Program` → `MirModule`.
- **MIR → LLVM IR: vía SSA interna.** `byc_backend/src/codegen/ssa.rs:34` llama
  `byc_mir::ssa::convert_module`. Existen **dos** módulos SSA relacionados
  (`byc_mir/src/ssa/mod.rs` 1553 LOC define `SsaFunction`/`SsaInst`/`PhiNode`;
  `byc_backend/src/codegen/ssa.rs` 1556 LOC los consume y baja a LLVM), lo que es división
  legítima de responsabilidades pero con un coste de acoplamiento: el backend importa
  tipos internos de MIR (`use byc_mir::ssa::{...}`, `ssa.rs:10`; también
  `runtime.rs:2` importa `SsaValueId`).

---

## 3. Módulos, imports y expansión de paquetes

Todo ocurre en `Pipeline::resolve_imports` (`pipeline/mod.rs:716-1118`), un método de
**~400 líneas**. Estrategia: **clonar el AST del módulo importado e insertarlo en el
`Vec<Decl>` del programa consumidor**.

### 3.1 Búsqueda de módulos

Se construyen rutas de búsqueda acumulativas (`pipeline/mod.rs:722-800`):
directorio base, `src/` del proyecto, `cwd/std`, `cwd` mismo, `cwd/packages`, `std/` y
`packages/` locales, `exe_dir/std`, `install_root/std`, `exe_dir/../packages`, más las
rutas de cada paquete del `by.lock` y **un escaneo completo del caché**
(`pipeline/mod.rs:792-799`).

Ese último punto es significativo: se itera *todo* `cache_root()` y se añade cualquier
subdirectorio con `src/` como search path, sin filtrar por nombre. Es una fuente de
colisión de módulos entre paquetes distintos y un coste O(paquetes) por compilación.

### 3.2 Expansión

- `Decl::Use` (`pipeline/mod.rs:807`): resuelve, fusiona `links`, **filtra por
  `is_public_declaration`** (820), aplica import selectivo por nombres (822-832), alias
  sólo si `module_decls.len() == 1` (834-840), y re-inyecta los `extern fn` públicos que
  el filtro selectivo hubiera descartado (841-850).
- `Decl::Import` / `Decl::FromImport` (857, 879): análogos; `FromImport` valida que cada
  nombre pedido exista y sea público, devolviendo error si no (900-910).
- Deduplicación global por nombre de módulo con `seen_modules: HashSet<String>`
  (803, 809, 858, 880) — clave sólo por *nombre*, no por ruta resuelta.
- Inserción: `split_off(idx + 1)` + `extend` + `append`, en orden inverso
  (941-947), para preservar posiciones.
- **Transitividad** (949-1021): itera `resolver.cache`, y por cada módulo caché re-resuelve
  sus propios `FromImport`, mutando el caché del resolver y guardando/restaurando
  `source_dir` manualmente. Es un efecto secundario sobre el resolver durante la lectura.
- **Cierre de padres y contratos** (1026-1115): un `loop` que, mientras aparezcan clases
  cuyo `parent` o `contracts` no estén presentes, rastrea *todos* los módulos del caché y
  clona las declaraciones faltantes. Sin cota explícita de iteraciones; termina cuando una
  pasada no añade nada (`any_added`, 1112-1114).

### 3.3 Visibilidad y spans

`is_public_declaration` (`pipeline/mod.rs:1557-1563`) es más débil de lo que parece:
para funciones exige `Visibility::Public`, pero para **todo lo demás** sólo comprueba que
el nombre no empiece por `_` (`declaration_name(decl).is_some_and(|n| !n.starts_with('_'))`).
Una clase marcada explícitamente como privada pero llamada `Foo` pasaría el filtro.

`set_declaration_spans` (`pipeline/mod.rs:1515-1535`) reescribe los spans de *todas* las
declaraciones importadas al span del sitio de import. El comentario (1511-1514) lo
justifica: los spans del parser apuntan a otro archivo y no son representables. Efecto
colateral: **todos los diagnósticos de código importado apuntan a la línea del `import`**,
perdiendo la ubicación real del error.

`rename_decl` (1493-1509) para alias. Sólo funciona con alias de un único símbolo
(`module_decls.len() == 1`, línea 835).

### 3.4 Paquetes

En el CLI: `resolve_project_dependencies` (`main.rs:78-125`) resuelve el grafo, descarga
tarballs, y **copia el paquete a `std/<name>/` del proyecto del usuario**
(`install_package_to_std`, `main.rs:144-158`). Es decir, la instalación de dependencias
**muta el árbol de fuentes del usuario** en lugar de aislar en `target/`. `by add`
(`main.rs:1933`) añade al manifiesto y luego resuelve, degradando fallos a *warning*
(`main.rs:1958-1959`: "Warning: could not resolve dependencies").

---

## 4. Despacho de comandos CLI

`main.rs:42-73` despacha por `args[1]`:

| Comando | Handler | Ruta efectiva |
|---|---|---|
| `build` | `cmd_build` (262) | proyecto: `main_source_path` → `build_source_*`; single-file: idem |
| `run` | `cmd_run` (563) | compila con `build_source_with_artifacts*_target` y ejecuta con `Command::status()` |
| `check` | `cmd_check` (823) | `check_native_source` (808) → `Pipeline::mir_source` **solamente** |
| `test` | `cmd_test` (1763) | `test_source_paths` → parsea `#[test]`, genera wrapper `main`, compila y ejecuta |
| `add` | `cmd_add` (1933) | `Manifest::add_dependency` + `resolve_project_dependencies` |
| `new`/`init` | `cmd_new` (1074) | `cmd_new_app`/`cmd_new_api`/`cmd_new_bare` |
| `serve` | `cmd_serve` (1351) | dev server + `build_byx_source` |
| `parse`/`mir` | 888 / 903 | `Pipeline::parse_source` / `mir_source` (debug) |
| `fmt`, `lsp`, `publish`, `login`, `update`, `outdated`, `install`, `info`, `remove`, `uninstall`, `completions`, `_complete` | 921, 1553, 2142, 2244, 2296, 2323, 2027, 2078, 1993, 2401, 1568, 1588 | varios |

Observaciones verificadas:

- **`by check` nunca llega al backend.** `check_native_source` (`main.rs:808-821`) llama
  `Pipeline::mir_source` y luego inspecciona `has_errors()`/`move_errors`. Correcto por
  diseño (evita codegen), pero implica que `mir_source` corre **optimización y borrow
  analysis** aunque sólo se quieran diagnósticos de tipo.
- **`by test` construye un `main` sintético** por concatenación de strings
  (`main.rs:1854-1856`): `source + "fn main() i32:\n    {test}()\n    println(...)\n    0\n"`.
  Si el archivo ya define `main`, colisiona. Además valida sólo que no haya parámetros
  (`main.rs:1843-1847`), sin comprobar el tipo de retorno.
- **`by run` usa `expect` en la ejecución del binario** (`main.rs:659`, `688`, `724`):
  `Command::status().expect("Failed to execute binary")` — un fallo de exec (p. ej. binario
  no ejecutable) paniquea en vez de reportar error.
- **Parsing de argumentos ad-hoc y frágil**: `first_file_arg` (167), `build_target` (187)
  y `run_file_arg` (240) son tres funciones separadas que reimplementan el mismo escaneo
  de flags con listas de keywords hardcodeadas y ligeramente distintas. `build_target`
  (187-200) escanea posicionales *en cualquier posición*, de modo que un archivo llamado
  `web` o `native` se interpretaría como target.
- `args.iter().position(|a| a == file).unwrap()` (`main.rs:598`, `main.rs:413`):
  localiza el índice del archivo buscando su *texto*, no su posición real de parseo.
- **Ramas UI en `build`**: sólo se activan si `is_byx_file(file)`
  (`main.rs:351-353, 422-424`). `has_ui_content` se usa en `run` (607, 636) pero **no** en
  `build` ni en `check`. Un `.by` con contenido UI no se compila por la ruta UI en `build`.

---

## 5. byc_ui, byc_runtime_wasm y byc_platform: ¿integrados u huérfanos?

### 5.1 El matiz sobre `default-members` (importante)

Hecho verificado con `cargo metadata --no-deps`:

```
workspace_default_members = [core, frontend, hir, semantic, mir, backend,
                             driver, cli, runtime, tools, platform]
ONLY IN workspace (excluidos de default-members): byc_ui, byc_runtime_wasm
```

`default-members` sólo afecta a comandos **sin** selector de paquete (`cargo build`,
`cargo test`, `cargo check` a secas en el workspace root). **No** afecta a:

- `cargo test --workspace` / `cargo clippy --workspace` — usados en CI
  (`.github/workflows/ci.yml:91,94`) y en `scripts/pre-release-check.sh:48,51,54`.
- `cargo build --release --bin by` (CI `ci.yml:85`), que construye el binario y por tanto
  **compila `byc_ui` como dependencia** (`crates/byc_cli/Cargo.toml:14`).
- `cargo build -p byc_runtime_wasm --target wasm32-unknown-unknown`
  (`scripts/test-wasm.sh:29`), explícito y ejecutado en CI (`ci.yml:118`).

**Conclusión:** ninguno de los dos está excluido del build ni del CI. La exclusión de
`default-members` sólo cambia el comportamiento de un `cargo test` desnudo ejecutado a
mano desde la raíz. La hipótesis "no se compilan ni se testean" es **falsa** aquí.

### 5.2 byc_ui (7825 LOC) — integrado, con acoplamiento cuestionable

Sí forma parte del build y del CI:

- Dependencia directa de `byc_cli` (`crates/byc_cli/Cargo.toml:14`) y de `byc_driver`
  (`crates/byc_driver/Cargo.toml:15`).
- Usado en `byc_cli/src/main.rs:475, 482, 505, 607, 636` y en
  `byc_driver/src/pipeline/mod.rs:1286, 1289, 1308, 1317, 1318`.
- Tiene suite propia: `crates/byc_ui/tests/ui_tests.rs` (188 LOC) con 14 fixtures
  `.byx` en `crates/byc_ui/tests/ui/`. Es un target `test` real según `cargo metadata`.

Pero hay problemas de diseño verificables:

- **El compilador nativo depende del compilador UI.** `byc_driver` —el orquestador del
  pipeline LLVM— importa `byc_ui` de forma incondicional para dos funciones
  (`build_byx_source`, `check_byx_source`). Un usuario que sólo quiera compilar `.by`
  arrastra todo el stack UI.
- **`byc_ui` es una torre separada**: tiene su propio `parser`, `ast`, `ir`, `resolver`,
  `js_gen`, `style_gen`, `anim_gen`, y backends `web`/`desktop`/`ios`. No comparte ni el
  lexer, ni el AST, ni el checker con el pipeline principal. Es, de facto, **un segundo
  compilador independiente** alojado en el mismo workspace.
- **El backend UI no es nativo LLVM.** `get_backend("web")` genera JS; `desktop`/`ios`
  también pasan por generación de código propia (`byc_ui/src/backend/desktop.rs` 1002 LOC,
  `ios.rs` 641). `build_byx_source` **hardcodea** `get_backend("web")`
  (`pipeline/mod.rs:1289`) — el parámetro `--target desktop/ios` del CLI no se propaga a
  esa ruta; se usa la variante en `main.rs` (`build_ui_backend_byx`) en su lugar.
- En `main.rs:1389` el resultado de `build_byx_source` se descarta con `let _ =` en la
  ruta del dev server.

Veredicto: **no es huérfano**, pero es un subsistema paralelo con integración mínima
(dos funciones en `byc_driver`) y solapamiento conceptual con el pipeline principal.

### 5.3 byc_runtime_wasm (813 LOC) — integrado, vía artefacto estático

- No es dependencia de ningún crate Rust; se referencia **por nombre de archivo** en el
  linker: `let wasm_lib = "libbyc_runtime_wasm.a";` (`byc_backend/src/linker/mod.rs:434`).
- Se construye explícitamente en `scripts/test-wasm.sh:29` y en CI.
- `crate-type = ["staticlib", "rlib"]` (`crates/byc_runtime_wasm/Cargo.toml`).
- CI añade además un smoke test funcional real: `by build tests/wasm_smoke.by --target
  wasm32-unknown-unknown` + validación con Node (`test-wasm.sh:32-46`).

Es un acoplamiento **por convención de nombre de archivo**, no por el sistema de tipos:
si el crate se renombra, el linker falla silenciosamente devolviendo `None` y la
compilación wasm produciría un binario sin runtime (ver 6.3).

### 5.4 byc_platform (197 LOC) — integrado, y pequeño

- Dependencia de `byc_runtime` (`crates/byc_runtime/Cargo.toml:23`), usada en
  `crates/byc_runtime/src/platform.rs` (16 llamadas a `byc_platform::fs::*` / `time::*`).
- Está en `default-members` (`Cargo.toml:29`), sin exclusión.
- Sólo dos módulos: `fs.rs` (165 LOC) y `time.rs` (30 LOC). Cero `unwrap`/`panic!`.

Es el crate más limpio del workspace en señales de calidad. El único punto a señalar es
que 197 LOC para una capa descrita como "platform-independent interfaces for file system,
networking, time, etc." indica que la promesa del docstring excede lo implementado
(no hay red en `byc_platform`).

---

## 6. Señales de calidad de código

### 6.1 Conteo de `unwrap()` / `expect(` / `panic!` / `todo!` / `unimplemented!`

Excluyendo archivos de test (`*test*.rs` y `/tests/`):

| Crate | LOC (no-test) | `unwrap()` | `expect(` | `panic!` | `todo!` | `unimplemented!` | `unreachable!` |
|---|---|---|---|---|---|---|---|
| byc_backend | 7740 | 5 | 3 | 0 | 0 | 0 | 0 |
| byc_cli | 2581 | 7 | 3 | 0 | 0 | 0 | 0 |
| byc_core | 3051 | 21 | 0 | 0 | 0 | 0 | 0 |
| byc_driver | 1908 | 4 | 11 | 0 | 0 | 0 | 0 |
| byc_frontend | 5207 | 8 | **79** | 0 | 0 | 0 | 0 |
| byc_hir | 630 | 1 | 0 | 0¹ | 0 | 0 | 0 |
| byc_mir | **20538** | **30** | 0 | 0¹ | 0 | 0 | **5** |
| byc_platform | 197 | 0 | 0 | 0 | 0 | 0 | 0 |
| byc_runtime | 9061 | **50** | 0 | 0¹ | 0 | 0 | 0 |
| byc_runtime_wasm | 813 | 4 | 0 | 0 | 0 | 0 | 0 |
| byc_semantic | 5711 | 2 | 2 | 0 | 0 | 0 | 4 |
| byc_tools | 6200 | **148** | 0 | 0 | 0 | 0 | 3 |
| **byc_ui** | 7637 | 13 | 0 | 0¹ | 0 | 0 | 0 |

¹ Los `panic!` reportados inicialmente caían todos dentro de bloques `#[cfg(test)]` o en
`unreachable!`; verificado uno a uno en `byc_hir/src/lib.rs:546,579,624,627`,
`byc_mir/src/optimize/mod.rs:983,1024,1076`, `byc_mir/src/borrow_analysis/mod.rs:2468`
(todos tras `mod tests`), y `byc_ui/src/parser/mod.rs:1067-1109` (helpers de test).

**Cero `todo!()` y cero `unimplemented!()` en todo el workspace.** También **cero**
comentarios `TODO`/`FIXME`/`HACK` (`grep -rn 'TODO\|FIXME\|HACK' crates/` → 0).

Lecturas:

- **byc_tools con 148 `unwrap()` en 6200 LOC** es el ratio más alto del workspace y el
  peor síntoma. Está concentrado en `lsp.rs` (3532 LOC). Un `unwrap()` en un servidor LSP
  mata el proceso del editor.
- **byc_frontend con 79 `expect(`** para 5207 LOC. Muchos serán en helpers de parser, pero
  es el segundo peor ratio.
- **byc_mir tiene sólo 30 `unwrap()` en 20538 LOC** — ratio bajo y disciplinado para su
  tamaño. Los 5 `unreachable!` son invariantes documentados
  (`lower/expr.rs:1454, 4219, 7445`; `lower/stmt.rs:713, 1016`), incluyendo el ya citado
  `unreachable!("desugared in HIR")` que codifica la dependencia no tipada con `byc_hir`.
- **byc_semantic es el mejor**: 2 `unwrap`, 2 `expect`, 4 `unreachable!` en 5711 LOC.
- **`unsafe`**: byc_runtime 603, byc_runtime_wasm 89, byc_backend 38, byc_platform 5
  (esperable en FFI/runtime). byc_mir, byc_semantic, byc_cli, byc_ui: **0**.
- **Cero `#[allow(dead_code)]` / `#[allow(unused)]`** en todo `crates/`, lo que sugiere
  que `clippy -D warnings` se respeta. No obstante, eso hace más llamativos los stubs
  vacíos de 6.4 (structs públicos con campos nunca leídos pasarían el lint por ser `pub`).

### 6.2 Duplicación de código

**a) Prelude embebido vs `std/`.** Verificado por intersección de nombres:

```
extern fn by_* únicos en BYLE_PRELUDE (pipeline/mod.rs:26-689) : 125
extern fn by_* únicos en std/*.by                               : 176
intersección                                                     :  71
```

71 de 125 (57%) declaraciones `extern` del prelude están **redeclaradas** en `std/`.
Ejemplos: todo el bloque atómico (`by_atomic_i64_*`, `by_atomic_bool_*`), `by_channel_*`,
`by_bytes_*`, `by_date_*`. El prelude tiene 663 líneas de código Byle dentro de un
`r#""#` literal en un archivo Rust — sin resaltado, sin tests unitarios propios, y
**duplicado** respecto a la stdlib.

**b) Los seis wrappers `build_source*`** en `pipeline/mod.rs:1178-1275`: seis funciones de
~15-20 líneas con el mismo cuerpo y sólo tres parámetros distintos. Podrían ser una sola
con un struct de opciones.

**c) Tres parsers de argumentos** en el CLI: `first_file_arg` (167), `build_target` (187),
`run_file_arg` (240) — misma lógica, listas de keywords divergentes.

**d) `rename_decl` (1493) vs `declaration_name` (1537) vs `set_declaration_spans` (1515)**
vs el match inline en `pipeline/mod.rs:915-924`: **cuatro** matches exhaustivos sobre
`byc_core::ast::Decl` que enumeran las mismas 10 variantes nombradas. Añadir una variante
a `Decl` obliga a tocar los cuatro.

**e) `byc_mir::ssa` (1553 LOC) y `byc_backend::codegen::ssa` (1556 LOC)** — nombres y
tamaños casi idénticos. Verificado que **no** es duplicación: el primero define la IR SSA,
el segundo la consume y baja a LLVM (`ssa.rs:10,34`). Pero la coincidencia de nombre y
tamaño es una trampa de mantenimiento.

### 6.3 Errores tragados

Casos verificados, ordenados por impacto:

1. **`let _ = module.run_passes(pipeline, &tm, opts);`** — `pipeline/mod.rs:1459`.
   El resultado de **toda la pipeline de optimización LLVM** se descarta. Si un pase falla,
   la compilación continúa y produce código sin optimizar (o mal optimizado) en silencio.
   Combinado con `Err(_) => return` en `optimize_module` (1448), cuando no se puede crear
   el `TargetMachine` la función **retorna sin hacer nada y sin avisar**.
2. **`if let Ok(mut f) = std::fs::File::create(&ir_path) { let _ = write!(f, ...); }`** —
   `pipeline/mod.rs:1388-1390`. Si no se puede escribir el `.ll`, se ignora; el usuario
   cree tener un dump de IR que no existe. Y el `write!` interno también se descarta (1389).
3. **`if let Ok(decl) = resolver.get_imported_declaration(...)`** —
   `pipeline/mod.rs:1002`. En la resolución transitiva, **cualquier error al resolver una
   importación se ignora silenciosamente** y la declaración simplemente no se añade
   (`if !decls.is_empty()` en 1006). En la ruta no transitiva el mismo fallo **sí** produce
   error (905-909). Asimetría de manejo de errores entre los dos caminos.
4. **El escaneo del caché** (`pipeline/mod.rs:792-799`) usa `entries.flatten()`, tragando
   errores de `read_dir` por entrada. Las rutas de búsqueda pueden quedar incompletas sin
   diagnóstico alguno, manifestándose luego como "módulo no encontrado" desorientador.
5. **`let _ = byc_driver::pipeline::Pipeline::build_byx_source(...)`** — `main.rs:1389`,
   en la ruta del dev server: el resultado del build se descarta.
6. **`resolve_and_check`** (`main.rs:127-141`) usa `if let Ok(manifest) = ...`, de modo que
   un `by.toml` **ilegible o corrupto se ignora por completo**; y `manifest.validate()`
   degrada a `eprintln!("Warning: ...")` sin afectar el exit code (129-133).
7. **`let _ = std::fs::create_dir_all(&build_dir)`** — 11 sitios en `main.rs`
   (325, 419, 495, 643, 680, 708, 745, 764, 1388, 1788). Si no se puede crear el directorio
   de salida, la siguiente escritura falla con un mensaje engañoso.
8. **Limpieza de binarios de test**: `let _ = fs::remove_file(&output);`
   (`main.rs:1902, 1919`) — fallos de limpieza ignorados (menor).
9. **`linker`/`find_runtime_lib_for_target` devuelve `Option<PathBuf>`** y el driver lo
   pasa como `runtime_lib.as_deref()` (`pipeline/mod.rs:1408-1413`). Si no encuentra la
   runtime, **no es un error aquí**; se delega al linker, que puede fallar o producir un
   binario sin runtime simbólico. No he verificado el comportamiento del linker en ese
   caso (requeriría ejecutar un link).

### 6.4 Código muerto / stubs

- **`byc_driver/src/build.rs`**: `pub struct BuildSystem { // incremental compilation, caching }`
  — struct vacío, 5 LOC, **cero usos** en el workspace.
- **`byc_driver/src/config.rs`**: `pub struct Config { ... }` con 4 campos, 8 LOC,
  **cero usos**. La configuración real se lee con `byc_tools::package::Manifest`.
- Ambos son `pub mod` en `lib.rs:7-8`, por lo que la API pública de `byc_driver` promete
  una capacidad de build incremental y configuración que no existe.
- **No hay compilación incremental ni caché de build**: verificado por `grep` de
  `mtime`/`SystemTime`/`incremental` en `pipeline/mod.rs` → 0 resultados. Cada invocación
  re-lexa, re-parsea, re-chequea y re-codegena todo, incluido el prelude de 663 líneas.

---

## 7. Los 5 archivos más complejos y riesgosos

Criterio: LOC × densidad de ramas (`grep -cE '^\s*(if |else if |match |for |while |loop |=>|\})'`),
más señales cualitativas. Nota metodológica: el conteo de ramas es una aproximación por
regex; incluye cierres de bloque y no distingue `if` de `else`, pero es comparable entre
archivos y consistente.

### 1. `crates/byc_mir/src/lower/expr.rs` — 8097 LOC, ~1901 ramas

**El archivo más grande del workspace**, y no por poco: 2× el siguiente. Densidad de ramas
1 por cada 4.3 líneas. Contiene sólo **3 funciones `fn` de nivel superior** — es decir,
hay funciones gigantes con `match` anidados profundos (9 `match` de nivel superior, con
anidamiento interno no medido). Es la traducción completa de expresión AST→MIR: toda la
semántica de operadores, coerciones, despacho de métodos y construcción de agregados pasa
por aquí. 6 `unwrap()` + 3 de los 5 `unreachable!` del crate
(líneas 1454, 4219, 7445). El `unreachable!("desugared in HIR")` de la línea 7445 es
particularmente frágil: depende de que `byc_hir::desugar` haya corrido, garantía que **no
existe en el sistema de tipos** (ver 1.3). Cualquier ruta que llame a `Lowerer` sin
desugar produce un panic en runtime del compilador, no un error de compilación.

### 2. `crates/byc_semantic/src/type_checker/mod.rs` — 4184 LOC, ~1164 ramas, 43 `match`

52 funciones, 43 `match` de nivel superior. Densidad de ramas 1/3.6 — la más alta entre
los archivos grandes. Es el único punto donde se valida todo el sistema de tipos, con 43
puntos de decisión independientes sobre formas de tipo. Riesgo: la cobertura de tests vive
en un módulo separado (`type_checker/tests.rs`, 774 LOC) que es ~18% del tamaño del
código bajo prueba. Tiene cero `unwrap()` y cero `panic!`, lo cual es encomiable, pero la
complejidad de ramas significa que los huecos de verificación son difíciles de localizar.
Nótese además el `match` de aridades de runtime hardcodeado
(`type_checker/mod.rs:105-110`, con `"by_channel_len" => Some(1)`) — un acoplamiento
directo y frágil entre el checker y los nombres de funciones del runtime.

### 3. `crates/byc_mir/src/borrow_analysis/mod.rs` — 3150 LOC, ~682 ramas

51 funciones, 14 `match`. Es el análisis de préstamos/ownership, la parte del compilador
donde un falso negativo produce **corrupción de memoria** en el binario emitido, no un
mensaje de error. El propio `AGENTS.md` documenta que es "conservative, partial escape
prevention, not general lifetime or alias safety". Riesgo estructural: corre **después**
de `Optimizer::optimize` (`pipeline/mod.rs:1161-1165`), es decir, sobre MIR ya
transformado. Los errores se acumulan como `Vec<String>` (`borrow_analysis/mod.rs:52`),
no como `Diagnostic` estructurado, así que no tienen código de error ni span tipado.

### 4. `crates/byc_cli/src/main.rs` — 2581 LOC, ~683 ramas, 66 funciones

Un único archivo que contiene **todo** el CLI: despacho, resolución de dependencias con
red (`ureq`), extracción de tarballs, dev server HTTP casero
(`serve_static`/`handle_connection`, líneas 780-806 y 1420-1470), instalación, publicación,
login, y hasta el desinstalador con limpieza de PATH específica de Windows
(`main.rs:2401-2475`). 7 `unwrap()` y 3 `expect(` —incluidos los `expect` de
`Command::status()` en las rutas `run`/`ui`. Es el punto donde un fallo de red, un
manifiesto corrupto o un argumento ambiguo se convierten en `process::exit(1)` sin
diagnóstico estructurado. La ausencia total de submódulos significa que no hay frontera
entre "capa de presentación" y "lógica de negocio".

### 5. `crates/byc_driver/src/pipeline/mod.rs` — 1884 LOC, ~293 ramas

Elegido no por LOC bruto sino por **concentración de responsabilidad crítica**:

- 663 líneas (35% del archivo) son el prelude embebido como string (26-689).
- `resolve_imports` (716-1118) = ~400 líneas de resolución de módulos con clonación de AST,
  mutación del caché del resolver, y un `loop` de cierre transitivo de padres/contratos
  sin cota explícita (1026-1115).
- `_build_source` (1336-1420): codegen, optimización, emisión y link.
- **11 `expect(`** — el valor más alto del workspace fuera de `byc_frontend`.
- Los errores tragados más graves del análisis están aquí (1459, 1388-1390, 1002, 792-799).

Es el archivo donde un cambio tiene el mayor radio de impacto: cualquier modificación a
la semántica de imports afecta a todos los consumidores, y no existe una capa intermedia
de tests de integración de módulos más allá de los dos tests en `pipeline/mod.rs:1565+`.

**Menciones que quedan fuera del top 5 pero merecen seguimiento:**
`crates/byc_tools/src/lsp.rs` (3532 LOC, ~946 ramas, **148 `unwrap()`** — el peor ratio
absolute del workspace y en un proceso de larga vida); `crates/byc_backend/src/codegen/function.rs`
(1979 LOC, 171 `?`, sin ninguna `fn` de nivel superior detectable por el patrón —indicando
código dentro de `impl` masivos—); `crates/byc_ui/src/backend/web.rs` (2583 LOC, ~671 ramas).

---

## 8. Riesgos y deudas técnicas

Ordenados por severidad, con la evidencia de cada uno.

### Críticos

**R1 — Errores de optimización LLVM descartados en silencio.**
`let _ = module.run_passes(pipeline, &tm, opts);` (`pipeline/mod.rs:1459`) y
`Err(_) => return` (`pipeline/mod.rs:1448`). Un fallo de pases o la imposibilidad de crear
el `TargetMachine` producen un binario silenciosamente no optimizado. No hay test que
detecte esto porque el resultado no se observa en ningún sitio.

**R2 — La frontera AST→HIR no está garantizada por el sistema de tipos.**
`desugar(&Program) -> Program` (`byc_hir/src/lib.rs:10`) con `byc_hir` sin tipos propios.
MIR asume el desugaring con `unreachable!("desugared in HIR")`
(`byc_mir/src/lower/expr.rs:7445`). Un `Program` sin desugar que llegue a `Lowerer` produce
un **panic del compilador**, no un error de compilación. Cualquier refactor futuro que
reordene el pipeline puede dispararlo.

**R3 — Resolución de imports asimétrica y silenciosa.**
En la ruta transitiva, `if let Ok(decl) = resolver.get_imported_declaration(...)`
(`pipeline/mod.rs:1002`) descarta errores que en la ruta directa **sí** se reportan
(`pipeline/mod.rs:905-909`). El mismo error de importación se diagnostica o se ignora
según si el módulo se alcanzó directa o transitivamente.

**R4 — `install_package_to_std` muta el árbol de fuentes del usuario.**
`main.rs:144-158` copia cada paquete a `<proyecto>/std/<name>/`. Esto (a) ensucia el
control de versiones del usuario, (b) crea una segunda fuente de verdad frente al caché y
`by.lock`, y (c) colisiona conceptualmente con las 8+ rutas de búsqueda que el resolver
construye (`pipeline/mod.rs:722-800`), incluido un escaneo indiscriminado de todo el caché
(792-799).

### Altos

**R5 — `byc_driver` promete build incremental que no existe.**
`build.rs:3-5` (`BuildSystem`) y `config.rs:3-7` (`Config`) son stubs vacíos sin ningún
uso. Públicos vía `lib.rs:7-8`. No hay caché de compilación (0 referencias a `mtime`/
`SystemTime`/`incremental`). El prelude de 663 líneas se re-lexa, re-parsea y re-chequea
en **cada** compilación.

**R6 — Duplicación prelude/`std/` (71/125 `extern fn`).**
El prelude vive dentro de un literal `r#"..."#` en `pipeline/mod.rs:26-689`, sin resaltado
ni tests, y el 57% de sus declaraciones `extern` están redeclaradas en `std/*.by`. Es una
fuente directa de divergencia de firmas ABI.

**R7 — byc_ui es un segundo compilador acoplado al driver nativo.**
`byc_driver` depende de `byc_ui` de forma incondicional
(`crates/byc_driver/Cargo.toml:15`; uso en `pipeline/mod.rs:1286-1318`) sólo para dos
funciones. `byc_ui` no comparte lexer, AST ni checker con el pipeline principal.
Además `build_byx_source` hardcodea el backend web (`pipeline/mod.rs:1289`), ignorando el
target solicitado.

**R8 — Todos los diagnósticos de código importado apuntan al sitio del import.**
`set_declaration_spans` (`pipeline/mod.rs:1515-1535`) reescribe spans. El comentario
explica el porqué, pero el efecto sobre el usuario es que un error en un paquete apunta a
la línea del `import` en su propio archivo, sin ruta ni línea reales.

**R9 — `is_public_declaration` no aplica visibilidad declarada a no-funciones.**
`pipeline/mod.rs:1557-1563`: sólo las funciones consultan `Visibility`; el resto se filtra
por convención de prefijo `_`. Una clase declarada privada con nombre público cruza la
frontera del módulo. `AGENTS.md` ya advierte "do not treat visibility as a security
boundary"; esto identifica un mecanismo concreto.

**R10 — `byc_tools/src/lsp.rs`: 148 `unwrap()` en un servidor de larga vida.**
3532 LOC. Un `unwrap()` sobre input del editor que falle mata el proceso LSP y con él la
sesión del usuario. Es el peor ratio del workspace (1 `unwrap` cada 24 LOC).

### Medios

**R11 — Borrow analysis corre después de optimizar, y reporta como `Vec<String>`.**
`pipeline/mod.rs:1161-1165`: `optimize` precede a `BorrowAnalysis::run`. Los errores son
strings (`borrow_analysis/mod.rs:52`), sin span ni código de error, a diferencia del
checker (`contracts.rs:135` usa `Diagnostic` + `ErrorCode`).

**R12 — `by check` ejecuta optimización y borrow analysis innecesariamente.**
`check_native_source` (`main.rs:808-821`) llama `Pipeline::mir_source`, que corre
`Lowerer` + `Optimizer` + `BorrowAnalysis` (`pipeline/mod.rs:1155-1174`) para sólo mirar
`has_errors()`. Con `lower/expr.rs` a 8097 LOC, esto hace que `by check` sea más lento de
lo necesario.

**R13 — Parsers de argumentos ad-hoc y ambiguos.**
Tres funciones solapadas (`main.rs:167, 187, 240`) con listas de keywords divergentes;
`build_target` acepta targets en cualquier posición posicional (187-200);
`args.iter().position(|a| a == file).unwrap()` localiza por texto (598, 413).

**R14 — `by test` construye `main` por concatenación de strings.**
`main.rs:1854-1856`. Colisiona si el archivo define `main`; valida sólo ausencia de
parámetros (1843-1847), no el tipo de retorno.

**R15 — Cuatro `match` exhaustivos sobre `Decl` duplicados.**
`rename_decl` (1493), `set_declaration_spans` (1515), `declaration_name` (1537), y el
match inline de alias (915-924). Añadir una variante a `byc_core::ast::Decl` requiere
tocar los cuatro sitios de forma coordinada.

**R16 — Acoplamiento por nombre de archivo con la runtime.**
`linker/mod.rs:434`: `"libbyc_runtime_wasm.a"` como string. `find_runtime_lib_for_target`
devuelve `Option` y el driver lo propaga como `as_deref()`
(`pipeline/mod.rs:1408-1413`), sin tratar la ausencia como error en ese punto.

**R17 — Rutas de búsqueda de módulos excesivamente permisivas.**
`pipeline/mod.rs:722-800` acumula 8+ search paths, incluyendo `cwd`, `cwd/std` y un
escaneo completo del caché (792-799). Junto con `seen_modules` deduplicando sólo por
**nombre** de módulo (803, 809), dos paquetes con un módulo homónimo pueden sombrearse
según el orden de los search paths.

### Notas de honestidad sobre verificación

- **No he compilado ni ejecutado nada** (análisis de solo lectura). Todas las afirmaciones
  sobre comportamiento en runtime del compilador derivan de lectura de código.
- **No he verificado** el comportamiento real del linker cuando `runtime_lib` es `None`
  (R16) — requeriría ejecutar un link real.
- **El conteo de ramas es una aproximación por regex**, no un análisis AST. Es comparable
  entre archivos pero no es McCabe.
- **No he auditado `byc_runtime` (9061 LOC, 603 `unsafe`)** en profundidad: está fuera del
  alcance "front-to-back pipeline" solicitado, y sus `unwrap()`/`unsafe` son esperables en
  FFI. Se incluye en las tablas por completitud.
- Los **tres archivos de `byc_ui` con más LOC** (`backend/web.rs` 2583, `parser/mod.rs`
  1151, `backend/desktop.rs` 1002) sólo se han inspeccionado por métricas, no leídos en
  detalle.
