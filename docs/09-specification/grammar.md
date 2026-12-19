# Gramática de referencia

Este EBNF resume la sintaxis reconocida por el parser Rust actual. No define
por sí solo la semántica ni garantiza que cada forma sea aceptada por el
typechecker, backend o runtime. Para el estado de implementación y la evidencia
de ejecución, consulta la [referencia del lenguaje](../15-byle-syntax-reference.md)
y la [matriz de conformidad](../../tests/SYNTAX_CHECKLIST.md).

La gramática es intencionalmente de alto nivel: indentación, precedencia de
operadores y algunas formas contextuales se describen en los capítulos
específicos y en el parser. Los nombres entre comillas son tokens; `[...]`
denota una parte opcional y `{...}` repetición EBNF, salvo cuando aparecen
literalmente dentro de una producción de tipo.

## Archivos y declaraciones

```ebnf
program          = { declaration | statement } ;
declaration      = function_decl | class_decl | struct_decl | enum_decl
                 | contract_decl | type_alias | import_decl | extern_decl
                 | variable_decl | constant_decl ;

function_decl    = [ "const" ] [ "async" ] "fn"
                   identifier [ type_params ] parameters [ "->" ] [ type ] ":" block ;
extern_decl      = "extern" "fn" identifier parameters [ type ] ;
parameters       = "(" [ parameter { "," parameter } [ "," ] ] ")" ;
parameter        = [ "^" ] [ "..." ] identifier [ ":" type ]
                   [ "=" expression ] ;
type_params      = "<" type_param { "," type_param } ">" ;
type_param       = identifier [ ":" type ] ;

class_decl       = [ "final" | "abstract" ] "class" identifier [ type_params ]
                   [ inheritance ] ":" block ;
inheritance      = "::" base_type { "," base_type } ;
base_type        = identifier [ "<" type { "," type } ">" ] ;
struct_decl      = "struct" identifier [ type_params ] ":" block ;
enum_decl        = "enum" identifier [ type_params ] ":" block ;
contract_decl    = "contract" identifier [ type_params ] ":" block ;
type_alias       = "type" identifier [ type_params ] "=" type ;
```

La producción de parámetros resume las formas comunes; restricciones
contextuales como `self`/`this` y validez de combinaciones de modificadores
pertenecen al parser y al análisis semántico. Un parámetro variádico debe ser
el último y omitir el valor por defecto. En el cuerpo tiene tipo `[T]`; la
llamada empaqueta en él los argumentos restantes y el checker valida cada uno
contra `T`. `^...` solo admite elementos `Copy` hasta implementar ownership y
destrucción de elementos propietarios en el ABI.
Las declaraciones `extern fn` no admiten parámetros variádicos mientras no
esté implementado el ABI C.
`::` declara una lista de bases. El análisis semántico determina si el primer
nombre es la clase padre: cuando es una clase, los nombres restantes son
contracts; cuando es un contract, todos los nombres son contracts.
Se permite como máximo una clase padre y debe aparecer antes de los contracts.
La gramática reconoce argumentos genéricos en bases y parámetros genéricos en
declaraciones de contracts; el análisis semántico aún los rechaza hasta que la
especialización esté implementada de extremo a extremo. La lista no puede
quedar vacía después de `::`, repetir nombres ni terminar en coma.

## Tipos

```ebnf
type             = base_type { type_suffix } ;
type_suffix      = "?" | "!" ;
base_type        = primitive_type | qualified_type | generic_type
                 | list_type | fixed_array_type | dict_type | set_type
                 | tuple_type | function_type | borrow_type
                 | mutable_type | slice_type ;

list_type        = "[" type "]" | "{" type "}" | "list" "<" type ">" ;
fixed_array_type = "[" type "," expression "]" ;
dict_type        = "{" type ":" type "}" ;
set_type         = "set" "<" type ">" ;
tuple_type       = "(" type { "," type } [ "," ] ")" ;
function_type    = "fn" "(" [ type { "," type } ] ")" [ type ] ;
borrow_type      = "&" type ;
mutable_type     = "^" type | "^" "&" type ;
slice_type       = "&" "[" type "]" ;
generic_type     = qualified_type "<" type { "," type } ">" ;
primitive_type   = "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32"
                 | "u64" | "f32" | "f64" | "bool" | "char" | "str"
                 | "bytes" | "ptr" | "void" ;
qualified_type   = identifier { "." identifier } ;
```

