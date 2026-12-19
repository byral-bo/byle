# `std.url`

`std.url` provides URL parsing, construction, component access and percent
encoding on top of Rust's `url` crate. Import the `Url` class explicitly:

```by
use std.url.{Url}

fn main():
    address := Url.parse("https://user:pass@example.com:8443/a?q=hello%20world#top")
    if not address.is_valid():
        return
    println(address.host())
    println(address.query_get("q"))
    address.free()
```

`Url.parse` returns a `Url` value whose `is_valid()` is false if parsing fails.
`Url.new()` creates the default URL `https://localhost/`; it does not create an
empty URL. `Url.from_parts(...)` applies each component setter and returns an
invalid value if any component is rejected. Always check `is_valid()` before
using the value.

## API

| Method | Behavior |
|---|---|
| `Url.parse(text)` | Parse an absolute URL; invalid input produces an invalid handle. |
| `Url.new()` | Create `https://localhost/`. |
| `Url.from_parts(scheme, host, port, path, query)` | Construct from components; invalid components produce an invalid handle. |
| `Url.encode(text)` / `Url.decode(text)` | Percent encode/decode. Encoding escapes every non-alphanumeric byte, including punctuation; this is not URL-component-specific encoding. |
| `.is_valid()` | Whether the handle can be used. |
| `.to_str()` | Canonical full URL; empty string for an invalid handle. |
| `.scheme()`, `.host()`, `.path()`, `.query()`, `.fragment()`, `.userinfo()` | Return the component; empty string when absent or invalid. `query()` is the raw encoded query. |
| `.port()` | Explicit port, or `-1` when absent/invalid. |
| `.query_get(key)` | First matching decoded query value, or empty string when absent/invalid. |
| `.set_scheme/host/port/path/query(...)` | Return `true` on success and `false` on invalid handle/component. A failed setter leaves that component unchanged. |
| `.free()` | Release the handle. Repeated calls are safe; after freeing, `is_valid()` is false and getters return their invalid-handle fallback. |

Strings returned from getters are Byle runtime-owned. The opaque URL handle is
caller-owned and should be freed when no longer needed; the type system does
not yet encode that ownership. The empty-string result from `query_get` cannot
distinguish a missing key from a key whose value is empty.

The functional E2E coverage is [`tests/std_url.by`](../../tests/std_url.by);
it exercises default construction, parsing, component getters/setters,
query access, encoding/decoding, invalid inputs and idempotent release.
