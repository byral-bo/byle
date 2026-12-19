# Standard Library

> Built-in modules available to all Byle programs without installation.
> Import with `use std.<module>`.

> **Estado:** este índice es un inventario de módulos, no una certificación de
> que todas las APIs estén completas o probadas exhaustivamente. Cada uno de
> los 21 módulos `.by` tiene un programa E2E dedicado bajo `tests/`; además,
> `scripts/test-by.sh` compila todos los wrappers. Esas suites cubren rutas
> representativas, con profundidad desigual: algunas funciones, plataformas,
> errores, límites y liberación de recursos aún necesitan más pruebas. `result`
> es una marca de compatibilidad; sus tipos y constructores son intrínsecos del
> lenguaje y no tienen wrapper propio. Consultar
> [la matriz de conformidad](../../tests/SYNTAX_CHECKLIST.md) para los límites
> conocidos. La presencia de un módulo o una prueba no significa que toda su API
> esté lista para producción.

## Modules

| Module | Import | Description |
|--------|--------|-------------|
| `result` | No import required | Compatibility marker only; `T?`, `T!`, `some/none`, and `ok/error` are language intrinsics, not a standard-library API. See [`result.md`](result.md) for current limits. |
| `json` | `use std.json.{Json}` | Parses, serializes, traverses and reads arbitrary JSON values; no mutation or class serialization yet; see [`json.md`](json.md) |
| `time` | `use std.time.{Date, Time, Datetime, Duration}` | Static wrappers over packed date/time values and epoch-millisecond datetimes; see [`time.md`](time.md) |
| `fs` | `use std.fs.{Fs}` | Static filesystem wrappers for reading, writing, metadata and file operations; see [`fs.md`](fs.md) |
| `path` | `use std.path.{Path}` | PathBuf handles: dirname, basename, extension, join |
| `str` | `use std.str.{Str}` | String helpers exposed by the `Str` class |
| `math` | `use std.math.{Math}` | Integer power, percentages and fixed-point decimal helpers; see [`math.md`](math.md) |
| `io` | `use std.io.{Io}` | Console and descriptor I/O; Unix-like targets only for file descriptors, see [`io.md`](io.md) |
| `net` | `use std.net.{Tcp}` | Experimental TCP server primitives; see [`net.md`](net.md) for limits and ownership caveats |
| `random` | `use std.random.{Random}` | Integer samples and CSPRNG byte buffers with explicit cleanup |
| `regex` | `use std.regex.{Regex}` | Compile/match/find/replace; opaque handles require explicit `free` |
| `thread` | `use std.thread.{Thread}` | OS thread spawn/join and parallel range; see [`thread.md`](thread.md) for callback and handle rules |
| `task` | `use std.task.{Task}` | Async task-handle release and cooperative yield; lifecycle and limits are documented in [`task.md`](task.md) |
| `sync` | `use std.sync.{Mutex, AtomicI64, AtomicBool, Channel}` | Synchronization primitives |
| `crypto` | `use std.crypto.{Crypto}` | SHA-256, base64, UUID and explicit-lifetime random buffers |
| `process` | `use std.process.{Process}` | Environment-variable access and low-level argv conversion; not general process execution |
| `testing` | `use std.testing.{Assert}` | Runtime assertions: `true`, `eq`, `ne`, `str_eq`; not a test discovery/framework API, see [`testing.md`](testing.md) |
| `log` | `use std.log.{Log, LOG_DEBUG, LOG_INFO, LOG_WARN, LOG_ERROR}` | Basic stderr/file logger with level filtering and global output; not structured, see [`log.md`](log.md) |
| `cli` | `use std.cli.{Cli}` | Command-line argument parsing |
| `csv` | `use std.csv.{Csv}` | CSV parsing and serialization |
| `url` | `use std.url.{Url}` | URL parsing, building and query access |
| `bytes` | `use std.bytes` | Hex/base64 encoding, endian conversion, binary buffer |

## Conventions

- Import forms vary by module; many current wrappers export final classes with static methods, e.g. `use std.math.{Math}` then `Math.pow(a, b)`.
- snake_case everywhere: functions, types, methods, variables
- The wrappers do not yet consistently expose errors as `T!` or optional results as `T?`; check each module's actual contract.
- String parameters use `&str` (borrow) to avoid ownership transfer
