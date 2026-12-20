// byc_core::ast — Full AST node type definitions
//
// Reference: docs/03-ast-specification.md
// Every node carries a `span: Span` for diagnostic reporting.

use crate::span::Span;
use std::fmt;

// ---------------------------------------------------------------------------
// Literal values
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub enum Literal {
    Integer(i64),
    Float(f64),
    String(String),
    Boolean(bool),
    Char(i32),
    None,
    Null,
}

// ---------------------------------------------------------------------------
// Types (inline AST nodes)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub enum AstType {
    Primitive {
        name: String,
        span: Span,
    },
    User {
        name: String,
        span: Span,
    },
    Generic {
        name: String,
        args: Vec<AstType>,
        span: Span,
    },
    Optional {
        inner: Box<AstType>,
        span: Span,
    },
    Error {
        inner: Box<AstType>,
        span: Span,
    },
    Dict {
        key: Box<AstType>,
        value: Box<AstType>,
        span: Span,
    },
    FnPtr {
        params: Vec<AstType>,
        return_: Box<AstType>,
        span: Span,
    },
    /// `^T` — mutable type (for mutable vars, params, fields)
    Mutable {
        inner: Box<AstType>,
        span: Span,
    },
    /// `&T` — borrow type
    Borrow {
        inner: Box<AstType>,
        span: Span,
    },
    /// `set{T}` — set type (unique elements, no order)
    Set {
        inner: Box<AstType>,
        span: Span,
    },
    /// `queue{T}` — FIFO queue type
    Queue {
        inner: Box<AstType>,
        span: Span,
    },
    /// `stack{T}` — LIFO stack type
    Stack {
        inner: Box<AstType>,
        span: Span,
    },
    /// `deque{T}` — double-ended queue type
    Deque {
        inner: Box<AstType>,
        span: Span,
    },
    /// `linked_list{T}` — linked list type
    LinkedList {
        inner: Box<AstType>,
        span: Span,
    },
    /// `[T]` — dynamic list type (heap-allocated)
    List {
        inner: Box<AstType>,
        span: Span,
    },
    /// `[T, N]` — fixed-size native array type
    Array {
        inner: Box<AstType>,
        size: usize,
        span: Span,
    },
    /// `ptr` — raw pointer type (for FFI/unsafe)
    Ptr {
        span: Span,
    },
    /// `&[T]` — slice type (fat pointer: ptr + len)
    Slice {
        inner: Box<AstType>,
        span: Span,
    },
    /// `chan<T>` — channel type (concurrent message passing)
    Chan {
        inner: Box<AstType>,
        span: Span,
    },
    /// `bytes` — raw byte buffer type (heap-allocated)
    Bytes {
        span: Span,
    },
}

impl AstType {
    /// Name of a nominal class/contract base and its explicit type arguments.
    pub fn nominal_base(&self) -> Option<(&str, &[AstType])> {
        match self {
            Self::User { name, .. } => Some((name, &[])),
            Self::Generic { name, args, .. } => Some((name, args)),
            _ => None,
        }
    }

