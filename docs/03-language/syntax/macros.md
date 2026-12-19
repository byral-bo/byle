# Macros y atributos

Byle no tiene actualmente un sistema de macros. El parser reconoce únicamente
los atributos `#[test]` y `#[bench]` antes de una función; no son macros ni
permiten generar código.

| Capacidad | Estado actual |
|---|---|
| `#[test]` | Reconocido para funciones de prueba y ejecutado por `by test`. |
| `#[bench]` | Reconocido como función de benchmark; no genera código. |
| Macros declarativas (`macro_rules!`) | No implementadas. |
| Macros procedurales y `derive` | No implementadas. |
| Evaluación de funciones en compilación | No implementada. |

Para reutilizar lógica hoy, usa funciones y genéricos dentro de las
capacidades que documenta la sección de [genéricos](../types/generics.md):

```by
fn identity<T>(value: T) T:
    return value
```

La sintaxis de atributos aceptada por el parser está limitada a `#[test]` y
`#[bench]`; cualquier otro nombre produce un error. No atribuyas a estos
atributos generación automática de implementaciones o serialización.

## Referencias

- [Atributos](attributes.md)
- [Genéricos](../types/generics.md)
