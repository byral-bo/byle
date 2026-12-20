# Referencia del lenguaje Byle

Este documento es la referencia principal de la sintaxis del compilador Rust
actual. No implica que cada construcción tenga semántica completa: la tabla
«estado de implementación» distingue lo que el parser acepta de lo que el
compilador valida y ejecuta correctamente. Los ejemplos marcados **probado**
aparecen en los tests del repositorio; los demás son ejemplos explicativos y
deben añadirse a la suite antes de considerarlos conformes.

Documentos detallados: [sintaxis](03-language/syntax/README.md),
[tipos](03-language/types/README.md), [memoria](03-language/memory/README.md),
[biblioteca estándar](04-standard-library/README.md) y
[checklist de conformidad](../tests/SYNTAX_CHECKLIST.md).

## Estado de las decisiones importantes

| Tema | Sintaxis de referencia | Estado actual comprobado |
|---|---|---|
| Variables y constantes | `name = value`, `name: ^T = value`, `NAME := value` | Implementado en los casos cubiertos por tests. |
| Opcional y puntero nulo | `T?` con `none`; `ptr` con `null` | Literales distintos; typechecker acepta sus contextos y rechaza `null` como opcional. |
| Fallible | `T!`; `expr!` propaga error | Verificado para payloads `i32`, `str`, `[i32]` y structs de usuario en los casos E2E documentados, incluido `tests/syntax/44_partial_struct_propagation.by`. El descarte libera el payload activo; la cobertura exacta se describe en la matriz de pruebas. El helper WASM solo soporta actualmente `str` y listas. `Result<T, E>` requiere `E = str`. |
| Lista dinámica | `[T]` | Forma canónica. `{T}` y `list<T>` son alias heredados normalizados al mismo nodo AST. |
| Array fijo | `[T, N]` | Aceptado; validar límites, tamaños no literales y tipos anidados. |
| Clase final | `final class Name:` | AST conserva el modificador; typechecker/E2E rechazan herencia de final y existe control de herencia normal. |
| `super` | `super.method()` | Dispatch estático al método del padre inmediato; E2E cubre tres niveles, argumentos y retorno fallible. No implica despacho dinámico. |
| Visibilidad | público por defecto; `_name`; `__name` | Imports públicos de enums/contracts y accesos entre módulos/subclases tienen pruebas; quedan más layouts de paquetes. No es una frontera de seguridad en runtime. |
| Contracts | `contract Name:` y `class C :: ContractA, ContractB:` | Se prueban conformidad estática, imports de dos contracts, rechazo de implementación incompleta y dispatch síncrono mediante un parámetro contract (`tests/syntax/24_contract_dispatch.by`). Los parámetros contract son vistas prestadas: guardarlos en locales o devolverlos como propios se rechaza; convertir una clase conforme al tipo contract en un retorno tampoco está soportado (`tests/negative/111_contract_values_escape.by`). Async, lifetimes de escape e interacciones heredadas siguen pendientes. |
| Genéricos anidados y aliases | `Map<str, List<i32>>` | Parser y E2E cubren tres niveles; aliases genéricos con aridad y sustitución probadas. `T: Copy` para retornos de campos de clases genéricas se valida en literales de clase; otros constraints y monomorfización completa siguen abiertos. |

La columna de estado separa lo que ya tiene evidencia automatizada de las
brechas que aún requieren pruebas; no implica cobertura exhaustiva de cada
combinación sintáctica.

Para la semántica exacta de propagación, patrones y restricciones de tipos
fallibles, consulta [manejo de errores](03-language/error-handling/result.md)
y la matriz de evidencia en [SYNTAX_CHECKLIST.md](../tests/SYNTAX_CHECKLIST.md).

## 1. Léxico y declaraciones

- Los archivos de lenguaje nativo usan UTF-8 y extensión `.by`.
- Los bloques se delimitan por indentación; la convención del proyecto es
  cuatro espacios.
- `#` inicia un comentario de línea. No hay comentario de bloque `/* ... */`.
- Los identificadores pueden empezar por letra o `_` y continuar con letras,
  dígitos o `_`.
- Palabras reservadas y operadores deben consultarse en
  [keywords](03-language/lexical/keywords.md) y
  [operators](03-language/lexical/operators.md). `none` representa ausencia
  opcional y `null` un puntero nulo; no son intercambiables.

Los parámetros de funciones y declaraciones `extern fn` se escriben como
`nombre: Tipo`. Un parámetro sin anotación se interpreta como `i64`; por eso
una firma FFI debe declarar explícitamente cada tipo:

