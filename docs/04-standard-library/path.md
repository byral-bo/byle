# `std.path`

`Path` wraps an allocated Rust `PathBuf` behind an integer handle. Every handle
returned by `Path.new` or `Path.join` must be released with `Path.free`.
Component methods return strings; path separators and normalization follow the
host platform's `PathBuf` behavior.

```by
use std.path.{Path}

fn main() i32:
    base := Path.new("alpha/beta")
    child := Path.join(base, "file.by")
    if Path.basename(base) != "beta":
        return 1
    if Path.to_str(child) != "alpha/beta/file.by":
        return 2
    Path.free(child)
    Path.free(base)
    return 0
```

| Method | Signature | Behavior |
|---|---|---|
| `Path.new(path)` | `(&str) -> i64` | Allocate a path handle. |
| `Path.dirname(handle)` | `(i64) -> str` | Parent path, or empty text if absent. |
| `Path.basename(handle)` | `(i64) -> str` | Final component, or empty text if absent. |
| `Path.extension(handle)` | `(i64) -> str` | Extension without the leading dot, or empty text. |
| `Path.join(handle, component)` | `(i64, &str) -> i64` | Allocate a new joined handle; does not consume the original. |
| `Path.to_str(handle)` | `(i64) -> str` | Render the path using host conventions. |
| `Path.free(handle)` | `(i64) -> void` | Release the handle. Passing zero is a no-op in the runtime. |

Except for `free(0)` and `join(0, component)`, which are handled explicitly,
all methods require a live handle. Do not pass a freed handle or use the null
results of component functions as ordinary strings. The E2E also covers an
empty path, a dotfile (no extension), a multi-suffix name (last suffix only),
and verifies that `join` leaves its input handle usable.

The wrapper does not currently expose `exists`, `is_file`, `is_dir`, `stem`,
variadic joins, or a `Path` value type. Coverage:
[`tests/std_path.by`](../../tests/std_path.by).
