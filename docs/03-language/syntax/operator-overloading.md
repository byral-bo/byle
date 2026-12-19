# Sobrecarga de operadores

Byle permite definir sobrecargas de operadores binarios como métodos de clase.
El método recibe `this` y exactamente un parámetro para el operando derecho.
Debe declarar un tipo de retorno no `void`; el checker valida el tipo del
operando derecho y exige que los operadores de comparación devuelvan `bool`.

## Mapping implementado

| Operador binario | Método | Estado de ejecución E2E |
|---|---|---|
| `+` | `op_add` | Verificado en `tests/syntax/11_operators.by`. |
| `-` | `op_sub` | Verificado en `tests/syntax/11_operators.by`. |
| `*` | `op_mul` | Verificado en `tests/syntax/85_operator_overloads.by`. |
| `/` | `op_div` | Verificado en `tests/syntax/85_operator_overloads.by`. |
| `%` | `op_mod` | Verificado en `tests/syntax/85_operator_overloads.by`. |
| `==` | `op_eq` | Verificado en `tests/syntax/11_operators.by`. |
| `!=` | `op_ne` | Verificado en `tests/syntax/85_operator_overloads.by`. |
| `<`, `>`, `<=`, `>=` | `op_lt`, `op_gt`, `op_le`, `op_ge` | Verificados en `tests/syntax/85_operator_overloads.by`. |

La fixture ejecuta los once operadores binarios sobre una clase y comprueba
resultados verdaderos y falsos de las comparaciones. Los negativos 113–117
rechazan tipo de operando incorrecto, retorno de comparación no booleano,
aridad inválida y retorno omitido o `void`. Esta cobertura no prueba todos los
tipos ni todos los targets. Los límites y la evidencia se mantienen en la
[matriz de conformidad](../../../tests/SYNTAX_CHECKLIST.md).

## Ejemplo ejecutable

```by
final class Vec2:
    x: f64
    y: f64

    fn op_add(this, other: Vec2) Vec2:
        return Vec2 { x: this.x + other.x, y: this.y + other.y }

fn main() i32:
    a = Vec2 { x: 1, y: 2 }
    b = Vec2 { x: 3, y: 4 }
    sum = a + b
    if sum.x != 4 or sum.y != 6:
        return 1
    return 0
```

La fixture `tests/syntax/11_operators.by` también cubre suma, resta, igualdad,
precedencia y asociatividad de algunos operadores nativos.

## Operadores unarios y de indexación

| Sintaxis | Método de instancia | Firma comprobada | Cobertura |
|---|---|---|---|
| `-value` | `op_neg` | Sin operandos explícitos; retorno no `void`. | Fixture 86 ejecuta negación aritmética sobre una clase. |
| `!value` | `op_not` | Sin operandos explícitos; retorno `bool`. | Fixture 86 comprueba valores verdaderos y falsos. |
| `value[index]` | `op_index` | Un parámetro de índice; retorno no `void`. | Fixture 86 ejecuta lectura y negativos 120, 124 rechazan tipo de índice incorrecto o método ausente. |
| `value[index] = item` | `op_index_set` | Índice y valor; retorno explícito `void`. | Fixture 86 ejecuta escritura con getter y también setter-only; negativos 121–127 comprueban valor, aridad, retorno y ausencia del método. |

La asignación indexada llama al setter directamente; no requiere que exista
`op_index`. El retorno `void` del setter debe escribirse explícitamente para
que la firma del método coincida con el ABI generado. La fixture
`tests/syntax/88_generic_operator_overload.by` ejecuta `op_eq`, `op_not`,
`op_index` y `op_index_set` en `Box<i32>`; la prueba negativa 128 verifica que
`Box<i32>` no acepte un operando `Box<str>` para `op_eq`.

## Implementado en lowering, aún no establecido como comportamiento

Las sobrecargas de clases genéricas se verifican para un tipo concreto en
`tests/syntax/88_generic_operator_overload.by`. La fixture
`tests/syntax/89_inherited_operator_overload.by` verifica resolución a través
de dos niveles de herencia para suma, igualdad, negación e indexación, y
confirma que se elige el override más cercano. La conversión implícita de una
subclase al tipo base declarado como operando no está implementada; por eso la
fixture pasa explícitamente un objeto de la clase base a esos métodos. Otros
parámetros genéricos y targets siguen sin estar establecidos. Los operadores
compuestos y la precedencia/asociatividad tienen cobertura separada en
`tests/syntax/87_compound_assignments.by` y en pruebas del parser. El operador
bitwise `~` no tiene un mapping de sobrecarga documentado.