```by
extern fn read_byte(address: ptr, index: i32) i32
```

Las llamadas a funciones, valores función, métodos de clase y contratos comprueban
los argumentos frente a los tipos declarados. Las funciones genéricas directas y
los métodos de clases genéricas infieren los parámetros de clase a partir del
tipo del receptor; el retorno también sustituye esos parámetros usando el tipo
concreto del receptor. Una clase no genérica puede declarar métodos genéricos
propios; los parámetros se infieren de los argumentos y se monomorfizan por
llamada:

```by
class Utility:
    marker: i32

    fn identity<U: Copy>(value: U) U:
        return value

fn main():
    utility = Utility{marker: 0}
    result: i32 = utility.identity(42)
```

`tests/syntax/92_generic_method_specialization.by` ejecuta especializaciones
`i32`, `i64`, `[i32]` y dos parámetros independientes; el negativo 143 rechaza
argumentos incompatibles para un mismo parámetro. El smoke WASM también verifica
la inferencia independiente de esos dos parámetros. `tests/syntax/93_generic_methods_on_generic_classes.by`
combina parámetros de clase y método en macOS ARM64. `tests/wasm_smoke.by`
ejecuta métodos genéricos de ambas formas de clase y combina `T` con `U` en
WASM. La aridad de argumentos, inferencia y
constraint `Copy` se verifican; los negativos 139 y 140 cubren parámetros no
inferibles y una violación de `Copy` en las dos formas de clase; los negativos
141/142 cubren los mismos errores dentro de una clase genérica. La restricción
`T: Copy` tiene soporte en los casos documentados para funciones,
métodos, clases y constructores genéricos; otros tipos de restricciones siguen
pendientes. El E2E `tests/syntax/83_generic_class_method_types.by` ejecuta
`Cell<i32>.get()` y `.set()`, y
`tests/negative/109_generic_class_method_return_type.by` verifica que el
retorno `str` de `Cell<str>.get()` no se acepte como `i32`. Las funciones
genéricas indirectas y la inferencia contextual desde el tipo de destino siguen
incompletas. Si un parámetro no aparece en ningún campo del literal, especifica
los argumentos directamente, por ejemplo `Token<str>{id: 9}`. El fixture
`tests/syntax/94_explicit_generic_literals.by` ejecuta literales explícitos de
struct y class; los negativos 144/145 verifican conflicto de campo y aridad.
El negativo 146 protege la constraint `Copy` en argumentos explícitos.
Consulta la matriz de
[`tests/SYNTAX_CHECKLIST.md`](../tests/SYNTAX_CHECKLIST.md).

## 2. Variables, mutabilidad y constantes

```by
name = "Byle"             # inmutable por defecto
count: ^i32 = 0           # mutable
count += 1
MAX_RETRIES := 3          # constante

name = "otro"             # error: name es inmutable
```

La asignación a una variable existente y a un campo conserva el tipo declarado;
una asignación incompatible produce un diagnóstico. Las asignaciones numéricas
permitidas siguen las conversiones documentadas por el typechecker. El
destructuring requiere una tupla a la derecha y la misma cantidad de elementos:

```by
pair = (7, "seven")
number, word = pair
number = 8
```

Asignar un escalar a `number, word` o destructurar una tupla con distinta
cantidad de elementos es un error. La cobertura E2E de estas reglas está en
`tests/syntax/53_mutable_assignment_type.by`,
`tests/syntax/54_tuple_destructure_reassignment.by` y los negativos
`tests/negative/53_tuple_destructure_scalar.by`,
`tests/negative/54_tuple_rhs_single_diagnostic.by`,
`tests/negative/55_mutable_assignment_type_mismatch.by` a
`tests/negative/60_list_element_assignment_type_mismatch.by`.

La mutabilidad `^T` en una anotación y el operador XOR `^` en una expresión
son contextuales. No existen declaraciones `let`, `var` ni `mut`.

Anotaciones frecuentes:

```by
enabled: bool = true
attempts: i32 = 3
ratio: f64 = 0.75
title: str = "hola"
items: [i32] = [1, 2, 3]
fixed: [i32, 3] = [10, 20, 30]
lookup: {str: i32} = {"ana": 10}
maybe: i32? = none
answer: i32! = ok(42)
```

El parser también acepta `{T}` y `list<T>` por compatibilidad heredada; las
tres formas se normalizan al mismo nodo AST. Preferir `[T]` en código nuevo.

## 3. Tipos

### Primitivos y tipos compuestos

