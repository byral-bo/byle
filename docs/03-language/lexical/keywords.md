# Palabras reservadas

Esta lista describe palabras reconocidas por el lexer actual. La reserva léxica
no implica que una construcción esté completamente implementada en análisis
semántico o backend.

```text
fn class final abstract abs struct enum contract
if elif else while for in loop match
return break continue defer guard unsafe
async await const static
true false none null
ok error
use import from as is super
get set
and or not
```

`none` representa ausencia opcional y `null` un puntero nulo; no son
intercambiables. `super.method()` despacha al método del padre inmediato.

Los nombres de tipos como `i32`, `str`, `bool`, `ptr` y `bytes` son
identificadores, no keywords especiales del lexer.

## No son palabras reservadas

`let`, `var` y `mut` no son palabras reservadas ni formas de declaración
admitidas. Las variables se escriben `name = value` y la mutabilidad se indica
con `^T`. `public`, `private` y `protected` no son modificadores: la
convención actual usa prefijos `_` y `__`, cuyo enforcement está incompleto.
`self` puede aparecer como identificador, pero la convención documentada es
`this`.

## Nota sobre `const`

`const` se reconoce para funciones constantes en los puntos soportados por el
parser. Para declarar una constante ordinaria se usa `NAME := value`; no usar
`const NAME = value` como sintaxis de variable.