    /// Replace type parameter names recursively while preserving all other
    /// syntax and source spans. A replacement is inserted as-is, so callers
    /// should provide already-specialized argument types.
    pub fn substitute_type_parameters(
        &self,
        substitutions: &std::collections::HashMap<String, AstType>,
    ) -> Self {
        match self {
            Self::User { name, .. } | Self::Primitive { name, .. } => substitutions
                .get(name)
                .cloned()
                .unwrap_or_else(|| self.clone()),
            Self::Generic { name, args, span } => Self::Generic {
                name: name.clone(),
                args: args
                    .iter()
                    .map(|arg| arg.substitute_type_parameters(substitutions))
                    .collect(),
                span: *span,
            },
            Self::Optional { inner, span } => Self::Optional {
                inner: Box::new(inner.substitute_type_parameters(substitutions)),
                span: *span,
            },
            Self::Error { inner, span } => Self::Error {
                inner: Box::new(inner.substitute_type_parameters(substitutions)),
                span: *span,
            },
            Self::Dict { key, value, span } => Self::Dict {
                key: Box::new(key.substitute_type_parameters(substitutions)),
                value: Box::new(value.substitute_type_parameters(substitutions)),
                span: *span,
            },
            Self::FnPtr {
                params,
                return_,
                span,
            } => Self::FnPtr {
                params: params
                    .iter()
                    .map(|param| param.substitute_type_parameters(substitutions))
                    .collect(),
                return_: Box::new(return_.substitute_type_parameters(substitutions)),
                span: *span,
            },
            Self::Mutable { inner, span } => Self::Mutable {
                inner: Box::new(inner.substitute_type_parameters(substitutions)),
                span: *span,
            },
            Self::Borrow { inner, span } => Self::Borrow {
                inner: Box::new(inner.substitute_type_parameters(substitutions)),
                span: *span,
            },
            Self::Set { inner, span } => Self::Set {
                inner: Box::new(inner.substitute_type_parameters(substitutions)),
                span: *span,
            },
            Self::Queue { inner, span } => Self::Queue {
                inner: Box::new(inner.substitute_type_parameters(substitutions)),
                span: *span,
            },
            Self::Stack { inner, span } => Self::Stack {
                inner: Box::new(inner.substitute_type_parameters(substitutions)),
                span: *span,
            },
            Self::Deque { inner, span } => Self::Deque {
                inner: Box::new(inner.substitute_type_parameters(substitutions)),
                span: *span,
            },
            Self::LinkedList { inner, span } => Self::LinkedList {
                inner: Box::new(inner.substitute_type_parameters(substitutions)),
                span: *span,
            },
            Self::List { inner, span } => Self::List {
                inner: Box::new(inner.substitute_type_parameters(substitutions)),
                span: *span,
            },
            Self::Array { inner, size, span } => Self::Array {
                inner: Box::new(inner.substitute_type_parameters(substitutions)),
                size: *size,
                span: *span,
            },
            Self::Slice { inner, span } => Self::Slice {
                inner: Box::new(inner.substitute_type_parameters(substitutions)),
                span: *span,
            },
            Self::Chan { inner, span } => Self::Chan {
                inner: Box::new(inner.substitute_type_parameters(substitutions)),
                span: *span,
            },
            Self::Ptr { .. } | Self::Bytes { .. } => self.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ParamMode {
    /// `s: T` — owned (move by default, except Copy types)
    Move,
    /// `s: &T` — borrowed immutably
    Borrow,
    /// `s: ^&T` — borrowed mutably
    MutableBorrow,
}

// ---------------------------------------------------------------------------
// Patterns (for match statements)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub enum Pattern {
    Identifier {
        name: String,
        span: Span,
    },
    Literal {
        value: Literal,
        span: Span,
    },
    Wildcard {
        span: Span,
    },
    EnumVariant {
        enum_name: String,
        variant: String,
        args: Vec<Pattern>,
        span: Span,
    },
    IsType {
        type_: AstType,
        span: Span,
    },
    Range {
        start: Literal,
        end: Literal,
        inclusive: bool,
        span: Span,
    },
    Tuple {
        elements: Vec<Pattern>,
        span: Span,
    },
    Or {
        patterns: Vec<Pattern>,
        span: Span,
    },
}

// ---------------------------------------------------------------------------
// Declarations
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct UseDecl {
    /// Dot-separated path parts. e.g. ["std", "io"] or ["std", "io", "print"]
    pub path: Vec<String>,
    /// Selective names from braces: use std.io.{print, read}
    pub names: Option<Vec<String>>,
    /// Alias: use std.io as io
    pub alias: Option<String>,
    /// Relative: use ~utils.helpers
    pub relative: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Import {
    pub module_name: String,
    pub alias: Option<String>,
    pub relative: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FromImport {
    pub module_name: String,
    pub imported_names: Vec<String>,
    pub alias: Option<String>,
    pub relative: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VariableDecl {
    pub name: String,
    pub type_: Option<AstType>,
    pub value: Box<Expr>,
    pub is_mutable: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConstantDecl {
    pub name: String,
    pub value: Box<Expr>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Parameter {
    pub name: String,
    pub type_: AstType,
    pub default: Option<Box<Expr>>,
    pub variadic: bool,
    pub mode: ParamMode,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TypeParam {
    pub name: String,
    pub constraint: Option<AstType>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FunctionDecl {
    pub name: String,
    pub type_params: Vec<TypeParam>,
    pub params: Vec<Parameter>,
    pub return_type: Option<AstType>,
    pub is_async: bool,
    pub is_const: bool,
    pub is_abstract: bool,
    pub is_static: bool,
    pub is_extern: bool,
    pub is_test: bool,
    pub is_bench: bool,
    pub visibility: Visibility,
    pub body: Option<Block>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub name: String,
    pub type_: AstType,
    pub is_mutable: bool,
    pub default: Option<Box<Expr>>,
    pub visibility: Visibility,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Visibility {
    Public,
    Protected,
    Private,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClassDecl {
    pub name: String,
    pub is_final: bool,
    pub type_params: Vec<TypeParam>,
    pub parent: Option<AstType>,
    pub contracts: Vec<AstType>,
    pub members: Vec<ClassMember>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AbstractClassDecl {
    pub name: String,
    pub type_params: Vec<TypeParam>,
    pub parent: Option<AstType>,
    pub contracts: Vec<AstType>,
    pub members: Vec<ClassMember>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ClassMember {
    Field(Field),
    Property(Property),
    Constructor(Constructor),
    Method(FunctionDecl),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Property {
    pub name: String,
    pub type_: AstType,
    pub getter: Option<Block>,
    pub setter: Option<(String, Block)>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Constructor {
    pub params: Vec<Parameter>,
    pub body: Block,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ContractDecl {
    pub name: String,
    pub type_params: Vec<TypeParam>,
    pub methods: Vec<ContractMethod>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ContractMethod {
    pub name: String,
    pub params: Vec<Parameter>,
    pub return_type: Option<AstType>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StructDecl {
    pub name: String,
    pub type_params: Vec<TypeParam>,
    pub fields: Vec<Field>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EnumVariant {
    pub name: String,
    pub payload: Vec<AstType>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EnumDecl {
    pub name: String,
    pub type_params: Vec<TypeParam>,
    pub variants: Vec<EnumVariant>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TypeAlias {
    pub name: String,
    pub type_params: Vec<TypeParam>,
    pub type_: AstType,
    pub span: Span,
}

// ---------------------------------------------------------------------------
// Top-level declaration enum
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub enum Decl {
    Use(UseDecl),
    Import(Import),
    FromImport(FromImport),
    Variable(VariableDecl),
    Constant(ConstantDecl),
    Function(FunctionDecl),
    Class(ClassDecl),
    AbstractClass(AbstractClassDecl),
    Struct(StructDecl),
    Enum(EnumDecl),
    Contract(ContractDecl),
    TypeAlias(TypeAlias),
    Link(String, Span),
    Expression(Expr),
}

// ---------------------------------------------------------------------------
// Statements
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub statements: Vec<Stmt>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IfStmt {
    pub condition: Box<Expr>,
    pub body: Block,
    pub elif_branches: Vec<ElifBranch>,
    pub else_branch: Option<Block>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ElifBranch {
    pub condition: Box<Expr>,
    pub body: Block,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IfExprElif {
    pub condition: Box<Expr>,
    pub body: Box<Expr>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BindingIf {
    pub name: String,
    pub value: Box<Expr>,
    pub body: Block,
    pub else_branch: Option<Block>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WhileStmt {
    pub condition: Box<Expr>,
    pub body: Block,
    pub else_branch: Option<Block>,
    pub label: Option<String>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WhileBind {
    pub name: String,
    pub iterable: Box<Expr>,
    pub body: Block,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ForStmt {
    pub variable: String,
    pub index_variable: Option<String>,
    pub iterable: Box<Expr>,
    pub body: Block,
    pub else_branch: Option<Block>,
    pub label: Option<String>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MatchArm {
    pub pattern: Pattern,
    pub guard: Option<Box<Expr>>,
    pub body: Block,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MatchStmt {
    pub expression: Box<Expr>,
    pub arms: Vec<MatchArm>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DeferStmt {
    pub call: Box<Expr>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GuardStmt {
    pub condition: Box<Expr>,
    pub body: Block,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct UnsafeBlock {
    pub body: Block,
    pub span: Span,
}

// ---------------------------------------------------------------------------
// Statement enum
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub enum Stmt {
    Variable(VariableDecl),
    TypedVariable(VariableDecl),
    Constant(ConstantDecl),
    Expression(Expr),
    Return(Option<Box<Expr>>),
    Break(Option<Box<Expr>>, Option<String>),
    Continue(Option<String>),
    If(IfStmt),
    BindingIf(BindingIf),
    While(WhileStmt),
    WhileBind(WhileBind),
    For(ForStmt),
    Match(MatchStmt),
    Defer(DeferStmt),
    Guard(GuardStmt),
    Unsafe(UnsafeBlock),
}

impl Stmt {
    /// Substitute type parameters in explicit local variable annotations
    /// throughout a statement's nested blocks.
    pub fn substitute_type_parameters(
        &mut self,
        substitutions: &std::collections::HashMap<String, AstType>,
    ) {
        fn visit_block(
            block: &mut Block,
            substitutions: &std::collections::HashMap<String, AstType>,
        ) {
            for statement in &mut block.statements {
                statement.substitute_type_parameters(substitutions);
            }
        }

        match self {
            Self::Variable(variable) | Self::TypedVariable(variable) => {
                if let Some(type_) = &mut variable.type_ {
                    *type_ = type_.substitute_type_parameters(substitutions);
                }
            }
            Self::If(statement) => {
                visit_block(&mut statement.body, substitutions);
                for branch in &mut statement.elif_branches {
                    visit_block(&mut branch.body, substitutions);
                }
                if let Some(block) = &mut statement.else_branch {
                    visit_block(block, substitutions);
                }
            }
            Self::While(statement) => {
                visit_block(&mut statement.body, substitutions);
                if let Some(block) = &mut statement.else_branch {
                    visit_block(block, substitutions);
                }
            }
            Self::WhileBind(statement) => visit_block(&mut statement.body, substitutions),
            Self::For(statement) => {
                visit_block(&mut statement.body, substitutions);
                if let Some(block) = &mut statement.else_branch {
                    visit_block(block, substitutions);
                }
            }
            Self::Match(statement) => {
                for arm in &mut statement.arms {
                    visit_block(&mut arm.body, substitutions);
                }
            }
            Self::Unsafe(block) => visit_block(&mut block.body, substitutions),
            Self::Guard(statement) => visit_block(&mut statement.body, substitutions),
            Self::BindingIf(statement) => {
                visit_block(&mut statement.body, substitutions);
                if let Some(block) = &mut statement.else_branch {
                    visit_block(block, substitutions);
                }
            }
            Self::Constant(_)
            | Self::Expression(_)
            | Self::Return(_)
            | Self::Break(_, _)
            | Self::Continue(_)
            | Self::Defer(_) => {}
        }
    }
}

// ---------------------------------------------------------------------------
// Expressions
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Literal {
        value: Literal,
        span: Span,
    },
    Identifier {
        name: String,
        span: Span,
    },
    Binary {
        left: Box<Expr>,
        operator: BinaryOp,
        right: Box<Expr>,
        span: Span,
    },
    Unary {
        operator: UnaryOp,
        operand: Box<Expr>,
        span: Span,
    },
    Assignment {
        target: Box<Expr>,
        operator: Option<BinaryOp>,
        value: Box<Expr>,
        span: Span,
    },
    FunctionCall {
        target: Box<Expr>,
        arguments: Vec<Expr>,
        type_args: Vec<AstType>,
        span: Span,
    },
    PropertyAccess {
        object: Box<Expr>,
        property: String,
        span: Span,
    },
    Array {
        elements: Vec<Expr>,
        span: Span,
    },
    ArrayRepeat {
        value: Box<Expr>,
        count: Box<Expr>,
        span: Span,
    },
    List {
        elements: Vec<Expr>,
        span: Span,
    },
    SetLiteral {
        collection_name: String,
        elements: Vec<Expr>,
        span: Span,
    },
    Dictionary {
        entries: Vec<(String, Expr)>,
        span: Span,
    },
    StructLiteral {
        struct_name: String,
        type_args: Vec<AstType>,
        fields: Vec<(String, Expr)>,
        span: Span,
    },
    Tuple {
        elements: Vec<Expr>,
        span: Span,
    },
    Closure {
        params: Vec<(String, Option<AstType>)>,
        body: Box<Expr>,
        span: Span,
    },
    Await {
        expression: Box<Expr>,
        span: Span,
    },
    Async {
        expression: Box<Expr>,
        span: Span,
    },
    AsyncBlock {
        body: Block,
        span: Span,
    },
    Spread {
        expression: Box<Expr>,
        span: Span,
    },
    Index {
        target: Box<Expr>,
        index: Box<Expr>,
        span: Span,
    },
    RangeSlice {
        target: Box<Expr>,
        start: Option<Box<Expr>>,
        end: Option<Box<Expr>>,
        span: Span,
    },
    OptionalChain {
        target: Box<Expr>,
        property: String,
        span: Span,
    },
    Loop {
        body: Block,
        label: Option<String>,
        span: Span,
    },
    ErrorProp {
        expression: Box<Expr>,
        span: Span,
    },
    StringInterp {
        parts: Vec<Expr>,
        span: Span,
    },
    Ternary {
        cond: Box<Expr>,
        then_expr: Box<Expr>,
        else_expr: Box<Expr>,
        span: Span,
    },
    MatchExpr {
        expression: Box<Expr>,
        arms: Vec<MatchArm>,
        span: Span,
    },
    /// `if cond: then_expr [elif cond: expr]* [else: expr]` — if expression
    IfExpr {
        condition: Box<Expr>,
        then_body: Box<Expr>,
        elif_branches: Vec<IfExprElif>,
        else_branch: Option<Box<Expr>>,
        span: Span,
    },
    /// `&expr` — borrow expression (call site)
    BorrowRef {
        expression: Box<Expr>,
        mutable: bool,
        span: Span,
    },
    /// `left ?? right` — default operator (returns left if not none, else right)
    NullCoalesce {
        left: Box<Expr>,
        right: Box<Expr>,
        span: Span,
    },
}

// ---------------------------------------------------------------------------
// Operators
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Pow,
    AddPercent,
    SubPercent,
    MulPercent,
    Eq,
    Neq,
    Lt,
    Gt,
    Le,
    Ge,
    And,
    Or,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
    Is,
    As,
    Assign,
    AddAssign,
    SubAssign,
    MulAssign,
    DivAssign,
    RemAssign,
    BitAndAssign,
    BitOrAssign,
    BitXorAssign,
    ShlAssign,
    ShrAssign,
    Range,
    RangeInclusive,
    RangeExclusive,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UnaryOp {
    Not,
    Neg,
    BitNot,
}

// ---------------------------------------------------------------------------
// Program node (root)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub declarations: Vec<Decl>,
    pub links: Vec<String>,
    pub span: Span,
}

/// Class `::` lists put the first name in the parser's parent slot until its
/// declaration kind is known. When that name denotes a contract, normalize it
/// into the contract list instead. This is run while parsing a module and
/// again after imports are expanded, so imported class declarations retain the
/// same canonical AST shape.
pub fn normalize_contract_only_bases(declarations: &mut [Decl]) {
    let contract_names: std::collections::HashSet<String> = declarations
        .iter()
        .filter_map(|decl| match decl {
            Decl::Contract(contract) => Some(contract.name.clone()),
            _ => None,
        })
        .collect();
    let class_names: std::collections::HashSet<String> = declarations
        .iter()
        .filter_map(|decl| match decl {
            Decl::Class(class) => Some(class.name.clone()),
            Decl::AbstractClass(class) => Some(class.name.clone()),
            _ => None,
        })
        .collect();
    for decl in declarations {
        let (parent, contracts) = match decl {
            Decl::Class(class) => (&mut class.parent, &mut class.contracts),
            Decl::AbstractClass(class) => (&mut class.parent, &mut class.contracts),
            _ => continue,
        };
        let contract_base = parent.as_ref().and_then(|base| {
            base.nominal_base().and_then(|(name, _)| {
                (contract_names.contains(name) && !class_names.contains(name)).then(|| base.clone())
            })
        });
        if let Some(contract) = contract_base {
            *parent = None;
            contracts.insert(0, contract);
        }
    }
}

// ---------------------------------------------------------------------------
// Display / pretty-printing
// ---------------------------------------------------------------------------

fn write_indent(f: &mut fmt::Formatter<'_>, indent: usize) -> fmt::Result {
    for _ in 0..indent {
        write!(f, "  ")?;
    }
    Ok(())
}

impl fmt::Display for Program {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "Program")?;
        for decl in &self.declarations {
            decl.fmt_depth(f, 1)?;
        }
        Ok(())
    }
}

trait DisplayDepth {
    fn fmt_depth(&self, f: &mut fmt::Formatter<'_>, d: usize) -> fmt::Result;
}

fn display_block(f: &mut fmt::Formatter<'_>, d: usize, label: &str, block: &Block) -> fmt::Result {
    write_indent(f, d)?;
    writeln!(f, "{}", label)?;
    for stmt in &block.statements {
        stmt.fmt_depth(f, d + 1)?;
    }
    Ok(())
}

impl DisplayDepth for Decl {
    fn fmt_depth(&self, f: &mut fmt::Formatter<'_>, d: usize) -> fmt::Result {
        match self {
            Decl::Use(u) => u.fmt_depth(f, d),
            Decl::Import(i) => i.fmt_depth(f, d),
            Decl::FromImport(fi) => fi.fmt_depth(f, d),
            Decl::Variable(v) => v.fmt_depth(f, d),
            Decl::Constant(c) => c.fmt_depth(f, d),
            Decl::Function(fd) => fd.fmt_depth(f, d),
            Decl::Class(c) => c.fmt_depth(f, d),
            Decl::AbstractClass(a) => a.fmt_depth(f, d),
            Decl::Struct(s) => s.fmt_depth(f, d),
            Decl::Enum(e) => e.fmt_depth(f, d),
            Decl::Contract(c) => c.fmt_depth(f, d),
            Decl::TypeAlias(t) => t.fmt_depth(f, d),
            Decl::Link(name, _) => {
                write_indent(f, d)?;
                writeln!(f, "Link \"{}\"", name)
            }
            Decl::Expression(e) => {
                write_indent(f, d)?;
                writeln!(f, "ExprDecl")?;
                e.fmt_depth(f, d + 1)
            }
        }
    }
}

impl DisplayDepth for UseDecl {
    fn fmt_depth(&self, f: &mut fmt::Formatter<'_>, d: usize) -> fmt::Result {
        write_indent(f, d)?;
        let path_str = self.path.join(".");
        if let Some(names) = &self.names {
            let names_str = names.join(", ");
            if let Some(alias) = &self.alias {
                writeln!(
                    f,
                    "Use module=\"{}\" names=\"{}\" as=\"{}\"{}",
                    path_str,
                    names_str,
                    alias,
                    if self.relative { " relative" } else { "" }
                )
            } else {
                writeln!(
                    f,
                    "Use module=\"{}\" names=\"{}\"{}",
                    path_str,
                    names_str,
                    if self.relative { " relative" } else { "" }
                )
            }
        } else {
            if let Some(alias) = &self.alias {
                writeln!(
                    f,
                    "Use path=\"{}\" as=\"{}\"{}",
                    path_str,
                    alias,
                    if self.relative { " relative" } else { "" }
                )
            } else {
                writeln!(
                    f,
                    "Use path=\"{}\"{}",
                    path_str,
                    if self.relative { " relative" } else { "" }
                )
            }
        }
    }
}

impl DisplayDepth for Import {
    fn fmt_depth(&self, f: &mut fmt::Formatter<'_>, d: usize) -> fmt::Result {
        write_indent(f, d)?;
        write!(f, "Import module=\"{}\"", self.module_name)?;
        if self.relative {
            write!(f, " relative")?;
        }
        if let Some(alias) = &self.alias {
            write!(f, " as=\"{}\"", alias)?;
        }
        writeln!(f)
    }
}

impl DisplayDepth for FromImport {
    fn fmt_depth(&self, f: &mut fmt::Formatter<'_>, d: usize) -> fmt::Result {
        write_indent(f, d)?;
        let names = self.imported_names.join(", ");
        if let Some(alias) = &self.alias {
            writeln!(
                f,
                "FromImport module=\"{}\" names=\"{}\" as=\"{}\"{}",
                self.module_name,
                names,
                alias,
                if self.relative { " relative" } else { "" }
            )
        } else {
            writeln!(
                f,
                "FromImport module=\"{}\" names=\"{}\"{}",
                self.module_name,
                names,
                if self.relative { " relative" } else { "" }
            )
        }
    }
}

impl DisplayDepth for VariableDecl {
    fn fmt_depth(&self, f: &mut fmt::Formatter<'_>, d: usize) -> fmt::Result {
        write_indent(f, d)?;
        write!(f, "Var name=\"{}\"", self.name)?;
        if self.is_mutable {
            write!(f, " mut")?;
        }
        if let Some(t) = &self.type_ {
            write!(f, " type=\"{}\"", t)?;
        }
        writeln!(f)?;
        self.value.fmt_depth(f, d + 1)?;
        Ok(())
    }
}

impl DisplayDepth for ConstantDecl {
    fn fmt_depth(&self, f: &mut fmt::Formatter<'_>, d: usize) -> fmt::Result {
        write_indent(f, d)?;
        writeln!(f, "Const name=\"{}\"", self.name)?;
        self.value.fmt_depth(f, d + 1)?;
        Ok(())
    }
}

impl DisplayDepth for Parameter {
    fn fmt_depth(&self, f: &mut fmt::Formatter<'_>, d: usize) -> fmt::Result {
        write_indent(f, d)?;
        write!(f, "Param name=\"{}\" type=\"{}\"", self.name, self.type_)?;
        if self.variadic {
            write!(f, " variadic")?;
        }
        match self.mode {
            ParamMode::Move => write!(f, " move")?,
            ParamMode::Borrow => write!(f, " borrow")?,
            ParamMode::MutableBorrow => write!(f, " mut")?,
        }
        if let Some(default) = &self.default {
            writeln!(f)?;
            write_indent(f, d + 1)?;
            write!(f, "default=")?;
            default.fmt_depth(f, 0)?;
        }
        writeln!(f)
    }
}

impl DisplayDepth for FunctionDecl {
    fn fmt_depth(&self, f: &mut fmt::Formatter<'_>, d: usize) -> fmt::Result {
        write_indent(f, d)?;
        write!(f, "Fn name=\"{}\"", self.name)?;
        if self.is_async {
            write!(f, " async")?;
        }
        if self.is_const {
            write!(f, " const")?;
        }
        if self.is_abstract {
            write!(f, " abstract")?;
        }
        if let Some(rt) = &self.return_type {
            write!(f, " -> \"{}\"", rt)?;
        }
        writeln!(f)?;
        for param in &self.params {
            param.fmt_depth(f, d + 1)?;
        }
        if let Some(body) = &self.body {
            display_block(f, d + 1, "body:", body)?;
        }
        Ok(())
    }
}

impl DisplayDepth for Field {
    fn fmt_depth(&self, f: &mut fmt::Formatter<'_>, d: usize) -> fmt::Result {
        write_indent(f, d)?;
        write!(
            f,
            "Field name=\"{}\" type=\"{}\" vis={:?}",
            self.name, self.type_, self.visibility
        )?;
        if self.is_mutable {
            write!(f, " mutable")?;
        }
        if let Some(default) = &self.default {
            write!(f, " default=")?;
            default.fmt_depth(f, 0)?;
        }
        writeln!(f)
    }
}

impl DisplayDepth for ClassDecl {
    fn fmt_depth(&self, f: &mut fmt::Formatter<'_>, d: usize) -> fmt::Result {
        write_indent(f, d)?;
        write!(f, "Class name=\"{}\"", self.name)?;
        if let Some(p) = &self.parent {
            write!(f, " extends=\"{}\"", p)?;
        }
        if !self.contracts.is_empty() {
            write!(f, " contracts={:?}", self.contracts)?;
        }
        writeln!(f)?;
        for member in &self.members {
            member.fmt_depth(f, d + 1)?;
        }
        Ok(())
    }
}

impl DisplayDepth for AbstractClassDecl {
    fn fmt_depth(&self, f: &mut fmt::Formatter<'_>, d: usize) -> fmt::Result {
        write_indent(f, d)?;
        write!(f, "AbsClass name=\"{}\"", self.name)?;
        if let Some(p) = &self.parent {
            write!(f, " extends=\"{}\"", p)?;
        }
        if !self.contracts.is_empty() {
            write!(f, " contracts={:?}", self.contracts)?;
        }
        writeln!(f)?;
        for member in &self.members {
            member.fmt_depth(f, d + 1)?;
        }
        Ok(())
    }
}

impl DisplayDepth for ClassMember {
    fn fmt_depth(&self, f: &mut fmt::Formatter<'_>, d: usize) -> fmt::Result {
        match self {
            ClassMember::Field(field) => field.fmt_depth(f, d),
            ClassMember::Property(prop) => prop.fmt_depth(f, d),
            ClassMember::Constructor(ctor) => ctor.fmt_depth(f, d),
            ClassMember::Method(method) => method.fmt_depth(f, d),
        }
    }
}

impl DisplayDepth for Property {
    fn fmt_depth(&self, f: &mut fmt::Formatter<'_>, d: usize) -> fmt::Result {
        write_indent(f, d)?;
        writeln!(f, "Property name=\"{}\" type=\"{}\"", self.name, self.type_)?;
        if let Some(getter) = &self.getter {
            display_block(f, d + 1, "get:", getter)?;
        }
        if let Some((_param, setter)) = &self.setter {
            display_block(f, d + 1, "set:", setter)?;
        }
        Ok(())
    }
}

impl DisplayDepth for Constructor {
    fn fmt_depth(&self, f: &mut fmt::Formatter<'_>, d: usize) -> fmt::Result {
        write_indent(f, d)?;
        writeln!(f, "Constructor")?;
        for param in &self.params {
            param.fmt_depth(f, d + 1)?;
        }
        display_block(f, d + 1, "body:", &self.body)?;
        Ok(())
    }
}

impl DisplayDepth for ContractDecl {
    fn fmt_depth(&self, f: &mut fmt::Formatter<'_>, d: usize) -> fmt::Result {
        write_indent(f, d)?;
        write!(f, "Contract name=\"{}\"", self.name)?;
        if !self.type_params.is_empty() {
            write!(f, "<")?;
            for (index, parameter) in self.type_params.iter().enumerate() {
                if index > 0 {
                    write!(f, ", ")?;
                }
                write!(f, "{}", parameter.name)?;
            }
            write!(f, ">")?;
        }
        writeln!(f)?;
        for method in &self.methods {
            method.fmt_depth(f, d + 1)?;
        }
        Ok(())
    }
}

impl DisplayDepth for ContractMethod {
    fn fmt_depth(&self, f: &mut fmt::Formatter<'_>, d: usize) -> fmt::Result {
        write_indent(f, d)?;
        write!(f, "Method name=\"{}\"", self.name)?;
        if let Some(rt) = &self.return_type {
            write!(f, " -> \"{}\"", rt)?;
        }
        writeln!(f)?;
        for param in &self.params {
            param.fmt_depth(f, d + 1)?;
        }
        Ok(())
    }
}

impl DisplayDepth for StructDecl {
    fn fmt_depth(&self, f: &mut fmt::Formatter<'_>, d: usize) -> fmt::Result {
        write_indent(f, d)?;
        writeln!(f, "Struct name=\"{}\"", self.name)?;
        for field in &self.fields {
            field.fmt_depth(f, d + 1)?;
        }
        Ok(())
    }
}

impl DisplayDepth for EnumDecl {
    fn fmt_depth(&self, f: &mut fmt::Formatter<'_>, d: usize) -> fmt::Result {
        write_indent(f, d)?;
        writeln!(f, "Enum name=\"{}\"", self.name)?;
        for variant in &self.variants {
            variant.fmt_depth(f, d + 1)?;
        }
        Ok(())
    }
}

impl DisplayDepth for EnumVariant {
    fn fmt_depth(&self, f: &mut fmt::Formatter<'_>, d: usize) -> fmt::Result {
        write_indent(f, d)?;
        write!(f, "Variant name=\"{}\"", self.name)?;
        if !self.payload.is_empty() {
            write!(f, " payload=[")?;
            for (i, t) in self.payload.iter().enumerate() {
                if i > 0 {
                    write!(f, ", ")?;
                }
                write!(f, "\"{}\"", t)?;
            }
            write!(f, "]")?;
        }
        writeln!(f)
    }
}

impl DisplayDepth for TypeAlias {
    fn fmt_depth(&self, f: &mut fmt::Formatter<'_>, d: usize) -> fmt::Result {
        write_indent(f, d)?;
        writeln!(
            f,
            "TypeAlias name=\"{}\" type=\"{}\"",
            self.name, self.type_
        )
    }
}

impl DisplayDepth for Stmt {
    fn fmt_depth(&self, f: &mut fmt::Formatter<'_>, d: usize) -> fmt::Result {
        match self {
            Stmt::Variable(v) => v.fmt_depth(f, d),
            Stmt::TypedVariable(v) => {
                write_indent(f, d)?;
                let type_str = v
                    .type_
                    .as_ref()
                    .map(|t| format!("{}", t))
                    .unwrap_or_default();
                writeln!(f, "TypedVar name=\"{}\" type=\"{}\"", v.name, type_str)?;
                v.value.fmt_depth(f, d + 1)
            }
            Stmt::Constant(c) => c.fmt_depth(f, d),
            Stmt::Expression(e) => {
                write_indent(f, d)?;
                writeln!(f, "ExprStmt")?;
                e.fmt_depth(f, d + 1)
            }
            Stmt::Return(e) => {
                write_indent(f, d)?;
                if let Some(val) = e {
                    writeln!(f, "Return")?;
                    val.fmt_depth(f, d + 1)
                } else {
                    writeln!(f, "Return (void)")
                }
            }
            Stmt::Break(v, l) => {
                write_indent(f, d)?;
                if let Some(label) = l {
                    writeln!(f, "Break label=\"{}\"", label)
                } else if let Some(val) = v {
                    writeln!(f, "Break")?;
                    val.fmt_depth(f, d + 1)
                } else {
                    writeln!(f, "Break")
                }
            }
            Stmt::Continue(l) => {
                write_indent(f, d)?;
                if let Some(label) = l {
                    writeln!(f, "Continue label=\"{}\"", label)
                } else {
                    writeln!(f, "Continue")
                }
            }
            Stmt::If(s) => {
                write_indent(f, d)?;
                writeln!(f, "If")?;
                s.condition.fmt_depth(f, d + 1)?;
                display_block(f, d + 1, "then:", &s.body)?;
                for elif in &s.elif_branches {
                    write_indent(f, d)?;
                    writeln!(f, "Elif")?;
                    elif.condition.fmt_depth(f, d + 1)?;
                    display_block(f, d + 1, "then:", &elif.body)?;
                }
                if let Some(el) = &s.else_branch {
                    display_block(f, d + 1, "else:", el)?;
                }
                Ok(())
            }
            Stmt::BindingIf(b) => {
                write_indent(f, d)?;
                writeln!(f, "BindingIf name=\"{}\"", b.name)?;
                b.value.fmt_depth(f, d + 1)?;
                display_block(f, d + 1, "then:", &b.body)?;
                if let Some(el) = &b.else_branch {
                    display_block(f, d + 1, "else:", el)?;
                }
                Ok(())
            }
            Stmt::While(s) => {
                write_indent(f, d)?;
                if let Some(label) = &s.label {
                    writeln!(f, "While label=\"{}\"", label)?;
                } else {
                    writeln!(f, "While")?;
                }
                s.condition.fmt_depth(f, d + 1)?;
                display_block(f, d + 1, "body:", &s.body)?;
                if let Some(el) = &s.else_branch {
                    display_block(f, d + 1, "else:", el)?;
                }
                Ok(())
            }
            Stmt::WhileBind(w) => {
                write_indent(f, d)?;
                writeln!(f, "WhileBind name=\"{}\"", w.name)?;
                w.iterable.fmt_depth(f, d + 1)?;
                display_block(f, d + 1, "body:", &w.body)?;
                Ok(())
            }
            Stmt::For(s) => {
                write_indent(f, d)?;
                if let Some(label) = &s.label {
                    writeln!(f, "For var=\"{}\" label=\"{}\"", s.variable, label)?;
                } else {
                    writeln!(f, "For var=\"{}\"", s.variable)?;
                }
                s.iterable.fmt_depth(f, d + 1)?;
                display_block(f, d + 1, "body:", &s.body)?;
                if let Some(el) = &s.else_branch {
                    display_block(f, d + 1, "else:", el)?;
                }
                Ok(())
            }
            Stmt::Match(s) => {
                write_indent(f, d)?;
                writeln!(f, "Match")?;
                s.expression.fmt_depth(f, d + 1)?;
                for arm in &s.arms {
                    arm.fmt_depth(f, d + 1)?;
                }
                Ok(())
            }
            Stmt::Defer(s) => {
                write_indent(f, d)?;
                writeln!(f, "Defer")?;
                s.call.fmt_depth(f, d + 1)
            }
            Stmt::Guard(s) => {
                write_indent(f, d)?;
                writeln!(f, "Guard")?;
                s.condition.fmt_depth(f, d + 1)?;
                display_block(f, d + 1, "body:", &s.body)
            }
            Stmt::Unsafe(s) => {
                write_indent(f, d)?;
                writeln!(f, "Unsafe")?;
                display_block(f, d + 1, "body:", &s.body)
            }
        }
    }
}

impl DisplayDepth for MatchArm {
    fn fmt_depth(&self, f: &mut fmt::Formatter<'_>, d: usize) -> fmt::Result {
        write_indent(f, d)?;
        writeln!(f, "Arm")?;
        self.pattern.fmt_depth(f, d + 1)?;
        if let Some(g) = &self.guard {
            write_indent(f, d)?;
            writeln!(f, "guard")?;
            g.fmt_depth(f, d + 1)?;
        }
        display_block(f, d + 1, "body:", &self.body)
    }
}

impl DisplayDepth for Pattern {
    fn fmt_depth(&self, f: &mut fmt::Formatter<'_>, d: usize) -> fmt::Result {
        match self {
            Pattern::Identifier { name, .. } => {
                write_indent(f, d)?;
                writeln!(f, "Pattern::Ident \"{}\"", name)
            }
            Pattern::Literal { value, .. } => {
                write_indent(f, d)?;
                writeln!(f, "Pattern::Lit {}", value)
            }
            Pattern::Wildcard { .. } => {
                write_indent(f, d)?;
                writeln!(f, "Pattern::Wildcard")
            }
            Pattern::EnumVariant {
                enum_name,
                variant,
                args,
                ..
            } => {
                write_indent(f, d)?;
                writeln!(
                    f,
                    "Pattern::EnumVariant {}.{} ({} args)",
                    enum_name,
                    variant,
                    args.len()
                )?;
                for arg in args {
                    arg.fmt_depth(f, d + 1)?;
                }
                Ok(())
            }
            Pattern::Tuple { elements, .. } => {
                write_indent(f, d)?;
                writeln!(f, "Pattern::Tuple ({} elements)", elements.len())?;
                for element in elements {
                    element.fmt_depth(f, d + 1)?;
                }
                Ok(())
            }
            Pattern::IsType { type_, .. } => {
                write_indent(f, d)?;
                writeln!(f, "Pattern::IsType \"{}\"", type_)
            }
            Pattern::Range {
                start,
                end,
                inclusive,
                ..
            } => {
                write_indent(f, d)?;
                writeln!(
                    f,
                    "Pattern::Range {}..{}{}",
                    start,
                    if *inclusive { "=" } else { "<" },
                    end
                )
            }
            Pattern::Or { patterns, .. } => {
                write_indent(f, d)?;
                writeln!(f, "Pattern::Or ({} patterns)", patterns.len())?;
                for p in patterns {
                    p.fmt_depth(f, d + 1)?;
                }
                Ok(())
            }
        }
    }
}

impl DisplayDepth for Expr {
    fn fmt_depth(&self, f: &mut fmt::Formatter<'_>, d: usize) -> fmt::Result {
        match self {
            Expr::Literal { value, .. } => {
                write_indent(f, d)?;
                writeln!(f, "Lit {}", value)
            }
            Expr::Identifier { name, .. } => {
                write_indent(f, d)?;
                writeln!(f, "Ident \"{}\"", name)
            }
            Expr::Binary {
                left,
                operator,
                right,
                ..
            } => {
                write_indent(f, d)?;
                writeln!(f, "BinaryOp {:?}", operator)?;
                left.fmt_depth(f, d + 1)?;
                right.fmt_depth(f, d + 1)
            }
            Expr::Unary {
                operator, operand, ..
            } => {
                write_indent(f, d)?;
                writeln!(f, "UnaryOp {:?}", operator)?;
                operand.fmt_depth(f, d + 1)
            }
            Expr::Assignment {
                target,
                operator,
                value,
                ..
            } => {
                write_indent(f, d)?;
                if let Some(op) = operator {
                    writeln!(f, "AssignOp {:?}", op)?;
                } else {
                    writeln!(f, "Assign")?;
                }
                target.fmt_depth(f, d + 1)?;
                value.fmt_depth(f, d + 1)
            }
            Expr::FunctionCall {
                target, arguments, ..
            } => {
                write_indent(f, d)?;
                writeln!(f, "Call")?;
                target.fmt_depth(f, d + 1)?;
                for arg in arguments {
                    arg.fmt_depth(f, d + 1)?;
                }
                Ok(())
            }
            Expr::PropertyAccess {
                object, property, ..
            } => {
                write_indent(f, d)?;
                writeln!(f, "PropAccess \"{}\"", property)?;
                object.fmt_depth(f, d + 1)
            }
            Expr::Array { elements, .. } => {
                write_indent(f, d)?;
                writeln!(f, "Array ({} elements)", elements.len())?;
                for elem in elements {
                    elem.fmt_depth(f, d + 1)?;
                }
                Ok(())
            }
            Expr::ArrayRepeat { value, count, .. } => {
                write_indent(f, d)?;
                writeln!(f, "ArrayRepeat")?;
                value.fmt_depth(f, d + 1)?;
                count.fmt_depth(f, d + 1)
            }
            Expr::SetLiteral {
                collection_name,
                elements,
                ..
            } => {
                write_indent(f, d)?;
                writeln!(
                    f,
                    "SetLiteral({}) ({} elements)",
                    collection_name,
                    elements.len()
                )?;
                for elem in elements {
                    elem.fmt_depth(f, d + 1)?;
                }
                Ok(())
            }
            Expr::List { elements, .. } => {
                write_indent(f, d)?;
                writeln!(f, "List ({} elements)", elements.len())?;
                for elem in elements {
                    elem.fmt_depth(f, d + 1)?;
                }
                Ok(())
            }
            Expr::Dictionary { entries, .. } => {
                write_indent(f, d)?;
                writeln!(f, "Dict ({} entries)", entries.len())?;
                for (key, val) in entries {
                    write_indent(f, d + 1)?;
                    writeln!(f, "key=\"{}\"", key)?;
                    val.fmt_depth(f, d + 2)?;
                }
                Ok(())
            }
            Expr::StructLiteral {
                struct_name,
                type_args: _,
                fields,
                ..
            } => {
                write_indent(f, d)?;
                writeln!(
                    f,
                    "StructLiteral \"{}\" ({} fields)",
                    struct_name,
                    fields.len()
                )?;
                for (key, val) in fields {
                    write_indent(f, d + 1)?;
                    writeln!(f, "{}", key)?;
                    val.fmt_depth(f, d + 2)?;
                }
                Ok(())
            }
            Expr::Tuple { elements, .. } => {
                write_indent(f, d)?;
                writeln!(f, "Tuple ({} elements)", elements.len())?;
                for elem in elements {
                    elem.fmt_depth(f, d + 1)?;
                }
                Ok(())
            }
            Expr::Closure { params, body, .. } => {
                write_indent(f, d)?;
                writeln!(f, "Closure params={:?}", params)?;
                body.fmt_depth(f, d + 1)
            }
            Expr::Await { expression, .. } => {
                write_indent(f, d)?;
                writeln!(f, "Await")?;
                expression.fmt_depth(f, d + 1)
            }
            Expr::Async { expression, .. } => {
                write_indent(f, d)?;
                writeln!(f, "Async")?;
                expression.fmt_depth(f, d + 1)
            }
            Expr::AsyncBlock { body, .. } => {
                write_indent(f, d)?;
                writeln!(f, "AsyncBlock {} stmts", body.statements.len())
            }
            Expr::Spread { expression, .. } => {
                write_indent(f, d)?;
                writeln!(f, "Spread")?;
                expression.fmt_depth(f, d + 1)
            }
            Expr::Index { target, index, .. } => {
                write_indent(f, d)?;
                writeln!(f, "Index")?;
                target.fmt_depth(f, d + 1)?;
                index.fmt_depth(f, d + 1)
            }
            Expr::RangeSlice {
                target, start, end, ..
            } => {
                write_indent(f, d)?;
                writeln!(f, "RangeSlice")?;
                target.fmt_depth(f, d + 1)?;
                if let Some(s) = start {
                    write_indent(f, d)?;
                    writeln!(f, "start")?;
                    s.fmt_depth(f, d + 1)?;
                }
                if let Some(e) = end {
                    write_indent(f, d)?;
                    writeln!(f, "end")?;
                    e.fmt_depth(f, d + 1)?;
                }
                Ok(())
            }
            Expr::OptionalChain {
                target, property, ..
            } => {
                write_indent(f, d)?;
                writeln!(f, "OptionalChain \"{}\"", property)?;
                target.fmt_depth(f, d + 1)
            }
            Expr::Loop { body, label, .. } => {
                write_indent(f, d)?;
                if let Some(label) = label {
                    writeln!(f, "Loop label=\"{}\"", label)?;
                } else {
                    writeln!(f, "Loop")?;
                }
                display_block(f, d + 1, "body:", body)
            }
            Expr::ErrorProp { expression, .. } => {
                write_indent(f, d)?;
                writeln!(f, "ErrorProp")?;
                expression.fmt_depth(f, d + 1)
            }
            Expr::StringInterp { parts, .. } => {
                write_indent(f, d)?;
                writeln!(f, "StringInterp ({} parts)", parts.len())?;
                for part in parts {
                    part.fmt_depth(f, d + 1)?;
                }
                Ok(())
            }
            Expr::Ternary {
                cond,
                then_expr,
                else_expr,
                ..
            } => {
                write_indent(f, d)?;
                writeln!(f, "Ternary")?;
                write_indent(f, d + 1)?;
                writeln!(f, "Cond:")?;
                cond.fmt_depth(f, d + 2)?;
                write_indent(f, d + 1)?;
                writeln!(f, "Then:")?;
                then_expr.fmt_depth(f, d + 2)?;
                write_indent(f, d + 1)?;
                writeln!(f, "Else:")?;
                else_expr.fmt_depth(f, d + 2)
            }
            Expr::IfExpr {
                condition,
                then_body,
                elif_branches,
                else_branch,
                ..
            } => {
                write_indent(f, d)?;
                writeln!(f, "IfExpr")?;
                write_indent(f, d + 1)?;
                writeln!(f, "Condition:")?;
                condition.fmt_depth(f, d + 2)?;
                write_indent(f, d + 1)?;
                writeln!(f, "Then:")?;
                then_body.fmt_depth(f, d + 2)?;
                for (i, elif) in elif_branches.iter().enumerate() {
                    write_indent(f, d + 1)?;
                    writeln!(f, "Elif {}:", i)?;
                    elif.condition.fmt_depth(f, d + 2)?;
                    write_indent(f, d + 1)?;
                    writeln!(f, "Body:")?;
                    elif.body.fmt_depth(f, d + 2)?;
                }
                if let Some(else_body) = else_branch {
                    write_indent(f, d + 1)?;
                    writeln!(f, "Else:")?;
                    else_body.fmt_depth(f, d + 2)?;
                }
                Ok(())
            }
            Expr::MatchExpr {
                expression, arms, ..
            } => {
                write_indent(f, d)?;
                writeln!(f, "MatchExpr")?;
                write_indent(f, d + 1)?;
                writeln!(f, "Expression:")?;
                expression.fmt_depth(f, d + 2)?;
                for arm in arms {
                    write_indent(f, d + 1)?;
                    writeln!(f, "Arm:")?;
                    arm.fmt_depth(f, d + 2)?;
                }
                Ok(())
            }
            Expr::BorrowRef {
                expression,
                mutable,
                ..
            } => {
                write_indent(f, d)?;
                if *mutable {
                    writeln!(f, "MutBorrowRef")?;
                } else {
                    writeln!(f, "BorrowRef")?;
                }
                expression.fmt_depth(f, d + 1)
            }
            Expr::NullCoalesce { left, right, .. } => {
                write_indent(f, d)?;
                writeln!(f, "NullCoalesce")?;
                left.fmt_depth(f, d + 1)?;
                right.fmt_depth(f, d + 1)
            }
        }
    }
}

impl fmt::Display for Literal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Literal::Integer(n) => write!(f, "{}", n),
            Literal::Float(n) => write!(f, "{}", n),
            Literal::String(s) => write!(f, "\"{}\"", s),
            Literal::Boolean(b) => write!(f, "{}", b),
            Literal::Char(c) => write!(f, "'{}'", char::from_u32(*c as u32).unwrap_or('\0')),
            Literal::None => write!(f, "None"),
            Literal::Null => write!(f, "null"),
        }
    }
}

impl fmt::Display for AstType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AstType::Primitive { name, .. } => write!(f, "{}", name),
            AstType::User { name, .. } => write!(f, "{}", name),
            AstType::Generic { name, args, .. } => {
                write!(f, "{}[", name)?;
                for (i, arg) in args.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{}", arg)?;
                }
                write!(f, "]")
            }
            AstType::Optional { inner, .. } => write!(f, "Option<{}>", inner),
            AstType::Error { inner, .. } => write!(f, "Result<{}>", inner),
            AstType::Dict { key, value, .. } => write!(f, "dict<{}, {}>", key, value),
            AstType::FnPtr {
                params, return_, ..
            } => {
                write!(f, "(")?;
                for (i, p) in params.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{}", p)?;
                }
                write!(f, ") {}", return_)
            }
            AstType::Mutable { inner, .. } => write!(f, "^{}", inner),
            AstType::Borrow { inner, .. } => write!(f, "&{}", inner),
            AstType::Set { inner, .. } => write!(f, "set<{}>", inner),
            AstType::Queue { inner, .. } => write!(f, "queue<{}>", inner),
            AstType::Stack { inner, .. } => write!(f, "stack<{}>", inner),
            AstType::Deque { inner, .. } => write!(f, "deque<{}>", inner),
            AstType::LinkedList { inner, .. } => write!(f, "linked_list<{}>", inner),
            AstType::List { inner, .. } => write!(f, "[{}]", inner),
            AstType::Array { inner, size, .. } => write!(f, "[{}; {}]", inner, size),
            AstType::Ptr { .. } => write!(f, "ptr"),
            AstType::Slice { inner, .. } => write!(f, "&[{}]", inner),
            AstType::Chan { inner, .. } => write!(f, "chan<{}>", inner),
            AstType::Bytes { .. } => write!(f, "bytes"),
        }
    }
}

#[cfg(test)]
mod type_substitution_tests {
    use super::AstType;
    use crate::span::Span;
    use std::collections::HashMap;

    fn user(name: &str) -> AstType {
        AstType::User {
            name: name.to_string(),
            span: Span::dummy(),
        }
    }

    #[test]
    fn substitutes_nested_generic_arguments_and_collection_wrappers() {
        let span = Span::dummy();
        let source = AstType::Generic {
            name: "Envelope".to_string(),
            args: vec![AstType::List {
                inner: Box::new(AstType::Generic {
                    name: "Pair".to_string(),
                    args: vec![user("T"), user("U")],
                    span,
                }),
                span,
            }],
            span,
        };
        let substitutions = HashMap::from([
            ("T".to_string(), user("i32")),
            (
                "U".to_string(),
                AstType::Optional {
                    inner: Box::new(user("str")),
                    span,
                },
            ),
        ]);

        let actual = source.substitute_type_parameters(&substitutions);
        let expected = AstType::Generic {
            name: "Envelope".to_string(),
            args: vec![AstType::List {
                inner: Box::new(AstType::Generic {
                    name: "Pair".to_string(),
                    args: vec![
                        user("i32"),
                        AstType::Optional {
                            inner: Box::new(user("str")),
                            span,
                        },
                    ],
                    span,
                }),
                span,
            }],
            span,
        };
        assert_eq!(actual, expected);
    }

    #[test]
    fn substitutes_function_parameters_and_return_types() {
        let span = Span::dummy();
        let source = AstType::FnPtr {
            params: vec![
                user("T"),
                AstType::Borrow {
                    inner: Box::new(user("U")),
                    span,
                },
            ],
            return_: Box::new(AstType::Array {
                inner: Box::new(user("T")),
                size: 4,
                span,
            }),
            span,
        };
        let substitutions = HashMap::from([
            ("T".to_string(), user("i64")),
            ("U".to_string(), user("str")),
        ]);

        let actual = source.substitute_type_parameters(&substitutions);
        let AstType::FnPtr {
            params, return_, ..
        } = actual
        else {
            panic!("substitution must preserve the function type shape");
        };
        assert_eq!(params[0], user("i64"));
        assert_eq!(
            params[1],
            AstType::Borrow {
                inner: Box::new(user("str")),
                span,
            }
        );
        assert_eq!(
            *return_,
            AstType::Array {
                inner: Box::new(user("i64")),
                size: 4,
                span,
            }
        );
    }

    #[test]
    fn leaves_unbound_types_and_non_generic_wrappers_unchanged() {
        let source = AstType::Dict {
            key: Box::new(user("str")),
            value: Box::new(user("T")),
            span: Span::dummy(),
        };
        let actual = source.substitute_type_parameters(&HashMap::new());
        assert_eq!(actual, source);
    }

    #[test]
    fn substitutes_local_annotations_through_nested_loop_blocks() {
        let span = Span::dummy();
        let mut statement = super::Stmt::WhileBind(super::WhileBind {
            name: "item".to_string(),
            iterable: Box::new(super::Expr::Identifier {
                name: "items".to_string(),
                span,
            }),
            body: super::Block {
                statements: vec![super::Stmt::If(super::IfStmt {
                    condition: Box::new(super::Expr::Literal {
                        value: super::Literal::Boolean(true),
                        span,
                    }),
                    body: super::Block {
                        statements: vec![super::Stmt::TypedVariable(super::VariableDecl {
                            name: "value".to_string(),
                            type_: Some(AstType::List {
                                inner: Box::new(user("T")),
                                span,
                            }),
                            value: Box::new(super::Expr::Identifier {
                                name: "item".to_string(),
                                span,
                            }),
                            is_mutable: false,
                            span,
                        })],
                        span,
                    },
                    elif_branches: vec![],
                    else_branch: None,
                    span,
                })],
                span,
            },
            span,
        });
        let substitutions = HashMap::from([("T".to_string(), user("u64"))]);

        statement.substitute_type_parameters(&substitutions);

        let super::Stmt::WhileBind(loop_) = statement else {
            panic!("statement kind must be preserved");
        };
        let super::Stmt::If(branch) = &loop_.body.statements[0] else {
            panic!("nested statement kind must be preserved");
        };
        let super::Stmt::TypedVariable(variable) = &branch.body.statements[0] else {
            panic!("nested declaration must be preserved");
        };
        assert_eq!(
            variable.type_,
            Some(AstType::List {
                inner: Box::new(user("u64")),
                span,
            })
        );
    }
}