Los tipos primitivos presentes en el sistema semántico son `i8`, `i16`, `i32`,
`i64`, `u8`, `u16`, `u32`, `u64`, `f32`, `f64`, `bool`, `char`, `str`, `void` y
`ptr`. `bytes` es un tipo integrado. `never` no está implementado como tipo
divergente y no forma parte del conjunto de tipos admitidos.
`tests/syntax/84_primitive_types.by` ejecuta los límites de los ocho tipos
enteros, flotantes, `bool`, `char` Unicode, `ptr`, retorno `void` y conversiones
seleccionadas. La suma, resta y multiplicación enteras usan aritmética modular
del ancho del tipo: el resultado se reduce módulo `2^N` y conserva esos bits,
tanto en tipos signed como unsigned. Por ejemplo, en `i8`, `127 + 1` produce
`-128`; en `u8`, `255 + 1` produce `0`. Los operandos se anotan con el tipo
correspondiente. No se promete panic ni detección de overflow.
Esta regla no define el comportamiento de división por cero, casts fuera de
rango ni overflow de punto flotante.

Tipos compuestos reconocidos por el AST/parser:

```text
T?                    opcional
T!                    resultado fallible
&T                    préstamo inmutable
^T                    valor mutable
^&T                   préstamo mutable
[T]                   lista dinámica (forma canónica)
[T, N]                array de tamaño fijo
&[T]                  slice
{K: V}                diccionario
set<T>                conjunto
queue<T>, stack<T>, deque<T>, linked_list<T>
chan<T>               canal
(T, U)                tupla
fn(T, U) R             tipo de función
box<T>                forma de tipo reconocida por el parser
```

La existencia de una forma en el parser no demuestra que todas las
combinaciones estén soportadas por inferencia, backend y runtime. Los genéricos
anidados están cubiertos hasta tres niveles; siguen pendientes constraints,
monomorfización completa y más interacciones entre `^`, `&`, `?` y `!`.

### Literales

Se admiten literales enteros decimales, hexadecimales y binarios, flotantes,
strings, caracteres y booleanos. `none` es ausencia para `T?`; `null` es un
literal separado para `ptr`, no es asignable a un opcional. `None` con
mayúscula no es un literal de Byle.

```by
decimal = 42
hexadecimal = 0x2A
binario = 0b101010
pi = 3.14
active = true
initial = 'B'
missing: str? = none
```

Los strings normales reconocen interpolaciones `{expr}`. Se verificaron
identificadores `str`/enteros, `f64`, `bool`, `char`, suma, llamadas y llaves
literales `\\{`/`\\}`. Los tipos complejos sin conversión son rechazados;
convierte explícitamente con `.to_str()` cuando esté disponible. Ver
[`string-interpolation.md`](03-language/syntax/string-interpolation.md) y
[`tests/syntax/39_string_interpolation.by`](../tests/syntax/39_string_interpolation.by).
El orden/única evaluación de llamadas con efectos se comprueba en
[`tests/syntax/40_string_interpolation_order.by`](../tests/syntax/40_string_interpolation_order.by).

### Conversión

```by
wide = 42 as i64
```

Los casts aceptados por el parser deben validarse por tipo y backend; no asumir
que toda conversión es segura o que las conversiones numéricas detectan
overflow.

## 4. Funciones y llamadas

```by
fn greet(name: str):
    print("Hola, " + name)

fn add(a: i32, b: i32) i32:
    return a + b

fn maybe_name(id: i32) str?:
    if id < 0:
        return none
    return "Byle"
```

El tipo de retorno se escribe después de los parámetros; `->` también se
acepta en la declaración del parser. Los parámetros sin anotación reciben un
tipo por defecto del parser, por lo que se recomienda anotarlos siempre.
Parámetros con `&T` y `^&T` expresan modos prestados; el tipo ordinario no debe
interpretarse como garantía de transferencia de ownership sin comprobar el
modo y tipo concreto.

Parámetros con valor por defecto, variádicos, genéricos, `const fn`, `static fn`,
closures y punteros a función existen en distintos niveles del pipeline, pero
no todas sus combinaciones están conformadas. `async fn` es experimental
y actualmente admite cero o un parámetro explícito; varios parámetros se
rechazan. Ver [async/await](03-language/concurrency/async-await.md),
[funciones](03-language/syntax/functions.md) y la matriz de tests.

Los defaults se evalúan al llamar y pueden referirse a parámetros anteriores;
si uno de esos parámetros también usa un default, su valor ya calculado se
utiliza en los siguientes. Los parámetros posteriores no están en alcance;
`tests/negative/86_default_cannot_reference_later_parameter.by` protege esa
regla. El fixture `tests/syntax/74_parameter_dependent_defaults.by` cubre funciones, métodos de instancia (incluido `this`), métodos estáticos,
llamadas `super.metodo(...)` y constructores padre invocados con `super(...)`.

