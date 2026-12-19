# Release Guide — Byle Distribution

The `0.x` preview release is macOS ARM64 only. This is the target validated for
the first usable preview; Linux and Windows are not published until their own
native validation is complete. The workflow keeps multi-platform jobs for a
later release line and gates `v0.*` tags on the macOS ARM64 job alone.

## Plataformas objetivo

| Bundle | Plataforma | Origen |
|--------|------------|--------|
| `by-macos-arm64.tar.gz` | macOS Apple Silicon | `macos-latest` (CI) o nativo |
| `by-linux-arm64.tar.gz` | Linux ARM64 | `ubuntu-24.04-arm` (CI) |
| `by-linux-x64.tar.gz` | Linux x86_64 | `ubuntu-24.04` (CI) |
| `by-windows-x64.zip` | Windows x86_64 | `windows-2025` (CI) |

For non-`0.x` tags, the CI release workflow builds and publishes all four
listed targets. macOS Intel is not supported; the macOS job verifies that its
runner is Apple Silicon. A `v0.*` tag publishes only `by-macos-arm64`.

Cada bundle contiene:
```
by (o by.exe)
runtime estático de la plataforma (`libbyc_runtime.a` en Unix,
`byc_runtime.lib` en Windows MSVC)
std/                 # módulos de biblioteca estándar .by
lib/                 # dylibs empaquetadas cuando macOS las requiere
LICENSE
```

### Estado de firma macOS

El bundle macOS actual usa firma ad-hoc y **no está firmado con Developer ID ni
notarizado por Apple**. `install.sh` informa esta limitación, elimina el
atributo de quarantine del ejecutable descargado y vuelve a firmar ad-hoc para
que el preview pueda ejecutarse. Esto no verifica la identidad del publicador
ni sustituye Gatekeeper. Descarga solo desde la release oficial y conserva la
verificación SHA-256 del instalador.

Para distribución macOS lista para usuarios se requiere una identidad Apple
Developer ID, hardened runtime, timestamp seguro, notarización con
`notarytool` y validación del ticket en un equipo limpio ([guía oficial de
Apple](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution)).
La clave/certificado debe configurarlo de forma segura la persona que administra
el equipo Apple; no se debe guardar en el repositorio.

---

## Opción A: GitHub Actions (automática, recomendada)

Solo hacer push del tag:

```bash
git tag -a v0.9.3 -m "Byle v0.9.3 Preview"
git push origin v0.9.3
```

Esto dispara `.github/workflows/release.yml` que:
1. Crea o reanuda un release **draft** en GitHub
2. Para `v0.9.3`, compila `by` + `byc_runtime` solo para macOS ARM64
3. Genera los bundles + checksums y verifica cada checksum
4. Extrae cada bundle para probar el compilador,
   `examples/hello.by` y la resolución de `std/` en su layout instalado
5. Sube el asset al draft; el preview solo se publica cuando el build macOS
   ARM64 y su smoke test pasan. Si un job falla, queda como draft y un
   reintento del workflow puede reanudarlo sin exponer una release parcial.
   Si el tag ya corresponde a una release publicada, el workflow la deja intacta.

**No requiere nada local.** Esperar ~30 min a que termine CI.

---

## Opción B: Build local + release CI

Crear y probar el bundle ARM64 localmente antes de subir el tag. Para `v0.9.3`,
CI vuelve a construir y validar únicamente macOS ARM64; no hay otros bundles
que CI deba generar para este preview.

```bash
# 1. Compilar el bundle local (macOS ARM64)
brew install llvm@18
export LLVM_SYS_181_PREFIX=$(brew --prefix llvm@18)
BY_TARGETS=aarch64-apple-darwin ./scripts/build-release.sh

# 2. Push tag → CI prepara el draft del preview ARM64
git tag -a v0.9.3 -m "Byle v0.9.3 Preview"
git push origin v0.9.3
```

---

## Opción C: Build local por plataforma

```bash
# Compila el bundle nativo; compila runtimes cruzados si cargo-zigbuild está
# configurado, pero no produce compiladores/bundles completos no nativos.
./scripts/build-release.sh
```

