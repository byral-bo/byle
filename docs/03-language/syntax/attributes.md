# Atributos

Los atributos son metadatos escritos antes de una declaración. El soporte y
efecto de cada atributo debe confirmarse en parser, driver y pruebas; que el
parser acepte `#[...]` no implica que el CLI ejecute esa función.

## `#[test]`

El parser registra el atributo y `by test` ejecuta las funciones de prueba
top-level de los archivos `.by` ubicados directamente dentro del directorio
`tests/` del proyecto. Las funciones no pueden recibir parámetros; cada una se
compila y ejecuta en un proceso separado.

```by
use std.testing.{Assert}

#[test]
fn test_addition():
    Assert.eq(2 + 2, 4)
```

La búsqueda no es recursiva. `#[bench]` también se reconoce y el CLI actual lo
ejecuta como una prueba ordinaria; no realiza mediciones de rendimiento ni
ofrece un formato de benchmark estable.

## `#[bench]`

El parser reconoce la forma, pero no se documenta aquí un runner de benchmarks
estable ni su formato de salida. Trátalo como experimental hasta que exista
una prueba de integración del comando correspondiente.

## Importaciones

`use module.name` pertenece a la sintaxis de módulos, no es un atributo. La
resolución de rutas, visibilidad y selección de símbolos tiene limitaciones
conocidas; consulta [modules](modules.md) antes de asumir encapsulación.

No se promete soporte general para atributos personalizados, macros de
atributos ni atributos de clase/módulo.