Un parámetro `...values: T` debe ser el último y no puede tener default. En el
cuerpo es `[T]`, formado por los argumentos que quedan desde esa posición; cada
argumento se valida contra `T`. Las pruebas E2E 69 y 70 cubren cero, varios,
strings prestados y parámetros fijos con default; la 70 ejecuta 1.000 llamadas.
Las pruebas negativas 76–78 protegen escapes prestados, tipos incompatibles y
el rechazo de `^...` con valores no `Copy`; las negativas 79–81 rechazan extern
variádico, posición no final y default; la negativa 83 impide devolver como
propio el paquete prestado y la negativa 84 rechaza borrar la aridad variádica
al usar la función como valor. El ABI todavía no
destruye elementos propietarios transferidos en una lista variádica ni aplica
el ABI C variádico.

La closure sin captura de `tests/syntax/71_closure_without_capture.by` se
ejecuta correctamente. Las capturas de variables locales se rechazan con
diagnóstico (negativo 82), porque el ABI actual no transporta un entorno.

### FFI

```by
@link "c"
extern fn puts(value: ptr) i32
```

`@link` y `extern fn` son construcciones de bajo nivel. La ABI, ownership de
buffers, convención de llamadas y liberación de recursos deben documentarse
para cada binding; no pasar un `str` Byle a una API C como si fuera
automáticamente un `char*` válido.

## 5. Expresiones y control de flujo

La precedencia y asociatividad normativa se mantiene en
[Operadores](03-language/lexical/operators.md). Las fixtures del parser fijan
cada nivel y sus asociatividades; `tests/syntax/87_compound_assignments.by`
ejecuta todas las formas de asignación compuesta y la asociatividad derecha de
`**`. Las asignaciones y los operadores de potencia asocian a la derecha; los
operadores binarios restantes asocian a la izquierda. Los prefijos `-`, `!` y
`~` se agrupan antes de `**`, por lo que `-a ** b` significa `(-a) ** b`.
Las sobrecargas binarias, unarias y de indexación en una clase genérica
concreta están cubiertas por `tests/syntax/88_generic_operator_overload.by`;
el operando genérico incompatible se rechaza en
`tests/negative/128_generic_operator_operand_mismatch.by`.
La resolución de sobrecargas en clases base y overrides heredados se ejecuta
en `tests/syntax/89_inherited_operator_overload.by`; el upcast implícito de
subclase a base continúa sin soporte.

```by
if count > 0:
    print("positivo")
elif count < 0:
    print("negativo")
else:
    print("cero")

while count < 10:
    count += 1

for item in items:
    print(item.to_str())

for index in 0..10:
    print(index.to_str())
```

También existen `break`, `continue`, `return`, `defer`, `guard`, bloques
`unsafe`, expresiones `if`, `match`, rangos y asignaciones compuestas. El
comportamiento de `for ... else` y binding en condiciones aún requiere pruebas
específicas. `match` exige todos los casos para `bool`, `Option`, `Result`/`T!`
y enums; para otros tipos requiere un wildcard o binding que cubra el resto.
Los brazos con guard no cuentan como cobertura. La comprobación enumera
variantes, pero no demuestra exhaustividad de subpatrones de payload.

`defer call(...)` registra una llamada en el bloque léxico actual y la ejecuta
al salir de ese bloque, en orden LIFO. En `return`, el valor se evalúa antes
del cleanup; la propagación `!`, `break` y `continue` ejecutan los defers de
los bloques que abandonan. Los defers de un cuerpo de loop se ejecutan en cada
iteración, incluso en loops anidados. Las fixtures
[`75_defer_return_order.by`](../tests/syntax/75_defer_return_order.by) y
[`77_defer_loop_scope.by`](../tests/syntax/77_defer_loop_scope.by) fijan estos
casos, incluido el retorno a través de scopes anidados. Cleanup durante panic
no está garantizado ni verificado.

## 6. Enums, clases, structs y contratos

