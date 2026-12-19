# RFC-0001: evolución histórica de Move y préstamos

**Estado:** registro histórico de la transición de diseño asociada a v0.6; no
es la especificación normativa del compilador actual.

> Las tablas de este documento describen la propuesta de aquella migración,
> no una garantía de que todo tipo no-Copy se mueva o se destruya
> correctamente hoy. Consulta las reglas verificadas de
> [ownership](../../03-language/types/ownership.md), la
> [clasificación Move](../../03-language/memory/move.md) y la
> [referencia del lenguaje](../../15-byle-syntax-reference.md).

## Contexto de la migración

La propuesta original de v0.5 describía parámetros prestados por defecto y
`^T` para transferencia/mutabilidad explícita. La revisión de v0.6 adoptó
`^T` para declarar bindings mutables, `&T` para préstamos inmutables y `^&T`
para préstamos mutables. La sintaxis ordinaria de parámetros pasó a expresarse
por valor, con ownership analizado para las familias de tipos soportadas.

```by
fn inspect(text: &str):
    print(text)

fn update(text: ^&str):
    text = "actualizado"

fn consume(text: str):
    print(text)
```

Estos ejemplos ilustran las formas sintácticas, no prueban todas las reglas de
aliasing, lifetimes, movimientos parciales o limpieza de recursos.

## Decisión histórica

| Forma | Significado de diseño |
|---|---|
| `^T` | Binding mutable |
| `&T` | Préstamo inmutable |
| `^&T` | Préstamo mutable |
| parámetro `T` | Parámetro por valor; el ownership depende del tipo y de la ruta del pipeline |

La implementación actual rastrea como Move solo determinadas familias, según
`is_move_type` en `crates/byc_mir/src/mir/mod.rs`. Arrays fijos, structs,
`bytes`, slices y `Result` requieren las salvedades de la documentación
normativa; no extrapolar la propuesta de “move por defecto” a ellos.

La motivación de la transición fue hacer más explícitos los préstamos y la
mutabilidad en el código. La decisión no implica que Byle tenga las mismas
garantías de seguridad que Rust.
