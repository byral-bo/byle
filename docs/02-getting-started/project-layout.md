# Layout de proyectos Byle

La CLI crea proyectos con `by new <nombre>` y variantes de plantilla. La
estructura convencional para una aplicación nativa es:

```text
myapp/
├── by.toml
├── src/
│   ├── main.by
│   └── lib.by
├── tests/
└── target/
    ├── debug/
    └── release/
```

Un archivo suelto se puede ejecutar o compilar sin manifiesto:

```sh
by run examples/hello.by
by check src/main.by
by build src/main.by
```

## Manifiesto `by.toml`

Los campos que entiende el parser del manifiesto incluyen metadatos de
proyecto, `[project]`, `[compiler]`, `[dependencies]`,
`[dev-dependencies]` y `[format]`. Ejemplo mínimo:

```toml
[project]
name = "myapp"
version = "0.1.0"
edition = "2024"
main = "src/main.by"

[compiler]
optimization = "O2"
target = "native"
debug = false

[dependencies]
# by-http = "1.0"
```

`main` es relativo a la raíz del proyecto y gobierna la selección del entry
point para `by run`, `by build` y `by check`. Cuando está vacío o no aparece, se
usa el orden convencional `app.byx`, `src/main.byx`, `src/main.by`. Si `main`
está configurado pero el archivo no existe, la CLI informa el error de lectura
de esa ruta en lugar de sustituirla silenciosamente por otro entry point.

## Tests y dependencias

`tests/` es el layout recomendado; el helper actual recoge archivos `.by`
directamente dentro de esa carpeta y no recorre subdirectorios
recursivamente. Validar `by test` antes de organizar suites anidadas. Las
dependencias declaradas se resuelven/instalan usando `by.lock` y la caché; una
instalación reproducible debe probarse desde caché vacía.

Ver también [comandos de build](build.md),
[gestor de paquetes](package-manager.md) y
[referencia de lenguaje](../15-byle-syntax-reference.md).
