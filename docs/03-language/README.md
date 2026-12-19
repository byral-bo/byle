# Lenguaje Byle

La [referencia de sintaxis](../15-byle-syntax-reference.md) es el punto de
entrada normativo; [Byle en breve](quick-reference.md) ofrece un resumen para
consulta rápida. Las páginas temáticas explican el diseño y anotan los límites
conocidos; no se debe interpretar su existencia como garantía de
implementación completa. La evidencia de pruebas está en
[`tests/SYNTAX_CHECKLIST.md`](../../tests/SYNTAX_CHECKLIST.md).

| Subdirectorio | Contenido |
|---------------|-----------|
| `lexical/` | Tokens, palabras reservadas, literales y operadores |
| `syntax/` | Variables, funciones, expresiones, sentencias e imports |
| `types/` | Primitivos, compuestos, clases, enums y genéricos |
| `memory/` | Ownership, move, copy, clone y allocación |
| `concurrency/` | Async/await, threads, channels y sincronización |
| `error-handling/` | Opcionales, resultados, panic y diagnósticos |
| `ffi/` | Interoperabilidad C, ABI y librerías nativas |
