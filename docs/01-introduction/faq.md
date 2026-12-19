# Preguntas frecuentes

## ¿Byle es de alto o bajo nivel?

Byle es un lenguaje compilado con acceso a punteros raw y FFI, además de una
sintaxis de alto nivel. El compilador genera ejecutables nativos mediante
LLVM. Que permita operaciones de bajo nivel no significa que todas las
garantías de memoria o todas las plataformas estén completamente verificadas.

## ¿Byle ofrece las mismas garantías de seguridad que Rust?

No. Byle tiene análisis de Move y préstamos para casos seleccionados, pero aún
no implementa ni verifica un modelo completo de ownership, lifetimes y
destrucción recursiva. Hay límites conocidos en `bytes`, structs/arrays con
campos owning, combinaciones de payloads `Result` y FFI. Consulta
[ownership](../03-language/types/ownership.md) y la
[matriz de conformidad](../../tests/SYNTAX_CHECKLIST.md).

## ¿Byle tiene recolector de basura?

No tiene un garbage collector. El runtime expone allocación/liberación y el
análisis MIR inserta algunos destructores para valores Move vivos al retornar
de funciones y para payloads `Result` cubiertos por `match`. No garantiza
liberación automática universal ni finalización LIFO de todos los recursos;
los punteros raw y `bytes` requieren especial cuidado.

## ¿Por qué no hay `let`, `var` o `mut`?

Las variables son inmutables por defecto y se declaran con `name = value`.
`^T` marca un binding mutable:

```by
count: ^i32 = 0
count += 1
```

## ¿Por qué se usa `^` para mutabilidad y `&` para préstamos?

Es una decisión sintáctica del lenguaje. Los símbolos tienen usos
contextuales: `^` también aparece como operador XOR; `&T` y `^&T` describen
formas de préstamo. Su presencia en la sintaxis no implica enforcement
completo de aliasing o lifetimes.

## ¿Dónde está el runtime?

El runtime nativo vive en `crates/byc_runtime/src/`; el subconjunto WASM está
en `crates/byc_runtime_wasm/`. La lista de módulos y su cobertura se mantiene
en [la documentación de la biblioteca estándar](../04-standard-library/README.md).
