# C Interop

> Llamar functions C from Byle using `extern fn` y `@link`.

## Declaration

```by
@link "c" # linkear with libc
extern fn strlen(s: ptr) i32
extern fn malloc(size: i64) ptr
extern fn free(address: ptr)

fn main() i32:
 s: ptr = "hello" as ptr
 n: i32 = strlen(s)
 println(n.to_str()) # 5
 0
```

## Typis equivalentes

| C | Byle |
|---|------|
| `int` | `i32` |
| `long` | `i64` |
| `float` | `f32` |
| `double` | `f64` |
| `char*` | `ptr` |
| `void*` | `ptr` |
| `size_t` | `i64` |
| `int32_t` | `i32` |
| `int64_t` | `i64` |

## Linkear libraries

```by
@link "m" # libm (math)
extern fn sqrt(x: f64) f64

@link "curl" # libcurl
extern fn curl_easy_init() ptr
```

## Bloques `unsafe`

`unsafe:` existe sintácticamente, pero el checker no exige que las llamadas
`extern fn` ni las operaciones con `ptr` estén dentro de ese bloque. Por eso,
el bloque no agrega actualmente una garantía de seguridad ni sustituye la
revisión del contrato de la función externa y de la validez del puntero.
La ABI y el estado de enforcement están descritos en [`abi.md`](abi.md).

```by
unsafe:
 buf: ptr = malloc(1024)
 # El autor asume la validez, alineación y duración de buf.
 free(buf)
```

## See also

- `abi.md` — ABI y calling convention
- `native-libraries.md` — Linkear libraries nativas
