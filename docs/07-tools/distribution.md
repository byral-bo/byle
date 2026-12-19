# Distribution — Multi-Platform Install

**Status:** Implemented release workflow; platform coverage is limited to the listed bundles.
**Last reviewed:** 2026-12-07
**Documentaci&oacute;n relacionada:**
- [`docs/10-design/rfc/0002-ui-architecture.md`](../10-design/rfc/0002-ui-architecture.md) — UI framework roadmap
- [`docs/02-getting-started/installation.md`](../02-getting-started/installation.md) — Instalaci&oacute;n desde c&oacute;digo fuente

---

## 1. Objetivo

Distribuir bundles del compilador y módulos estándar por plataforma. No todas
las arquitecturas y sistemas operativos están publicados, y la instalación
desde bundle no elimina las dependencias nativas que requiere el toolchain para
enlazar programas.

- El compilador `by` (o `by.exe`) para su plataforma
- La biblioteca estática de runtime de su plataforma
- Configuraci&oacute;n autom&aacute;tica del PATH

No se requiere Rust para ejecutar `by`; para compilar programas nativos se
requiere un toolchain del sistema compatible.

### 1.1 Plataformas objetivo

| Plataforma | Arquitectura | Triplete LLVM | Bundle |
|------------|-------------|---------------|--------|
| macOS | ARM64 (Apple Silicon) | `aarch64-apple-darwin` | `by-macos-arm64.tar.gz` |
| Linux | ARM64 | `aarch64-unknown-linux-gnu` | `by-linux-arm64.tar.gz` |
| Linux | x86_64 | `x86_64-unknown-linux-gnu` | `by-linux-x64.tar.gz` |
| Windows | x86_64 | `x86_64-pc-windows-msvc` (bundle oficial) | `by-windows-x64.zip` |

---

## 2. Experiencia de instalaci&oacute;n

### 2.1 macOS / Linux

El usuario ejecuta un solo comando:

```bash
curl -fsSL https://raw.githubusercontent.com/byral-bo/byle/main/scripts/install.sh | sh
```

El script `scripts/install.sh`:

1. Detecta SO y arquitectura (`uname -s` + `uname -m`)
   - macOS requiere Apple Silicon; Intel se rechaza con un mensaje explícito.
2. Descarga el bundle correcto desde GitHub Releases
3. Descarga y verifica el checksum SHA-256; rechaza bundles sin checksum válido.
4. Extrae en un directorio temporal privado creado con `mktemp`.
5. Instala bajo `BY_PREFIX`, o elige `/usr/local` si está disponible y `~/.by`
   en caso contrario.
6. Copia el binario, runtime estático si está presente, `std/` y dylibs
   incluidos. En macOS firma ad-hoc y configura las rutas de dylibs; avisa que
   el artefacto no está notarizado y que se elimina quarantine para ejecutarlo.
7. Intenta configurar PATH mediante `/etc/paths.d`; usa un archivo de shell
   como alternativa.

El instalador reemplaza archivos existentes sin preguntar. Usa `BY_VERSION`
para elegir versión y `BY_PREFIX` para elegir el directorio de instalación.

### 2.2 Windows

El usuario ejecuta en PowerShell:

```powershell
iwr -Uri "https://raw.githubusercontent.com/byral-bo/byle/main/scripts/install.ps1" | iex
```

El script:

1. Detecta arquitectura x64 (Windows ARM64 no está soportado por este instalador)
2. Descarga el ZIP correcto desde GitHub Releases
3. Descarga y verifica el checksum SHA-256 del ZIP.
4. Instala `by.exe`, el runtime MSVC cuando está en el bundle y `std/` bajo el
   prefijo (`BY_PREFIX` o `-Prefix`; por defecto `%USERPROFILE%\.by`).
5. Agrega `bin` al PATH del usuario y comprueba `by.exe --version`.

### 2.3 Descarga directa (avanzado)

Usuarios avanzados pueden descargar manualmente desde GitHub Releases:

