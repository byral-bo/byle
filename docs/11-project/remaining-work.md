# Byle — archivo de notas de implementación

> **Estado: histórico, no normativo y parcialmente desactualizado.** Este
> archivo contiene propuestas y notas acumuladas de distintas etapas; sus
> porcentajes, conteos, listas de bugs y afirmaciones de funcionamiento no
> están validados contra el árbol actual y no deben usarse para declarar una
> feature implementada ni para planificar un release.
>
> La fuente vigente para cobertura del lenguaje es
> [`tests/SYNTAX_CHECKLIST.md`](../../tests/SYNTAX_CHECKLIST.md). Para el estado
> del ecosistema de paquetes, consultar
> [`backend-packages-plan.md`](backend-packages-plan.md). Marcar una capacidad
> como verificada requiere pruebas específicas que lleguen hasta el nivel
> indicado en esa checklist; el número total de tests no demuestra cobertura.

## Estado verificado en la revisión actual

En la revisión del 2026-12-18, `scripts/pre-release-check.sh` pasó en macOS ARM:
formato, enlaces, metadata, higiene de migración, workspace check, tests con
todas las features, Clippy estricto, auditoría RustSec, build de release,
290/290 E2E, cleanup instrumentado de agregados y smoke WASM. La matriz incluye
argumentos y métodos genéricos, rechazo de métodos genéricos propios y
fronteras de valores contract (fixtures 106–111), además de la cobertura de
operadores y la suite estándar. `std.json` también prueba parseo/serialización
de valores generales y liberación de handles.

La E2E `tests/syntax/84_primitive_types.by` encontró y protege dos errores de
codegen: extender `u8`/`u16` como signed, y comparar `f32` con `f64` sin
normalizar el ancho. Se corrigieron en los caminos SSA y fallback. La fixture
comprueba límites enteros, casts seleccionados, ambos caminos de codegen y
comparaciones de flotantes. Después, fixtures 85–86 ejecutan los once operadores
binarios, unary y de indexación; 86 incluye una clase con setter sin getter. El
checker valida sus aridades y tipos, exige `bool` para `op_not`/comparaciones,
retorno no-void para getters/unary y `void` explícito para `op_index_set`.
Negativos 113–127 cubren firmas erróneas y métodos ausentes. La revisión halló
y corrigió tres fallas en lowering MIR. Primero, `&=`, `|=`, `^=`, `<<=` y `>>=`
caían al caso de suma; fixture 87 ahora ejecuta los diez operadores compuestos
y confirma `2 ** 3 ** 2 == 512`. Segundo, las sobrecargas en clases genéricas no
se especializaban y podían convertirse en operaciones estructurales; fixture
88 verifica `op_eq`, `op_not`, `op_index` y `op_index_set` en `Box<i32>`, y
negativo 128 rechaza `Box<str>` como operando incompatible. Tercero, las
sobrecargas heredadas se consultaban solo en la tabla directa de la clase;
fixture 89 ejecuta suma, igualdad, negación e indexación heredadas a través de
dos niveles y confirma la selección del override más cercano. La conversión
implícita de subclase a base para operandos sigue sin implementarse.

La tabla normativa de precedencia quedó alineada con el parser, con pruebas
unitarias de grupos y asociatividad. La fixture 90 comprueba dispatch dinámico
por contract con una implementación heredada y un override en una subclase
que hereda la conformidad. La gate completa pasó con 290/290 E2E. Dos bundles
ARM64 independientes coincidieron en SHA-256
`1ceb999373911213393989cf1504489519bed541b443a42e97ae38c9b40b0971`; el bundle
extraído pasó versión, ayuda, hello, fixtures 85–90 y `std.math`.
La medición del allocator comprueba balance agregado en los casos instrumentados;
no prueba liberación individual exactamente una vez en todos los caminos. El
linker sigue mostrando una advertencia de Homebrew `libunwind`, y los objetos
instrumentados construidos para macOS 27.3 se enlazaron con un target 27.0.

Se actualizó `serde_json` de 1.0.150 a 1.0.157 después de que RustSec añadiera los avisos RUSTSEC-2026-0650 y RUSTSEC-2026-0649; la nueva auditoría pasó sin vulnerabilidades. La gate pasó con `WASM_LD=/opt/homebrew/opt/llvm@18/bin/wasm-ld`; `cargo audit`
actualizó el índice de crates.io y no encontró advisories en 165 dependencias.
Fixtures 75–77 y 88–104 cubren `defer`, exhaustividad de `match` y prevención
conservadora de escapes de borrows, con los límites detallados en
[`tests/SYNTAX_CHECKLIST.md`](../../tests/SYNTAX_CHECKLIST.md). Los fixtures
actuales 80–82 son `80_owned_aggregate_list_removal.by`,
`81_option_owned_aggregate_transfer.by` y `82_option_aggregate_field.by`;
prueban extracción/movimiento de agregados propietarios y un campo Option.
Los bundles y hashes registrados en revisiones anteriores corresponden a un
árbol anterior. La validación adicional encontró que el checker de sobrecargas
no validaba el tipo y aridad del operando derecho ni el retorno booleano de las
comparaciones; además, omitía exigir un retorno no `void`. Se corrigió y los
negativos 113–117 verifican estos errores. Dos bundles ARM64 independientes en
directorios aislados dieron SHA-256 idéntico:
`ffbd4b53f78d6198c7b6097abc31bdbff87ee34c801144e60b8507f16f2c2231`. El bundle
extraído pasó `--version`, `--help`, `examples/hello.by`, fixtures 84–86 y
`tests/std_math.by`. La CI ahora usa tests con todas
las features y Clippy estricto para todos los targets en Linux/macOS y Linux
ARM; esos runners aún deben ejecutar esta configuración tras el cambio. Los
demás targets no se consideran validados por la evidencia ARM64 local.

