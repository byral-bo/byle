# Interpolación de strings

**Estado:** el parser, typechecker y lowering implementan interpolación
`{...}`. El E2E
[`tests/syntax/39_string_interpolation.by`](../../../tests/syntax/39_string_interpolation.by)
verifica identificadores `str`, enteros, `bool`, `f32`, `f64` y un `char`
Unicode, suma, llamada a función, salida exacta y llaves literales/escapadas.
[`tests/syntax/40_string_interpolation_order.by`](../../../tests/syntax/40_string_interpolation_order.by)
y `scripts/test-by.sh` verifican que dos expresiones con efectos ocurran una
vez y en orden (`A`, luego `B`). Los tipos que no se convierten son rechazados
por el typechecker; no asumir que cualquier expresión o tipo Byle funciona
dentro de llaves.

## Forma reconocida

```by
name = "Ana"
message = "Hola, {name}!"
```

El parser extrae el contenido entre llaves y lo procesa como expresión. Las
llamadas y expresiones aritméticas simples están cubiertas por E2E. Se admiten
llaves escapadas `\\{` y `\\}` para producir delimitadores literales. Una
llave de cierre sin pareja es texto literal; una apertura de interpolación sin
cierre produce error de parseo. Se convierten a texto `str`, tipos enteros,
`f32`/`f64`, `bool` (`true`/`false`) y `char` (Unicode escalar en UTF-8). Los
demás tipos deben convertirse explícitamente con `.to_str()` cuando esté
disponible. La expresión se analiza por separado; esto no demuestra que
interpolaciones anidadas, bloques, cierres o todas las expresiones multilínea
estén soportadas.

Los strings multilínea y la interpolación son características distintas. No
se garantiza interpolación dentro de cada variante de literal hasta que haya
pruebas específicas.

## Semántica pendiente de fijar

El lowering mantiene las partes `str`, usa conversiones específicas para
enteros, flotantes, booleanos y caracteres, y crea una string temporal por
conversión. El typechecker rechaza colecciones, structs, opciones y otros
tipos sin conversión implícita. Las expresiones se evalúan una vez, de
izquierda a derecha, en el subconjunto probado por el caso E2E. Los casos con
control de flujo, salida temprana o closures todavía necesitan cobertura.

## Cobertura necesaria

Faltan pruebas de acceso a campos, `.to_str()` explícito para tipos complejos,
expresiones con efectos que incluyan control de flujo/closures, strings
multilínea y errores de parseo adicionales. La matriz no debe considerar
completa la interpolación hasta cerrar esos casos.

Consulta [expresiones](expressions.md) y [literales](../lexical/literals.md).
