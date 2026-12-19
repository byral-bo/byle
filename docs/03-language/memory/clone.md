# `clone()` y copias explícitas

`clone()` no es una operación universal para todos los tipos no-Copy. En el
lowering actual hay implementaciones integradas para `str`, listas dinámicas y
diccionarios. Otros tipos pueden ofrecer un método de usuario llamado
`clone`, pero su comportamiento lo define ese método.

## Strings

Para `str`, `clone()` crea una nueva asignación con una copia de los bytes:

```by
original = "hola"
copia = original.clone()
print(original)
print(copia)
```

Ambos valores son strings owned independientes y deben liberarse según el
ownership administrado por el compilador/runtime. La limpieza automática de
resultados `by_clone_str` aún requiere cobertura adicional en paths con varias
salidas; consulta la [matriz de conformidad](../../../tests/SYNTAX_CHECKLIST.md)
antes de depender de esos casos.

## Listas y diccionarios

El runtime crea un contenedor nuevo y copia sus elementos/entradas. En listas,
los elementos se copian como valores de máquina (`i64`); no se clonan
recursivamente los objetos a los que esos valores pudieran apuntar. Por eso,
`list.clone()` es una copia del contenedor, no una garantía de copia profunda
de sus elementos. El diccionario actual almacena claves `str` y valores `i64`.

La API integrada no promete `clone()` para arrays fijos ni clases. Un método
`clone` definido por el usuario en una clase es una llamada ordinaria y no
recibe automáticamente una implementación de copia.

## Estado y límites

El parser/typechecker y el lowering deben verificarse juntos para cada forma y
tipo. El hecho de que un tipo sea Move no implica que tenga `clone()`, y la
presencia de un método `clone()` no establece por sí sola que haga una copia
profunda. La liberación, aliasing y propiedad de elementos de colecciones
requieren pruebas por tipo y por flujo de control.

Ver también [ownership](../types/ownership.md), [move](move.md) y la
[matriz de conformidad](../../../tests/SYNTAX_CHECKLIST.md).