Los bundles oficiales para Linux y Windows se generan en los runners nativos
del workflow de release. Instalar targets de Rust no proporciona por sí solo
los linkers, sysroots y runtimes requeridos para cross-link.

---

## Script de build local

```bash
./scripts/build-release.sh
```

Variables de entorno:

| Variable | Default | Descripción |
|----------|---------|-------------|
| `BY_VERSION` | (de Cargo.toml) | Versión para nombrar bundles |
| `CARGO_PROFILE` | `release` | Perfil de compilación |
| `BY_DIST_DIR` | `dist/` | Directorio de salida para bundles y checksums |
| `BY_TARGETS` | Matriz completa del script | Lista separada por espacios de targets Rust que se intentarán compilar |
| `SOURCE_DATE_EPOCH` | `0` | Timestamp Unix normalizado para metadata del archivo |

Solo compila targets con el toolchain instalado y omite los que faltan. El
comando falla si no pudo generar ningún bundle, para que un release totalmente
omitido no aparezca como exitoso.

---

## Verificar bundles localmente

```bash
# Probar primero el bundle tal como se distribuye (by y lib/ como hermanos)
repo_root="$(pwd)"
bundle_root="$(mktemp -d "${TMPDIR:-/tmp}/byle-bundle.XXXXXX")"
tar xzf dist/by-macos-arm64.tar.gz -C "$bundle_root"
(cd "$bundle_root" && ./by --version)
(cd "$bundle_root" && ./by run "$repo_root/examples/hello.by")
(cd "$bundle_root" && ./by run "$repo_root/tests/fixtures/installed_std.by")
```

---

## Scripts de instalación

| Script | Plataforma | Comando |
|--------|------------|---------|
| `install.sh` | macOS / Linux | `curl -fsSL https://raw.githubusercontent.com/byral-bo/byle/main/scripts/install.sh \| sh` |
| `install.ps1` | Windows | `iwr -Uri "https://raw.githubusercontent.com/byral-bo/byle/main/scripts/install.ps1" \| iex` |

Ambos scripts:
1. Detectan SO + arquitectura automáticamente
2. Descargan el bundle correcto desde GitHub Releases
3. Verifican checksum SHA-256
4. Instalan el ejecutable, runtime estático y `std/`
5. Configuran PATH automáticamente

---

## Notas técnicas

### Linker por plataforma

El linker del host usa `clang`/`cc`; para cross-link Linux se usa Zig o un GCC
específico del target, y macOS permite seleccionar `-arch` desde un host macOS.
El runtime debe existir para el triple solicitado; no se sustituye por el
archive del host cuando los formatos/ABI difieren. Windows GNU cruzado desde
macOS/Linux se rechaza con un mensaje explícito porque requiere MinGW GCC y su
unwinder. Estos builds cruzados producen artefactos, pero no prueban ejecución
ni compatibilidad en el sistema destino: la CI nativa sigue siendo la fuente
de validación de release.

### Windows + LLVM 18

GitHub Actions `windows-2025` tiene LLVM 20 pre-instalado, pero inkwell requiere LLVM 18.
El workflow descarga el zip portable de LLVM 18.1.8 y lo extrae (más confiable que el installer MSI).

### Checksums

Cada bundle tiene su SHA-256 (`bundle.tar.gz.sha256`). `install.sh` verifica automáticamente.

### Directorio de instalación

```
~/.by/                       # (o /usr/local/)
  bin/by                     # Compilador
  lib/libbyc_runtime.a       # Runtime estático (Windows usa byc_runtime.lib)
  std/                       # Módulos estándar Byle
  lib/*.dylib                # Dependencias dinámicas macOS, si aplican
```

En el bundle descargable (estructura plana), `by` busca las dylibs mediante
`@executable_path/lib/`. Tras instalarlo como `bin/by`, el instalador lo cambia
a `@executable_path/../lib/` y vuelve a firmar el ejecutable.

El linker `by` busca el runtime nativo junto al ejecutable, en `../lib/`, en
el workspace y en rutas relativas al directorio de trabajo. Para WASM usa la
biblioteca `libbyc_runtime_wasm.a` en rutas propias del target.