Un constructor se completa al terminar su cuerpo; no puede usar `return` para
salir antes ni `!` para propagar errores, pues no tiene un tipo de retorno
fallible. El checker rechaza ambas formas con `BYLE-E0001`; usa una función de
fábrica que devuelve `Result` cuando la construcción puede fallar. Las
regresiones `tests/negative/69_constructor_early_return.by` y
`tests/negative/70_constructor_error_propagation.by` comprueban los rechazos.
Cada campo declarado directamente en la clase debe asignarse en todos los
caminos del constructor explícito. Si una clase derivada declara campos
propios, también debe asignar los campos heredados que no tengan default. Un
campo sin inicializar se rechaza antes del lowering. Un default declarado en
un campo propio no exime al constructor explícito: debe asignar `this.campo`.
El encadenamiento al constructor padre se escribe como `super(argumentos)` y
debe ser la primera y única llamada al constructor padre. Si el padre tiene
parámetros requeridos, todo constructor explícito de la subclase debe llamar a
`super(...)`, incluso si la subclase no declara campos propios. Una subclase
sin constructor explícito y sin campos propios reenvía sus argumentos al
constructor heredado. Si el padre solo tiene parámetros con valores por
defecto, la llamada puede omitirse y esos valores se aplican automáticamente.
`tests/syntax/61_derived_constructor_inherited_fields.by`,
`tests/syntax/62_implicit_parent_constructor_chain.by`,
`tests/syntax/63_multilevel_parent_constructor_chain.by`,
`tests/syntax/64_inherited_constructor_forwarding.by`,
`tests/syntax/65_explicit_fieldless_parent_constructor.by` y
`tests/syntax/66_inherited_default_constructor.by`,
`tests/syntax/67_explicit_child_parent_defaults.by` y
`tests/syntax/68_parent_constructor_owned_field.by`,
`tests/negative/75_fieldless_child_missing_super.by` cubren estos caminos.
El uso de defaults que dependen de parámetros anteriores y el ownership en
caminos más complejos siguen sin estar verificados.
La asignación en ambos brazos de `if/else` cuenta; un bucle no demuestra que
el campo se inicialice. Una asignación compuesta tampoco sirve, porque lee el
valor previo. `tests/negative/71_constructor_uninitialized_field.by`,
`tests/negative/72_constructor_field_initialized_in_one_branch.by`,
`tests/negative/73_constructor_compound_assignment_uninitialized_field.by`,
`tests/negative/74_constructor_uninitialized_inherited_field.by` y
la prueba semántica `constructors_require_fields_on_every_control_flow_path`
verifican estas reglas; `tests/syntax/10_generics.by` cubre inicialización en
ambos brazos y `tests/syntax/61_derived_constructor_inherited_fields.by`
comprueba inicialización explícita de campos propios y heredados sin default.
Defaults que dependen de parámetros anteriores y ownership en caminos más
complejos siguen pendientes.

```by
enum Color:
    Red(i32)
    Green

class Animal:
    name: str

    fn speak() str:
        return "..."

class Dog :: Animal:
    fn speak() str:
        return "guau"

abstract class Named:
    label: str = "anonymous"

    fn display() str:
        return "named"

class Person :: Named:
    pass

contract Drawable:
    fn draw()

contract Clickable:
    fn click()

class Shape:
    pass

class Circle :: Shape, Drawable:
    fn draw():
        print("círculo")

class RootShape :: Drawable:
    fn draw():
        print("shape")

class MultiShape :: Drawable, Clickable:
    fn draw():
        print("multi-shape")

    fn click():
        pass
```

