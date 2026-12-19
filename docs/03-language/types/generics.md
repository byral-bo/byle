# Genéricos

El parser reconoce parámetros de tipo `<T>` en funciones, clases, structs y
aliases, y argumentos `<Type>` en tipos. Los aliases transparentes genéricos
se expanden sustituyendo sus parámetros en análisis semántico y MIR, también
en cadenas de aliases; hay pruebas semánticas para aliases de opcionales/listas
y una prueba release que importa y ejecuta un alias genérico de lista anidado.
La aridad de aliases y tipos genéricos declarados por el usuario se valida
incluso si un alias está sin usar. Constraints, inferencia y monomorfización
todavía requieren pruebas por combinación; la sintaxis reconocida no garantiza
por sí sola que cada constraint se aplique.

```by
fn identity<T>(value: T) T:
    return value

answer = identity(42)
```

Clase genérica con retorno de un campo Copy:

```by
class Box<T: Copy>:
    value: T

    fn get() T:
        return this.value
```

`Box<T: Copy>` permite devolver el campo `T` por valor porque el receptor es
prestado y el constraint limita sus instancias a valores clasificados como
Copy por el checker. La inferencia valida el constraint tanto para literales
como para llamadas posicionales a constructores: las instancias con `i32`
pasan y las que usan `str` se rechazan en
`tests/negative/28_generic_copy_constraint.by` y
`tests/negative/30_generic_copy_constructor.by`.
`tests/syntax/10_generics.by` ejecuta métodos especializados en clases creadas
con constructor sintetizado y con uno explícito cuyo cuerpo copia parámetros a
campos; también prueba otro constructor explícito con una inicialización
condicional observable en un campo (ambas ramas). Un default de campo constante
omitido también se ejercita. Los defaults que dependan de parámetros previos y
las interacciones amplias con ownership/herencia aún requieren cobertura.

## Constraints

El parser reconoce `T: Constraint`. La comprobación `Copy` descrita arriba se
limita a clases genéricas y a retornos directos de campos; no demuestra que
cualquier constraint esté implementado. Las interacciones de constructores
genéricos con ownership, defaults e herencia requieren cobertura adicional.

Alias genérico:

```by
type Maybe<T> = T?
type Values<T> = [T]
type Identity<T> = T

maybe: Maybe<i32> = none
values: Values<i32> = [1, 2, 3]
answer: Identity<i32> = 42
```

## Tipos genéricos anidados

El parser separa contextualmente los cierres `>>` de parámetros de tipo
anidados. Hay pruebas de parser y E2E para tres niveles sin espacios:
`Outer<Middle<Inner<i32>>>`. Aún falta cubrir combinaciones con `?`, `!`, tipos
de función y arrays.

## Evidencia requerida

Probar inferencia explícita/implícita, múltiples parámetros, constraints
satisfechas e incumplidas, tipos recursivos/anidados, clases genéricas,
métodos genéricos, enums genéricos, errores legibles y monomorfización de
instancias múltiples.
