# Funciones

## Declaración y retorno

```by
fn add(a: i32, b: i32) i32:
    return a + b

fn greet(name: str):
    print("hello " + name)
```

El tipo de retorno va después de `)`; el parser también acepta `-> Type`.
Funciones sin tipo de retorno retornan `void`. El retorno por última expresión
existe en varias rutas, pero se recomienda `return` hasta completar pruebas de
todos los bloques y expresiones.

## Parámetros

```by
fn view(text: &str):
    print(text)

fn update(text: ^&str):
    text = "updated"

fn connect(host: str, port: i32 = 8080):
    print(host + port.to_str())
```

Los parámetros aceptan anotaciones, valores por defecto y variádicos. Un tipo
`T` sin prefijo se presta por defecto; `&T` expresa préstamo compartido y
`^&T` préstamo mutable. El prefijo `^` antes del nombre solicita transferencia
de ownership:

Un valor por defecto se evalúa al llamar la función, solo si se omite ese
argumento. Puede usar los parámetros anteriores, incluidos defaults que ya se
calcularon en esa llamada; cada expresión se evalúa una vez y en orden:
los parámetros posteriores todavía no están en alcance.

```by
fn total(first: i32, second: i32 = first + 2, third: i32 = second + 3) i32:
    return first + second + third

value = total(4) # 19
```

El mismo alcance se aplica a defaults de métodos de instancia (incluido el
receptor `this`), métodos estáticos y métodos del padre invocados con
`super.metodo(...)`, además de constructores heredados al usar `super(...)`.
`tests/syntax/74_parameter_dependent_defaults.by` cubre funciones, métodos y
constructores padre de copia directa y con comportamiento.

El parámetro variádico se escribe `...values: T`, debe ser el último y no
admite valor por defecto. En el cuerpo se ve como `[T]`; cada argumento desde
esa posición se empaqueta en una lista, incluso cuando no se pasa ninguno.
Los argumentos se comprueban contra `T`. Por ahora `^...values: T` solo admite
elementos `Copy`: el runtime aún no implementa transferencia y destrucción de
elementos propietarios para esta llamada. `extern fn` variádicas se rechazan
hasta implementar el ABI C variádico. Los préstamos variádicos pueden
usarse durante la llamada, pero no retornarse ni guardarse como valores propios.
Las pruebas `tests/syntax/69_variadic_arguments.by` y
`tests/syntax/70_variadic_strings.by` cubren cero, varios, strings prestados y
parámetros fijos con default; la segunda repite 1.000 llamadas para ejercitar el
cleanup automático del paquete temporal. Los negativos 76–81 y 83–84 verifican
escapes, tipos, ownership, ubicación, defaults, ABI externo y rechazo de
funciones variádicas usadas como valores. El negativo 82 cubre las capturas de
closures sin entorno.

La E2E `tests/syntax/40_string_interpolation_order.by` verifica lectura y
mutación de enteros signed/unsigned de 8/16/32/64 bits, `f32`, `f64`, `bool`
y `char` Unicode mediante `^&T`; incluye un `i64` mayor que el rango de 32 bits
y un carácter fuera del BMP. Se ejercitan tanto `.set()` como asignaciones
directas al parámetro prestado. También verifica dos préstamos compartidos `&T`
simultáneos. Los negativos `tests/negative/34_aliasing_two_mutable_borrows.by`
y `tests/negative/35_aliasing_shared_and_mutable_borrow.by` confirman el
rechazo de aliasing mutable y compartido/mutable en una misma llamada.
`tests/wasm_smoke.by` verifica mutaciones escalares en WASM. Estos casos no
garantizan reglas completas de aliasing a través de múltiples sentencias,
branches, escapes/lifetimes ni referencias a agregados heap.

```by
fn consume(^text: str):
    print(text)
```

El callee es responsable de liberar el valor transferido si no lo retorna ni
lo transfiere de nuevo. El análisis MIR verifica el cleanup de parámetros
`^name`, preserva los parámetros prestados y no libera prematuramente un
parámetro transferido que se retorna o se reenvía a otra función.
`tests/syntax/30_branch_move_join_cleanup.by` y
`tests/syntax/31_return_moved_parameter.by` cubren el cleanup condicional y la
transferencia de retorno/reenvío, respectivamente. Combinaciones con defaults,
variádicos, referencias y llamadas posicionales aún requieren cobertura más
amplia.

## Funciones genéricas y tipos de función

```by
fn identity<T>(value: T) T:
    return value

fn apply(value: i32, callback: fn(i32) i32) i32:
    return callback(value)
```

El parser reconoce parámetros genéricos `<T>` y firmas `fn(T) R`. Las
restricciones genéricas, inferencia de argumentos, tipos anidados y despacho
deben confirmarse por pruebas del typechecker y monomorfización.

## Closures

El AST/parser y el lowering tienen soporte de closures, pero la cobertura no
es uniforme. La documentación de funciones y la checklist registran límites
en closures inline dentro de cuerpos de funciones y como callbacks de algunas
colecciones. Una función nombrada o un puntero a función es la alternativa más
segura hasta ampliar las pruebas.

Las closures que capturan variables locales se rechazan con diagnóstico: el
ABI actual solo representa una dirección de función y todavía no transporta un
entorno. `tests/negative/82_closure_capture_not_supported.by` protege este
límite. `tests/syntax/71_closure_without_capture.by` verifica una closure sin
captura con parámetro anotado y llamada. Esto no establece semántica de captura
por referencia/valor ni garantías de lifetime, mutabilidad o escape.

## Métodos y funciones estáticas

```by
class Counter:
    value: ^i32 = 0

    fn increment():
        this.value += 1

    static fn zero() i32:
        return 0
```

Los métodos de instancia reciben `this` implícitamente en el AST cuando no se
declara un primer parámetro `this`/`self`. `static fn` no recibe receptor.
Probar constructores, llamada heredada, visibilidad y firmas de override antes
de depender de ellas.

## `async` y `await`

El lexer/parser y lowering reconocen `async fn`, bloques async, expresiones
`async` y `await`, pero eso no garantiza un runtime de futures con cancelación,
backpressure o scheduling estructurado. Consultar
[concurrencia](../concurrency/async-await.md) y su tabla de límites; mantener
ejemplos marcados experimentales si no tienen ejecución verificada.

## FFI

```by
@link "c"
extern fn puts(text: ptr) i32
```

Los bindings `extern fn` requieren declarar con precisión ABI, ownership,
representación de strings/punteros y librerías de enlace. No usar estas
declaraciones como APIs portables sin probarlas en el target.