`::` inicia la lista de bases. Se permite como máximo una clase padre y debe
ser el primer nombre; todos los nombres posteriores son contracts. Si el
primer nombre es un contract, todos los nombres de la lista son contracts.
Así, `class Child :: Parent, Drawable:`
hereda de `Parent` y conforma `Drawable`, mientras que
`class Shape :: Drawable:` conforma el contract sin heredar de una clase. Los
contracts también pueden listarse solos como `class Shape :: Drawable, Clickable:`.
El orden contract primero y clase después, y la lista de dos clases padre, se
rechazan. `::` no puede quedar vacío: debe llevar al menos una clase o
contract, y la lista no admite nombres repetidos ni coma final. El parser
preserva argumentos genéricos en el AST. Una clase derivada no genérica puede
usar una base de clase genérica con argumentos concretos y aridad válida; los
E2E `tests/syntax/95_generic_class_base.by` y
`tests/syntax/96_generic_class_base_owned_field.by` verifican `Parent<i32>` y
`Parent<str>`, `super(value)` y una llamada heredada. El segundo caso también
comprueba la destrucción del campo propietario con
`tests/allocator/generic_parent_cleanup.by`. La herencia genérica reenviada
`class Child<T> :: Parent<T>:` también tiene cobertura de dispatch heredado en
`tests/syntax/98_generic_child_parent_forwarding.by` y de una cadena concreta
`TextChild :: Child<str>` con campo heredado y cleanup en
`tests/syntax/99_generic_child_owned_parent.by` y el test allocator. La
forma anidada `Child<T> :: Parent<[T]>` está cubierta por
`tests/syntax/100_generic_child_nested_forwarding.by`; su fixture allocator
comprueba `[i32]`. Los constructores transfieren los valores con la forma
documentada `^value: T` y `super(value)`. Una forma adicional de struct anidado
con campos `str` y `[str]` se lee y se mide con allocator en fixture 101; no
cubre todas las combinaciones de agregados. La
especialización concreta evita emitir inicializadores con `T` sin resolver.
También se valida la constraint
`Copy`; la prueba semántica
`generic_class_bases_validate_arity_and_copy_constraints` cubre aridad y
rechazo de `str` para una base que exige `Copy`; el negativo
`tests/negative/150_generic_class_base_unknown_argument.by` verifica un tipo de
argumento no resuelto, y el negativo 151 verifica la aridad de un tipo
genérico anidado. El E2E `tests/syntax/97_generic_class_base_nested_argument.by`
cubre `Parent<[i32]>`. La especialización de bases de clases derivadas
genéricas está implementada en los casos E2E indicados, incluidos dispatch
heredado, constructor y campo `str`; no prueba todas las formas de parámetros,
layouts ni interacciones de ownership. Los contratos genéricos siguen sin
implementación end-to-end. Los argumentos genéricos de contratos y las
interacciones más amplias de bases siguen en el
[RFC-0006](10-design/rfc/0006-generic-class-bases.md). Los métodos
requeridos por un contract deben ser públicos; los nombres de base no
resueltos o que no designen clase/contract se rechazan. Una implementación
`_method` o `__method` se rechaza con `BYLE-E0022`. La conformidad se comprueba estáticamente, y los
parámetros contract permiten dispatch síncrono no escapante por los métodos
declarados; el E2E cubre argumentos y resultados `i32`/`str` en dos clases.
El parámetro contract es una vista prestada: guardarlo en una variable local o
devolverlo como valor propio se rechaza. También se rechaza devolver una clase
concreta donde el retorno declara un contract. `tests/negative/111_contract_values_escape.by`
verifica estos límites semánticos. El almacenamiento y retorno de valores
contract requieren una representación con ownership/lifetime explícitos; async
y escapes tampoco están soportados. La herencia de clases es simple y su
resolución de métodos es estática: una instancia derivada no es actualmente
asignable a un valor cuyo tipo declarado sea su clase base. Por ejemplo,
`Child` no puede usarse como payload declarado `Base` en un enum. Para el
dispatch dinámico actualmente verificado, se debe declarar un `contract` y
usarlo como tipo del parámetro.
`final class`
impide heredar. `super.method()` llama estáticamente al método del padre
inmediato; E2E cubre tres niveles, argumentos y retorno fallible. `struct` tiene una declaración
separada de campos; no se debe tratar como sinónimo semántico probado de una
clase final.

Una `abstract class` no se puede instanciar directamente; una clase concreta
puede heredar sus campos (incluidos defaults) y métodos con cuerpo. Esto está
comprobado por `tests/syntax/38_abstract_class_runtime.by` y
`tests/negative/26_abstract_class_instantiation.by`. `this` recibe el tipo de
la clase declarante, incluidos sus argumentos genéricos, así que los accesos
tipados a campos funcionan en métodos de clases ordinarias y abstractas.
`tests/syntax/10_generics.by` cubre un método genérico con receptor implícito.
El receptor no transfiere la propiedad de sus campos: para devolver un campo
con ownership como valor independiente, el método debe clonarlo explícitamente (por
ejemplo, `return this.label.clone()`). La prueba runtime de la clase abstracta
verifica también que el valor devuelto y el campo original se limpian sin
doble liberación. El checker rechaza el retorno directo de un campo no-Copy de
`this`/`self` con `BYLE-E0001`, y mantiene ese origen al asignarlo a una
variable local o reasignarla; la prueba semántica cubre ambos caminos. Para un
campo de tipo genérico `T`, el retorno por valor requiere `T: Copy`; las
instancias inferidas como `str` se rechazan tanto en literales como en llamadas
posicionales al constructor. `tests/syntax/10_generics.by` ejecuta métodos de
clases construidas con constructor sintetizado, con constructor explícito de
copia de campos, y con constructor explícito que inicializa otro campo en ambas
ramas de una condición. También cubre un default constante omitido. Defaults
que dependan de parámetros previos y las interacciones amplias con ownership
aún requieren cobertura runtime.

