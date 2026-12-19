# Tokens

El lexer clasifica identificadores, literales, palabras reservadas, operadores,
puntuación e indentación. La lista exacta de keywords está en
[keywords.md](keywords.md); que exista un token no significa que la feature
esté completa en el compilador.

## Literales

```text
42       entero
3.14     flotante
"hello"  string
'a'      carácter
true/false booleanos
none     ausencia opcional normativa
```

El lexer también reconoce `null` como literal de puntero nulo (`ptr`), distinto
de la ausencia opcional `none`. `None` con mayúscula no es un literal.

## Operadores

El lexer reconoce, entre otros: `+ - * / % **`, `== != < > <= >=`,
`and or not`, `& | ^ ~ << >>`, `= :=`, asignaciones compuestas, rangos
`.. ..= ..<`, `? ?. ?? !`, `->` y `=>`. Ver
[operators.md](operators.md) y la referencia del lenguaje para contexto y
limitaciones.

## Indentación

Cambios de indentación generan tokens `Indent` y `Dedent`; `:` suele preceder
el bloque. La indentación de cuatro espacios es la convención recomendada.