Consulta [GitHub Releases](https://github.com/byral-bo/byle/releases) para
descargar el bundle y su checksum. Verifícalo antes de extraerlo.

---

## 3. Estructura de los bundles

### 3.1 macOS / Linux (.tar.gz)

```
by-macos-arm64.tar.gz
  by                    # Binario compilado (executable)
  libbyc_runtime.a      # Runtime est&aacute;tico
  std/                   # Módulos estándar .by
  lib/                   # dylibs macOS, cuando aplican
  LICENSE               # Licencia MIT
```

El tarball conserva `by` y `lib/` como hermanos, así que las dylibs del bundle
usan `@executable_path/lib/<nombre>`. Al instalar, `install.sh` mueve el
ejecutable a `bin/by` y reescribe la ruta a `@executable_path/../lib/<nombre>`.
El smoke test debe probar tanto el archivo extraído sin reubicar como la
instalación, ya que cada disposición requiere una ruta relativa distinta.

### 3.2 Windows (.zip)

```
by-windows-x64.zip
  by.exe                # Binario compilado (executable)
  byc_runtime.lib       # Runtime est&aacute;tico MSVC (nombre emitido por el target)
  std/                   # Módulos estándar .by
  LICENSE               # Licencia MIT
```

---

## 4. Instalador POSIX: `scripts/install.sh`

El script acepta `BY_VERSION` (por defecto `latest`) y `BY_PREFIX` (instalación
personalizada). Sin prefijo explícito, selecciona `/usr/local` si puede
escribirlo o usar `sudo -n`; si no, instala en `$HOME/.by`. Comprueba el
checksum antes de extraer, usa un directorio temporal privado y configura PATH
mediante `/etc/paths.d` o el archivo de shell disponible. No pregunta antes de
reemplazar una instalación existente.

```sh
BY_VERSION=v0.9.3 BY_PREFIX="$HOME/.by" \
  sh scripts/install.sh
```

El instalador siempre intenta configurar PATH; `BY_NO_MODIFY_PATH` no está
implementado.

| Variable | Efecto |
|----------|--------|
| `BY_VERSION=v0.9.3` | Instala una versión específica (incluido el prefijo `v`). |
| `BY_PREFIX=/custom/path` | Instala en el prefijo personalizado. |

## 5. Instalador Windows: `scripts/install.ps1`

Acepta `-Version` / `-Prefix`, o las variables `BY_VERSION` / `BY_PREFIX`.
Verifica el checksum, extrae el ZIP en `%TEMP%`, instala el ejecutable, runtime
si está incluido y `std/`, agrega `bin` al PATH de usuario y comprueba la
versión ejecutando el binario. Solo admite Windows x64 en el estado actual.

## 6. Build/Release script: `scripts/build-release.sh`

### 6.1 Cross-compilación

`scripts/build-release.sh` usa `Cargo.lock` y distingue tres casos:

- En el host nativo compila `by` y `byc_runtime`, crea el bundle y verifica su SHA-256.
- En targets no nativos puede compilar el runtime con `cargo-zigbuild`, pero omite el bundle completo porque `by` depende de las librerías LLVM nativas del host.
- Un fallo real de compilación termina el script con error; los targets no instalados se reportan como omitidos.
- El comando termina con error si no produjo ningún bundle; un resultado donde todos los targets se omitieron no cuenta como release generado.
- `scripts/archive_release.py` normaliza orden, timestamps y metadata de propietario de los archivos tar.gz/ZIP, y conserva si un archivo es ejecutable. `scripts/test_archive_release.py`, también ejecutado por la compuerta pre-release, verifica igualdad byte a byte tras cambiar mtimes de entrada. Esto cubre el empaquetado con la misma versión de las herramientas de compresión y los mismos permisos de entrada; no garantiza la reproducibilidad del binario entre toolchains ni entre versiones de zlib.
- `scripts/test_installer.py`, también parte de la compuerta, simula una descarga válida y otra con checksum incorrecto, comprueba instalación con `BY_PREFIX` aislado y protege rutas de sistema no elegidas por el usuario.

La forma recomendada de generar releases completos es el workflow nativo de GitHub Actions (`.github/workflows/release.yml`). El script local se ejecuta así:

```bash
./scripts/build-release.sh
```

`SOURCE_DATE_EPOCH` permite fijar otro timestamp normalizado para todos los
miembros; por defecto se usa `0` para que el resultado no dependa del reloj del
runner.

`BY_TARGETS` permite limitar una ejecución local a una lista separada por
espacios de triples Rust, por ejemplo `BY_TARGETS=aarch64-apple-darwin` para
reconstruir solo el bundle nativo ARM64. Si se omite, se procesa la matriz
completa configurada en el script.

Los bundles contienen el compilador, la biblioteca estática del runtime con el
nombre apropiado al target (`libbyc_runtime.a` en Unix; `byc_runtime.lib` en
Windows MSVC), `LICENSE` y `std/`; macOS puede añadir dylibs en `lib/`. Cada
bundle incluye un checksum `.sha256`.
Los checksums verifican integridad del artefacto descargado; la normalización
de metadata hace reproducible el archivo para bytes de entrada idénticos.

### 6.2 Toolchains necesarias

| Target | Toolchain | Instalación |
|--------|-----------|-------------|
| `aarch64-apple-darwin` | Nativo (macOS ARM64) | — |
| `x86_64-apple-darwin` | Rust target | `rustup target add x86_64-apple-darwin` |
| `x86_64-unknown-linux-gnu` | Rust target + Zig | `rustup target add ...` + `cargo install cargo-zigbuild` + Zig |
| `aarch64-unknown-linux-gnu` | Rust target + Zig | `rustup target add ...` + `cargo install cargo-zigbuild` + Zig |
| `x86_64-pc-windows-gnu` | MinGW GCC + runtime GNU compatible | Solo para builds locales con esa toolchain; desde otro host se rechaza el cross-link |

El bundle oficial de Windows usa MSVC y se construye en el runner Windows
nativo del workflow de release. El target GNU del script local es una ruta
distinta; no genera ni sustituye el bundle oficial MSVC.

---

## 7. Target triples del compilador

El pipeline expone un target explícito y fija el triple/layout del módulo. La
generación de objetos con triple no nativo no basta para probar un ejecutable
cruzado: además hacen falta linker, sysroot, bibliotecas runtime y ABI
compatibles. En macOS ARM64 se verificó el formato de salida de cruces a macOS
x86_64 y Linux x86_64/ARM64, sin ejecutar esos binarios. Windows cruzado se
rechaza si no hay un toolchain/ABI respaldado; los bundles oficiales se
generan y prueban en runners nativos.

### 7.1 Flag `--target` en `by build`

`by build` acepta un target triple explícito:

```bash
by build app.by
by build tests/wasm_smoke.by --target wasm32-unknown-unknown
```

### 7.2 Estado de linkers y runtimes por target

El linker de host selecciona `clang`/`cc` según el sistema anfitrión. Para
WASM se selecciona `WASM_LD` o una variante versionada de `wasm-ld`; esa ruta
se compila, valida y ejecuta en Node mediante `scripts/test-wasm.sh`. Linux
x86_64/ARM64 usa Zig (con `-lunwind`) o un GCC del target; en macOS, `clang`
puede enlazar las arquitecturas Apple compatibles si están disponibles el SDK y
el runtime correcto. Windows GNU/MSVC cruzado desde otro host se rechaza con un
diagnóstico específico. Los cruces verificados aquí solo prueban el formato y
la arquitectura del binario; no reemplazan pruebas en runners nativos.

### 7.3 Búsqueda de runtime

El compilador busca el runtime nativo junto al ejecutable, en su `../lib/`, y
en ubicaciones del workspace/directorio de trabajo. Para WASM busca
`libbyc_runtime_wasm.a` en rutas de runtime WASM del bundle/workspace. Los
bundles de distribución son por plataforma; no incluyen una matriz de runtimes
cruzados.

---

## 8. Estructura de directorios instalada

```
~/.by/                          # (o /usr/local/)
  bin/
    by                          # Compilador
  lib/
    libbyc_runtime.a            # Runtime de la plataforma
  std/
    io.by                       # Módulos estándar importables (`use std.io`)
```

---

## 9. Seguridad

| Medida | Descripción |
|--------|-------------|
| **HTTPS** | Todas las descargas via HTTPS desde GitHub |
| **Checksums** | Cada release incluye SHA-256 del bundle |
| **Firma macOS** | Firma ad-hoc del binario y dylibs cuando aplica; no es Developer ID ni notarización. `install.sh` advierte y elimina quarantine para permitir ejecutar el preview, lo que no equivale a validar la identidad del desarrollador. |
| **Verificación** | `install.sh` exige y verifica el checksum antes de instalar |
| **Minimal** | Solo se descarga lo necesario para la plataforma |

---

## 10. Mantenimiento

### Por release

1. Ejecutar CI para generar los cuatro bundles oficiales (Linux ARM64/x64, macOS ARM64 y Windows x64)
2. Verificar checksums y contenido de cada bundle
3. Subir bundles a GitHub Releases
4. (Opcional) Actualizar install.sh si cambia la URL base

### Nueva plataforma

Para agregar un nuevo target (ej: Linux RISC-V):

1. Agregar el target a `TARGETS` en `build-release.sh`
2. Agregar el triplete al mapa de bundles
3. Agregar detección en `install.sh` y `install.ps1`

---

## 11. Referencias

- [`docs/10-design/rfc/0002-ui-architecture.md`](../10-design/rfc/0002-ui-architecture.md) — UI framework roadmap
- [`docs/02-getting-started/installation.md`](../02-getting-started/installation.md) — Instalación desde fuente
- [`docs/07-tools/compiler-cli.md`](./compiler-cli.md) — CLI del compilador
- [`docs/07-tools/package-manager.md`](./package-manager.md) — Package manager
