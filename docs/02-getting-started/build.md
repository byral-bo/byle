# Build y ejecución

La CLI actual es `by`; las formas verificables aparecen en `by help`.

## Archivo individual

```sh
by check examples/hello.by
by run examples/hello.by
by build examples/hello.by
by build examples/hello.by --target aarch64-apple-darwin
```

`by run` compila y ejecuta `.by`; `by build` genera un ejecutable nativo. El
nombre/salida se determina por la implementación actual; no documentar `-o`
hasta que la CLI lo soporte.
`by run --target` solo acepta un triple que coincida con el host, pues no puede
ejecutar un binario cruzado. Para compilar otro target usa `by build` y ejecuta
el artefacto en la plataforma correspondiente; para WASM usa el flujo de
[compilación WASM](../06-compiler/wasm.md).

## Proyecto

Desde el directorio del proyecto que contiene `by.toml`:

```sh
by check
by build
by build --release
by run
by test
```

La selección del entry point prioriza el campo `main` de `by.toml` cuando está
configurado; la resolución de esa ruta y el error ante un archivo ausente
tienen cobertura en `tests/fixtures/project_configured_main/` ejecutada por
`scripts/test-by.sh`. Sin `main`, se aplican las rutas convencionales descritas
en [layout de proyectos](project-layout.md). La matriz de layouts sigue siendo
limitada.

## Tests de repositorio

```sh
cargo test --workspace --locked
./scripts/test-by.sh ./target/release/by
./scripts/pre-release-check.sh
```

La compuerta de pre-release requiere `cargo-audit`. El éxito es evidencia de
los tests incluidos en esa compuerta en el host actual; no certifica cada API
del lenguaje/stdlib ni otras plataformas.
