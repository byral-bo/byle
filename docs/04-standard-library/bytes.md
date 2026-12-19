# `std.bytes`

Wrapper de buffers de bytes, conversiones endian y hex/base64. Los buffers se
representan como punteros/handles `i64`; no son un tipo `bytes` con ownership
automático.

## Funciones del módulo

```by
size: ^i32 = 0
raw = from_hex_with_size("4869", &size)
text = to_hex(raw, size)
first = byte_at_checked(raw, size, 0)
bytes_free(raw, size)
```

El módulo incluye `new`, los accesos legacy `byte_at`/`set_byte`, las variantes
acotadas `byte_at_checked(ptr, size, index)` y
`set_byte_checked(ptr, size, index, value)`, `bytes_free`, `to_hex`,
`to_base64`, los decoders legacy `from_hex`/`from_base64` y las variantes
recomendadas `from_hex_with_size(text, out_size)`/
`from_base64_with_size(text, out_size)`. También ofrece conversiones endian
`to_be_i32`, `to_le_i32`, `to_be_i64`, `to_le_i64`, sus inversas y lecturas
`from_be_i32_at`/`from_be_i64_at`. Para lecturas endian acotadas hay
`read_be_i32_checked`, `read_be_i64_checked`, `read_le_i32_checked` y
`read_le_i64_checked`; reciben tamaño, offset y una referencia de salida.

Los decoders reciben `str` por valor (`from_hex(text)` y
`from_hex_with_size(text, out_size)`; equivalente para Base64). `str` ya es un
handle/puntero en el ABI nativo; pasar `&str` aquí añadiría una indirección que
el wrapper FFI no espera. `out_size` sí es una referencia mutable `^i32` y se
pasa como `&size`.

Los decoders legacy descartan el tamaño de salida y no permiten liberar de
forma segura el puntero. Usa las variantes `_with_size`: escriben el tamaño
exacto en `^i32` y lo dejan en cero si falla la decodificación. Libera el
resultado con `bytes_free(ptr, size)`. Las conversiones enteras reservan 4 u 8
bytes; libera pasando el tamaño correspondiente.

`from_hex` acepta dígitos hexadecimales ASCII separados por whitespace ASCII o
guiones; rechaza otros caracteres y cantidades impares de dígitos.
`from_base64` rechaza entradas inválidas. Ambos decoders devuelven null para
entrada vacía o inválida: el API de puntero no representa buffers vacíos.
Las variantes `*_checked` rechazan tamaño no positivo, índice negativo y
`index >= size`; la lectura devuelve `-1` ante error y la escritura devuelve
`0`/`-1` para éxito/error. El caller todavía debe garantizar que el puntero
corresponde a una asignación legible/escribible de al menos `size` bytes.
Las lecturas endian `*_checked` verifican que los 4 u 8 bytes completos estén
dentro del tamaño declarado, devuelven `0`/`-1` y no alteran la salida si
fallan. Las lecturas endian `_at` siguen sin longitud y no verifican límites;
el caller debe garantizar que hay 4 u 8 bytes desde el offset solicitado.

## `Buffer`

```by
buffer = Buffer.new(32)
buffer.write_be_i32(42)
size: ^i32 = 0
raw = buffer.to_bytes(&size)
buffer.free()
bytes_free(raw, size)
```

`Buffer` ofrece `new`, `free`, `len`, `write_byte`, escrituras endian,
`write_str`, `to_bytes(out_size: ^i32)` y `clear`. La liberación es manual; no
hay garantía de Drop automática. El resultado de `to_bytes` es una copia
independiente que el caller debe liberar con su tamaño.

## Cobertura y límites

[`tests/std_bytes.by`](../../tests/std_bytes.by) cubre round-trips, accesos
acotados e índices límite, conversiones endian, buffer, errores de decoding,
entradas vacías y tamaños de asignación no positivos; ejercita todas las
escrituras públicas de `Buffer`, `clear`, reutilización y liberación. Las
pruebas Rust comprueban
separadores, errores y que no se creen layouts de tamaño cero. `byte_at`/
`set_byte`, las conversiones directas y las lecturas `_at` siguen siendo APIs
crudas; usa las variantes `_checked` para acceso por índice y lecturas endian
por offset cuando se conoce el tamaño. Los punteros aún requieren ownership y
tamaño exactos; hace falta un tipo/handle que gestione ambos para considerar
este módulo plenamente seguro.

Los decoders legacy `from_hex` y `from_base64` descartan el tamaño necesario
para liberar su resultado; evita usarlos y prefiere las variantes
`*_with_size`. No se ejercitan en E2E por no tener una liberación segura del
buffer devuelto.