`?` y `!` son sufijos: `T?` es opcional y `T!` es fallible. `none` representa
ausencia opcional; `null` es un literal distinto para `ptr`. `[T]` es la forma
canónica de lista; `{T}` y `list<T>` son aliases heredados. El parser reconoce
las formas anteriores, pero su disponibilidad semántica y de runtime varía;
`never`, por ejemplo, no es un tipo implementado. Consulta la tabla de tipos
compuestos en la [referencia principal](../15-byle-syntax-reference.md#3-tipos).

## Sentencias y bloques

```ebnf
block            = NEWLINE INDENT { statement | declaration } DEDENT ;
statement        = variable_decl | typed_decl | constant_decl | assignment
                 | if_stmt | while_stmt | for_stmt | match_stmt
                 | return_stmt | break_stmt | continue_stmt | defer_stmt
                 | guard_stmt | unsafe_block | expression ;
variable_decl    = identifier "=" expression ;
typed_decl       = identifier ":" type "=" expression ;
constant_decl    = identifier ":=" expression ;
assignment       = expression assignment_operator expression ;
assignment_operator = "=" | "+=" | "-=" | "*=" | "/=" | "%="
                    | "&=" | "|=" | "^=" ;
if_stmt          = "if" expression ":" block
                   { "elif" expression ":" block }
                   [ "else" ":" block ] ;
while_stmt       = "while" expression ":" block ;
for_stmt         = "for" pattern "in" expression ":" block ;
match_stmt       = "match" expression ":" NEWLINE INDENT
                   { pattern ":" block } DEDENT ;
return_stmt      = "return" [ expression ] ;
unsafe_block     = "unsafe" ":" block ;
pattern          = "_" | literal | identifier | qualified_type
                 | pattern "|" pattern
                 | qualified_type "(" [ pattern { "," pattern } ] ")" ;
```

Esta notación no especifica la precedencia de operadores ni todas las formas
de patrones, asignaciones compuestas, `defer` y `guard`; esos detalles deben
seguir el parser y sus pruebas, no inferirse de este resumen.

## Expresiones

```ebnf
expression       = literal | identifier | unary_expr | binary_expr
                 | call | index | member_access | collection_literal
                 | if_expr | match_expr | await_expr | async_expr
                 | "(" expression ")" ;
call             = expression "(" [ expression { "," expression } ] ")" ;
index            = expression "[" expression "]" ;
await_expr       = "await" expression ;
async_expr       = "async" ":" block | "async" expression ;
literal          = INTEGER | FLOAT | STRING | CHAR | "true" | "false"
                 | "none" | "null" ;
unary_expr       = unary_operator expression ;
binary_expr      = expression binary_operator expression ;
member_access    = expression "." identifier ;
collection_literal = "[" [ expression { "," expression } ] "]"
                   | "{" [ expression ":" expression
                     { "," expression ":" expression } ] "}"
                   | "set" "{" [ expression { "," expression } ] "}" ;
if_expr          = "if" expression ":" block [ "else" ":" block ] ;
match_expr       = "match" expression ":" block ;
unary_operator   = "-" | "+" | "!" | "~" | "^" | "&" | "*" ;
binary_operator  = "+" | "-" | "*" | "/" | "%" | "==" | "!="
                 | "<" | ">" | "<=" | ">=" | "and" | "or" | "??"
                 | ".." | "..=" | "as" ;
```

Las listas literales usan `[...]`, los diccionarios `{key: value}` y los sets
`set{...}`. `none` y `null` son literales distintos.

## Imports

```ebnf
import_decl      = "use" [ "~" | "." ] import_path
                   [ ".{" identifier { "," identifier } "}"
                   | ".*" | "as" identifier ]
                 | "import" [ "~" ] import_path [ "as" identifier ]
                 | "from" [ "~" ] import_path "import"
                   identifier { "," identifier } [ "as" identifier ] ;
import_path      = identifier { "." identifier } ;
```

La resolución de rutas y la visibilidad pública son reglas del driver y del
análisis semántico; esta gramática no establece por sí sola qué nombres se
pueden importar.

## Referencias de implementación

- [Referencia de sintaxis y estado de implementación](../15-byle-syntax-reference.md)
- [Lexer y parser](../06-compiler/pipeline.md)
- [Sintaxis detallada](../03-language/syntax/README.md)
- [Pruebas de conformidad](../../tests/SYNTAX_CHECKLIST.md)
