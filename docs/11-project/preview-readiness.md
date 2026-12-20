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

### Decisión de alcance para el preview

Estas categorías determinan qué impide etiquetar la versión y qué se puede
ofrecer como límite explícito de una versión `0.x`:

| Estado | Criterio | Evidencia actual |
|---|---|---|
| Bloqueante | Bug de compilación o runtime en una forma que la referencia presenta como soportada; especialmente pérdida, doble liberación o corrupción de ownership. | Fixture 101 y el allocator instrumentado ya cubren un struct anidado con campos `str` y `[str]`. Siguen abiertas otras formas agregadas y salidas; cada riesgo conocido debe corregirse o excluirse explícitamente del alcance antes de publicar. |
| Bloqueante | El bundle ARM64 actual no compila/ejecuta los ejemplos y casos que se anuncian, o falla el gate automatizado. | El bundle local desde `454f7e0` pasó 330/330 y su CI pasó (run [`50661100130`](https://github.com/byral-bo/byle/actions/runs/50661100130)). Esta evidencia no sustituye la ejecución del workflow de release con tag. |
| Bloqueante | Instrucciones de instalación, versión o comportamiento contradicen el artefacto publicado. | La documentación dice que aún no existen bundles publicados; queda una revisión final al producirse la release real. |
| Límite aceptable si se anuncia | Características experimentales o subconjuntos no implementados que no rompen las formas soportadas. | Contracts genéricos, capturas en closures, límites de async, upcasts, cobertura parcial de borrow, APIs std parciales y WASM limitado están descritos en la referencia y la matriz. |
| Fuera del primer target | Plataforma sin validación nativa y distribución de macOS sin identidad notarizada. | Primera preview solo macOS ARM64; firma ad-hoc y ausencia de notarización están declaradas. |

Los límites aceptables no pueden usarse para rebajar un fallo conocido de
ownership a simple falta de cobertura. La matriz debe distinguir “no
implementado/rechazado” de “sintaxis aceptada con seguridad o cleanup sin
verificar”.

### Lenguaje y sintaxis

- [x] `::` requiere al menos una base; acepta solo una clase padre al inicio,
  seguida de cero o más contracts, o una lista compuesta solo por contracts.
- [x] Rechazar bases repetidas, coma final, dos clases padre, clase después de
  un contract y nombres de base inválidos.
- [x] Documentar y probar el alcance actual: una clase derivada no genérica
  admite una base de clase genérica concreta, incluidos argumentos anidados;
  bases reenviadas desde una clase genérica, contracts genéricos y
  declaraciones `contract Name<T>` siguen rechazados o incompletos.
- [x] Parser/AST preservan argumentos de tipo en bases y parámetros genéricos
  de contracts; el formatter conserva la sintaxis con `::`. La semántica y el
  pipeline soportan el subconjunto concreto descrito arriba.
- [ ] Resolver semánticamente aridad, constraints, sustitución de argumentos y
  compatibilidad de overrides/contracts genéricos para bases reenviadas y
  contratos genéricos. Aridad, tipos desconocidos y `Copy` ya se prueban para
  bases concretas.
- [x] Especializar en MIR/codegen campos, métodos y constructores heredados,
  layout y limpieza de valores propietarios en los casos cubiertos: padres
  concretos (fixtures 95–97) y bases reenviadas (98–100). Esto no cubre todos
  los argumentos, layouts, overrides, contratos ni interacciones de ownership.
- [x] Métodos con parámetros genéricos propios en clases no genéricas: inferencia
  desde argumentos, verificación de `Copy`, especialización MIR/codegen y
  diagnósticos cuando un parámetro no se puede inferir. Evidencia:
  `tests/syntax/92_generic_method_specialization.by` y negativos 139/140.
- [x] Métodos genéricos dentro de clases genéricas combinan sustitución de
  parámetros de clase y método: fixture 93 prueba un retorno que depende de
  `T`; negativos 141/142 prueban inferencia y `Copy`. Fixture 93 y los casos
  equivalentes se ejecutan en macOS ARM64 y WASM.
- [x] Literales de struct/class genéricos respetan argumentos explícitos aunque
  el parámetro no aparezca en campos; fixture 94 es positivo y negativos 144/145
  cubren conflicto de campo y aridad; negativo 146 cubre la restricción `Copy`.
- [x] Seguir el diseño propuesto en
  [`RFC-0006`](../10-design/rfc/0006-generic-class-bases.md); cualquier ajuste
  a la sintaxis normativa se revisa contra el diseño de `::` ya aceptado.
- [x] Probar bases genéricas reenviadas (`Parent<T>`) en los casos cubiertos:
  fixture 98 comprueba dispatch heredado y 99 comprueba un campo `str` en una
  cadena multinivel. La especialización MIR tiene regresión propia y la prueba
  allocator mide el cleanup del campo reenviado.
- [ ] Implementar y probar generic contracts, todas las combinaciones de
  herencia multinivel, imports y diagnósticos de ciclos/instanciaciones
  incompatibles. Para esta preview, contracts genéricos se excluyen y se
  documentan como no soportados; eso no resuelve las brechas de ownership en
  formas que sí se aceptan.
- [x] Probar una base genérica concreta en una clase derivada no genérica:
  los fixtures 95–97 ejecutan constructor, `super(value)` y dispatch heredado
  con `Parent<i32>`, `Parent<str>` y `Parent<[i32]>` en macOS ARM64; el
  allocator instrumentado confirma balance para campos propietarios `str` y
  `[i32]`.
- [x] Declarar los límites de herencia genérica para preview: bases concretas
  y reenviadas se anuncian solo para los casos probados; contracts genéricos y
  combinaciones no cubiertas siguen documentadas como pendientes.
- [x] Añadir criterio de salida para clasificar brechas P0/P1 como bloqueantes
  o límites aceptados; la auditoría fila por fila de la matriz sigue abierta.

### Calidad del compilador en macOS ARM64

- [x] Suite nativa E2E: `scripts/test-by.sh ./target/release/by` — 300 PASS,
  0 FAIL en el árbol de `298f6cb`.
- [x] Pruebas focalizadas de parser/frontend y semántica: 97 + 72 PASS; Clippy
  estricto del crate frontend pasó.
- [x] Enlaces Markdown (254 archivos) y `git diff --check` pasaron en la
  revisión registrada abajo.
- [x] Ejecutar `scripts/pre-release-check.sh` sobre el árbol actual en macOS
  ARM64; workspace, Clippy estricto, auditoría, cleanup instrumentado, E2E,
  WASM smoke y build ARM64 pasaron. El linker WASM requiere indicar
  `WASM_LD=/opt/homebrew/opt/llvm@18/bin/wasm-ld` en este host.
- [x] Dos bundles ARM64 construidos en directorios aislados coinciden por
  SHA-256; el bundle extraído ejecutó `--version`, `examples/hello.by`,
  `tests/syntax/90_inherited_contract_dispatch.by` y `tests/std_math.by`.
- [x] Instalar en `HOME` y prefijo temporales de macOS ARM64 desde el bundle
  local `eb7591a`; verificar checksum, firma ad-hoc, rutas de dylib y ejecutar
  `--version`, `examples/hello.by`, fixture 93 y `tests/std_math.by`. El artefacto
  local pasó; falta repetir desde un release publicado en GitHub cuando exista.
- [x] Corregir el traslado de `Option<struct>` al hacer `match` sobre una
  variable: BorrowAnalysis ahora sigue el alias `_load` hasta el owner original
  y lo invalida al moverlo al temporal del match. El fixture E2E 95 y el caso
  mínimo de reproducción pasaron 100 ejecuciones directas cada uno; el cleanup
  allocator de una opción retornada y consumida por `match` quedó balanceado.
- [x] Corregir ejemplos del README que no correspondían a la sintaxis actual,
  agregar `tests/syntax/95_readme_examples.by` y repetirlo en el runner. Los
  ejemplos de `none`, `T?`, `T!`, colecciones y mutabilidad pasan E2E.
- [x] Fijar Rust 1.88 como MSRV según el lockfile, declararlo en el workspace y
  crates, actualizar instrucciones y agregar un job de CI. Verificación local:
  `cargo +1.88.0 check --workspace --all-targets --all-features --locked`.
- [x] Retirar las afirmaciones de rendimiento actuales del README; las cifras
  disponibles pertenecen a `v0.6.0` y no se pueden reproducir con los fuentes
  presentes.
- [x] El cambio de literales genéricos explícitos pasó el gate integral en
  macOS ARM64 + WASM: workspace, Clippy estricto, auditoría (165 dependencias),
  cleanup instrumentado, E2E 311/311, build ARM64 y WASM smoke. La suite E2E se
  repitió tras ampliar el fixture 94 con tipos genéricos anidados y volvió a
  pasar 311/311; el smoke WASM también pasó con esos casos. Avisos conocidos:
  linker Homebrew `libunwind` y objetos del allocator etiquetados macOS 27.3
  para un target 27.0.
- [x] Auditoría puntual de métodos stdlib que no se invocaban desde sus tests:
  se añadieron casos para `Buffer`, predicados de `Str`, stores de `Mutex` y
  atomics, cierre de channel, getters/setters URL, `Fs.list_dir`, `Io.input`/
  stdout y `Tcp.close` inválido. Se corrigieron dos bugs runtime: `Mutex.store`
  ahora escribe bajo el lock, y `Channel.send` rechaza canales cerrados aunque
  quede capacidad. Evidencia: suite runtime 69/69 y gate integral E2E 311/311,
  Clippy, workspace, auditoría, cleanup y WASM smoke.

### Documentación y distribución

- [x] El workflow configura el primer `0.x` exclusivamente para macOS ARM64.
  Los tags `v0.*` omiten los demás builds; la publicación exige build y smoke
  del bundle ARM64. Las otras plataformas esperan validación propia.
  `scripts/test_release_draft.py` y el parseo YAML verifican la selección
  estática; falta ejecutar el workflow en GitHub con un tag real.
- [ ] Confirmar que README, guía de inicio, referencia sintáctica, stdlib,
  instalación y notas de versión describan exactamente el subconjunto probado.
- [x] Preparar borrador de notas de preview con sintaxis soportada, gaps importantes,
  targets probados, instalación, comandos `new/add/check/test/build/run` y
  cómo reportar bugs: [`preview-notes.md`](preview-notes.md). La versión
  candidata ya está elegida; falta revisión editorial final para convertir el
  borrador en notas del release.
- [x] Construir el bundle ARM64 candidato `v0.9.3` desde `454f7e0`, verificar
  checksum, extraerlo y ejecutar la suite E2E completa contra el binario
  empaquetado: 330/330. Esto incluye fixtures 95–101, la biblioteca estándar,
  ejemplos, ciclo de proyecto, registry local y layout instalado con dylibs
  reubicadas. El binario es Mach-O arm64 y el bundle tiene firma ad-hoc.
  SHA-256: `12e6f0b90631907a6d4c32279588a691401c875c5717cf24ffc0749080b38b66`.
- [ ] Ejecutar el workflow real de GitHub y comprobar la descarga/instalación
  del artefacto publicado. El workflow publica automáticamente si pasan los
  checks; por eso requiere autorización explícita para subir el tag.
- [x] Seleccionar `v0.9.3`, siguiente patch posterior al mayor tag local
  `v0.9.2`; el workspace e instrucciones de instalación/releases están
  alineados. No crear/publicar el tag hasta cerrar las demás puertas.

## Estado parcial: bases genéricas

La herencia de clases genéricas tiene cobertura para padres concretos y
reenviados. `Parent<i32>`, `Parent<str>` y `Parent<[i32]>` se prueban en
fixtures 95–97. Fixtures 98–100 ejercitan `Child<T> :: Parent<T>`, el
argumento anidado `Parent<[T]>`, dispatch heredado y cleanup medido de campos
propietarios `str`/`[i32]`. Esto
no cubre contracts genéricos, todo el espacio de parámetros/layouts, ciclos ni
instanciaciones incompatibles; esos límites están en
[`RFC-0006`](../10-design/rfc/0006-generic-class-bases.md). No confundir esta
cobertura con `Box<T>`, funciones genéricas ni métodos de clases genéricas,
que tienen pruebas separadas. Los bundles reproducibles y una instalación
local en un prefijo aislado pasaron; falta probar la descarga desde un release
publicado.

## Registro de ejecuciones

| Fecha | Commit | Plataforma | Resultado | Comando / notas |
|---|---|---|---|---|
| 2026-12-20 | `454f7e0` | macOS ARM64 + GitHub Actions | PASS: E2E nativo 330/330; allocator instrumentado balanceó struct anidado con campos `str` y `[str]`; CI pasó (run [`50661100130`](https://github.com/byral-bo/byle/actions/runs/50661100130)). Bundle ARM64 reconstruido desde este commit, Mach-O arm64, SHA-256 `12e6f0b90631907a6d4c32279588a691401c875c5717cf24ffc0749080b38b66`; E2E completo sobre el binario extraído pasó 330/330, incluido el layout instalado. Avisos de linker Homebrew `libunwind` y objetos allocator etiquetados macOS 27.3 enlazados para target 27.0. | `./scripts/test-by.sh ./target/release/by`; `./scripts/test-allocator-cleanup.sh ./target/release/by`; `BY_TARGETS=aarch64-apple-darwin BY_DIST_DIR=/private/tmp/byle-preview-v0.9.3-454f7e0 ./scripts/build-release.sh`; `scripts/test-by.sh` con el binario extraído; GitHub Actions `50661100130` |
| 2026-12-20 | `11aaa08` | macOS ARM64 + GitHub Actions | PASS: ownership transfer through `Parent<T>`, `Child<T>` and `super(value)` now uses the documented move parameter form `^value: T`. E2E passed 329/329; allocator-instrumented cleanup passed for forwarded `str` and `[i32]`; GitHub Actions passed (run [`50652237460`](https://github.com/byral-bo/byle/actions/runs/50652237460)). This commit changes tests only; the most recent full compiler gate is the preceding entry and did not include fixture 100 or this ownership-transfer extension. No release bundle was built from this commit. | `./scripts/test-by.sh ./target/release/by`; `./scripts/test-allocator-cleanup.sh`; GitHub Actions `50652237460` |
| 2026-12-20 | worktree posterior a `7c6b3d9` | macOS ARM64 | PASS: se añadió el caso anidado `Child<T> :: Parent<[T]>`; el runner completo pasó 329/329, incluidas diez repeticiones del fixture 100. `scripts/test-allocator-cleanup.sh` confirmó balance para los campos reenviados `str` y `[i32]`. El último gate integral del compilador, antes de añadir solo este fixture, pasó workspace, Clippy, RustSec, 327/327, allocator y WASM; el CI del siguiente commit repetirá esos checks con fixture 100 incluido. | `./scripts/test-by.sh ./target/release/by`; `./scripts/test-allocator-cleanup.sh` |
| 2026-12-20 | árbol de trabajo con soporte de bases reenviadas | macOS ARM64 + WASM smoke | PASS: compuerta integral local; `cargo test --workspace --locked`, Clippy estricto, RustSec sin findings (165 dependencias), build release ARM64, E2E 327/327, allocator instrumentado y WASM smoke. Fixtures 98–99 pasaron; el test MIR verifica especialización a `Parent__str` sin `Parent__T::__byle_init`. Enlaces Markdown válidos en 255 archivos. WASM smoke sigue siendo estrecho y no ejecuta herencia genérica. Avisos del linker Homebrew `libunwind` y objetos allocator macOS 27.3 enlazados para target 27.0. | `env WASM_LD=/opt/homebrew/opt/llvm@18/bin/wasm-ld ./scripts/pre-release-check.sh` |
| 2026-12-20 | `2ba9eb9` + checklist `76752b2` | macOS ARM64 + WASM smoke + CI | PASS local: `scripts/pre-release-check.sh` completo; workspace tests, Clippy estricto, RustSec audit sin findings en 165 dependencias, release build, E2E 323/323, allocator instrumentado y WASM smoke. Enlaces Markdown válidos en 255 archivos. Fixtures 95–97 cubren bases concretas `Parent<i32>`, `Parent<str>` y `Parent<[i32]>`; negativos 148–151 cubren aridad, `Copy`, nombre no resuelto y aridad anidada. El allocator confirma balance para `str` y `[i32]`. WASM smoke no ejecuta estos fixtures nuevos. CI para `2ba9eb9` pasó todos los jobs (run [`50577164329`](https://github.com/byral-bo/byle/actions/runs/50577164329)); CI para `76752b2` también pasó (run [`50578239869`](https://github.com/byral-bo/byle/actions/runs/50578239869)). Continúan pendientes bases reenviadas, contracts genéricos y más combinaciones de herencia; no hay release publicado. | `env WASM_LD=/opt/homebrew/opt/lld@21/bin/wasm-ld ./scripts/pre-release-check.sh`; `python3 scripts/check-markdown-links.py`; GitHub Actions `50577164329`, `50578239869` |
| 2026-12-19 | `27ea9b0` | GitHub Actions: macOS ARM64, Linux x86_64/ARM64, MSRV y validación PowerShell | PASS: CI run [`50558005633`](https://github.com/byral-bo/byle/actions/runs/50558005633), todos los jobs terminaron correctamente. macOS y ambos jobs Linux ejecutaron formato, tests, Clippy estricto, build release, smoke, E2E y cleanup instrumentado. El smoke WASM pasó en macOS y Linux x86_64; RustSec pasó en Linux x86_64. MSRV Rust 1.88 y el parser del instalador Windows pasaron. Esto es evidencia de CI para `27ea9b0`, no prueba de todas las APIs ni del release publicado. | GitHub Actions `50558005633` |
| 2026-12-19 | árbol de trabajo posterior a `1a37aa2` | macOS ARM64 + WASM + GitHub Actions | PASS local: compuerta integral (workspace, Clippy estricto, RustSec sin findings en 165 dependencias, build, E2E 314/314, allocator y WASM); luego se amplió `tests/wasm_smoke.by` para leer una lista prestada y el smoke volvió a pasar. Fixture 43 verifica `4242` para índice de lista y `Dict.get` en macOS nativo. La lowering especial se limita a handles de colección/runtime, no `Ptr`; el runtime WASM no exporta helpers de diccionario, así que esa API no se incluye en su smoke. Rust 1.88 pasó. El bundle ARM64 extraído pasó su suite E2E completa 314/314; Mach-O arm64, firma estricta y checksum también verificados. SHA-256 `f544c730738bc570c1b33bcf2ede2619223f41bb20cd6e793e7b0d5656b4de2a`. CI de `af90f16` señaló seis casts de pruebas redundantes en Clippy Linux; se corrigieron con `.cast::<u8>()`, Clippy/runtime nativos pasaron y Actions pasó en todos los jobs para `da901b6` (run `50556364536`) y para el commit documental actual `3b87312` (MSRV, ARM Linux, macOS, Ubuntu e instalador Windows; run `50557472009`). El check cruzado ARM Linux no corrió localmente por falta de `aarch64-linux-gnu-gcc`; el job Linux real pasó en CI. Avisos de linker Homebrew `libunwind` y objetos del allocator compilados para macOS 27.3 al enlazar target 27.0. | `env WASM_LD=/opt/homebrew/opt/llvm@18/bin/wasm-ld ./scripts/pre-release-check.sh`; `env WASM_LD=/opt/homebrew/opt/llvm@18/bin/wasm-ld bash scripts/test-wasm.sh`; `cargo +1.88.0 check --workspace --all-targets --all-features --locked`; `./scripts/test-by.sh /private/tmp/byle-preview-current-20261219/extracted/by` (314/314); `BY_TARGETS=aarch64-apple-darwin BY_DIST_DIR=/private/tmp/byle-preview-current-20261219 ./scripts/build-release.sh`; `cargo clippy -p byc_runtime --all-targets --locked -- -D warnings`; `cargo test -p byc_runtime --locked` (69/69) |
| 2026-12-19 | árbol posterior a `0d2d09e` | macOS ARM64 + CI Linux | PASS local: gate integral 314/314, workspace, Clippy, RustSec, allocator y WASM; Rust 1.88 también pasó. El CI de `0d2d09e` encontró que Linux necesitaba `-lm` también en debug, que los tests E2E de salida exacta mezclaban stderr del linker con stdout, y que un test del pipeline excedía la pila mínima de threads ARM64. Se corrigieron los tres casos y se repitió el gate local completo. CI remoto para este nuevo árbol aún pendiente. | `env WASM_LD=/opt/homebrew/opt/llvm@18/bin/wasm-ld ./scripts/pre-release-check.sh`; `cargo +1.88.0 check --workspace --all-targets --all-features --locked`; resultado de Actions `50515820807` para el commit previo |
| 2026-12-19 | árbol basado en `71c7f35` + correcciones CI locales | macOS ARM64 + WASM + Linux compile check | PASS local: pre-release gate completo, workspace, Clippy estricto, RustSec sin hallazgos (165 dependencias), build release, E2E 314/314, pruebas std y negativas, cleanup allocator instrumentado y WASM smoke. Rust 1.88 check, `cargo fmt --check` y `git diff --check` pasaron. CI había detectado lint `needless_range_loop`, ABI `c_char` en WASM Linux y dos pruebas runtime frágiles; las correcciones locales pasan el gate y `byc_runtime_wasm` compila para `aarch64-unknown-linux-gnu`. Pendiente confirmar el rerun remoto. Avisos del linker Homebrew `libunwind` y objetos allocator macOS 27.3 enlazados para deployment target 27.0. | `env WASM_LD=/opt/homebrew/opt/llvm@18/bin/wasm-ld ./scripts/pre-release-check.sh`; `cargo +1.88.0 check --workspace --all-targets --all-features --locked`; `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`; `cargo check -p byc_runtime_wasm --all-targets --target aarch64-unknown-linux-gnu --locked` |
| 2026-12-19 | bundle local del árbol `084120c` | macOS ARM64 | PASS: bundle `v0.9.3` de 42 MB; checksum verificado; archivo extraído; Mach-O ARM64; firma ad-hoc válida; `--version`, `--help`, ejemplos, E2E completo 314/314 y smoke de layout instalado con dylibs copiadas y rutas reescritas pasaron. No es una descarga de GitHub ni ejecución del workflow remoto. SHA-256 `ccf5181a8dde0016f07aa29a0e876189c464edb1d064195426495bbbf5503e3c`. | `BY_TARGETS=aarch64-apple-darwin BY_DIST_DIR=/private/tmp/byle-preview-v0.9.3-final ./scripts/build-release.sh`; checksum, extracción y `scripts/test-by.sh` con el binario extraído |
| 2026-12-19 | bundle local del árbol posterior a `632120f` | macOS ARM64 | PASS histórico: bundle `v0.9.3` de 42 MB; checksum verificado; archivo extraído; Mach-O ARM64; `--version`, `--help`, `examples/hello.by` y `tests/fixtures/installed_std.by` pasaron. El layout instalado fue probado con `bin/`, `lib/`, `std/`, rutas `@executable_path/../lib/` y firmas ad-hoc verificadas. No es una descarga de GitHub ni ejecución del workflow remoto. SHA-256 `21d5dd41969c2e2662d0d54cb2798dd74545efa00e2432446a94ca902740be99`. | `BY_TARGETS=aarch64-apple-darwin ./scripts/build-release.sh`; checksum, extracción y smoke del bundle |
| 2026-12-19 | `8102221` | macOS ARM64 + WASM | PASS: gate completo; workspace tests, Clippy estricto, RustSec sin hallazgos (165 dependencias), build release ARM64, E2E 313/313, cleanup allocator instrumentado y WASM smoke. Rust 1.88 `cargo check --workspace --all-targets --all-features --locked` pasó. El nuevo fixture README y el caso mínimo `Option<struct>` consumido por match pasaron 100/100 ejecuciones directas; el allocator también balanceó el camino retornado. `git diff --check`, fmt, shell syntax y enlaces Markdown pasaron. Avisos: Homebrew `libunwind` y objetos del allocator compilados para macOS 27.3 enlazados con target 27.0. Este commit está en `origin/main`; no se creó tag ni release. | `env WASM_LD=/opt/homebrew/opt/llvm@18/bin/wasm-ld ./scripts/pre-release-check.sh`; `cargo +1.88.0 check --workspace --all-targets --all-features --locked`; 100 ejecuciones directas de cada caso de reproducción |
| 2026-12-19 | árbol basado en `084120c` | macOS ARM64 + WASM | PASS: gate integral en el árbol final; workspace, Clippy estricto, RustSec (165 dependencias, sin findings), build release, E2E 314/314, allocator instrumentado y WASM smoke. Rust 1.88 check había pasado en el commit base; la suite actual y bundle extraído pasan 314/314. El bundle `v0.9.3` de 42 MB es Mach-O ARM64, checksum y firma verificados; el test de layout instalado pasa tras copiar dylibs, reescribir rutas y volver a firmar. El uso directo del caso `Option<struct>` pasó 100/100; allocator balanceado. Avisos: Homebrew `libunwind` y objetos allocator macOS 27.3 enlazados para target 27.0. Commit base en `origin/main`; no se creó tag ni release. | `env WASM_LD=/opt/homebrew/opt/llvm@18/bin/wasm-ld ./scripts/pre-release-check.sh`; `cargo +1.88.0 check --workspace --all-targets --all-features --locked`; `scripts/test-by.sh` sobre el bundle extraído |
| 2026-12-19 | `8102221` | macOS ARM64 + WASM | PASS: gate completo; workspace tests, Clippy estricto, RustSec sin hallazgos (165 dependencias), build release ARM64, E2E 313/313, cleanup allocator instrumentado y WASM smoke. Rust 1.88 `cargo check --workspace --all-targets --all-features --locked` pasó. El nuevo fixture README y el caso mínimo `Option<struct>` consumido por match pasaron 100/100 ejecuciones directas; el allocator también balanceó el camino retornado. `git diff --check`, fmt, shell syntax y enlaces Markdown pasaron. Avisos: Homebrew `libunwind` y objetos del allocator compilados para macOS 27.3 enlazados con target 27.0. Este commit está en `origin/main`; no se creó tag ni release. | `env WASM_LD=/opt/homebrew/opt/llvm@18/bin/wasm-ld ./scripts/pre-release-check.sh`; `cargo +1.88.0 check --workspace --all-targets --all-features --locked`; 100 ejecuciones directas de cada caso de reproducción |
| 2026-12-19 | árbol local basado en `53db5c9`, candidato `0.9.3` | macOS ARM64 + WASM | PASS histórico: workspace tests, Clippy estricto, RustSec sin findings (165 dependencias), build release ARM64, E2E 311/311, cleanup instrumentado y WASM smoke. Runtime 69/69; instalador 3/3; release draft 5/5; formato, scripts y enlaces de 255 documentos. Se corrigieron `Mutex.store` (ahora escribe bajo el lock) y `Channel.send` (rechaza envíos después del cierre) y se añadieron llamadas E2E a APIs stdlib antes sin invocación directa. Candidato `0.9.3` confirmado como libre en el listado remoto de tags consultado entonces; no se creó tag ni release. Avisos conocidos: Homebrew `libunwind` y objetos del allocator etiquetados macOS 27.3 enlazados para target 27.0. | `env WASM_LD=/opt/homebrew/opt/llvm@18/bin/wasm-ld ./scripts/pre-release-check.sh`; `python3 scripts/test_installer.py`; `python3 scripts/test_release_draft.py`; `cargo fmt --all -- --check`; `python3 scripts/check-markdown-links.py` |
| 2026-12-19 | árbol local después de `07aa21e` | documentación | PASS: borrador de notas de preview preparado con límites del lenguaje, cobertura std, macOS ARM64, instalación, comandos CLI y reporte de bugs. README, instalación, índice del proyecto y matriz reflejan el alcance; enlaces válidos en 255 documentos. Pendiente versión final, revisión documental completa y publicación. | `python3 scripts/check-markdown-links.py`; `git diff --check`; `python3 scripts/test_release_draft.py` |
| 2026-12-19 | `07aa21e` | macOS ARM64 + release workflow | PASS: tags `v0.*` seleccionan solo macOS ARM64; la ruta multiplaforma queda disponible para tags posteriores. 5 pruebas de draft/release, YAML de workflow, enlaces (254 archivos), formato, gate integral: workspace, Clippy estricto, auditoría (165 dependencias), E2E 311/311, cleanup instrumentado, build ARM64 y WASM smoke. Avisos conocidos: linker Homebrew `libunwind` y objetos del allocator macOS 27.3 enlazados para target 27.0. | `python3 scripts/test_release_draft.py`; `ruby -e 'require "yaml"; YAML.load_file(".github/workflows/release.yml")'`; `env WASM_LD=/opt/homebrew/opt/llvm@18/bin/wasm-ld ./scripts/pre-release-check.sh` |
| 2026-12-19 | árbol local después de `49f5ca4` | macOS ARM64 + WASM | PASS: gate integral 311/311 E2E, workspace, Clippy estricto, RustSec sin findings (165 dependencias), cleanup instrumentado, build ARM64 y WASM smoke. Después, fixture 94 se amplió con genéricos anidados; E2E 311/311 y WASM smoke se repitieron y pasaron. Literales explícitos cubren struct, class y argumentos genéricos anidados; negativos 144–146 verifican conflicto, aridad y `Copy`. | `env WASM_LD=/opt/homebrew/opt/llvm@18/bin/wasm-ld ./scripts/pre-release-check.sh`; `./scripts/test-by.sh ./target/release/by`; `env WASM_LD=/opt/homebrew/opt/llvm@18/bin/wasm-ld bash scripts/test-wasm.sh` |
| 2026-12-19 | bundle local de `eb7591a` | macOS ARM64 | PASS: instalador POSIX desde un bundle real de 42 MB, con `HOME`/prefijo aislados y transporte local sustituido; SHA-256 `dad5a07d16bb6f23178ee3c2a069dd5582e73f980a1d2cd710fb6e0a166644ec`. Binario confirmado Mach-O ARM64 y `codesign --verify --strict` pasó. `--version`, hello, fixture 93 y std/math pasaron desde el prefijo instalado. No es verificación de descarga/release publicado. | `BY_TARGETS=aarch64-apple-darwin BY_DIST_DIR=/private/tmp/byle-arm64-install-test ./scripts/build-release.sh`; `scripts/install.sh` con `BY_PREFIX` y transporte local; smoke del binario instalado |
| 2026-12-19 | árbol de trabajo después de `bd76051` | macOS ARM64 + WASM | PASS: E2E 307/307 y WASM smoke; fixture 92 y WASM prueban dos parámetros de método inferidos de forma independiente; fixture 143 verifica conflicto. El workspace, Clippy y gate integral pasaron en el commit anterior, que no tenía estos cambios de pruebas. | `./scripts/test-by.sh ./target/release/by`; `env WASM_LD=/opt/homebrew/opt/llvm@18/bin/wasm-ld bash scripts/test-wasm.sh` |
| 2026-12-19 | `440bdda` | macOS ARM64 + WASM | Gate integral PASS: workspace tests, Clippy estricto, RustSec sin findings (165 dependencias), E2E 306/306, cleanup instrumentado, build ARM64 y WASM smoke. Fixture 93 y negativos 141/142 cubren genéricos combinados. Avisos: Homebrew `libunwind`; allocator con objetos macOS 27.3 enlazados para target 27.0. | `env WASM_LD=/opt/homebrew/opt/llvm@18/bin/wasm-ld ./scripts/pre-release-check.sh` |
| 2026-12-19 | cambios locales después de `5003c8b` | WASM (Node.js) | PASS: smoke completo; método genérico ejecutado con `i32`, `i64` y `[i32]`, `main` devolvió 20 y el trap de `unwrap(none)` siguió ocurriendo. Falta consolidar y subir la prueba/documentación. | `env WASM_LD=/opt/homebrew/opt/llvm@18/bin/wasm-ld bash scripts/test-wasm.sh` |
| 2026-12-19 | `daa7fbe` | macOS ARM64 | PASS: workspace tests, semantic 72, MIR 32, E2E 304/304, Clippy estricto, formato y enlaces de 254 documentos. Fixture 92 ejecuta especializaciones `i32`, `i64` y `[i32]`; negativos 139/140 verifican inferencia y `Copy`. WASM específico para métodos genéricos aún no verificado. | `cargo test --workspace --locked`; `cargo clippy --workspace --locked -- -D warnings`; `./scripts/test-by.sh ./target/release/by`; `cargo fmt --all -- --check`; `python3 scripts/check-markdown-links.py` |
| 2026-12-18 | árbol de trabajo revisado | macOS ARM64 + WASM smoke | Gate completo: PASS. 301 E2E, cleanup instrumentado, build ARM64, workspace, Clippy estricto, auditoría de 165 dependencias y WASM smoke pasaron. Dos bundles aislados coincidieron (`ca1d9d8bb741549fa6627deeb7124ab477053ec72f0d88db43103d73f01eddd6`); el bundle extraído pasó versión, hello, dispatch de contrato y std/math. Falta validar instalación en un entorno macOS limpio. | `WASM_LD=/opt/homebrew/opt/llvm@18/bin/wasm-ld ./scripts/pre-release-check.sh`; `cargo audit` (165 dependencias, sin findings; acceso de red requerido); `BY_TARGETS=aarch64-apple-darwin ./scripts/build-release.sh` dos veces. Avisos: Homebrew `libunwind`; allocator enlazó objetos etiquetados macOS 27.3 con target 27.0. `MACOSX_DEPLOYMENT_TARGET=27.0` no se pudo probar porque `xcrun` no encuentra el SDK `MacOSX.sdk`; el host indica macOS 27.0.1. |
