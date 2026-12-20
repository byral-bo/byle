# Byle 0.x Preview — notas de versión (borrador)

> Estado: borrador interno para `v0.9.3`. La publicación queda pendiente.
> No usar estas notas para etiquetar un release hasta cerrar
> [`preview-readiness.md`](preview-readiness.md).

## Objetivo y plataforma

Esta preview busca que desarrolladores prueben Byle en macOS ARM64 y reporten
problemas antes de definir estabilidad 1.0. El gate local pasó workspace tests,
Clippy estricto, auditoría RustSec sin findings en 165 dependencias, limpieza
instrumentada, E2E 314/314, build ARM64 y WASM smoke. Rust 1.88 pasó el check de
todos los targets/features. GitHub Actions pasó para el commit actual
`27ea9b0` (run
[`50558005633`](https://github.com/byral-bo/byle/actions/runs/50558005633));
todos sus jobs pasaron: MSRV Rust 1.88, ARM Linux, macOS, Ubuntu y validación
del instalador Windows. macOS y ambos jobs Linux ejecutaron formato, tests,
Clippy estricto, build release, smoke, E2E y cleanup instrumentado. El smoke
WASM pasó en macOS y Linux x86_64; RustSec pasó en Linux x86_64. Esto valida el
CI del commit, no cada API ni un release publicado.
El bundle ARM64 reconstruido y extraído se comprobó como Mach-O arm64, con
checksum y firma válidos; pasó `--version`, `examples/hello.by`, los fixtures
43 y 10, `tests/std_math.by` y la suite E2E completa (314/314) usando el binario
extraído. El bundle se produjo desde `af90f16`; `da901b6` solo ajustó casts en
pruebas Rust. Estas comprobaciones no certifican ausencia de bugs ni todas las
APIs. El SHA-256 es
`f544c730738bc570c1b33bcf2ede2619223f41bb20cd6e793e7b0d5656b4de2a`.

La primera línea `0.x` distribuirá únicamente macOS ARM64. Linux y Windows
esperan validación nativa antes de ofrecer bundles. El bundle macOS usa firma
ad-hoc y no tiene notarización Apple; véase la [guía de release](release.md).

## Qué se puede probar

- Compilar y ejecutar archivos `.by` como código nativo.
- Crear proyectos con `by new`, configurar `by.toml` y usar `by check`,
  `by test`, `by build` y `by run`.
- Usar tipos primitivos, funciones, structs, enums, clases, herencia y
  conformidad a contracts con `::`, genéricos en las formas verificadas,
  colecciones, `Option`/`Result`, importación de módulos y operaciones de
  ownership cubiertas por la matriz de sintaxis.
- Importar módulos de `std/`. La suite prueba cada wrapper mediante programas
  E2E, pero la profundidad de casos, errores, límites y cleanup varía; el
  inventario no certifica todas las APIs como completas.

Consulta la [referencia sintáctica](../15-byle-syntax-reference.md) y la
[matriz con evidencia y límites](../../tests/SYNTAX_CHECKLIST.md) para conocer
qué casos concretos están verificados.

## Limitaciones conocidas

- Una clase derivada no genérica admite una base genérica concreta; fixtures
  95–97 cubren `Parent<i32>`, `Parent<str>` y `Parent<[i32]>`, y el allocator
  instrumentado comprueba cleanup de campos heredados propietarios. Bases
  reenviadas desde una clase genérica, contratos genéricos y sus interacciones siguen
  pendientes según RFC-0006. Los genéricos de funciones, métodos de clase y
  literales explícitos cubiertos por sus fixtures son capacidades distintas.
  La sintaxis `Parent<T>` no funcionaba antes de esta migración: el AST
  previo solo guardaba nombres simples.
- `std.bytes.from_hex` y `from_base64` conservan un API legacy que devuelve un
  puntero sin informar su tamaño; no permite una liberación correcta. Usa las
  variantes `*_with_size` y `bytes_free(ptr, size)`.
- No hay upcast implícito de subclase a clase padre. Los valores contract se
  admiten como vistas prestadas dentro del subconjunto probado, con límites de
  almacenamiento, retorno, async y escape.
- Los closures no capturan variables. Async admite cero o un parámetro explícito
  en el subconjunto actual y requiere liberar manualmente handles retenidos.
- El análisis de borrow/ownership es conservador y parcial; no equivale a una
  garantía general de seguridad de memoria para todos los alias, escapes, FFI o
  interacciones de control de flujo.
- La cobertura WASM es un smoke subset, no paridad de API con macOS. Red,
  filesystem, threads y muchas funciones de std no se verifican allí.
- La cobertura de la biblioteca estándar y del gestor de paquetes es desigual.
  Revisa sus límites documentados antes de depender de una API.

Esta preview no promete estabilidad de sintaxis ni compatibilidad binaria. Los
cambios pueden requerir migraciones mientras se recopila evidencia y
retroalimentación.

## Instalación y comandos

Los bundles se publicarán en [GitHub Releases](https://github.com/byral-bo/byle/releases)
cuando el flujo de release pase. Hasta entonces, compila desde fuente siguiendo
[`BUILD.md`](../../BUILD.md). Para crear un programa:

```sh
by new myapp
cd myapp
by add http
by check src/main.by
by test
by run
by build --release
```

Para un archivo individual:

```sh
by check examples/hello.by
by run examples/hello.by
by build examples/hello.by
```

La sintaxis de argumentos y las rutas de entrada pueden variar según si se
trabaja con un proyecto o con un archivo; `by help` muestra los comandos de la
versión instalada.

## Reportar problemas

Abre un issue en [GitHub](https://github.com/byral-bo/byle/issues) con:

- versión de `by` y salida de `by --version`;
- versión de macOS y arquitectura (`uname -m`);
- un ejemplo `.by` mínimo que reproduzca el problema;
- comando ejecutado, salida completa y resultado esperado;
- si afecta compilación nativa, ejecución, `std/`, instalación o WASM.

No incluyas secretos ni datos privados en ejemplos o logs.
