# Runtime de Byle

El runtime Rust implementa las funciones nativas enlazadas por programas Byle.
El inventario autoritativo de módulos y símbolos exportados es
[`crates/byc_runtime/src/lib.rs`](../../crates/byc_runtime/src/lib.rs); esta
página resume los 33 módulos `pub mod` de ese crate. La presencia de un módulo
no implica cobertura completa ni paridad entre plataformas: consulta
[`tests/SYNTAX_CHECKLIST.md`](../../tests/SYNTAX_CHECKLIST.md).

## Documentación

| Tema | Documento |
|---|---|
| Asignación y liberación de memoria | [memory.md](memory.md), [allocator.md](allocator.md) |
| Tasks async y ciclo de vida de handles | [scheduler.md](scheduler.md) |
| Inicio del runtime | [startup.md](startup.md) |
| Panic | [panic.md](panic.md) |
| Abstracciones por plataforma | [platform.md](platform.md) |

## Módulos compilados

| Módulo Rust | Responsabilidad principal |
|---|---|
| `assert` | Aserciones del runtime |
| `async_` | Pool de workers, spawn, await y release de tasks |
| `big_int` | Operaciones de enteros grandes |
| `bytes` | Buffers binarios y codificación hexadecimal/base64 |
| `channel` | Canales entre threads |
| `cli` | Parseo de argumentos de línea de comandos |
| `crypto` | Hash y generación de bytes aleatorios |
| `csv` | Parseo y serialización CSV |
| `date`, `datetime`, `duration` | Fechas, horas, datetimes y duraciones |
| `decimal` | Conversión y operaciones decimales |
| `deque`, `linked_list`, `list`, `queue`, `set`, `stack` | Colecciones nativas |
| `dict` | Diccionarios y conversión JSON/struct |
| `error` | Tipos y utilidades internas de error |
| `io` | Consola, archivos y tiempo básico |
| `log` | Logging |
| `memory` | Allocator, retain/release y destructores de payloads |
| `net` | TCP, WebSocket y helpers de punteros |
| `panic` | Salida por panic |
| `path_`, `platform` | Rutas y operaciones dependientes del sistema operativo |
| `regex` | Expresiones regulares |
| `string` | Strings, builders y entorno |
| `sync`, `thread` | Primitivas de sincronización y threads |
| `url` | Parseo y composición de URLs |
| `uuid` | Identificadores UUID |

La biblioteca estándar Byle (`std/*.by`) es una capa separada de wrappers; su
inventario y nivel de cobertura están en
[`docs/04-standard-library/README.md`](../04-standard-library/README.md).
