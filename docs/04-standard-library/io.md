# `std.io`

`Io` wraps descriptor-based file I/O. Global `print`, `println` and `input`
remain available directly; the class exposes them as convenience methods too.

```by
use std.io.{Io}

fn main() i32:
    fd = Io.open("data.txt", "w")
    if fd < 0:
        return 1
    Io.write(fd, "hello")
    Io.close(fd)
    return 0
```

| API | Contract |
|---|---|
| `Io.print/println(text)` | Write text to stdout, with/without a newline. |
| `Io.input()` | Read one stdin line. The wrapper currently has no prompt parameter. |
| `Io.open(path, mode)` | Open with `r`, `r+`, `w`, `w+`, `a`, or `a+`; returns descriptor or `-1`. |
| `Io.read(fd, count)` | Read at most `count` bytes; returns an empty string for non-positive counts, EOF or error. |
| `Io.write(fd, text)` | Write the null-terminated string; returns bytes written or `-1`. |
| `Io.close(fd)` | Close the descriptor; returns `0` or `-1`. |
| `Io.sleep(ms)` | Sleep for positive milliseconds; non-positive values are no-ops. |

The Windows descriptor implementation is currently a placeholder and returns
errors; this module is not yet cross-platform functional. The E2E test
[`tests/std_io.by`](../../tests/std_io.by) runs on Unix-like hosts and exercises
redirected stdin, stdout wrappers, write/read at the exact requested byte
count, close, invalid descriptors and cleanup. The runtime allocates one extra
byte for the string terminator.
