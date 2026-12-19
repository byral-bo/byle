# Punteros crudos

`ptr` representa una dirección cruda para interoperabilidad y operaciones de
bajo nivel. Es un valor `Copy`; no tiene seguimiento de ownership ni
comprobación automática de límites o lifetime. Su uso requiere que el programa
garantice por su cuenta que cada dirección sea válida.

El literal `null` representa un puntero nulo y solo es compatible con `ptr`.
No lo confundas con `none`, que expresa ausencia en un tipo opcional (`T?`).

```by
empty: ptr = null
address: ptr = some_value as ptr
```

## Interoperabilidad

Las declaraciones `extern` permiten describir funciones del runtime o de una
ABI externa. El contrato de cada función — tipos, ownership, validez de
direcciones y tamaños de buffer — debe respetarse en el llamador.

```by
extern fn by_alloc(size: i64) ptr
extern fn by_free(address: ptr) i32
extern fn by_ptr_read_i32(address: ptr) i32
extern fn by_ptr_write_i32(address: ptr, value: i32)

buffer: ptr = by_alloc(4)
by_ptr_write_i32(buffer, 42)
value: i32 = by_ptr_read_i32(buffer)
by_free(buffer)
```

El ejemplo muestra el contrato de las funciones usadas, no una garantía de
que cualquier operación externa sea segura. No uses `buffer` después de
liberarlo ni pases direcciones inválidas a una función que las desreferencie.

## Conversión y aritmética

`as ptr` permite convertir un valor compatible con una dirección al tipo de
puntero. El cast no valida que la dirección resultante exista ni que esté
alineada. Los literales numéricos admitidos no incluyen separadores `_`:

```by
register: ptr = 0xFF000000 as ptr
```

El checker conserva la procedencia de un borrow a través del cast: no permite
retornar `value as ptr`, guardarlo en una variable ni pasarlo a una función
Byle que recibe `ptr`. Un cast explícito pasado a un parámetro `ptr` de una
función `extern` cruza la frontera FFI; el compilador no conoce si esa función
retiene la dirección, por lo que el llamador debe asegurar que la memoria siga
válida durante todo el uso externo. El fixture 78 ejecuta el caso síncrono con
`by_strlen`; los negativos 95–102 fijan los rechazos de retorno, almacenamiento
local/en colección y escapes hacia funciones Byle o agregados.

La aritmética de punteros y los casts entre punteros e enteros dependen del
backend/target; no deben tratarse como operaciones portables entre targets sin
una prueba específica. Para código FFI, prefiere las funciones del runtime con
contratos de longitud explícitos.

## Bloques `unsafe`

`unsafe:` marca una región donde el autor asume las obligaciones de seguridad
de las operaciones de bajo nivel. No añade comprobaciones ni vuelve válida
una dirección incorrecta:

```by
unsafe:
    buffer: ptr = by_alloc(4)
    by_ptr_write_i32(buffer, 42)
    by_free(buffer)
```

La semántica de punteros, FFI y `unsafe` sigue teniendo áreas pendientes de
cobertura por target. Consulta [la ABI FFI](../ffi/abi.md) y la matriz de
evidencia en [`tests/SYNTAX_CHECKLIST.md`](../../../tests/SYNTAX_CHECKLIST.md)
antes de depender de una operación no cubierta.
