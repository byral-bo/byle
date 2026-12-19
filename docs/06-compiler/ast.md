# AST (Abstract Syntax Tree)

> Representation estructurada del program after del parsing.
> Crate: `byc_core/src/ast.rs` (~1372 lines).

## Responsabilidad

El AST is representscion intermedia between parbe y resto del compiler.
Es un arbol que refleja directamente syntax del program. A diferencia del HIR,
 AST rehas estructura sintactica exacta (incluyendo sugar sintactico).

## Estructura principal

```
Module
├── Declarations
│ ├── Function → fn declarations
│ ├── Class → class / final class
│ ├── Enum → enum variants
│ ├── Contract → contract (traits)
│ ├── Variable → global variables
│ ├── Constant → NAME := expr
│ ├── TypeAlias → type alias
│ └── Import → from/import
└── Statements (module-level)
 ├── Variable
 ├── Expression
 ├── If / While / For / Match
 └── Return / Break / Continue
```

## Typis (AstType)

```rust
 enum AstType {
 Primitive { name: String, span: Span },
 Ube { name: String, span: Span },
 Generic { name: String, args: Vec<AstType>, span: Span },
 Optional { inner: Box<AstType>, span: Span }, // T?
 Error { inner: Box<AstType>, span: Span }, // T!
 Dict { key: Box<AstType>, value: Box<AstType>, span: Span }, // {K: V}
 FnPtr { params: Vec<AstType>, return_: Box<AstType>, span: Span },
 Mutable { inner: Box<AstType>, span: Span }, // ^T
 Borrow { inner: Box<AstType>, span: Span }, // &T
 Array { inner: Box<AstType>, size: usize, span: Span }, // [T, N]
 Ptr { span: Span },
}
```

> **Nota:** `[T]` produce `AstType::List`; `{T}` y `list<T>` se normalizan
> también a `List` por compatibilidad. `{K: V}` produce `AstType::Dict`.
> Los tipos de array fijo usan `AstType::Array`; los literales de struct se
> representan en la variante de expresión correspondiente.

## Span

Cada nodo del AST has un `Span` que indicatis su position exacta en code source:

```rust
 struct Span {
 start: usize, // byte offset
 end: usize, // byte offset
 line: u32,
 column: u32,
}
```

Los spans are fundamentalis for reportar errors with ubicacion precisa.

## Example

```by
# Code source
fn add(a: i32, b: i32) i32:
 a + b
```

Produce un AST como:

```
Module
└── Function "add"
 ├── Params
 │ ├── "a": Primitive("i32")
 │ └── "b": Primitive("i32")
 ├── Return: Primitive("i32")
 └── Body
 └── BinaryOp(Add)
 ├── Identifier("a")
 └── Identifier("b")
```

## See also

- `parser.md` — Construye AST
- `hir.md` — Desugaring del AST a HIR
