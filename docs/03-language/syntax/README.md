# Sintaxis

La [referencia principal del lenguaje](../../15-byle-syntax-reference.md)
resume la sintaxis y declara explícitamente las limitaciones conocidas. Los
documentos de esta sección son explicativos; si difieren de la referencia,
debe corregirse la diferencia antes de considerar congelada esa regla.

| Documento | Tema |
|---|---|
| [variables](variables.md) | Declaraciones, mutabilidad, constantes y destructuring |
| [funciones](functions.md) | Parámetros, retornos, funciones genéricas, closures y async |
| [expresiones](expressions.md) | Operadores, llamadas y expresiones |
| [statements](statements.md) | Control de flujo y declaraciones de bloque |
| [módulos](modules.md) | Resolución de archivos, imports y visibilidad |
| [pattern matching](pattern-matching.md) | `match`, patrones y límites de exhaustividad |
| [atributos](attributes.md) | Atributos reconocidos como tests |
| [macros](macros.md) | Estado de macros |
| [interpolación](string-interpolation.md) | Strings interpolados |
| [errores](error-propagation.md) | Opcionales, fallibles y propagación `!` |
| [sobrecarga](operator-overloading.md) | Métodos de operadores efectivamente soportados |
| [UI](ui-syntax.md) | Sintaxis `.byx`, subsistema experimental separado |

Una característica se marca implementada solo cuando tiene pruebas del parser,
semántica y ejecución apropiadas; aceptación léxica por sí sola no basta.
