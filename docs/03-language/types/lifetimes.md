# Lifetimes y duración de préstamos

Byle no expone anotaciones de lifetime como `'a` en su sintaxis. Eso no basta
para afirmar que todos los patrones de referencia estén aceptados o que el
análisis de préstamos garantice seguridad completa: las reglas efectivas
dependen del checker y de los casos cubiertos por pruebas.

```by
fn read(value: &str):
    println(value)
```

El ejemplo ilustra un parámetro prestado. Por seguridad, una función no puede
declarar un retorno `&T`: Byle todavía no ata el lifetime del resultado a un
parámetro ni propaga la procedencia del préstamo. El checker lo rechaza con
`functions cannot return borrowed references yet`. Para devolver texto,
produce un valor propio mediante `clone()` y declara retorno `str`:

```by
fn duplicate(value: &str) str:
    return value.clone()
```

El checker también rechaza tipos con referencias en campos de structs/clases,
payloads de enums, propiedades, retornos de contratos y anotaciones de
variables; asignar una referencia explícita o guardarla en una colección
tampoco está permitido. El checker conserva procedencia prestada en parámetros
`&T` y aliases locales, por lo que tampoco permite devolver un parámetro
prestado o reasignarlo a una variable propia y retornarlo. Las regresiones
`tests/negative/37_borrowed_local_storage.by`,
`tests/negative/38_borrowed_field_storage.by` y
`tests/negative/39_borrowed_value_reassigned_as_owned.by` cubren almacenamiento
local (incluidos resultados de `match`), reasignaciones, retornos como valores
propios, campos, payloads de enum y retornos de contracts. Los argumentos
prestados tampoco pueden pasar a parámetros propios ni a llamadas conocidas
por almacenar valores (constructores y mutadores de colecciones); las funciones
receptoras deben declarar `&T` y cumplir las mismas reglas. La regresión
`tests/negative/40_borrowed_argument_aggregate_escape.by` cubre un constructor
de clase y la inserción en una lista. Las llamadas a `extern fn` rechazan
argumentos prestados directos porque el cuerpo FFI no se puede auditar desde
Byle (`tests/negative/44_borrowed_argument_extern.by`). La excepción explícita
`borrow as ptr` hacia un parámetro `ptr` de `extern` cruza la frontera FFI: los
fixtures `tests/syntax/78_borrowed_pointer_ffi_boundary.by` y
`tests/negative/95_borrowed_value_cast_return.by`–
`tests/negative/102_nested_borrowed_pointer_escape.by` prueban el uso
síncrono y los escapes que el compilador sí puede rechazar. El código externo
puede conservar el puntero; su validez y duración quedan a cargo del llamador.
Las pruebas 98–100 también bloquean almacenar el puntero crudo en una lista,
devolverlo dentro de un struct o escribirlo en un campo de clase. La llamada
diferida tampoco puede cruzar a una función Byle sin contrato no-escape
(fixture 101). Una llamada con efecto escapante también se rechaza aunque esté anidada como argumento de otra llamada (fixture 102).
Esto es una barrera conservadora en los casos reconocidos, no una prueba de
seguridad completa: escapes indirectos mediante aliases de módulos, funciones
indirectas, valores de puntero crudo guardados antes del cast u otras llamadas
no modeladas todavía requieren análisis y pruebas dedicados.
Un método con firma/clase resuelta se comprueba con sus parámetros y cuerpo;
una llamada a método no resuelto que recibe un préstamo se rechaza por no tener
contrato no-escape. `tests/negative/42_borrowed_argument_unknown_method.by`
protege esta regla. Fixture 43 confirma que un método conocido no puede guardar
su parámetro prestado en un campo. Las excepciones de builtins observadores son
puntuales; las llamadas FFI que necesitan retener datos requieren ownership
explícito (por ejemplo, una clonación) hasta que existan contratos de lifetime
para FFI. Las llamadas a través de módulos también carecen de contratos
explícitos.
El acceso por índice conserva la procedencia para elementos no `Copy` de slices,
listas, arrays y diccionarios. Los resultados no-`Copy` de `get` se tratan como
préstamos del almacenamiento interior incluso si el receptor es propietario.
Fixture 41 rechaza retornar un `str`
indexado u obtenido mediante `get`, mientras
`tests/syntax/43_copy_element_from_borrowed_collection.by` verifica que un
elemento `i32` puede copiarse por índice desde una lista prestada y mediante
`get` desde un diccionario prestado; el E2E comprueba ambos valores (`4242`).
El smoke WASM también comprueba lectura indexada de una lista prestada; no
cubre diccionarios, cuyos helpers no están disponibles en ese runtime.
Otros métodos, aliases de módulo y wrappers de FFI aún no tienen un contrato
general de propagación de préstamos; los tipos genéricos deben declarar
`T: Copy` para retornar un elemento sin ownership.

El análisis rechaza en la misma llamada dos parámetros `^&T` que apuntan al
mismo local, y también una combinación `&T` + `^&T` sobre ese local. Lo
verifican `tests/negative/34_aliasing_two_mutable_borrows.by` y
`tests/negative/35_aliasing_shared_and_mutable_borrow.by`. Dos `&T` del mismo
escalar están cubiertos positivamente en
`tests/syntax/40_string_interpolation_order.by`. `tests/syntax/41_shared_string_borrow.by`
verifica parámetros `&str` con una variable, un literal, dos argumentos
simultáneos y lectura de longitud. Esto no define duraciones entre llamadas ni
aliasing indirecto a través de campos, colecciones o referencias que escapan.

## Contrato por completar

La especificación debe declarar y las pruebas deben confirmar:

- cuándo comienza y termina un préstamo;
- exclusividad de `^&T` frente a `&T` y aliasing;
- propagación segura de procedencia para habilitar retornos prestados (por
  ahora `&T` de retorno se rechaza), y referencias almacenadas en objetos/
  colecciones;
- préstamos a temporales, campos y elementos indexados;
- movimientos, clonación explícita y destrucción;
- diagnósticos para cada programa inválido.

Hasta entonces, considera experimental cualquier patrón de referencia que
escape de la llamada actual. Consulta [ownership](ownership.md) y
[análisis de préstamos](../../06-compiler/borrow-analysis.md); esas páginas deben leerse junto con
las pruebas, no como garantía de memory safety total.
