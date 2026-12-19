# Task

`std.task` provides explicit release for task handles that outlive a direct
`await` expression or are intentionally detached.

```by
use std.task.{Task}

handle = async: do_work()
Task.release(handle)
```

`Task.release(handle)` returns `true` only the first time a live handle is
released. It is safe to call again and returns `false`. A released handle can
no longer be awaited; `by_await_task` returns `0` for an unknown or released
handle. Releasing while the worker is active drops the registry's reference;
the worker retains its state until it completes, but its result is discarded.
`Task.yield_now()` is a cooperative hint backed by `std::thread::yield_now`; it
does not guarantee that a particular task will run next.

An `await` applied directly to an async function call, async expression or
async block releases that temporary handle after collecting its result. A
handle saved in a variable is not automatically released when it leaves scope:
the language does not yet have a dedicated linear `Task<T>` type or ownership
tracking for task handles, so call `Task.release` when the result will not be
awaited. Do not release a handle before the last `await` that needs its result.

Async is experimental; this wrapper does not establish safe transfer of
borrowed or owning values across threads. See the [runtime scheduler](../05-runtime/scheduler.md)
and [async/await status](../03-language/concurrency/async-await.md).
