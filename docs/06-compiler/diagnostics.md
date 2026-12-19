# Diagnostics

Esta página enlaza al catálogo vigente de diagnósticos. La lista de códigos,
títulos y severidades se mantiene en
[`03-language/error-handling/diagnostics.md`](../03-language/error-handling/diagnostics.md),
y su implementación en `crates/byc_core/src/diagnostic.rs`. No se mantiene una
segunda tabla aquí para evitar códigos y descripciones divergentes.

Las posiciones de código de usuario permanecen relativas al archivo fuente,
incluido cuando el pipeline inyecta declaraciones internas. Los errores de
visibilidad de implementaciones de contratos usan `BYLE-E0022`.
