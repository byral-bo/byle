# `std.net`

`std.net` currently exposes a small TCP server API:

```by
use std.net.{Tcp}

fn main() i32:
    listener = Tcp.listen(8080)
    if listener < 0:
        return 1
    client = Tcp.accept(listener) # blocks until a client connects
    if client < 0:
        Tcp.close(listener)
        return 2
    request = Tcp.read(client, 4096)
    written = Tcp.write(client, "response", 8)
    Tcp.close(client)
    Tcp.close(listener)
    return 0
```

| Method | Behavior |
|---|---|
| `Tcp.listen(port)` | Bind/listen on the port; returns an opaque `i32` descriptor/handle or `-1`. The current Unix implementation binds all interfaces. |
| `Tcp.accept(handle)` | Blocking accept; returns a client handle or `-1`. |
| `Tcp.read(handle, count)` | Read up to `count` bytes as a string; returns `""` for invalid handles, non-positive counts, EOF or read failure. |
| `Tcp.write(handle, data, length)` | Write up to `length` bytes from `data`; returns bytes written or `-1`. |
| `Tcp.close(handle)` | Close/remove a handle; returns `0` on success and `-1` for an invalid/closed handle. |

Descriptors are opaque and their numeric meaning differs by platform. `accept`
blocks, and the current module has no client-connect, bound-port lookup, timeout,
or nonblocking APIs. In particular, port `0` can request an ephemeral listener
but the API cannot report which port was assigned. Treat the current module as
an experimental server primitive, not a complete networking library.

[`tests/std_net.by`](../../tests/std_net.by) covers invalid descriptors and
argument boundaries, including rejection of close on an invalid descriptor. A local ephemeral bind/close was also exercised on macOS;
the repository sandbox denies local socket creation, so that assertion is
conditionally skipped there.