Los campos de un `struct` no tienen valores por defecto: cada literal debe
inicializar todos los campos exactamente una vez, con nombres y tipos válidos.
Campos omitidos, desconocidos, duplicados o incompatibles producen un error de
tipo antes de bajar a MIR, evitando leer almacenamiento sin inicializar.

```by
struct Point:
    x: i32
    y: i32

point = Point { x: 12, y: 30 }
```

Los structs genéricos infieren parámetros desde campos que los usan directamente
o dentro de tipos estructurados compatibles, como listas, opcionales, arrays,
tuplas, `box<T>`, diccionarios y contenedores nativos. Los usos repetidos del mismo parámetro
deben inferir tipos compatibles; los parámetros que no aparecen en los campos
no se pueden inferir y se rechazan. La prueba positiva ejecutable está en
`tests/syntax/36_struct_literal.by`; los diagnósticos negativos de campos
incompletos y de inferencias incompatibles directas/anidadas están en
`tests/negative/20_incomplete_struct_literal.by`,
`tests/negative/21_inconsistent_generic_struct.by` y
`tests/negative/22_inconsistent_nested_generic_struct.by`. Los parámetros que
no se pueden inferir y los nombres de tipo desconocidos se rechazan en
`tests/negative/23_uninferable_generic_struct.by` y
`tests/negative/24_unknown_struct_literal.by`.

Los literales de clase validan campos conocidos, valores duplicados, tipos y
campos obligatorios (los campos con default pueden omitirse), incluidos los
campos heredados. Un campo redeclarado en la subclase reemplaza el del padre
solo si conserva su tipo; cambiar el tipo heredado se rechaza para preservar
la disposición común. `tests/negative/105_inherited_field_type_change.by`
protege este diagnóstico; el default más específico de un campo compatible se
usa al inicializar. El E2E
`tests/syntax/37_class_literal.by` comprueba el default sobrescrito en runtime;
`class_literals_validate_fields_defaults_and_inheritance`
comprueba diagnósticos semánticos. Los parámetros genéricos de clase se
infieren desde campos en los casos directos cubiertos por
`tests/syntax/10_generics.by`; la combinación de herencia genérica y defaults
requiere más cobertura.

La evaluación de un literal conserva un orden definido: primero se evalúan las
expresiones de los campos explícitos, en el orden escrito; después, los
defaults de campos omitidos, en el orden de los campos del tipo, desde los
heredados hacia los declarados por la clase concreta. El agregado se materializa
solo cuando esas expresiones terminan correctamente. Si una expresión usa `!`
y propaga un error, los valores propios evaluados antes se limpian antes del
retorno. `tests/syntax/44_partial_struct_propagation.by` y
`tests/syntax/45_partial_class_default_propagation.by` ejecutan propagación
fallida de inicializadores; pruebas MIR verifican el `by_free` en ambas rutas
de error. La cobertura no equivale a instrumentación de allocators ni cubre
inicialización parcial dentro de constructores. La asignación a un campo
mutable de tipo propietario ya inicializado evalúa el nuevo valor, conserva el
anterior en un temporal y lo libera mediante `DropIfOwned`; el constructor no
libera el almacenamiento previo. `tests/syntax/46_owned_field_replacement.by`
y su prueba MIR cubren los campos `str` y `[i32]`, lectura posterior y la
distinción respecto de la inicialización. Tipos propietarios menos comunes,
campos agregados anidados, aliasing y asignaciones parciales por ramas aún
requieren cobertura.

La visibilidad de miembros de clase se deriva de los prefijos: `name` es
público, `_name` protegido (clase declarante y subclases) y `__name` privado
(solo la clase declarante). El typechecker aplica esas restricciones a campos,
métodos y campos inicializados por literales de clase: un literal no permite
eludir la visibilidad. `tests/negative/25_private_class_literal.by` comprueba
el rechazo desde otro módulo; una prueba semántica confirma que una subclase sí
puede inicializar un campo protegido. También hay E2E de accesos
privados/protegidos entre módulos e imports/ejecución de contracts y enums.
Faltan más layouts de paquetes. No es una frontera de
seguridad en runtime.

## 7. Pattern matching y errores

```by
match color:
    Color.Red(value): print(value.to_str())
    Color.Green: print("verde")
    _: print("otro")

fn divide(a: i32, b: i32) i32!:
    if b == 0:
        return error("división por cero")
    return ok(a / b)

fn calculate() i32!:
    result = divide(12, 3)!
    return ok(result * 2)
```