Historial anterior: el gate tras constructores había pasado 212/212 y audit limpio; incluido el
acceso a un campo de struct anidado y acceso/reemplazo/cleanup WASM de listas
anidadas mediante un alias local prestado, rechazo de `Copy` inválido y de argumentos
con tipos incorrectos en constructores, rechazo de interpolación sin cierre,
`Option<T>` en `pop`/`pop_first`/`remove_at` para valores vacíos, índices inválidos y `Some(0)`, además de trap WASM para `unwrap(none)`; conversiones de bool/float/char Unicode, referencias mutables a enteros
signed/unsigned de 8/16/32/64 bits, `f32`, `f64`, `bool` y `char` en nativo y
WASM, y orden/única evaluación de expresiones interpoladas con efectos.
`cargo audit --deny warnings` pasó con 165 dependencias y sin warnings denegados; se migró `chrono` sin mantenimiento a `time`, con pruebas de calendario, parseo RFC3339/UTC, aritmética y formato strftime. La fixture 60 transporta un enum propietario de nueve strings por `Result`, invalida el discriminante fuente al moverlo y se repite diez veces en E2E. Dos bundles ARM64 independientes construidos después de la gate coincidieron byte a byte (SHA-256 `32e7141f15cbdb6b2f7de6cac90b71df93a97ba9ca0e1815c5939439d26768f8`); el bundle extraído ejecutó `by --version`, `examples/hello.by` y fixtures 64 y 68 de reenvío heredado, incluido un campo `str` propietario con efectos laterales en el constructor padre. La gate emite una advertencia del linker de Homebrew sobre `libunwind`; no impide el build.
La compilación se limitó a ARM64 nativo porque el entorno restringido no permite
que Zig cree su caché fuera del workspace; las demás plataformas siguen pendientes.
La verificación del 2026-12-06 también incluye `tests/negative/69_constructor_early_return.by` y `tests/negative/70_constructor_error_propagation.by`: los constructores rechazan `return` anticipado y `!`, pues no tienen retorno fallible. Los fixtures 71–73 y una prueba semántica requieren que cada campo propio se asigne en todos los caminos y rechazan campo ausente, rama incompleta y asignación compuesta. El fixture 74 rechaza un campo heredado sin inicializar cuando la subclase declara campos propios; la fixture 61 prueba la asignación explícita de ambos. Desde esa ejecución se implementó el encadenamiento `super(...)` y el reenvío de constructores heredados sin campos propios: fixtures 61–68 comprueban variantes explícitas, implícitas, multinivel y con defaults, y fixture negativo 75 comprueba la llamada requerida. La gate posterior pasó con 212/212 E2E y smoke WASM después de estos cambios; la revisión más reciente elevó el total a 216/216 al agregar cobertura de funciones variádicas. Ownership en flujo complejo sigue pendiente.
La revisión adicional agregó `tests/negative/52_borrowed_alias_branch_reassignment.by`
y `tests/syntax/52_borrowed_alias_sequential_reassignment.by`:
el checker ahora une orígenes posibles cuando un alias se reasigna desde
bloques distintos, para evitar que una rama oculte el origen previo. La prueba
negativa y el caso de reasignación secuencial segura pasaron; los joins
complejos aún se tratan conservadoramente. El typechecker también valida asignaciones mutables/compuestas, fields y aridad de tuplas; el reporter elimina diagnósticos idénticos y conserva los que apuntan a spans distintos. `read_str` infiere `str` y los miembros declarados prevalecen sobre builtins homónimos.
La revisión detectó que `remove_at` podía dejar vivo un alias a otro índice
aunque borrar desplaza los elementos; ahora invalida conservadoramente todos
los aliases vivos. Fixture 61 verifica el rechazo y fixture 55 permite quitar
el elemento después de la última lectura del alias. El gate y ambas pruebas
pasaron.
También se corrigió `List.clear()`: antes solo ponía la longitud a cero y
filtraba los handles owned sin destruirlos; el lowering ahora usa
`by_list_clear_owned` cuando el elemento tiene destructor conocido. Los tests
nativos cuentan liberaciones exactas para strings y listas anidadas; WASM
prueba esos mismos casos y conserva el handle reutilizable. Fixture 56 verifica
el comportamiento observable, fixture negativo 64 rechaza el uso de un alias
después de limpiar la lista, y el smoke WASM pasa. El gate completo terminó con
185/185 E2E; dos bundles independientes ARM64 fueron idénticos y el bundle
extraído ejecutó fixture 56 y rechazó fixture 64.
Una revisión posterior detectó otro caso: una lectura al inicio de la siguiente
iteración podía quedar fuera de la búsqueda de usos posteriores a una mutación
en el mismo bloque. `tests/negative/62_borrowed_alias_loop_backedge.by` lo
reproduce. El recorrido ahora visita el bloque tanto desde la instrucción
posterior a la mutación como desde su comienzo. Pasaron 26 pruebas unitarias de
`byc_mir` y 185/185 casos del runner E2E. El gate completo de pre-release
volvió a pasar con este cambio, incluido Clippy estricto, `cargo-audit` y WASM.
Dos builds independientes del bundle ARM64 anterior a `List.clear()` fueron
idénticos byte a byte (SHA-256
`8219479591f3b03459999a41304a287bd88d6a484a2365002536bd550451dfeb`);
ambos bundles pasaron `by --version`; el bundle extraído ejecutó
`tests/syntax/48_nested_owned_list_cleanup.by` y
`tests/syntax/50_borrowed_nested_container_mutation.by` (ambos produjeron
`new`), permitió el alias muerto de fixture 49 y rechazó los usos inválidos de
fixtures 47–50, y `tests/syntax/51_borrowed_alias_other_slot_mutation.by` y
`tests/syntax/52_borrowed_alias_sequential_reassignment.by` produjeron `one`;
fixtures negativas 51 y 52 rechazaron un índice dinámico y una reasignación
ambigua entre ramas, todo con el runtime empaquetado. También ejecutó `tests/syntax/53_mutable_assignment_type.by` (salida `2`), `tests/syntax/54_tuple_destructure_reassignment.by` (salida `7seven`) y `tests/syntax/46_owned_field_replacement.by` (salida `after2`); rechazó los casos negativos 52 (alias ambiguo), 55 (asignación simple incompatible), 59 (elementos de tupla incompatibles) y 60 (elemento de lista incompatible). Los targets cruzados
compilaron su runtime; los bundles completos no nativos se omitieron
correctamente en este host ARM64.
El bundle extraído de la compilación actual informó `by v0.8.9`, ejecutó
fixture 57 con salida `lastmiddlenestedremoved` y rechazó fixture negativo 65
por índice no entero en `remove_at`. Dos bundles ARM64 independientes
coincidieron byte a byte: SHA-256
`f296d9409c9a3096d939d349f9259a397f9bdebf787184cde6fdeec897e6f7af`.
La revisión añadió validación semántica de aridad/índice y lowering para
`pop`, `pop_first` y `remove_at`. Se alineó el contrato con la hoja de ruta: las
tres operaciones devuelven `Option<T>`, `Some` transfiere el elemento y los
casos vacío/fuera de rango producen `none`. La fixture 57 cubre `Some(0)`,
ausencia, índices inválidos, strings y listas anidadas; el negativo 68 confirma
que el retorno no se puede asignar como `T` directo. El runtime WASM exporta las
operaciones y `by_assert`; el smoke verifica `unwrap(none)` como trap en Node.
La fixture 58 verifica literales de listas de structs escalares, `clear()` y
reutilización; runtime y MIR tests comprueban la liberación de sus asignaciones
de respaldo. En esa revisión todavía no estaban cubiertos structs propietarios
ni enums. Después se añadió fixture 59 para structs con campo `str`: verifica
lectura, reemplazo, `clear()`, reutilización y destrucción en nativo; el smoke
WASM cubre el mismo ciclo salvo destrucción final explícita. El gate integrado
ARM64 macOS pasó entonces con 192/192 casos E2E, Clippy estricto, auditoría
limpia y smoke WASM. Dos bundles ARM64
construidos de forma independiente coinciden con SHA-256
`58012ebec7adb15dbfa96fb45c7c3bea7a53ca4a6bdd976daa3ddf7365260fa8`; el
bundle extraído ejecutó fixture 58 correctamente. El checksum anterior al
soporte de literales escalares se conserva arriba como evidencia histórica y no
describe el árbol actual.

