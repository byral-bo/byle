# Compilación WebAssembly

**Estado:** experimental; el target no tiene todavía paridad con el runtime nativo.

## Alcance verificado

Byle puede generar y enlazar un módulo `wasm32-unknown-unknown` para programas
con un punto de entrada `main`. El smoke test [`scripts/test-wasm.sh`](../../scripts/test-wasm.sh)
compila `tests/wasm_smoke.by`, valida el módulo con Node.js y lo ejecuta. Ese
caso verifica el ABI de punteros de 32 bits, conversión de `i64` a cadena,
`strlen`, liberación y exportación de `main`; no implica que toda la librería
estándar funcione en WASM.

El runtime WASM actual proporciona asignación mediante `dlmalloc`, las
operaciones de cadena y lista implementadas en
[`crates/byc_runtime_wasm`](../../crates/byc_runtime_wasm/src/lib.rs), y exporta
la memoria lineal y `main`. `by_print`/`by_println` todavía no producen salida:
no existe integración de consola JavaScript. El acceso al DOM, `fetch`, sistema
de archivos, sockets y threads tampoco está implementado en este runtime.

El backend UI `web` para archivos `.byx` genera JavaScript y es un camino
separado; no debe confundirse con compilar código `.by` a WebAssembly. No hay
un paquete `web` con bindings DOM/Fetch listo para usar.

## Requisitos

- Rust con el target `wasm32-unknown-unknown`:

  ```sh
  rustup target add wasm32-unknown-unknown
  ```

- LLVM con backend WebAssembly y `wasm-ld` (o una versión con sufijo, como
  `wasm-ld-18`). Si el ejecutable tiene otro nombre o ubicación, configúralo
  con `WASM_LD=/ruta/a/wasm-ld`.
- Node.js para correr el smoke test.

## Compilar y validar

```sh
cargo build --locked -p byc_runtime_wasm --target wasm32-unknown-unknown
by build tests/wasm_smoke.by --target wasm32-unknown-unknown
node -e 'const fs=require("node:fs"); const m=new WebAssembly.Module(fs.readFileSync("target/debug/wasm_smoke")); const i=new WebAssembly.Instance(m,{}); if(i.exports.main()!==20) process.exit(1)'
```

Para ejecutar todas las comprobaciones anteriores con diagnósticos y
precondiciones, usa:

```sh
WASM_LD=/ruta/a/wasm-ld bash scripts/test-wasm.sh
```

El artefacto actual queda en `target/debug/<nombre-base>` y su contenido es un
módulo `.wasm`, aunque el nombre no lleve esa extensión. El linker exporta
`main` y `memory`; el `main` generado debe llamarse desde el host WebAssembly.

## Limitaciones y siguiente cobertura

- El runtime no importa APIs del navegador. La impresión es un no-op.
- Solo están cubiertas las funciones ejercitadas por el smoke test y las
  pruebas unitarias del crate WASM. Los wrappers nativos de `std/` no se
  consideran portados por el hecho de compilar para este target.
- No se han verificado módulos con varias unidades, dependencias nativas,
  memoria agotada, excepciones/panic, ABI de structs ni ejecución en todos los
  motores y navegadores.
- Antes de declarar estable este target, ampliar el smoke test con colecciones,
  retornos `void`, errores, tests de límites y módulos reales de la stdlib; e
  implementar explícitamente el host JavaScript requerido para consola y web.
