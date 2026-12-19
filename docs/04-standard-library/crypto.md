# `std.crypto`

Wrapper de operaciones criptográficas básicas. La presencia de una operación
en el runtime no sustituye pruebas de seguridad, calidad criptográfica,
portabilidad ni manejo de memoria. No usar hashes rápidos como SHA-256 para
almacenar contraseñas; usar un algoritmo dedicado de password hashing cuando
exista un paquete auditado.

## API expuesta por `std/crypto.by`

La clase `Crypto` declara métodos estáticos:

| Método | Firma en el wrapper |
|---|---|
| `sha256(data)` | `(str) -> str` |
| `random_bytes(count)` | `(i32) -> i64` (handle/puntero representado como entero) |
| `free_random_bytes(data)` | `(i64) -> void` |
| `uuid_v4()` | `() -> str` |
| `uuid_parse(text)` | `(str) -> str` |
| `base64_encode(data, len)` | `(i64, i32) -> str` |
| `to_hex(data, len)` | `(i64, i32) -> str` |

Usar los métodos como `Crypto.sha256(...)` según la sintaxis de métodos
estáticos. El wrapper no declara `sha1`, `base64_decode`, ni un valor
`bytes` administrado automáticamente; ejemplos antiguos que usan
`crypto.sha1(...)` o interpretan `random_bytes` como `bytes` no corresponden a
la API actual.

## Estado y precauciones

- `sha256` usa `ring` en todos los targets y está cubierto con vectores `abc` y
  entrada vacía en unit tests; el E2E también valida ambos valores conocidos.
- `random_bytes` usa el mismo CSPRNG del runtime y devuelve un buffer asignado
  con el allocator de Byle; requiere llamar `Crypto.free_random_bytes`. `i64`
  es un handle opaco, no un tipo seguro de bytes, y el llamador debe conservar
  también el tamaño para leerlo con seguridad.
- `uuid_v4` devuelve texto administrado por Byle. `uuid_parse` valida y
  normaliza el UUID a su representación textual canónica; ante una entrada
  inválida devuelve `""` (no un tipo opcional ni un error). Ambos caminos están
  cubiertos por E2E, incluyendo parseo, igualdad y entrada inválida.
- `base64_encode` y `to_hex` aceptan un puntero entero y longitud. El wrapper no
  puede validar que el puntero referencia realmente esa cantidad de bytes; el
  llamador debe respetar el contrato de memoria.
- La validación observada en esta etapa corresponde a macOS ARM; todavía hay
  que compilar y probar el backend `ring` en cada target soportado.

Esta biblioteca no ofrece actualmente HMAC, password hashing, JWT ni cifrado
de alto nivel.
