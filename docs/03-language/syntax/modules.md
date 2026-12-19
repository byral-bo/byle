# Módulos, imports y visibilidad

La referencia normativa es [Byle Syntax Reference](../../15-byle-syntax-reference.md).
Este documento describe la implementación actual y sus límites; no promete aún
encapsulación segura.

## Módulos y resolución

Un módulo es un archivo `.by`. Los puntos de una ruta se convierten en
directorios: `use util.text` busca `util/text.by` y también considera
`util/text/lib.by` o layouts de paquete. Los imports relativos con `~` se
resuelven respecto al directorio del archivo que importa. El driver agrega
rutas del proyecto, `std`, `packages` y paquetes descargados cuando están
disponibles.

```text
my_app/
├── by.toml
└── src/
    ├── main.by
    └── util/
        └── text.by
```

## Formas que reconoce el parser

```by
use util.text
use util.text as text
use util.text.{trim, normalize}
use util.text.*
use ~helpers.format

# También se conservan por compatibilidad:
import util.text
from util.text import trim
```

La forma recomendada para código nuevo es `use`. Aunque el parser permite
varias formas, el comportamiento de namespace/alias no debe suponerse
equivalente a los módulos de Python: el driver expande declaraciones dentro
del programa que compila. Deben completarse pruebas de alias, imports repetidos,
imports circulares, rutas anidadas y reexportaciones.

## Visibilidad aplicada en imports

| Nombre | Intención |
|---|---|
| `name` | Público |
| `_name` | No público; no se importa desde otro módulo |
| `__name` | Privado; no se importa desde otro módulo |

No existen modificadores `public`, `private` o `protected`. El driver filtra
las declaraciones superiores importadas por `use`, `import` y
`from ... import`: solo expone nombres públicos (sin prefijo `_`) y rechaza
importaciones selectivas de nombres no públicos. El AST conserva la
visibilidad aunque el prefijo se retire del nombre de métodos.

En clases, los métodos y campos aplican estas reglas en análisis semántico:
`name` es público, `_name` protegido (clase y subclases) y `__name` privado
(solo la clase declarante). Hay pruebas semánticas para métodos privados,
métodos protegidos y campos privados, además de E2E para métodos privados y
protegidos entre módulos y acceso protegido desde una subclase externa. Esto es
encapsulación estática del lenguaje, no una frontera de seguridad en runtime.
La matriz completa de imports para todos los tipos de declaración aún debe
ampliarse.

## Límites conocidos y pruebas requeridas

1. La prueba del driver cubre filtrado de funciones, clases, enums y aliases,
   y rechazo de imports selectivos no públicos para estas declaraciones.
2. E2E importa y ejecuta una función, clase, alias, enum y dos contracts
   públicos; negativos verifican imports privados e implementaciones de
   contract no válidas. También se prueba acceso privado/protegido entre
   módulos y acceso protegido desde una subclase externa. El dispatch
   síncrono mediante parámetros contract está probado para los métodos,
   argumentos y tipos de retorno cubiertos por
   `tests/syntax/24_contract_dispatch.by`; no implica que valores contract
   almacenados, devueltos o escapados sean compatibles. Véase
   [contracts](../types/traits.md).
3. Falta una matriz de imports para constantes, variables, reexportaciones y
   exports de paquetes.
4. Probar que un alias de módulo (`use path as alias`) permite la forma
   documentada `alias.symbol` sin filtrar símbolos al namespace local.
5. Probar imports desde archivos vecinos, `src/`, `std/` y paquetes instalados,
   además de rutas inexistentes, ciclos e imports repetidos.

## Proyecto

`by.toml` declara metadatos y dependencias; la selección del entry point
configurado tiene cobertura E2E en el caso de fixture documentado por la
checklist. El resolver reconoce layouts convencionales, pero esto no equivale
a una matriz completa de layouts de paquetes. Ver
[layout de proyectos](../../02-getting-started/project-layout.md).
