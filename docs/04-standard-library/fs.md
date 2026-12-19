# `std.fs`

The current module exports static methods on `Fs`. Operations return booleans
or integer values; they do not currently return `Result` values, and methods
such as recursive directory operations, append, and byte-file helpers from
older drafts are not present.

```by
use std.fs.{Fs}

fn main() i32:
    root := "target/byle-fs-example"
    file := "target/byle-fs-example/data.txt"
    if not Fs.create_dir(root):
        return 1
    if not Fs.write(file, "hello"):
        return 2
    if not Fs.exists(file) or not Fs.is_file(file):
        return 3
    if Fs.size(file) != 5:
        return 4
    if not Fs.remove(file) or not Fs.remove_dir(root):
        return 5
    return 0
```

## Current API

| Method | Signature | Return / failure behavior |
|---|---|---|
| `Fs.exists(path)` | `(path: &str) -> bool` | False when absent or inaccessible. |
| `Fs.is_dir(path)` | `(path: &str) -> bool` | False when not a directory or inaccessible. |
| `Fs.is_file(path)` | `(path: &str) -> bool` | False when not a file or inaccessible. |
| `Fs.size(path)` | `(path: &str) -> i64` | Runtime-specific error sentinel on failure. |
| `Fs.copy(src, dst)` | `(&str, &str) -> bool` | True on success. |
| `Fs.remove(path)` | `(&str) -> bool` | True on success. |
| `Fs.create_dir(path)` | `(&str) -> bool` | Creates one directory; does not promise recursive creation. |
| `Fs.remove_dir(path)` | `(&str) -> bool` | Removes one empty directory. |
| `Fs.rename(src, dst)` | `(&str, &str) -> bool` | True on success. |
| `Fs.read(path)` | `(&str) -> str` | Reads UTF-8 text; returns an empty string if the runtime cannot read the path, so an empty file and a read failure are not distinguishable. |
| `Fs.write(path, data)` | `(&str, &str) -> bool` | True on success. |
| `Fs.list(path)` / `Fs.list_dir(path)` | `(&str) -> i64` | Entry count, or negative sentinel on failure; does not return entry names. |

`Fs.read` calls the runtime pointer ABI directly and converts a null return to
an empty string. The filesystem E2E covers create, write, read, existence/type
checks, size, copy, listing, rename and deletion. It also checks error
sentinels for missing paths, failed copy/rename/remove/write, and refusal to
remove a non-empty directory. See
[`tests/std_fs_path.by`](../../tests/std_fs_path.by) and
[`crates/byc_runtime/src/platform.rs`](../../crates/byc_runtime/src/platform.rs).
