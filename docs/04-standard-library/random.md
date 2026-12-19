# `std.random`

`Random` provides a uniform-in-range integer helper and raw random byte buffers
from the operating-system CSPRNG (through `ring`). Byte buffers are opaque
integer handles and must be manually released with the exact size used to
allocate them.

```by
use std.random.{Random}

fn main() i32:
    roll := Random.int(6)
    if roll < 0 or roll >= 6:
        return 1
    bytes := Random.bytes(16)
    if bytes == 0:
        return 2
    first := Random.byte_at(bytes, 0)
    if first < 0 or first > 255:
        Random.free(bytes, 16)
        return 3
    Random.free(bytes, 16)
    return 0
```

| Method | Signature | Behavior |
|---|---|---|
| `Random.int(max)` | `(i32) -> i32` | Value in `[0, max)`; returns `0` for nonpositive max or entropy/allocation failure. Modulo reduction introduces a small statistical bias. |
| `Random.bytes(count)` | `(i32) -> i64` | Allocates/fills a byte buffer; returns `0` for nonpositive count or failure. |
| `Random.byte_at(buffer, index)` | `(i64, i32) -> i32` | Returns byte 0–255, or `-1` for null/negative index. Caller must ensure index is below the original buffer length. |
| `Random.free(buffer, count)` | `(i64, i32) -> void` | Releases the buffer; pass its original positive size. |

This module does not expose floating-point random values, ranges, shuffle, or
choice. `Random.int` currently uses modulo reduction, so it is not perfectly
uniform for arbitrary bounds. E2E covers boundary behavior, byte access and
manual cleanup in [`tests/std_random.by`](../../tests/std_random.by).