El detalle
de cobertura y las brechas vigentes están en
[`tests/SYNTAX_CHECKLIST.md`](../../tests/SYNTAX_CHECKLIST.md). Esto verifica
solo el árbol, herramientas y ambiente probados; no todos los APIs, targets,
versiones de macOS ni una instalación limpia.

El contenido restante de este archivo son snapshots históricos, incluso donde
los títulos digan “lo que falta” o “roto”; no describen necesariamente el árbol
actual. Confirmar cada afirmación contra el código y las pruebas antes de
usarla. Este gate no significa que el lenguaje esté completo ni listo para
declarar estabilidad.

El contenido restante se conserva como inventario histórico de ideas y rutas
de código. Antes de ejecutar cualquier propuesta, verificar los archivos y
comportamientos actuales; varios nombres, estados y ejemplos pueden haber
cambiado.

**Backend packages:** consultar [`backend-packages-plan.md`](backend-packages-plan.md)
como plan activo y confirmar cada estado con código y pruebas.

---

## Tabla de Contenidos

1. [Resumen Ejecutivo](#1-resumen-ejecutivo-reemplazado-por-evidencia-actual)
2. [Features a Implementar](#2-features-a-implementar)
   - 2.1 [unsafe block (as_ptr)](#21-unsafe-block-as_ptr)
   - 2.2 [Macros (macro_rules!, derive, proc macros)](#22-macros)
   - 2.3 [Async/Await](#23-asyncawait)
3. [UI Backends Rotos](#3-ui-backends-rotos)
4. [Documentación del Lenguaje](#4-documentación-del-lenguaje)
5. [Arquitectura del Compilador](#5-arquitectura-del-compilador)
6. [Patrones de Diseño del Código](#6-patrones-de-diseño-del-código)
7. [Guía de Pruebas](#7-guía-de-pruebas)
8. [Bugs Corregidos (no repetir)](#8-bugs-corregidos-no-repetir)

---

## 1. Resumen Ejecutivo — reemplazado por evidencia actual

Byle es un lenguaje compilado y estáticamente tipado que genera código nativo
con LLVM. La arquitectura y el alcance real de las features deben verificarse
en el workspace actual; el número de crates y la descripción de ownership de
esta nota son históricos.

Las métricas antiguas (243/243, 100%, cero fallos, 13/13 y 182+ tests) se
retiran: no tienen una matriz reproducible que las respalde. La ejecución
registrada el 2026-11-09 pasó en macOS ARM con 185/185 casos E2E y smoke test
WASM; la evidencia y brechas por feature están en
[`tests/SYNTAX_CHECKLIST.md`](../../tests/SYNTAX_CHECKLIST.md).
No se infiere de ese gate que todas las features, APIs std, plataformas o
escenarios de instalación estén completos.

---

## 2. Features a Implementar

### 2.1 unsafe block (as_ptr)

**Archivos involucrados:**
- `crates/byc_frontend/src/parser/stmt.rs` — parseo del bloque unsafe
- `crates/byc_semantic/src/type_checker/mod.rs` — type checking
- `crates/byc_mir/src/lower/expr.rs` — lowering de `as_ptr`
- `crates/byc_backend/src/codegen/expr.rs` — codegen de ptr operations

**Descripción:** El parser ya reconoce `unsafe:` como keyword y parsea el bloque. Pero la expresión `as_ptr` (para convertir `&T` a ptr raw) no está implementada en el type checker ni en el MIR lowering.

**Documentación de sintaxis:**
- `docs/15-byle-syntax-reference.md` (sección 7: Punteros)
- `docs/03-language/syntax/expressions.md`
- `docs/03-language/types/pointers.md`

**Sintaxis esperada:**
```by
unsafe:
    ptr = &val as ptr    # convertir &T a ptr raw
    byte = ptr[0]        # leer byte en dirección de memoria
    ptr[0] = 42          # escribir byte en dirección de memoria
```

**Lo que ya funciona:**
- `unsafe:` es parseado como keyword
- `ptr[N]` indexing ya funciona vía `by_ptr_read_i32` / `by_ptr_write_i32`
- `p + N` pointer arithmetic ya funciona

**Lo que falta:**
1. `&val as ptr` — convertir una referencia a raw pointer (MIR lowering)
2. Type checking de la expresión `as_ptr`
3. Asegurar que las operaciones de ptr dentro de `unsafe:` no activen el borrow checker

---

### 2.2 Macros

**Archivos involucrados:** Todo el pipeline
- `crates/byc_frontend/src/parser/expr.rs` — `macro_rules!` syntax
- `crates/byc_frontend/src/parser/decl.rs` — `#[derive]` attribute handling
- `crates/byc_driver/src/pipeline/mod.rs` — macro expansion step
- `crates/byc_semantic/src/type_checker/mod.rs` — derive expansion
- `crates/byc_hir/src/lib.rs` — macro desugaring

**Documentación de sintaxis:**
- `docs/03-language/syntax/macros.md`
- `docs/03-language/syntax/attributes.md`
- `docs/03-language/types/traits.md`

**Nada está implementado actualmente.** El sistema de macros completo incluye:

1. **`macro_rules!`** — macros por pattern-matching (como en Rust)
2. **`#[derive]`** — derivar traits automáticamente
3. **Proc macros** — macros externas compiladas como shared libraries

---

### 2.3 Async/Await

**Estado actualizado:** La lista que sigue a este encabezado es una nota
histórica del plan inicial y ya no describe el estado del compilador:
`async fn`, `await` y su llamada al runtime sí tienen lowering, codegen y type
checking. No implementar state machines/coroutines a partir de la propuesta
antigua sin una RFC nueva.

El soporte actual es experimental y limitado a cero o un parámetro explícito;
el typechecker rechaza más de uno (`tests/negative/11_async_multiple_parameters.by`).
La prueba positiva `tests/syntax/18_async_single_parameter.by` cubre un
parámetro entero. No se ha verificado ownership de handles heap entre threads,
cancelación, propagación de panics ni scheduling.

**Estado corregido:** los handles ya no son punteros crudos. `by_await_task`
usa IDs opacos registrados; los awaits directos liberan el handle temporal y
`std.task.Task.release` permite liberar handles guardados de forma idempotente.
Sigue pendiente el cleanup automático de handles guardados/detached y un tipo
lineal `Task<T>` que haga cumplir su ciclo de vida. La transferencia de
ownership entre threads también requiere especificación y pruebas. La
implementación y su matriz de cobertura están descritas en
[`docs/05-runtime/scheduler.md`](../05-runtime/scheduler.md) y
[`docs/03-language/concurrency/async-await.md`](../03-language/concurrency/async-await.md).

---

## 3. UI Backends Rotos

### Desktop (SDL2/Skia)

| Aspecto | Detalle |
|---------|---------|
| **Archivo** | `crates/byc_ui/src/backend/desktop.rs` |
| **Problema principal** | Sin `SDL_PollEvent`, sin eventos, ventana no responsive |
| **Documentación** | `docs/03-language/ui/` (14 docs), `docs/10-design/rfc/0005-ui-rearchitecture-plan.md` |

**Fixes necesarios:**
1. Implementar `SDL_PollEvent` loop + manejar `SDL_QUIT`
2. Arreglar `SDL_WINDOWPOS_UNDEFINED`
3. Usar `SDL_RenderFillRect` (no drawLine loop)
4. Soportar `@if`, `@for`, `@match`, `@expr`
5. Soportar 30+ ComponentTags (hoy solo 11/46)

### iOS (SwiftUI)

| Aspecto | Detalle |
|---------|---------|
| **Archivo** | `crates/byc_ui/src/backend/ios.rs` |
| **Problema principal** | Swift inválido generado |

**Fixes necesarios:**
1. `.fontWeight(.bold())` → `.fontWeight(.bold)`
2. Extensión `Color(hex:)` en código generado
3. `Package.swift` con `.library` (no `.executable`)
4. No ignorar `Slot`, `Match`, `Expr`, `CodeBlock`
5. Soportar 30+ ComponentTags (hoy solo 12/46)
6. Routing: `NavigationStack` + `NavigationLink`

### WASM

| Aspecto | Detalle |
|---------|---------|
| **Archivo** | `crates/byc_ui/src/backend/web.rs` |
| **Estado** | No probado — compila pero no hay pruebas |

---

## 4. Documentación del Lenguaje

### 4.1 Estructura completa de docs/

El proyecto tiene **~211 archivos de documentación** en `docs/`. Esta es la estructura completa:

```
docs/
├── 01-introduction/           (7 files)
│   ├── README.md, architecture.md, faq.md, philosophy.md
│   ├── principles.md, roadmap.md, vision.md
│
├── 02-getting-started/        (10 files)
│   ├── README.md, build.md, debugging.md, first-program.md
│   ├── ide.md, installation.md, package-manager.md
│   ├── performance.md, project-layout.md, testing.md
│
├── 03-language/               (60 files)
│   ├── README.md
│   ├── lexical/     (7) — tokens, keywords, literals, operators, comments, identifiers
│   ├── syntax/      (15) — variables, functions, statements, expressions, pattern-matching,
│   │                        modules, macros, attributes, collections, operator-overloading,
│   │                        error-propagation, string-interpolation, ui-syntax
│   ├── types/       (12) — primitive-types, compound-types, enums, structs, generics,
│   │                        traits, ownership, lifetimes, pointers, reflection
│   ├── error-handling/ (5) — result, option, panic, diagnostics
│   ├── concurrency/     (6) — async-await, threads, channels, atomics, synchronization
│   ├── ffi/             (5) — c, cpp, abi, native-libraries
│   └── ui/             (14) — routing, style-system, state-events, a11y, i18n, ssr,
│                              portals, animation, composition, testing, file-picker,
│                              error-boundaries, context-patterns
│
├── 04-standard-library/       (21 files)
│   ├── core, strings, math, json, http, fs, net, regex
│   ├── crypto, serialization, database, sync, thread, time
│   ├── io, path, process, random, testing, xml
│
├── 05-runtime/                (7 files)
│   ├── memory, allocator, panic, platform, scheduler, startup
│
├── 06-compiler/               (18 files)
│   ├── overview, pipeline, lexer, parser, ast, hir, semantic
│   ├── mir, ssa, optimizer, borrow-analysis, codegen, backend
│   ├── linker, wasm, incremental, diagnostics
│
├── 07-tools/                  (13 files)
│   ├── compiler-cli, language-server, formatter, debugger
│   ├── profiler, linter, package-manager, build-system
│   ├── editor-support, vscode, project-config, distribution
│
├── 08-ecosystem/              (10 files)
│   ├── registry, publishing, versioning, dependency-resolution
│   ├── http, json, sqlite, postgres packages
│
├── 09-specification/          (8 files)
│   ├── grammar, type-system, abi, memory-model
│   ├── concurrency-model, precedence, binary-format
│
├── 10-design/                 (7 files)
│   ├── rfc/0001-move-semantics, 0002-ui-architecture
│   ├── rfc/0003-ui-translation, 0004-ui-roadmap
│   ├── rfc/0005-ui-rearchitecture-plan
│   └── adr/0001-layered-architecture
│
├── 11-project/                (10 files)
│   ├── roadmap, remaining-work, self-hosting, status
│   ├── benchmarks, ci-cd, release, syntax-roadmap, test-checklist
│
├── 12-history/                (4 files)
│   ├── changelog, migration-guides, deprecated
│
└── packages/                  (12 files)
    ├── http.json, json.json, sqlite.json, env.json
    └── versioned tarballs + deps
```

### 4.2 Referencia de Sintaxis (docs/15-byle-syntax-reference.md)

El archivo más importante (663 líneas). Contiene ejemplos de código Byle válido para TODO el lenguaje. Cubre:

1. **Variables** — Inmutables por defecto, `^T` mutable, tipos ortogonales (`?` `!` `&` `^`)
2. **Funciones** — `fn`, default params, multi-return tuples, `extern fn`, `@link`
3. **Control Flow** — `if/elif/else`, `while`, `for` (range, list, index), `for-else`, `break/continue`, `defer`, `guard`, binding `if`
4. **Pattern Matching** — `match`, literals, identifiers, or-patterns `|`, range `..=`, guard `if`, `is` type test, enum variants, optional `some(v)/none`
5. **Clases** — `final class`, `class` (heredable), `abstract class`, `enum`, herencia y conformidad a contracts con `::`, constructor, properties `get:/set:`
6. **Genéricos** — `class Box<T>`, `fn first<T>`, constraints `T: copy`
7. **Colecciones** — `{T}` list, `{K:V}` dict, `set<T>`, `[T,N]` array, `(T1,T2)` tuple, `&[T]` slice, iterators `map/filter/fold`
8. **Punteros** — `ptr`, `box<T>`, `unsafe`, ptr arithmetic `p+N`, ptr indexing `p[0]`
9. **Errores** — `T!`, `ok(val)`/`error(msg)`, `!` propagation, `T?`, `none`, `??` coalescing
10. **Módulos** — `use X.Y`, wildcard `use my.*`, alias `as`, relative `~`, package imports
11. **Operator Overloading** — 28 operadores sobrecargables (`op_add`, `op_sub`, `op_eq`, `op_index`, etc.)
12. **Async** — `async fn`, `await`, `chan<T>` channels

### 4.3 Guías por Feature

| Feature | Docs a leer |
|---------|-------------|
| **unsafe block** | `docs/03-language/types/pointers.md`, `docs/03-language/syntax/expressions.md`, `docs/15-byle-syntax-reference.md` §7 |
| **Macros** | `docs/03-language/syntax/macros.md`, `docs/03-language/syntax/attributes.md`, `docs/03-language/types/traits.md` |
| **Async/await** | `docs/03-language/concurrency/async-await.md`, `docs/03-language/concurrency/channels.md`, `docs/09-specification/concurrency-model.md` |
| **Desktop UI** | `docs/03-language/ui/` (14 docs), `docs/10-design/rfc/0005-ui-rearchitecture-plan.md` |
| **iOS UI** | `docs/03-language/ui/`, `docs/10-design/rfc/0003-ui-translation.md` |
| **WASM** | `docs/06-compiler/wasm.md` |

---

## 5. Arquitectura del Compilador

### 5.1 Pipeline

```
Source (.by)
  → byc_frontend (lexer → parser → AST)
  → byc_hir (desugaring → HIR)
  → byc_semantic (type checker + borrow analysis)
  → byc_mir/lower (AST→MIR lowering)
  → byc_mir/ssa (SSA construction + optimizations)
  → byc_backend (LLVM IR codegen)
  → linker → binary
```

### 5.2 Crate Map

| Crate | Líneas | Propósito |
|-------|--------|-----------|
| `byc_core` | ~800 | AST types, diagnostics, spans (`ast/mod.rs`) |
| `byc_frontend` | ~3,500 | Lexer + parser (`parser/mod.rs`, `parser/expr.rs`, `parser/stmt.rs`, `parser/decl.rs`) |
| `byc_hir` | ~420 | HIR desugaring (`lib.rs`) |
| `byc_semantic` | ~2,200 | Type checker, scope, borrows (`type_checker/mod.rs`, `scope/mod.rs`) |
| `byc_mir` | ~10,500 | MIR lowering + SSA + optimize (`lower/expr.rs`, `lower/stmt.rs`, `lower/ctx.rs`, `ssa/mod.rs`) |
| `byc_backend` | ~3,200 | LLVM codegen (`codegen/function.rs`, `codegen/ssa.rs`, `codegen/runtime.rs`, `codegen/expr.rs`) |
| `byc_driver` | ~570 | Pipeline orchestration + prelude (`pipeline/mod.rs`) |
| `byc_cli` | ~1,533 | CLI binary (`main.rs`) |
| `byc_runtime` | ~3,500 | Runtime library (`src/lib.rs`, `src/string.rs`, `src/platform.rs`, `src/net.rs`) |
| `byc_tools` | ~5,000 | LSP, formatter, package manager |
| `byc_platform` | ~500 | Platform API (fs, time, tcp) |
| `byc_ui` | ~3,000 | .byx parser + UI backends |

### 5.3 Archivos por Fase

**Lexer + Parser:**
```
crates/byc_frontend/src/
├── lexer/mod.rs         ← tokenizer
├── token.rs             ← TokenKind enum
├── parser/mod.rs        ← Parser base, current_is_expr_start()
├── parser/decl.rs       ← parse_decl, parse_use, parse_function, parse_class
├── parser/expr.rs       ← parse_expr, parse_call, parse_binary_op
├── parser/stmt.rs       ← parse_stmt (if, while, for, match, return, defer, unsafe)
├── parser/pattern.rs    ← pattern matching
├── parser/type_parser.rs ← type parsing
└── parser/interp.rs     ← string interpolation
```

**Type Checker:**
```
crates/byc_semantic/src/
├── type_checker/mod.rs  ← infer_expr, check_stmt
├── scope/mod.rs         ← SymbolTable, lookup
└── module_resolver.rs   ← import resolution
```

**MIR Lowering:**
```
crates/byc_mir/src/
├── lower/mod.rs         ← Lowerer, lower_program, lower_function
├── lower/expr.rs        ← lower_expr (Expression → Vec<MirInst>)
├── lower/stmt.rs        ← lower_stmt (Statement → Vec<MirInst>)
├── lower/ctx.rs         ← Context (alloc_local, emit_return, fresh_block)
├── lower/types.rs       ← ast_type_to_mir, builtin_return_type
├── lower/function.rs    ← lower_function, param handling
├── ssa/mod.rs           ← SSA construction
├── optimize/mod.rs      ← optimizer
└── borrow_analysis/mod.rs ← ownership
```

**LLVM Backend:**
```
crates/byc_backend/src/
├── codegen/mod.rs       ← Codegen, llvm_type, tbaa
├── codegen/function.rs  ← compile_function (Load, Store, FieldPtr, SliceMake, Call)
├── codegen/ssa.rs       ← SSA→LLVM
├── codegen/expr.rs      ← value_to_llvm, cast_to_type
├── codegen/runtime.rs   ← runtime function declarations
└── linker/mod.rs        ← object → binary
```

---

## 6. Patrones de Diseño del Código

### 6.1 AST (byc_core/src/ast/mod.rs)

```rust
// Enum para cada categoría de nodo. Cada variante lleva span.
pub enum Expr {
    Literal { value: Literal, span: Span },
    Identifier { name: String, span: Span },
    BinaryOp { left: Box<Expr>, operator: BinaryOp, right: Box<Expr>, span: Span },
    FunctionCall { target: Box<Expr>, arguments: Vec<Expr>, type_args: Vec<AstType>, span: Span },
    Cast { expression: Box<Expr>, to_type: AstType, span: Span },
    ErrorProp { expression: Box<Expr>, span: Span },  // result!
    // ~30 variants total
}

pub enum Stmt {
    Expression(Expr),
    Return(Option<Box<Expr>>),
    If(IfStmt),
    While(WhileStmt),
    For(ForStmt),
    Match(MatchStmt),
    // ~15 variants
}

pub enum Decl {
    Function(FunctionDecl),
    Class(ClassDecl),
    Enum(EnumDecl),
    Use(UseDecl),
    Variable(VariableDecl),
    // ...
}
```

### 6.2 Parser — Recursive Descent

```rust
impl Parser {
    pub fn parse(&mut self) -> Result<Program, String>;
    fn at(&self, kind: TokenKind) -> bool;
    fn advance(&mut self);
    fn eat_identifier(&mut self) -> String;
    fn current_is_expr_start(&self) -> bool;  // ← Crítico para return ok()
    fn parse_expr(&mut self) -> Result<Expr, String>;
    fn parse_binary_op(&mut self, left: Expr, min_prec: u8) -> Result<Expr, String>;
```

**current_is_expr_start()** debe incluir TODOS los keywords que pueden iniciar una expresión (`Identifier`, `Integer`, `String`, `True`, `False`, `LParen`, `Minus`, `Bang`, `If`, `Match`, `Async`, `OkKw`, `None`, etc.).

### 6.3 Type Checker — Visitor

```rust
impl TypeChecker {
    fn infer_expr(&mut self, expr: &Expr) -> Type {
        match expr {
            Expr::Literal { value, .. } => match value {
                Literal::Integer(_) => Type::I32,
                Literal::None => Type::Option(Box::new(Type::Void)),
                Literal::Null => Type::Ptr,
            },
            Expr::FunctionCall { target, arguments, .. } => {
                // Special handling for: ok, error, some, box, print, etc.
                if let Expr::Identifier { name, .. } = target.as_ref() {
                    match name.as_str() {
                        "ok" => Type::Generic("Result", vec![arg_type, Type::Str]),
                        "some" => Type::Option(Box::new(arg_type)),
                        // ...
                    }
                }
            }
        }
    }
}
```

**Funciones built-in con type inference:** `ok(val)` → `Result<T, str>`, `some(val)` → `Option<T>`, `error(msg)` → `Result<void, str>`.

### 6.4 MIR Lowering — Instruction Builder

```rust
impl Lowerer {
    fn lower_expr(&mut self, ctx: &mut Context, expr: &Expr) -> &mut Context {
        match expr {
            Expr::Literal { value, .. } => {
                let local = ctx.alloc_local("_lit", mir_type);
                ctx.emit(MirInst::Store { dest: local, value: MirValue::Constant(c) });
                ctx
            }
            Expr::FunctionCall { target, arguments, .. } => {
                // 1. Process arguments → args: Vec<MirValue>
                // 2. Determine call_type (return type)
                // 3. Handle special cases (print, ok, error, some, box)
                // 4. Emit MirInst::Call { dest, name, args }
                // 5. For ok/error: construir struct Result manualmente
            }
        }
    }
}
```

**Contexto (ctx.rs):**
```rust
pub struct Context {
    pub locals: HashMap<String, usize>,       // name → local_id
    pub local_types: HashMap<usize, MirType>,
    pub current_block: MirBasicBlock,
    pub next_local: usize,                    // auto-increment
    pub is_fallible: bool,                    // true if fn returns T!
    pub ref_param_locals: HashSet<usize>,     // &T params
    pub string_locals: Vec<usize>,            // str-typed locals
}

// Métodos clave:
ctx.alloc_local("name", MirType) → usize      // crea local, retorna id
ctx.fresh_block() → String                    // nuevo nombre de bloque
ctx.emit_return(MirValue)                     // termina bloque con return
ctx.finish_block(MirTerminator)               // termina bloque con branch/ret/unreachable
```

**Tipos MIR:**
```rust
pub enum MirType {
    I32, I64, U32, U64, F32, F64, Bool, Char, Str, Void,
    Ptr(Box<MirType>),
    Struct(String, Vec<(String, MirType)>),
    List(Box<MirType>), Dict(Box<MirType>, Box<MirType>),
    Set(Box<MirType>), Slice(Box<MirType>),
    Array(Box<MirType>, usize),
    // ...
}
```

### 6.5 LLVM Backend — Visitor

```rust
impl Codegen {
    fn compile_function(&mut self, func: &MirFunction) -> Result<(), String> {
        // 1. Declare LLVM function with correct type
        // 2. Create entry block, allocas
        // 3. Pre-scan ref-param structs
        // 4. For each basic block:
        //    a. Create LLVM block
        //    b. Translate each MirInst → LLVM IR
        //    c. Handle terminator
    }
}

// Instrucciones clave:
MirInst::Load     → build_load (double load for ref_params)
MirInst::Store    → build_store (auto-cast to match alloca type)
MirInst::Cast     → build_int_cast, build_pointer_cast, etc.
MirInst::FieldPtr → build_in_bounds_gep (special handling for ref_params)
MirInst::Call     → build_call (direct or indirect)
MirInst::SliceMake → build_struct + insert_value {ptr, i64}
```

### 6.6 Runtime (byc_runtime)

```rust
// Todas las funciones runtime se exportan con:
#[unsafe(no_mangle)]
pub extern "C" fn by_*(...) -> ... { ... }

// Strings: by_clone_str, by_strlen, by_str_cmp, by_clone_substr
// Lists: by_list_new, by_list_push, by_list_pop, by_list_get, by_list_set, etc.
// Dicts: by_dict_new, by_dict_set, by_dict_get, by_dict_has, etc.
// FS: by_fs_exists, by_fs_is_dir, by_fs_read_to_string, etc.
// Net: by_tcp_listen, by_tcp_accept, by_tcp_read, by_tcp_write
// Ptr: by_ptr_read_i32, by_ptr_read_ptr, by_ptr_write_i32, by_ptr_write_ptr
// Thread: by_spawn_thread, by_join_thread
// Channel: by_channel_new, by_channel_send, by_channel_recv
```

### 6.7 Prelude (byc_driver/src/pipeline/mod.rs)

```by
# Código Byle inyectado en cada compilación.
# Patrón: extern fn + wrapper Byle

extern fn by_fs_exists(path: ptr) i32

fn fs_exists(path: &str) i32:
    by_fs_exists(path as ptr)    # ← NO usar by_ptr_read_ptr
```

**⚠️ Importante:** Las funciones del prelude con `&str` params deben usar `path as ptr` directamente. El backend LLVM ya hace la doble indirección para parámetros `&T`. Usar `by_ptr_read_ptr` causa SIGSEGV (doble dereferencia).

---

## 7. Guía de Pruebas

```bash
# Compilar
cargo build --release --bin by

# Syntax tests (13 archivos)
for f in tests/syntax/*.by; do
    by run "$f" && echo "PASS: $f" || echo "FAIL: $f"
done

# Rust tests
cargo test --workspace --exclude byc_runtime_wasm

# Package tests
by check packages/http/src/lib.by
by check packages/sqlite/src/lib.by
by check packages/postgres/src/lib.by
by check packages/env/src/lib.by
by check packages/ui/src/lib.byx

# UI build
by build examples/counter.byx

# Debugging
by parse file.by          # AST dump
by check file.by          # semantic + MIR ownership checks; no native binary
by mir file.by            # MIR dump
by build --emit-llvm file.by   # LLVM IR → .ll
```

---

## 8. Bugs Corregidos (no repetir)

| Bug | Causa | Fix | Archivo |
|-----|-------|-----|---------|
| `return ok(42)` → `return; ok(42)` | `OkKw`/`None` no en `current_is_expr_start()` | Added keywords | `parser/mod.rs` |
| `return none` type mismatch | `Literal::None` → `Option<void>` vs `Option<i32>` | Skip check for None | `type_checker/mod.rs:508` |
| `!` operator SSA verify | `Unreachable` era `{}` en SSA | `build_unreachable()` | `codegen/ssa.rs:1002` |
| Runtime functions 0 args | `else if i < supplied` eliminado | Added back | `lower/expr.rs:3439` |
| `&[T]` slice garbage | Array→Slice coercion faltante | `ArrayElemPtr`+`SliceMake` | `lower/expr.rs` |
| `&[T]` param type mismatch | Array ptr vs `{ptr,i64}` struct | Auto coercion | `lower/expr.rs` |
| Field access `i32` truncation | Tipo incorrecto en codegen | Tipo real respetado | `codegen/expr.rs` |
| `_call` SSA (str_builder) | str_builder_* sin declaración | Declaraciones explícitas | `codegen/runtime.rs:541` |
| `&str` prelude SIGSEGV | `ref_param_locals` + `by_ptr_read_ptr` en str | Carga directa | `lower/expr.rs:192` |
| `^[str].pop()` garbage | Falta i64→Str cast | Added cast | `lower/expr.rs` |
| String comparison wrong | No había `by_str_cmp` | Added runtime+lowering | `runtime/string.rs` |
| `.find()` link error | `find` no era alias | Added alias | `lower/expr.rs` |
| `.split()` wrong substrings | `by_clone_substr` faltaba | Added by-length clone | `runtime/string.rs` |
| `by_clone_str` crash | `#[unsafe(no_mangle)]` faltaba | Restored | `runtime/string.rs` |
| `_name`/`__name` scope | Scope no manejaba `_` prefix | Added lookup | `scope/mod.rs` |

---

## 9. Bugs Conocidos (2026-08)

Descubiertos al implementar los módulos `std.*`. Workarounds ya aplicados en `packages/std/`.

| Bug | Síntoma | Workaround/aplicado | Nota |
|-----|---------|---------------------|------|
| Clase **sin campos** + método estático `new` | SSA: `ret %Foo` ≠ i64 (collisiona con el constructor default auto-sintetizado `Foo::new()` en `parser/decl.rs:459`) | `std/sync.by` usa `create` en vez de `new` | Fix real: no sintetizar ctor `new()` si hay `static fn new`; o manejar struct vacío en `ret` |
| Structs con campos propietarios dentro de listas | El caso histórico de struct con `str` fallaba porque el handle `i64` no se materializaba como el struct | Corregido para campos `str` soportados: fixture 59, WASM smoke y callbacks exactos nativo/WASM cubren lectura, reemplazo, clear, reutilización y destrucción. `tests/allocator/owned_aggregate_list_removal.by` mide balance agregado de asignaciones en `pop`, `pop_first` y `remove_at` para un struct con `str`. | Otros tipos/campos anidados y enum list elements siguen sin cobertura amplia; WASM no tiene la medición allocator compilada de esos caminos y el balance total no demuestra exactamente una liberación por cada puntero. |
| Literal `[]` vacío en binding local | Infiere `list<i32>` aunque se anote `: [str]` | `out := src[0..0]` (slice vacío tipado) | Inferencia ignora la anotación de binding local |
| `i32 as str` | Crashea en runtime | Usar `.to_str()` | `as str` es cast de puntero, no de dígito |
