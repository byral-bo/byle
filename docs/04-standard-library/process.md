# `std.process`

The current standard wrapper exposes environment-variable access and a low-level
argument-list initializer. It does not currently expose process execution,
working-directory changes, PID lookup, or process exit. Use `std.cli` for
command-line option parsing.

```by
use std.process.{Process}

fn main() i32:
    if not Process.setenv("APP_MODE", "development"):
        return 1
    mode = Process.getenv("APP_MODE")
    if mode != "development":
        return 2
    return 0
```

| API | Behavior |
|---|---|
| `Process.getenv(name)` | Return the environment value, or `""` when the variable is absent or allocation fails. |
| `Process.setenv(name, value)` | Set/overwrite a variable; returns `true` on success and `false` for an invalid name or runtime failure. Names must be non-empty and cannot contain `=`. |
| `Process.init_args(argc, argv)` | Low-level FFI helper that creates a Byle list from `argv[1..argc]`, skips null entries, and copies each non-null argument into runtime-owned memory; returns an opaque pointer to the runtime list. The caller must provide a valid C-compatible array, release each copied string with `by_free`, then release the list with `by_list_free`. There is no ergonomic Byle wrapper for this lifecycle yet. |

Environment changes affect only the running process and its future children;
the E2E test uses a dedicated executable process. See
[`tests/std_process.by`](../../tests/std_process.by). The wrapper does not yet
provide an unset operation or distinguish an absent variable from a present
empty value. The lower-level argv conversion has Rust runtime tests for
skipping `argv[0]`, preserving arguments around a null entry, rejecting a
missing argv array, and freeing copied arguments and the list.
