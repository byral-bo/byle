# Structs y clases

La sintaxis declarativa reconoce `struct`, `class` y `abstract class`. La
semántica y la cobertura no son idénticas; no tratar `struct` como alias
automático de una clase final.

## Struct

```by
struct Point:
    x: i32
    y: i32
```

El AST actual representa structs con campos. Métodos, visibilidad individual,
valores por defecto y constructores personalizados para `struct` no están
definidos de forma equivalente a `class`. La sintaxis de construcción debe
probarse contra el parser y el backend antes de usarla como garantía de API.

## Clase y miembros

```by
class Counter:
    count: ^i32 = 0

    fn increment():
        this.count += 1

    fn value() i32:
        return this.count

counter = Counter(0)
counter.increment()
```

Los campos se escriben `name: Type`; `^T` indica mutabilidad. Los métodos se
declaran con `fn`, los estáticos con `static fn`. Si no se escribe constructor,
el parser sintetiza uno a partir de los campos de clase en los casos
implementados. Un constructor explícito usa el nombre de la clase como nombre
de método dentro del bloque.
Los parámetros sin prefijo son préstamos; si el constructor guarda un valor
Move en un campo propietario, declara la transferencia en el parámetro con
`^`, por ejemplo `new(^name: str): this.name = name`. Si el constructor solo
usa el valor temporalmente, déjalo prestado. `tests/syntax/05_classes.by`
ejercita el caso de transferencia explícita.

Las propiedades se escriben con tipo y bloques indentados `get:`/`set:`; no
existe una palabra reservada `property` confirmada.

## Herencia

```by
class Animal:
    fn speak() str:
        return "..."

class Dog :: Animal:
    fn speak() str:
        return "guau"
```

La forma `::` acepta un padre y nombres adicionales para contracts. Hay
resolución estática de métodos heredados en el lowering. La sintaxis no tiene
una palabra `override`. `super.method()` invoca estáticamente el método del
padre inmediato; E2E cubre overrides en tres niveles, argumentos y retorno
fallible. La herencia de clase no implica subtipado asignable: un valor de una
clase derivada no se acepta donde se declara la clase base (incluidos los
payloads de enum). Esta conversión requiere conservar el destructor concreto
del objeto al transferir ownership; el ABI actual aún no lleva esa información.
El dispatch dinámico cubierto actualmente se obtiene por `contract`, no por una
referencia polimórfica a una clase base. Aún falta
ampliar la matriz de resolución y fallos semánticos.

## Clases abstractas y finales

```by
abstract class Shape:
    fn area() f64

final class Circle:
    radius: f64
```

El parser acepta ambas declaraciones. `final class` conserva el modificador en
el AST y el typechecker rechaza heredar de ella; hay prueba semántica y E2E
negativo. Los contracts y las clases abstractas tienen pruebas semánticas de
firmas e implementación heredada; faltan casos E2E de instanciación/rechazo.

## Visibilidad de miembros de clase

No hay modificadores `public/private/protected`; la visibilidad se expresa por
prefijos: `name` es público, `_name` protegido (clase declarante y subclases)
y `__name` privado (solo la clase declarante). El análisis semántico aplica
estas reglas a métodos y campos. Hay pruebas semánticas para métodos/campos y
E2E para rechazo de acceso privado/protegido entre módulos y acceso protegido
desde una subclase externa; faltan más casos entre paquetes. No es una frontera
de seguridad en runtime.

## Pruebas que definen conformidad

- Campos mutables e inmutables, inicialización y asignación externa.
- Constructor sintetizado y explícito, defaults y herencia de campos.
- Métodos de instancia, estáticos, sobrecarga, propiedades get/set.
- Clase final heredada (rechazo semántico ya probado), clase abstracta instanciada (debe
  rechazarse) y abstract method no implementado (debe rechazarse).
- `super.method()` ya cubre varias capas, argumentos y retornos fallibles;
  mantener negativos para método inexistente y receptor fuera de una clase.
- Acceso público/protegido/privado desde módulo, clase y subclase; ampliar
  combinaciones para distintos tipos de declaración y paquetes.
