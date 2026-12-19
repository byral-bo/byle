# Threads

The standard wrapper currently exposes `Thread.spawn`, `Thread.join` and
`Thread.parallel_for`; see the [standard-library contract](../../04-standard-library/thread.md)
for the exact callback ABI and handle ownership rules.

```by
use std.thread.{Thread}

fn double(value: i64) i64:
    return value * 2

fn main() i32:
    task = Thread.spawn(double as ptr, 21)
    if task == 0:
        return 1
    if Thread.join(task) != 42:
        return 2
    return 0
```

Callbacks must accept and return one `i64` and be cast to `ptr`. `join` blocks
and consumes a nonzero handle exactly once. The runtime does not yet provide
scoped threads, cancellation, thread IDs, or panic propagation. `parallel_for`
blocks until the callback has run once for each index in `[start, end)`; it
ignores callback return values.
