# `std.thread`

The current wrapper exposes operating-system threads and a blocking parallel
range operation. A callback must have the C-compatible shape
`fn(i64) i64` and be cast to `ptr`:

```by
use std.thread.{Thread}

fn worker(value: i64) i64:
    return value * 2

fn main() i32:
    handle = Thread.spawn(worker as ptr, 21)
    if handle == 0:
        return 1
    result = Thread.join(handle)
    if result != 42:
        return 2
    return 0
```

| API | Contract |
|---|---|
| `Thread.spawn(fn_ptr, arg)` | Spawn a callback with one `i64` argument; return an opaque handle or `0` when the callback pointer is null. |
| `Thread.join(handle)` | Block and return the callback result. Joining consumes the handle; a second/unknown handle returns `0`. A null handle returns `0`. A callback panic is mapped to `0`. |
| `Thread.parallel_for(fn_ptr, start, end)` | Run the callback for each index in `[start, end)` on the runtime worker pool and wait for all work. Null callbacks and empty/reversed ranges return `0`; an overflowing range returns `-1`. Callback return values are ignored. |

The current API does not provide sleep, thread IDs, cancellation, scoped
lifetimes, panic propagation, or a typed function-pointer abstraction. Callback
code must not retain pointers to stack data that may expire before the thread
finishes. See [`tests/std_thread.by`](../../tests/std_thread.by); the runtime
parallel-range test verifies every index executes once.