Los `match` deben cubrir todos los casos de `bool`, `T?`, `T!` y enums. Para
tipos de dominio abierto como enteros o strings se requiere `_` o un patrón
identificador; los brazos protegidos con guard no cuentan como cobertura. Se
rechazan variantes duplicadas y brazos posteriores a una cobertura completa.
Esta comprobación enumera variantes y no prueba subpatrones de payload. Aunque
el parser reconoce patrones de tupla y `is Type`, el checker los rechaza hasta
que tengan lowering semánticamente correcto.

`T?` y `T!` son tipos distintos: ausencia no es un error. `expr!` propaga el
error de una expresión fallible hacia una función compatible; no equivale al
unwrap de un opcional. Actualmente `T!` corresponde a `Result<T, str>`; el
segundo tipo de `Result<T, E>` debe ser `str`. La E2E cubre payloads `i32`,
`str` y `[i32]`. El descarte directo de `Result` libera el payload activo para
esos dos tipos según `tests/syntax/26_result_discard_cleanup.by`; el helper
WASM solo soporta actualmente `str` y listas. No se ha probado aún la matriz
completa de payloads/ownership ni todos los retornos tempranos. Consulta [la
especificación de Result](03-language/error-handling/result.md) y sus [casos
E2E](../tests/syntax/22_result_propagation.by).

## 8. Módulos e imports

Los módulos son archivos `.by`. El parser acepta `use`, `import` y
`from ... import ...`; la forma recomendada para código nuevo es `use`.

```by
use utils.math
use utils.math as math
use utils.math.{sum, average}
use ~helpers.text
```

Las rutas relativas y aliases dependen del resolver y del contexto del
proyecto. El driver filtra imports para exponer solo declaraciones públicas.
Hay E2E de importación y ejecución de un enum público, de imports de contracts
y de rechazo de imports privados; también hay pruebas de acceso a miembros
entre módulos y subclases. Aún falta una matriz completa de layouts de paquetes.
Ver
[módulos](03-language/syntax/modules.md) y no tratar la visibilidad como
frontera de seguridad en runtime.

## 9. Colecciones y memoria

La sintaxis de listas literales usa corchetes; los diccionarios usan llaves con
pares clave/valor; los sets usan `set{...}`. Arrays fijos tienen longitud en
el tipo. La mutabilidad de una variable/colección y la mutabilidad de sus
elementos son cuestiones relacionadas pero distintas.

```by
values: ^[i32] = [1, 2, 3]
values.push(4)
values.clear()
last = values.pop()
first = values.pop_first()
removed = values.remove_at(0)
scores: {str: i32} = {"ana": 10}
ids: set<i32> = set{1, 2, 3}
fixed: [i32, 3] = [4, 5, 6]
```

El modelo incluye move/copy, `clone()`, préstamos `&T` y `^&T`. Sus garantías
de aliasing, lifetimes y destrucción deben verificarse por la suite del
compilador; no inferirlas solo de la sintaxis. La referencia detallada es
[ownership](03-language/types/ownership.md).
`List.clear()` conserva la lista y destruye elementos propietarios para los
tipos de runtime con destructor implementado; la evidencia y los límites de
paridad WASM se detallan en
[colecciones](03-language/types/collections.md).
Las operaciones de retirada devuelven `Option<T>`: `Some(value)` transfiere el
ownership y una lista vacía o un índice fuera de rango devuelve `none`.
`remove_at` recibe un índice entero. Desenvuelve el resultado con `unwrap`,
`unwrap_or`, `is_some` o `match`.

## 10. Comandos principales

```sh
by run examples/hello.by
by build examples/hello.by
by check examples/hello.by
by test
by new my_app
```

Se puede pasar una ruta explícita a `run`, `build` y `check`. En modo proyecto,
`by.toml` puede definir `main` relativo a la raíz; si no está definido, se
busca `app.byx`, `src/main.byx` y `src/main.by`, en ese orden.
`by run --target` solo ejecuta un triple compatible con el host. Para targets
cruzados usa `by build` y ejecuta el binario en el sistema destino.
`by test` ejecuta los tests del proyecto definido por `by.toml`; no selecciona
un archivo de prueba por argumento.

## Conformidad

Los capítulos descriptivos bajo `docs/03-language/` deben enlazar a esta
referencia y no contradecirla. Cada forma marcada como implementada debe tener
al menos: prueba de lexer/parser, prueba semántica positiva, prueba negativa
cuando corresponda y prueba de ejecución end-to-end. La biblioteca estándar
requiere pruebas por API, no solo compilar sus módulos.
