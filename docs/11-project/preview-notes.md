# Byle 0.x Preview — notas de versión (borrador)

> Estado: borrador interno para `v0.9.3`. La publicación queda pendiente.
> No usar estas notas para etiquetar un release hasta cerrar
> [`preview-readiness.md`](preview-readiness.md).

## Objetivo y plataforma

Esta preview busca que desarrolladores prueben Byle en macOS ARM64 y reporten
problemas antes de definir estabilidad 1.0. La última validación local registrada
del gate integral pasó workspace tests, Clippy estricto, auditoría RustSec sin
findings en 165 dependencias, limpieza instrumentada, E2E y smoke WASM. Después
se añadieron fixtures de herencia genérica, transferencia de ownership y
cleanup de un struct anidado: el runner E2E pasó 330/330 y el allocator
instrumentado pasó. El commit `454f7e0` pasó GitHub Actions en el run
[`50661100130`](https://github.com/byral-bo/byle/actions/runs/50661100130).
Esto valida ese commit y los jobs configurados, no cada API ni un release
publicado. El bundle ARM64 reconstruido desde `454f7e0` es Mach-O arm64 y su
SHA-256 es
`12e6f0b90631907a6d4c32279588a691401c875c5717cf24ffc0749080b38b66`. La suite
E2E completa pasó 330/330 usando el binario extraído del bundle; esto incluye
el layout instalado con dylibs reubicadas. El bundle aún no procede de un
release publicado ni de una instalación descargada desde GitHub Releases.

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

- La herencia genérica está soportada solo en formas probadas: padres concretos
  `Parent<i32>`, `Parent<str>` y `Parent<[i32]>` (fixtures 95–97), y bases
  reenviadas `Child<T> :: Parent<T>` y `Child<T> :: Parent<[T]>` (fixtures
  98–100). Estos casos ejercitan construcción, dispatch heredado y cleanup
  instrumentado de valores propietarios, incluyendo el paso de ownership con
  `^value: T` y `super(value)`. No implica soporte completo de genéricos:
  contracts genéricos/declaraciones `contract Name<T>`, todas las combinaciones
  multinivel, ciclos e instanciaciones incompatibles siguen pendientes o
  rechazados. Los genéricos de funciones, métodos y literales tienen cobertura
  separada. Consulta RFC-0006 y la matriz de conformidad para los límites.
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
- La limpieza de agregados anidados tiene una forma adicional verificada en
  macOS: struct dentro de struct, con campos `str` y `[str]`, lectura antes de
  salir del scope y balance de allocations/deallocations instrumentado. Esto
  no demuestra cleanup correcto para cada combinación de structs, clases,
  enums, Options, Result y salidas de control.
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
