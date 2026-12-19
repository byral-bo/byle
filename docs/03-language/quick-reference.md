# Byle en breve

Guía de consulta rápida para leer y escribir Byle. No reemplaza la
[referencia de sintaxis](../15-byle-syntax-reference.md), que describe el
lenguaje reconocido por el compilador, ni la
[matriz de conformidad](../../tests/SYNTAX_CHECKLIST.md), que registra qué
comportamientos tienen evidencia de pruebas.

## Forma general

Byle usa bloques por indentación y dos puntos para introducirlos. Los ejemplos
de esta página resumen la sintaxis; consulta la referencia y sus fixtures antes
de depender de una combinación concreta.

```by
name = "Byle"             # inmutable por defecto
count: ^i32 = 0           # binding mutable
MAX_RETRIES := 3          # constante

fn add(left: i32, right: i32) i32:
    return left + right

if count == 0:
    count = add(count, 1)
```

No hay declaraciones `let`, `var` o `mut`. `^T` marca mutabilidad en una
anotación de tipo; en una expresión, `^` también puede ser XOR.

## Tipos que conviene distinguir

| Forma | Idea |
|---|---|
| `T?` | Valor opcional; usa `none` para la ausencia. |
| `T!` | Resultado fallible; `expr!` propaga el error compatible. Actualmente el tipo de error es `str`. |
| `&T` | Préstamo inmutable. |
| `^T` | Valor mutable. |
| `^&T` | Préstamo mutable. |
| `[T]` | Lista dinámica; es la forma canónica. |
| `[T, N]` | Array fijo. |
| `{K: V}` | Diccionario. |

`none` y `null` no son equivalentes: `none` representa ausencia opcional y
`null` es el literal de puntero nulo (`ptr`). `{T}` y `list<T>` se aceptan como
formas heredadas de lista; prefiere `[T]` en código nuevo.

```by
maybe: i32? = none
answer: i32! = ok(42)
values: [i32] = [1, 2, 3]
scores: {str: i32} = {"ana": 10}
```

## Funciones, errores y control de flujo

El tipo de retorno suele ir después de los parámetros, sin `->`:

```by
fn divide(a: i32, b: i32) i32!:
    if b == 0:
        return error("división por cero")
    return ok(a / b)

fn positive(value: i32) bool:
    return value > 0
```

`T?` modela ausencia; `T!` modela éxito o error. La propagación `?` se usa en
contextos opcionales y `!` en contextos fallibles: no intercambies sus
significados ni asumas que `T!` admite tipos de error arbitrarios.

El flujo de control incluye `if`/`elif`/`else`, `while`, `for`, `match`,
`return`, `break` y `continue`. Los bloques se escriben con indentación:

```by
match result:
    ok(value): print(value.to_str())
    error(message): print(message)
```

`match` requiere cobertura para los dominios cerrados que el checker reconoce.
La exhaustividad de subpatrones y algunas formas de patrón siguen teniendo
límites; consulta la referencia antes de depender de ellas.

## Tipos de usuario y módulos

```by
struct Point:
    x: i32
    y: i32

point = Point { x: 12, y: 30 }

contract Drawable:
    fn draw()

class Circle :: Drawable:
    fn draw():
        print("círculo")

use geometry.point
```

Las clases usan `::` para declarar una clase padre y/o contracts.
`super.method()` despacha estáticamente al método del padre inmediato. No
asumas subtipado dinámico de clases: el despacho por contract está comprobado
solo para los casos descritos en la matriz de conformidad.

## Lo que esta sintaxis no promete por sí sola

- Que una forma aceptada por el parser también esté implementada en el checker,
  MIR, backend y runtime.
- Que el análisis de préstamos tenga todas las garantías de Rust. Lifetimes,
  aliasing, escapes y cleanup tienen cobertura parcial.
- Que todas las APIs o todos los targets tengan la misma cobertura. El runtime
  WASM y las funciones de plataforma tienen límites propios.
- Que las ideas de `NEED.md`, RFCs o documentos de roadmap ya estén
  implementadas. Son propuestas o dirección de trabajo salvo evidencia actual.

Para comprobar una característica, sigue el ejemplo correspondiente en
[`tests/SYNTAX_CHECKLIST.md`](../../tests/SYNTAX_CHECKLIST.md). Para cambiar
gramática o semántica, actualiza la referencia, las pruebas y las páginas
temáticas afectadas en el mismo cambio.
