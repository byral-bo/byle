use crate::scope::ScopeResolver;
use crate::symbol_table::{SymKind, Symbol, SymbolTable};
use byc_core::ast::*;
use byc_core::diagnostic::{Diagnostic, DiagnosticReporter, ErrorCode};
use byc_core::source_map::SourceMap;
use byc_core::span::Span;
use byc_core::types::*;
use std::collections::HashMap;

#[derive(Clone, Copy)]
enum OperatorReturnRule {
    AnyNonVoid,
    Bool,
    Void,
}

fn assigned_constructor_field(statement: &Stmt) -> Option<&str> {
    let Stmt::Expression(expression) = statement else {
        return None;
    };
    let target = match expression {
        Expr::Assignment {
            target,
            operator: None,
            ..
        }
        | Expr::Binary {
            left: target,
            operator: BinaryOp::Assign,
            ..
        } => target.as_ref(),
        _ => return None,
    };
    let Expr::PropertyAccess {
        object, property, ..
    } = target
    else {
        return None;
    };
    matches!(object.as_ref(), Expr::Identifier { name, .. } if name == "this" || name == "self")
        .then_some(property.as_str())
}

fn super_constructor_arguments(statement: &Stmt) -> Option<&[Expr]> {
    let Stmt::Expression(Expr::FunctionCall {
        target, arguments, ..
    }) = statement
    else {
        return None;
    };
    matches!(target.as_ref(), Expr::Identifier { name, .. } if name == "__byle_super__")
        .then_some(arguments.as_slice())
}

fn pattern_is_catch_all(pattern: &Pattern) -> bool {
    match pattern {
        Pattern::Identifier { .. } | Pattern::Wildcard { .. } => true,
        Pattern::Or { patterns, .. } => patterns.iter().any(pattern_is_catch_all),
        _ => false,
    }
}

fn pattern_covers_domain(pattern: &Pattern, domain: &str, variant: &str) -> bool {
    match pattern {
        Pattern::Identifier { .. } | Pattern::Wildcard { .. } => true,
        Pattern::Literal { value, .. } if domain == "bool" => matches!(
            (value, variant),
            (Literal::Boolean(true), "true") | (Literal::Boolean(false), "false")
        ),
        Pattern::Literal {
            value: Literal::None,
            ..
        } => domain == "Option" && variant == "None",
        Pattern::EnumVariant {
            enum_name,
            variant: pattern_variant,
            ..
        } => enum_name == domain && pattern_variant == variant,
        Pattern::Or { patterns, .. } => patterns
            .iter()
            .any(|nested| pattern_covers_domain(nested, domain, variant)),
        _ => false,
    }
}

fn definitely_initialized_constructor_fields(
    block: &Block,
    mut initialized: std::collections::HashSet<String>,
) -> std::collections::HashSet<String> {
    for statement in &block.statements {
        if let Some(field) = assigned_constructor_field(statement) {
            initialized.insert(field.to_string());
            continue;
        }
        let Stmt::If(if_statement) = statement else {
            // Loops and other control-flow forms do not guarantee that their
            // bodies execute, so assignments inside them cannot prove init.
            continue;
        };

        let mut branches = vec![&if_statement.body];
        branches.extend(if_statement.elif_branches.iter().map(|branch| &branch.body));
        let mut outcomes: Vec<_> = branches
            .into_iter()
            .map(|branch| definitely_initialized_constructor_fields(branch, initialized.clone()))
            .collect();
        if let Some(else_branch) = &if_statement.else_branch {
            outcomes.push(definitely_initialized_constructor_fields(
                else_branch,
                initialized.clone(),
            ));
        } else {
            // The condition may be false for every explicit branch.
            outcomes.push(initialized.clone());
        }
        initialized = outcomes
            .into_iter()
            .reduce(|left, right| left.intersection(&right).cloned().collect())
            .unwrap_or(initialized);
    }
    initialized
}

pub struct TypeChecker {
    pub reporter: DiagnosticReporter,
    symbols: SymbolTable,
    pub fn_return_types: HashMap<String, Type>,
    fn_const_flags: HashMap<String, bool>,
    current_return_type: Option<Type>,
    current_return_is_generic: bool,
    copy_type_parameters: std::collections::HashSet<String>,
    current_class: Option<String>,
    in_constructor: bool,
    allow_super_constructor_call: bool,
    closure_scope_indices: Vec<usize>,
    abstract_classes: std::collections::HashSet<String>,
    reported_type_arities: std::collections::HashSet<(String, usize, usize, usize)>,
}

impl Default for TypeChecker {
    fn default() -> Self {
        Self::new()
    }
}

impl TypeChecker {
    pub fn new() -> Self {
        Self {
            reporter: DiagnosticReporter::new(),
            symbols: SymbolTable::new(),
            fn_return_types: HashMap::new(),
            fn_const_flags: HashMap::new(),
            current_return_type: None,
            current_return_is_generic: false,
            copy_type_parameters: std::collections::HashSet::new(),
            current_class: None,
            in_constructor: false,
            allow_super_constructor_call: false,
            closure_scope_indices: Vec::new(),
            abstract_classes: std::collections::HashSet::new(),
            reported_type_arities: std::collections::HashSet::new(),
        }
    }

    pub fn with_source(mut self, source_map: SourceMap, name: String) -> Self {
        self.reporter = self.reporter.with_source(source_map, name);
        self
    }

    pub fn symbols(&self) -> &SymbolTable {
        &self.symbols
    }

    /// Extract a display name from a function call target expression.
    fn target_name(target: &Expr) -> Option<&str> {
        match target {
            Expr::Identifier { name, .. } => Some(name.as_str()),
            Expr::PropertyAccess { property, .. } => Some(property.as_str()),
            _ => None,
        }
    }

    /// Hardcoded expected argument counts for built-in functions.
    fn builtin_expected_args(name: &str) -> Option<usize> {
        match name {
            "print" | "println" | "print_err" => Some(1),

            "len" => Some(1),
            "input" => Some(0),
            "open" => Some(2),
            "read_str" => Some(2),
            "write_str" => Some(2),
            "close" => Some(1),
            "box" => Some(1),
            "sleep" => Some(1),
            "now" => Some(0),
            "contains" => Some(2),
            "to_upper" | "to_lower" | "trim" => Some(1),
            "replace" => Some(3),
            "substr" => Some(3),
            "char_at" => Some(2),
            "ord" => Some(1),
            "is_digit" | "is_alpha" | "is_alnum" => Some(1),
            "is_whitespace" | "is_upper" | "is_lower" => Some(1),
            "error" => Some(1),
            "assert" => Some(1),
            "assert_eq" | "assert_str" | "assert_ne" => Some(2),
            "range" => Some(2),
            "json_parse" | "json_stringify" | "json_stringify_str" | "serialize" => Some(1),
            "deserialize" => Some(1),
            "type" => Some(0),
            "list_new" => Some(0),
            "list_push" => Some(2),
            "list_pop" | "list_len" => Some(1),
            "ceil" | "floor" | "round" => Some(1),
            "by_spawn_thread" => Some(2),
            "by_join_thread" => Some(1),
            "by_parallel_for" => Some(3),
            "by_channel_new" => Some(1),
            "by_channel_send" => Some(2),
            "by_channel_recv" => Some(1),
            "by_channel_close" => Some(1),
            "by_channel_len" => Some(1),
            "by_channel_free" => Some(1),
            _ => None,
        }
    }

    pub fn has_errors(&self) -> bool {
        self.reporter.has_errors()
    }

    pub fn emit_diagnostics(&self) {
        self.reporter.emit_all();
    }

    pub fn check_program(&mut self, program: &Program) {
        let mut normalized_program = program.clone();
        byc_core::ast::normalize_contract_only_bases(&mut normalized_program.declarations);
        let program = &normalized_program;
        self.abstract_classes = program
            .declarations
            .iter()
            .filter_map(|decl| match decl {
                Decl::AbstractClass(class) => Some(class.name.clone()),
                _ => None,
            })
            .collect();
        let mut resolver = ScopeResolver::new(std::mem::take(&mut self.reporter));
        resolver.resolve(program);
        self.symbols = resolver.symbols;
        self.reporter = resolver.reporter;

        for decl in &program.declarations {
            match decl {
                Decl::TypeAlias(alias) => {
                    self.resolve_ast_type(&alias.type_);
                }
                Decl::Function(function) => {
                    let ret = function
                        .return_type
                        .as_ref()
                        .map(|ty| self.resolve_ast_type(ty))
                        .unwrap_or(Type::Void);
                    self.fn_return_types.insert(function.name.clone(), ret);
                    self.fn_const_flags
                        .insert(function.name.clone(), function.is_const);
                }
                _ => {}
            }
        }

        for decl in &program.declarations {
            match decl {
                Decl::Function(f) => {
                    self.check_function(f);
                }
                Decl::Struct(structure) => {
                    for field in &structure.fields {
                        self.reject_borrowed_storage_type(
                            &field.type_,
                            field.span,
                            "struct fields",
                        );
                    }
                }
                Decl::Enum(enumeration) => {
                    for variant in &enumeration.variants {
                        for payload in &variant.payload {
                            self.reject_borrowed_storage_type(
                                payload,
                                variant.span,
                                "enum payloads",
                            );
                        }
                    }
                }
                Decl::Contract(contract) => {
                    if !contract.type_params.is_empty() {
                        self.reporter.report(
                            Diagnostic::error(
                                ErrorCode::E0001,
                                format!(
                                    "generic contract '{}' is not supported yet",
                                    contract.name
                                ),
                            )
                            .with_span(contract.span),
                        );
                    }
                    for method in &contract.methods {
                        if let Some(return_type) = &method.return_type {
                            self.reject_borrowed_storage_type(
                                return_type,
                                method.span,
                                "contract return types",
                            );
                        }
                    }
                }
                Decl::Variable(v) => {
                    self.check_variable(v);
                }
                Decl::Constant(c) => {
                    let ty = self.infer_expr(&c.value);
                    self.check_const_expr(&c.value, &c.name);
                    let _ = self.symbols.insert(
                        c.name.clone(),
                        Symbol::new(c.name.clone(), SymKind::Constant(ty)),
                    );
                }
                Decl::Class(c) => {
                    self.check_class(c);
                }
                Decl::AbstractClass(c) => {
                    self.check_abstract_class(c);
                }
                Decl::Expression(e) => {
                    self.infer_expr(e);
                }
                _ => {}
            }
        }
    }

    fn check_function(&mut self, f: &FunctionDecl) {
        let previous_copy_type_parameters = std::mem::replace(
            &mut self.copy_type_parameters,
            f.type_params
                .iter()
                .filter(|parameter| {
                    matches!(
                        &parameter.constraint,
                        Some(AstType::User { name, .. }) if name == "Copy"
                    )
                })
                .map(|parameter| parameter.name.clone())
                .collect(),
        );
        if f.return_type
            .as_ref()
            .is_some_and(|type_| self.contains_borrowed_type(type_))
        {
            self.reject_borrowed_storage_type(
                f.return_type.as_ref().expect("checked Some above"),
                f.span,
                "function return types",
            );
        }
        let return_type = f
            .return_type
            .as_ref()
            .map(|ty| self.resolve_ast_type(ty))
            .unwrap_or(Type::Void);
        let previous_return_type = self.current_return_type.replace(return_type);
        let previous_return_is_generic = std::mem::replace(
            &mut self.current_return_is_generic,
            f.type_params.iter().any(|param| {
                self.current_return_type.as_ref() == Some(&Type::Named(param.name.clone()))
            }) || self.current_class.as_ref().is_some_and(|class_name| {
                self.symbols
                    .lookup(class_name)
                    .is_some_and(|symbol| match &symbol.kind {
                        SymKind::Class(class) => class.type_params.iter().any(|param| {
                            self.current_return_type.as_ref()
                                == Some(&Type::Named(param.name.clone()))
                        }),
                        _ => false,
                    })
            }),
        );
        let async_param_count = f
            .params
            .iter()
            .filter(|param| param.name != "this" && param.name != "self")
            .count();
        if f.is_extern && f.params.iter().any(|param| param.variadic) {
            self.reporter.report(
                Diagnostic::error(
                    ErrorCode::E0001,
                    "extern variadic functions are unsupported until the C variadic ABI is implemented",
                )
                .with_span(f.span),
            );
        }
        if f.is_async && async_param_count > 1 {
            self.reporter.report(
                Diagnostic::error(
                    ErrorCode::E0021,
                    "async functions currently support at most one parameter",
                )
                .with_span(f.span),
            );
        }
        self.symbols.push_scope();
        for (index, param) in f.params.iter().enumerate() {
            if param.variadic && index + 1 != f.params.len() {
                self.reporter.report(
                    Diagnostic::error(
                        ErrorCode::E0001,
                        "variadic parameter must be the final parameter",
                    )
                    .with_span(param.span),
                );
            }
            if param.variadic && param.default.is_some() {
                self.reporter.report(
                    Diagnostic::error(ErrorCode::E0001, "variadic parameter cannot have a default")
                        .with_span(param.span),
                );
            }
            let parameter_type = self.resolve_ast_type(&param.type_);
            if param.variadic
                && param.mode == ParamMode::Move
                && !self.is_copy_in_current_context(&parameter_type)
            {
                self.reporter.report(
                    Diagnostic::error(
                        ErrorCode::E0001,
                        "variadic move parameters currently require a Copy element type",
                    )
                    .with_span(param.span),
                );
            }
            let ty = if param.variadic {
                Type::List(Box::new(parameter_type))
            } else {
                parameter_type
            };
            // Type-check default expression against declared parameter type
            if !param.variadic
                && let Some(default) = &param.default
            {
                let default_ty = self.infer_expr(default);
                if !self.types_match(&default_ty, &ty) {
                    self.reporter.report(Diagnostic::error(
                        ErrorCode::E0001,
                        format!(
                            "default value type '{}' does not match parameter '{}' type '{}'",
                            default_ty, param.name, ty
                        ),
                    ));
                }
            }
            let is_mutable = matches!(param.mode, ParamMode::MutableBorrow | ParamMode::Move);
            let mut symbol = Symbol::new_var(param.name.clone(), Some(ty), is_mutable);
            if let SymKind::Variable { borrowed_value, .. } = &mut symbol.kind {
                *borrowed_value = param.variadic || self.parameter_is_borrowed(param);
            }
            let _ = self.symbols.insert(param.name.clone(), symbol);
        }
        if let Some(body) = &f.body {
            if f.is_const {
                self.check_const_block(body, &f.name);
            } else {
                self.check_block(body);
            }
        }
        self.symbols.pop_scope();
        self.current_return_type = previous_return_type;
        self.current_return_is_generic = previous_return_is_generic;
        self.copy_type_parameters = previous_copy_type_parameters;
    }

    fn contains_borrowed_type(&self, type_: &AstType) -> bool {
        self.contains_borrowed_type_inner(type_, &mut std::collections::HashSet::new())
    }

    fn parameter_is_borrowed(&self, parameter: &Parameter) -> bool {
        let parameter_type = self.resolve_ast_type_inner(
            &parameter.type_,
            &mut std::collections::HashSet::new(),
            &HashMap::new(),
        );
        self.contains_borrowed_type(&parameter.type_)
            || (parameter.mode != ParamMode::Move
                && !self.is_copy_in_current_context(&parameter_type))
    }

    fn parameter_accepts_borrowed_argument(&self, parameter: &Parameter) -> bool {
        parameter.mode != ParamMode::Move || self.contains_borrowed_type(&parameter.type_)
    }

    fn reject_borrowed_storage_type(
        &mut self,
        type_: &AstType,
        span: byc_core::span::Span,
        context: &str,
    ) {
        if self.contains_borrowed_type(type_) {
            let message = if context == "function return types" {
                "functions cannot return borrowed references yet; clone the value or return an owned value".to_string()
            } else {
                format!("borrowed references cannot be stored in {context} yet; use an owned value")
            };
            self.reporter
                .report(Diagnostic::error(ErrorCode::E0001, message).with_span(span));
        }
    }

    fn contains_borrowed_type_inner(
        &self,
        type_: &AstType,
        aliases_seen: &mut std::collections::HashSet<String>,
    ) -> bool {
        match type_ {
            AstType::Borrow { .. } => true,
            AstType::Generic { name, args, .. } => {
                let in_args = args
                    .iter()
                    .any(|argument| self.contains_borrowed_type_inner(argument, aliases_seen));
                let in_alias = self.symbols.lookup(name).is_some_and(|symbol| {
                    if let SymKind::TypeAlias(alias) = &symbol.kind {
                        aliases_seen.insert(alias.name.clone())
                            && self.contains_borrowed_type_inner(&alias.type_, aliases_seen)
                    } else {
                        false
                    }
                });
                in_args || in_alias
            }
            AstType::User { name, .. } => self.symbols.lookup(name).is_some_and(|symbol| {
                if let SymKind::TypeAlias(alias) = &symbol.kind {
                    aliases_seen.insert(alias.name.clone())
                        && self.contains_borrowed_type_inner(&alias.type_, aliases_seen)
                } else {
                    false
                }
            }),
            AstType::Optional { inner, .. }
            | AstType::Error { inner, .. }
            | AstType::Mutable { inner, .. }
            | AstType::Set { inner, .. }
            | AstType::Queue { inner, .. }
            | AstType::Stack { inner, .. }
            | AstType::Deque { inner, .. }
            | AstType::LinkedList { inner, .. }
            | AstType::List { inner, .. }
            | AstType::Array { inner, .. }
            | AstType::Slice { inner, .. }
            | AstType::Chan { inner, .. } => self.contains_borrowed_type_inner(inner, aliases_seen),
            AstType::Dict { key, value, .. } => {
                self.contains_borrowed_type_inner(key, aliases_seen)
                    || self.contains_borrowed_type_inner(value, aliases_seen)
            }
            AstType::FnPtr {
                params, return_, ..
            } => {
                params
                    .iter()
                    .any(|param| self.contains_borrowed_type_inner(param, aliases_seen))
                    || self.contains_borrowed_type_inner(return_, aliases_seen)
            }
            AstType::Primitive { .. } | AstType::Ptr { .. } | AstType::Bytes { .. } => false,
        }
    }

    /// Check if a field is mutable, walking the inheritance chain if needed.
    fn is_field_mutable(&self, class_decl: &ClassDecl, property: &str) -> bool {
        // Check current class members
        for member in &class_decl.members {
            match member {
                ClassMember::Field(f) => {
                    if f.name == property {
                        return f.is_mutable;
                    }
                }
                ClassMember::Property(p) if p.name == property && p.setter.is_some() => {
                    return true;
                }
                _ => {}
            }
        }
        // Walk inheritance chain
        if let Some((parent_name, _)) = class_decl.parent.as_ref().and_then(AstType::nominal_base)
            && let Some(sym) = self.symbols.lookup(parent_name)
            && let SymKind::Class(parent_decl) = &sym.kind
        {
            return self.is_field_mutable(parent_decl, property);
        }
        false
    }

    /// Retrieve the type of a class member (field, property, or method return type), walking the inheritance chain.
    fn get_class_member_type(&mut self, class_decl: &ClassDecl, property: &str) -> Option<Type> {
        self.get_class_member_type_with_substitutions(class_decl, property, &HashMap::new())
    }

    fn get_class_member_type_with_substitutions(
        &mut self,
        class_decl: &ClassDecl,
        property: &str,
        substitutions: &HashMap<String, AstType>,
    ) -> Option<Type> {
        for member in &class_decl.members {
            match member {
                ClassMember::Field(f) => {
                    if f.name == property {
                        let type_ = f.type_.substitute_type_parameters(substitutions);
                        return Some(self.resolve_ast_type(&type_));
                    }
                }
                ClassMember::Property(p) => {
                    if p.name == property {
                        let type_ = p.type_.substitute_type_parameters(substitutions);
                        return Some(self.resolve_ast_type(&type_));
                    }
                }
                ClassMember::Method(m) if m.name == property => {
                    let ret = m
                        .return_type
                        .as_ref()
                        .map(|type_| {
                            self.resolve_ast_type(&type_.substitute_type_parameters(substitutions))
                        })
                        .unwrap_or(Type::Void);
                    return Some(ret);
                }
                _ => {}
            }
        }
        if let Some((parent_name, parent_args)) =
            class_decl.parent.as_ref().and_then(AstType::nominal_base)
        {
            let parent_decl = if let Some(sym) = self.symbols.lookup(parent_name) {
                if let SymKind::Class(parent_decl) = &sym.kind {
                    Some(parent_decl.clone())
                } else {
                    None
                }
            } else {
                None
            };
            if let Some(parent_decl) = parent_decl {
                let parent_substitutions = parent_decl
                    .type_params
                    .iter()
                    .zip(parent_args)
                    .map(|(parameter, argument)| {
                        (
                            parameter.name.clone(),
                            argument.substitute_type_parameters(substitutions),
                        )
                    })
                    .collect();
                return self.get_class_member_type_with_substitutions(
                    &parent_decl,
                    property,
                    &parent_substitutions,
                );
            }
        }
        None
    }

    fn find_class_method(&self, class_decl: &ClassDecl, method_name: &str) -> Option<FunctionDecl> {
        self.find_class_method_with_substitutions(class_decl, method_name, &HashMap::new())
    }

    fn find_class_method_with_substitutions(
        &self,
        class_decl: &ClassDecl,
        method_name: &str,
        substitutions: &HashMap<String, AstType>,
    ) -> Option<FunctionDecl> {
        if let Some(mut method) = class_decl.members.iter().find_map(|member| match member {
            ClassMember::Method(method) if method.name == method_name => Some(method.clone()),
            _ => None,
        }) {
            for parameter in &mut method.params {
                parameter.type_ = parameter.type_.substitute_type_parameters(substitutions);
            }
            if let Some(return_type) = &mut method.return_type {
                *return_type = return_type.substitute_type_parameters(substitutions);
            }
            if let Some(body) = &mut method.body {
                for statement in &mut body.statements {
                    statement.substitute_type_parameters(substitutions);
                }
            }
            return Some(method);
        }

        let (parent_name, parent_args) = class_decl.parent.as_ref()?.nominal_base()?;
        let parent = self.symbols.lookup(parent_name).and_then(|symbol| {
            if let SymKind::Class(class) = &symbol.kind {
                Some(class.clone())
            } else {
                None
            }
        })?;
        let parent_substitutions = parent
            .type_params
            .iter()
            .zip(parent_args)
            .map(|(parameter, argument)| {
                (
                    parameter.name.clone(),
                    argument.substitute_type_parameters(substitutions),
                )
            })
            .collect();
        self.find_class_method_with_substitutions(&parent, method_name, &parent_substitutions)
    }

    fn check_class_operator(
        &mut self,
        class_name: &str,
        class_arguments: &[Type],
        operator_name: &str,
        argument_types: &[Type],
        return_rule: OperatorReturnRule,
        span: Span,
    ) -> Type {
        let Some(class) = self.symbols.lookup(class_name).and_then(|symbol| {
            if let SymKind::Class(class) = &symbol.kind {
                Some(class.clone())
            } else {
                None
            }
        }) else {
            return Type::Void;
        };
        let Some(method) = self.find_class_method(&class, operator_name) else {
            self.reporter.report(
                Diagnostic::error(
                    ErrorCode::E0001,
                    format!(
                        "class '{class_name}' does not define operator method '{operator_name}'"
                    ),
                )
                .with_span(span),
            );
            return Type::Void;
        };
        let bindings: HashMap<String, Type> = class
            .type_params
            .iter()
            .zip(class_arguments.iter().cloned())
            .map(|(parameter, argument)| (parameter.name.clone(), argument))
            .collect();
        let parameters: Vec<_> = method
            .params
            .iter()
            .filter(|parameter| parameter.name != "this" && parameter.name != "self")
            .collect();
        if parameters.len() != argument_types.len() {
            self.reporter.report(
                Diagnostic::error(
                    ErrorCode::E0001,
                    format!(
                        "operator method '{operator_name}' must declare exactly {} operand parameter(s)",
                        argument_types.len()
                    ),
                )
                .with_span(span),
            );
        }
        for (parameter, actual) in parameters.iter().zip(argument_types) {
            let expected = self.resolve_ast_type_inner(
                &parameter.type_,
                &mut std::collections::HashSet::new(),
                &bindings,
            );
            if !self.types_match(actual, &expected) {
                self.reporter.report(
                    Diagnostic::error(
                        ErrorCode::E0001,
                        format!(
                            "operator '{operator_name}' expects operand of type '{expected}', found '{actual}'"
                        ),
                    )
                    .with_span(span),
                );
            }
        }
        let declares_return_type = method.return_type.is_some();
        let result = method
            .return_type
            .as_ref()
            .map(|return_type| {
                self.resolve_ast_type_inner(
                    return_type,
                    &mut std::collections::HashSet::new(),
                    &bindings,
                )
            })
            .unwrap_or(Type::Void);
        let valid_return = match return_rule {
            OperatorReturnRule::AnyNonVoid => result != Type::Void,
            OperatorReturnRule::Bool => result == Type::Bool,
            OperatorReturnRule::Void => declares_return_type && result == Type::Void,
        };
        if !valid_return {
            let message = match return_rule {
                OperatorReturnRule::AnyNonVoid => format!(
                    "operator method '{operator_name}' must return a non-void type, found '{result}'"
                ),
                OperatorReturnRule::Bool => format!(
                    "operator method '{operator_name}' must return 'bool', found '{result}'"
                ),
                OperatorReturnRule::Void => format!(
                    "operator method '{operator_name}' must explicitly declare return type 'void'"
                ),
            };
            self.reporter
                .report(Diagnostic::error(ErrorCode::E0001, message).with_span(span));
        }
        result
    }

    fn find_member_visibility(
        &self,
        class_name: &str,
        member_name: &str,
    ) -> Option<(String, Visibility)> {
        let mut current = Some(class_name.to_string());
        let mut seen = std::collections::HashSet::new();
        while let Some(name) = current {
            if !seen.insert(name.clone()) {
                break;
            }
            let class = self.symbols.lookup(&name).and_then(|symbol| {
                if let SymKind::Class(class) = &symbol.kind {
                    Some(class.clone())
                } else {
                    None
                }
            })?;
            for member in &class.members {
                match member {
                    ClassMember::Field(field) if field.name == member_name => {
                        return Some((name, field.visibility.clone()));
                    }
                    ClassMember::Method(method) if method.name == member_name => {
                        return Some((name, method.visibility.clone()));
                    }
                    _ => {}
                }
            }
            current = class
                .parent
                .as_ref()
                .and_then(AstType::nominal_base)
                .map(|(name, _)| name.to_string());
        }
        None
    }

    fn is_subclass_of(&self, class_name: &str, ancestor: &str) -> bool {
        let mut current = Some(class_name.to_string());
        let mut seen = std::collections::HashSet::new();
        while let Some(name) = current {
            if name == ancestor {
                return true;
            }
            if !seen.insert(name.clone()) {
                return false;
            }
            current = self.symbols.lookup(&name).and_then(|symbol| {
                if let SymKind::Class(class) = &symbol.kind {
                    class
                        .parent
                        .as_ref()
                        .and_then(AstType::nominal_base)
                        .map(|(name, _)| name.to_string())
                } else {
                    None
                }
            });
        }
        false
    }

    fn class_implements_contract(&self, class_name: &str, contract_name: &str) -> bool {
        let Some(symbol) = self.symbols.lookup(class_name) else {
            return false;
        };
        let SymKind::Class(class) = &symbol.kind else {
            return false;
        };
        class.contracts.iter().any(|base| {
            base.nominal_base()
                .is_some_and(|(name, _)| name == contract_name)
        }) || class
            .parent
            .as_ref()
            .and_then(AstType::nominal_base)
            .is_some_and(|(parent, _)| self.class_implements_contract(parent, contract_name))
    }

    fn check_member_visibility(&mut self, object_type: &Type, property: &str, span: Span) {
        let Type::Named(class_name) = object_type else {
            return;
        };
        let Some((owner, visibility)) = self.find_member_visibility(class_name, property) else {
            return;
        };
        let accessible = match visibility {
            Visibility::Public => true,
            Visibility::Protected => self
                .current_class
                .as_deref()
                .is_some_and(|current| self.is_subclass_of(current, &owner)),
            Visibility::Private => self.current_class.as_deref() == Some(owner.as_str()),
        };
        if !accessible {
            let level = match visibility {
                Visibility::Public => "public",
                Visibility::Protected => "protected",
                Visibility::Private => "private",
            };
            self.reporter.report(
                Diagnostic::error(
                    ErrorCode::E0014,
                    format!("cannot access {level} member '{property}' of class '{owner}'"),
                )
                .with_span(span),
            );
        }
    }

    fn check_super_constructor_call(&mut self, arguments: &[Expr], span: Span) {
        let parent_base = self
            .current_class
            .as_deref()
            .and_then(|name| self.symbols.lookup(name))
            .and_then(|symbol| match &symbol.kind {
                SymKind::Class(class) => class.parent.clone(),
                _ => None,
            });
        let Some(parent_base) = parent_base else {
            self.reporter.report(
                Diagnostic::error(ErrorCode::E0009, "super(...) requires a parent class")
                    .with_span(span),
            );
            return;
        };
        let Some((parent_name, parent_args)) = parent_base.nominal_base() else {
            self.reporter.report(
                Diagnostic::error(ErrorCode::E0009, "super(...) requires a parent class")
                    .with_span(span),
            );
            return;
        };
        let parent_name = parent_name.to_string();
        let parent_class =
            self.symbols
                .lookup(&parent_name)
                .and_then(|symbol| match &symbol.kind {
                    SymKind::Class(class) => Some(class.clone()),
                    _ => None,
                });
        let Some(parent_class) = parent_class else {
            self.reporter.report(
                Diagnostic::error(
                    ErrorCode::E0009,
                    format!("parent class '{parent_name}' not found"),
                )
                .with_span(span),
            );
            return;
        };
        let substitutions: HashMap<String, AstType> = parent_class
            .type_params
            .iter()
            .zip(parent_args)
            .map(|(parameter, argument)| (parameter.name.clone(), argument.clone()))
            .collect();
        let constructor = parent_class.members.iter().find_map(|member| match member {
            ClassMember::Constructor(constructor) => Some(constructor),
            _ => None,
        });
        let Some(constructor) = constructor else {
            if !arguments.is_empty() {
                self.reporter.report(
                    Diagnostic::error(
                        ErrorCode::E0001,
                        format!(
                            "parent class '{}' has no constructor accepting arguments",
                            parent_class.name
                        ),
                    )
                    .with_span(span),
                );
            }
            return;
        };
        let required = constructor
            .params
            .iter()
            .filter(|parameter| parameter.default.is_none())
            .count();
        if arguments.len() < required || arguments.len() > constructor.params.len() {
            self.reporter.report(
                Diagnostic::error(
                    ErrorCode::E0001,
                    format!(
                        "parent constructor '{}' expects {}-{} argument(s), got {}",
                        parent_class.name,
                        required,
                        constructor.params.len(),
                        arguments.len()
                    ),
                )
                .with_span(span),
            );
        }
        for (argument, parameter) in arguments.iter().zip(&constructor.params) {
            let actual = self.infer_expr(argument);
            let expected_type = parameter.type_.substitute_type_parameters(&substitutions);
            let expected = self.resolve_ast_type(&expected_type);
            if !self.types_match(&actual, &expected) {
                self.reporter.report(
                    Diagnostic::error(
                        ErrorCode::E0001,
                        format!(
                            "parent constructor parameter '{}' expects '{}', found '{}'",
                            parameter.name, expected, actual
                        ),
                    )
                    .with_span(span),
                );
            }
        }
    }

    fn check_class(&mut self, c: &ClassDecl) {
        for member in &c.members {
            let storage_type = match member {
                ClassMember::Field(field) => Some((&field.type_, field.span, "class fields")),
                ClassMember::Property(property) => {
                    Some((&property.type_, property.span, "class properties"))
                }
                _ => None,
            };
            if let Some((type_, span, context)) = storage_type {
                self.reject_borrowed_storage_type(type_, span, context);
            }
        }
        if let Some((base_name, base_args)) = c.parent.as_ref().and_then(AstType::nominal_base) {
            match self
                .symbols
                .lookup(base_name)
                .map(|symbol| symbol.kind.clone())
            {
                Some(SymKind::Class(parent)) => {
                    if parent.type_params.len() != base_args.len() {
                        self.reporter.report(
                            Diagnostic::error(
                                ErrorCode::E0001,
                                format!(
                                    "class base '{}' expects {} generic argument(s), got {}",
                                    base_name,
                                    parent.type_params.len(),
                                    base_args.len()
                                ),
                            )
                            .with_span(c.span),
                        );
                    } else {
                        for (parameter, argument) in parent.type_params.iter().zip(base_args) {
                            self.validate_type_arities(argument);
                            if let Some(unknown) =
                                self.unresolved_base_argument_name(argument, &c.type_params)
                            {
                                self.reporter.report(
                                    Diagnostic::error(
                                        ErrorCode::E0009,
                                        format!(
                                            "type '{}' in generic base '{}' was not found",
                                            unknown, base_name
                                        ),
                                    )
                                    .with_span(c.span),
                                );
                                continue;
                            }
                            if !matches!(
                                &parameter.constraint,
                                Some(AstType::User { name, .. }) if name == "Copy"
                            ) {
                                continue;
                            }
                            if let AstType::User { name, .. } = argument
                                && let Some(child_parameter) = c
                                    .type_params
                                    .iter()
                                    .find(|candidate| candidate.name == *name)
                            {
                                if !matches!(
                                    &child_parameter.constraint,
                                    Some(AstType::User { name, .. }) if name == "Copy"
                                ) {
                                    self.reporter.report(
                                        Diagnostic::error(
                                            ErrorCode::E0001,
                                            format!(
                                                "generic parameter '{}' of class '{}' must satisfy Copy for base '{}'",
                                                child_parameter.name, c.name, base_name
                                            ),
                                        )
                                        .with_span(c.span),
                                    );
                                }
                                continue;
                            }
                            let argument_type = self.resolve_ast_type(argument);
                            if Self::is_copy_value_type(&argument_type) {
                                continue;
                            }
                            self.reporter.report(
                                Diagnostic::error(
                                    ErrorCode::E0001,
                                    format!(
                                        "generic parameter '{}' of base '{}' requires Copy, found '{}'",
                                        parameter.name, base_name, argument_type
                                    ),
                                )
                                .with_span(c.span),
                            );
                        }
                    }
                }
                Some(_) => self.reporter.report(
                    Diagnostic::error(
                        ErrorCode::E0001,
                        format!("base '{}' must name a class or contract", base_name),
                    )
                    .with_span(c.span),
                ),
                None => self.reporter.report(
                    Diagnostic::error(
                        ErrorCode::E0009,
                        format!("class or contract base '{}' not found", base_name),
                    )
                    .with_span(c.span),
                ),
            }
        }
        if let Some((parent_name, _)) = c.parent.as_ref().and_then(AstType::nominal_base)
            && let Some(parent_symbol) = self.symbols.lookup(parent_name)
            && let SymKind::Class(parent_class) = &parent_symbol.kind
            && parent_class.is_final
        {
            self.reporter.report(
                Diagnostic::error(
                    ErrorCode::E0001,
                    format!("cannot inherit from final class '{}'", parent_name),
                )
                .with_span(c.span),
            );
        }
        if let Some(parent_base) = c.parent.clone() {
            let mut ancestor_base = Some(parent_base);
            let mut seen = std::collections::HashSet::new();
            let mut checked_fields = std::collections::HashSet::new();
            let mut inherited_substitutions = HashMap::new();
            while let Some(base) = ancestor_base {
                let Some((name, base_args)) = base.nominal_base() else {
                    break;
                };
                let name = name.to_string();
                if !seen.insert(name.clone()) {
                    break;
                }
                let Some(SymKind::Class(parent_class)) =
                    self.symbols.lookup(&name).map(|symbol| symbol.kind.clone())
                else {
                    break;
                };
                let substitutions: HashMap<String, AstType> = parent_class
                    .type_params
                    .iter()
                    .zip(base_args)
                    .map(|(parameter, argument)| {
                        (
                            parameter.name.clone(),
                            argument.substitute_type_parameters(&inherited_substitutions),
                        )
                    })
                    .collect();
                for member in &c.members {
                    let ClassMember::Field(field) = member else {
                        continue;
                    };
                    if checked_fields.contains(&field.name) {
                        continue;
                    }
                    if let Some(parent_field) = parent_class.members.iter().find_map(|member| {
                        if let ClassMember::Field(parent_field) = member
                            && parent_field.name == field.name
                        {
                            Some(parent_field)
                        } else {
                            None
                        }
                    }) {
                        checked_fields.insert(field.name.clone());
                        let child_type = self.resolve_ast_type(&field.type_);
                        let parent_field_type = parent_field
                            .type_
                            .substitute_type_parameters(&substitutions);
                        let parent_type = self.resolve_ast_type(&parent_field_type);
                        if child_type != parent_type {
                            self.reporter.report(
                                Diagnostic::error(
                                    ErrorCode::E0001,
                                    format!(
                                        "inherited class field '{}' cannot change type from '{}' to '{}'",
                                        field.name, parent_type, child_type
                                    ),
                                )
                                .with_span(field.span),
                            );
                        }
                    }
                }
                inherited_substitutions = substitutions;
                ancestor_base = parent_class
                    .parent
                    .as_ref()
                    .map(|parent| parent.substitute_type_parameters(&inherited_substitutions));
            }
        }
        let previous_class = self.current_class.replace(c.name.clone());
        self.symbols.push_scope();
        let _ = self.symbols.insert(
            "this".to_string(),
            Symbol::new_var("this".to_string(), Some(Type::Named(c.name.clone())), false),
        );
        for member in &c.members {
            if let ClassMember::Method(f) = member {
                self.check_function(f);
            }
        }
        // Type-check constructor bodies (permiten asignar a campos inmutables)
        for member in &c.members {
            if let ClassMember::Constructor(ctor) = member {
                let super_call_positions: Vec<_> = ctor
                    .body
                    .statements
                    .iter()
                    .enumerate()
                    .filter_map(|(index, statement)| {
                        super_constructor_arguments(statement).map(|_| index)
                    })
                    .collect();
                if super_call_positions.iter().any(|position| *position != 0)
                    || super_call_positions.len() > 1
                {
                    self.reporter.report(
                        Diagnostic::error(
                            ErrorCode::E0001,
                            "super(...) must be the first and only parent-constructor call",
                        )
                        .with_span(ctor.span),
                    );
                }
                let has_super_call = !super_call_positions.is_empty();
                let synthesized_fieldless_constructor = !c
                    .members
                    .iter()
                    .any(|member| matches!(member, ClassMember::Field(_)))
                    && ctor.span.start == c.span.start;
                let parent_constructor = c
                    .parent
                    .as_ref()
                    .and_then(AstType::nominal_base)
                    .map(|(name, _)| name)
                    .and_then(|name| self.symbols.lookup(name))
                    .and_then(|symbol| match &symbol.kind {
                        SymKind::Class(parent) => parent.members.iter().find_map(|member| {
                            if let ClassMember::Constructor(constructor) = member {
                                Some(constructor.clone())
                            } else {
                                None
                            }
                        }),
                        _ => None,
                    });
                if !has_super_call
                    && !synthesized_fieldless_constructor
                    && parent_constructor.as_ref().is_some_and(|constructor| {
                        constructor
                            .params
                            .iter()
                            .any(|parameter| parameter.default.is_none())
                    })
                {
                    self.reporter.report(
                        Diagnostic::error(
                            ErrorCode::E0001,
                            "constructor must begin with super(...) because the parent constructor requires arguments",
                        )
                        .with_span(ctor.span),
                    );
                }
                self.symbols.push_scope();
                for param in &ctor.params {
                    let ty = self.resolve_ast_type(&param.type_);
                    let is_mutable =
                        matches!(param.mode, ParamMode::MutableBorrow | ParamMode::Move);
                    let _ = self.symbols.insert(param.name.clone(), {
                        let mut symbol = Symbol::new_var(param.name.clone(), Some(ty), is_mutable);
                        if let SymKind::Variable { borrowed_value, .. } = &mut symbol.kind {
                            *borrowed_value = self.parameter_is_borrowed(param);
                        }
                        symbol
                    });
                }
                self.in_constructor = true;
                self.allow_super_constructor_call = super_call_positions.first() == Some(&0);
                self.check_block(&ctor.body);
                self.allow_super_constructor_call = false;
                let mut initialized = definitely_initialized_constructor_fields(
                    &ctor.body,
                    std::collections::HashSet::new(),
                );
                let mut required_fields: std::collections::HashSet<String> = c
                    .members
                    .iter()
                    .filter_map(|member| match member {
                        ClassMember::Field(field) => Some(field.name.clone()),
                        _ => None,
                    })
                    .collect();
                // A derived class with its own state must also establish the
                // inherited state in its constructor. There is no constructor
                // chaining syntax yet, so silently returning an uninitialized
                // base subobject would be unsafe.
                if !required_fields.is_empty() {
                    let mut parent_name = c
                        .parent
                        .as_ref()
                        .and_then(AstType::nominal_base)
                        .map(|(name, _)| name.to_string());
                    let mut seen = std::collections::HashSet::new();
                    while let Some(name) = parent_name {
                        if !seen.insert(name.clone()) {
                            break;
                        }
                        let Some(symbol) = self.symbols.lookup(&name) else {
                            break;
                        };
                        let SymKind::Class(parent_class) = &symbol.kind else {
                            break;
                        };
                        for member in &parent_class.members {
                            if let ClassMember::Field(field) = member
                                && field.default.is_none()
                            {
                                required_fields.insert(field.name.clone());
                                let parent_ctor_auto_runs =
                                    parent_constructor.as_ref().is_none_or(|constructor| {
                                        constructor
                                            .params
                                            .iter()
                                            .all(|parameter| parameter.default.is_some())
                                    });
                                if has_super_call || parent_ctor_auto_runs {
                                    initialized.insert(field.name.clone());
                                }
                            }
                        }
                        parent_name = parent_class
                            .parent
                            .as_ref()
                            .and_then(AstType::nominal_base)
                            .map(|(name, _)| name.to_string());
                    }
                }
                for field_name in required_fields {
                    if !initialized.contains(&field_name) {
                        self.reporter.report(
                            Diagnostic::error(
                                ErrorCode::E0001,
                                format!(
                                    "field '{}' is not initialized on every constructor path",
                                    field_name
                                ),
                            )
                            .with_span(ctor.span),
                        );
                    }
                }
                self.in_constructor = false;
                self.symbols.pop_scope();
            }
        }
        // Type-check field defaults against declared field types
        for member in &c.members {
            if let ClassMember::Field(f) = member
                && let Some(ref default_expr) = f.default
            {
                let default_ty = self.infer_expr(default_expr);
                let field_ty = self.resolve_ast_type(&f.type_);
                if !self.types_match(&default_ty, &field_ty) {
                    self.reporter.report(Diagnostic::error(
                        ErrorCode::E0001,
                        format!(
                            "default value type '{}' does not match field '{}' type '{}'",
                            default_ty, f.name, field_ty
                        ),
                    ));
                }
            }
        }

        // If this class has a parent, enforce that all abstract methods are implemented
        if let Some((parent_name, _)) = c.parent.as_ref().and_then(AstType::nominal_base)
            && let Some(parent_sym) = self.symbols.lookup(parent_name)
            && let SymKind::Class(parent_class) = &parent_sym.kind
        {
            let abstract_methods: Vec<&FunctionDecl> = parent_class
                .members
                .iter()
                .filter_map(|m| {
                    if let ClassMember::Method(f) = m {
                        if f.is_abstract { Some(f) } else { None }
                    } else {
                        None
                    }
                })
                .collect();
            for abstract_fn in &abstract_methods {
                let implemented = c.members.iter().any(|m| {
                    if let ClassMember::Method(f) = m {
                        f.name == abstract_fn.name
                    } else {
                        false
                    }
                });
                if !implemented {
                    self.reporter.report(Diagnostic::error(
                        ErrorCode::E0001,
                        format!(
                            "class '{}' must implement abstract method '{}' from parent '{}'",
                            c.name, abstract_fn.name, parent_name
                        ),
                    ));
                }
            }
        }
        self.symbols.pop_scope();
        self.current_class = previous_class;
    }

    fn unresolved_base_argument_name(
        &self,
        type_: &AstType,
        class_parameters: &[TypeParam],
    ) -> Option<String> {
        match type_ {
            AstType::User { name, .. } => {
                if class_parameters
                    .iter()
                    .any(|parameter| parameter.name == *name)
                    || self.symbols.lookup(name).is_some()
                    || self.symbols.lookup_type(name).is_some()
                {
                    None
                } else {
                    Some(name.clone())
                }
            }
            AstType::Generic { name, args, .. } => {
                let builtin_generic = matches!(
                    name.as_str(),
                    "Option" | "Result" | "list" | "dict" | "set" | "box"
                );
                if !builtin_generic
                    && self.symbols.lookup(name).is_none()
                    && self.symbols.lookup_type(name).is_none()
                    && !class_parameters
                        .iter()
                        .any(|parameter| parameter.name == *name)
                {
                    return Some(name.clone());
                }
                args.iter().find_map(|argument| {
                    self.unresolved_base_argument_name(argument, class_parameters)
                })
            }
            AstType::Optional { inner, .. }
            | AstType::Error { inner, .. }
            | AstType::Mutable { inner, .. }
            | AstType::Borrow { inner, .. }
            | AstType::Set { inner, .. }
            | AstType::Queue { inner, .. }
            | AstType::Stack { inner, .. }
            | AstType::Deque { inner, .. }
            | AstType::LinkedList { inner, .. }
            | AstType::List { inner, .. }
            | AstType::Array { inner, .. }
            | AstType::Slice { inner, .. }
            | AstType::Chan { inner, .. } => {
                self.unresolved_base_argument_name(inner, class_parameters)
            }
            AstType::Dict { key, value, .. } => self
                .unresolved_base_argument_name(key, class_parameters)
                .or_else(|| self.unresolved_base_argument_name(value, class_parameters)),
            AstType::FnPtr {
                params, return_, ..
            } => params
                .iter()
                .find_map(|parameter| {
                    self.unresolved_base_argument_name(parameter, class_parameters)
                })
                .or_else(|| self.unresolved_base_argument_name(return_, class_parameters)),
            AstType::Primitive { .. } | AstType::Ptr { .. } | AstType::Bytes { .. } => None,
        }
    }

    fn check_abstract_class(&mut self, c: &AbstractClassDecl) {
        for member in &c.members {
            if let ClassMember::Field(field) = member {
                self.reject_borrowed_storage_type(&field.type_, field.span, "class fields");
            }
        }
        let previous_class = self.current_class.replace(c.name.clone());
        self.symbols.push_scope();
        let _ = self.symbols.insert(
            "this".to_string(),
            Symbol::new_var("this".to_string(), Some(Type::Named(c.name.clone())), false),
        );
        for member in &c.members {
            if let ClassMember::Method(f) = member
                && !f.is_abstract
            {
                self.check_function(f);
            }
        }
        for member in &c.members {
            if let ClassMember::Field(field) = member
                && let Some(default) = &field.default
            {
                let actual = self.infer_expr(default);
                let expected = self.resolve_ast_type(&field.type_);
                if !self.types_match(&actual, &expected) {
                    self.reporter.report(Diagnostic::error(
                        ErrorCode::E0001,
                        format!(
                            "default value type '{}' does not match field '{}' type '{}'",
                            actual, field.name, expected
                        ),
                    ));
                }
            }
        }
        self.symbols.pop_scope();
        self.current_class = previous_class;
    }

    fn check_const_block(&mut self, block: &Block, fn_name: &str) {
        for stmt in &block.statements {
            match stmt {
                Stmt::Expression(e) => self.check_const_expr(e, fn_name),
                Stmt::Return(e) => {
                    if let Some(e) = e {
                        self.check_const_expr(e, fn_name);
                    }
                }
                Stmt::Variable(v) => {
                    self.check_const_expr(&v.value, fn_name);
                }
                Stmt::TypedVariable(v) => {
                    self.check_const_expr(&v.value, fn_name);
                }
                Stmt::If(s) => {
                    self.check_const_expr(&s.condition, fn_name);
                    self.check_const_block(&s.body, fn_name);
                    for el in &s.elif_branches {
                        self.check_const_block(&el.body, fn_name);
                    }
                    if let Some(el) = &s.else_branch {
                        self.check_const_block(el, fn_name);
                    }
                }
                Stmt::While(w) => {
                    self.check_const_expr(&w.condition, fn_name);
                    self.check_const_block(&w.body, fn_name);
                }
                Stmt::For(f) => {
                    self.check_const_expr(&f.iterable, fn_name);
                    self.check_const_block(&f.body, fn_name);
                }
                Stmt::Match(m) => {
                    self.check_const_expr(&m.expression, fn_name);
                    for arm in &m.arms {
                        self.check_const_block(&arm.body, fn_name);
                    }
                }
                _ => {
                    self.reporter.report(Diagnostic::error(
                        ErrorCode::E0001,
                        format!("const fn '{}' contains unsupported statement", fn_name),
                    ));
                }
            }
        }
    }

    fn check_const_expr(&mut self, expr: &Expr, context: &str) {
        match expr {
            Expr::Literal { .. } | Expr::Identifier { .. } => {}
            Expr::Binary { left, right, .. } => {
                self.check_const_expr(left, context);
                self.check_const_expr(right, context);
            }
            Expr::Unary { operand, .. } => self.check_const_expr(operand, context),
            Expr::FunctionCall {
                target, arguments, ..
            } => {
                let is_const_call = if let Expr::Identifier { name, .. } = target.as_ref() {
                    let pure_builtins = ["len", "str"];
                    pure_builtins.contains(&name.as_str())
                        || self.fn_const_flags.get(name).copied().unwrap_or(false)
                } else {
                    false
                };
                if !is_const_call {
                    self.reporter.report(Diagnostic::error(
                        ErrorCode::E0001,
                        format!(
                            "constant expression in '{}' cannot call runtime function",
                            context
                        ),
                    ));
                }
                for arg in arguments {
                    self.check_const_expr(arg, context);
                }
            }
            Expr::IfExpr { .. } => unreachable!("desugared in HIR"),
            Expr::Ternary {
                cond,
                then_expr,
                else_expr,
                ..
            } => {
                self.check_const_expr(cond, context);
                self.check_const_expr(then_expr, context);
                self.check_const_expr(else_expr, context);
            }
            Expr::Assignment { target, value, .. } => {
                self.check_const_expr(target, context);
                self.check_const_expr(value, context);
            }
            Expr::List { elements, .. } | Expr::SetLiteral { elements, .. } => {
                for e in elements {
                    self.check_const_expr(e, context);
                }
            }
            Expr::ArrayRepeat { value, count, .. } => {
                self.check_const_expr(value, context);
                self.check_const_expr(count, context);
            }
            _ => {
                self.reporter.report(Diagnostic::error(
                    ErrorCode::E0001,
                    format!("unsupported expression in constant '{}'", context),
                ));
            }
        }
    }

    fn is_enum_value(&self, expr: &Expr) -> bool {
        let obj = match expr {
            Expr::PropertyAccess { object, .. } => object.as_ref(),
            Expr::FunctionCall { target, .. } => target.as_ref(),
            _ => return false,
        };
        if let Expr::Identifier { name, .. } = obj {
            self.symbols
                .lookup(name)
                .map(|s| matches!(s.kind, SymKind::Enum(_)))
                .unwrap_or(false)
        } else {
            false
        }
    }

    fn check_variable(&mut self, v: &VariableDecl) {
        if let Some(type_) = &v.type_ {
            self.reject_borrowed_storage_type(type_, v.span, "local variables");
        }
        let borrowed_value = self.contains_borrowed_storage_value(&v.value);
        if borrowed_value {
            self.reporter.report(
                Diagnostic::error(
                    ErrorCode::E0001,
                    "borrowed references cannot be stored in local variables yet; pass the borrow directly to a call",
                )
                .with_span(v.span),
            );
        }
        if let Expr::FunctionCall {
            target,
            arguments,
            span,
            ..
        } = v.value.as_ref()
            && self.call_captures_borrowed_argument(target, arguments)
        {
            self.reporter.report(
                Diagnostic::error(
                    ErrorCode::E0001,
                    "this call has no verified non-escaping borrow parameter; pass an owned value (clone) or call a function that declares a borrow",
                )
                .with_span(*span),
            );
        }
        let is_uninit = matches!(
            v.value.as_ref(),
            Expr::Literal {
                value: Literal::None,
                ..
            }
        );
        // Empty collection literals take their type from the annotation:
        // `x: ^{i32} = {}`, `s: ^set<str> = set()`, `l: ^[i32] = []`.
        let is_empty_coll = match v.value.as_ref() {
            Expr::Dictionary { entries, .. } => entries.is_empty(),
            Expr::SetLiteral { elements, .. } => elements.is_empty(),
            Expr::List { elements, .. } => elements.is_empty(),
            Expr::FunctionCall {
                target, arguments, ..
            } => {
                arguments.is_empty()
                    && matches!(
                        Self::target_name(target),
                        Some("set" | "queue" | "stack" | "deque" | "linked_list")
                    )
            }
            _ => false,
        };
        let take_declared = is_uninit
            || (is_empty_coll && v.type_.is_some())
            || (self.is_enum_value(&v.value) && v.type_.is_some());
        let mut inferred = if take_declared {
            if let Some(declared) = &v.type_ {
                self.resolve_ast_type(declared)
            } else {
                Type::Option(Box::new(Type::Void))
            }
        } else {
            self.infer_expr(&v.value)
        };
        if let Some(declared) = &v.type_ {
            let declared_ty = self.resolve_ast_type(declared);
            if !is_uninit
                && !self.is_enum_value(&v.value)
                && !self.types_match(&inferred, &declared_ty)
            {
                // Plain value → Option<T> coercion: `y: i32? = 42`
                let coerces = match &declared_ty {
                    Type::Option(inner) => self.types_match(&inferred, inner),
                    _ => false,
                };
                if coerces {
                    inferred = declared_ty;
                } else {
                    self.reporter.report(
                        Diagnostic::error(
                            ErrorCode::E0001,
                            format!(
                                "type mismatch: expected '{}', found '{}'",
                                declared_ty, inferred
                            ),
                        )
                        .with_span(v.span),
                    );
                }
            }
        }
        let borrowed_from_this_field = self.expression_borrows_this_field(&v.value);
        let mut symbol = Symbol::new_var(v.name.clone(), Some(inferred), v.is_mutable);
        if let SymKind::Variable {
            borrowed_from_this_field: origin,
            borrowed_value: is_borrowed,
            ..
        } = &mut symbol.kind
        {
            *origin = borrowed_from_this_field;
            *is_borrowed = borrowed_value;
        }
        self.symbols.insert(v.name.clone(), symbol).ok();
    }

    fn reject_copy_of_owned_option(&mut self, value: &Expr, span: Span) {
        let Expr::Identifier { name, .. } = value else {
            return;
        };
        if name == "none" {
            return;
        }
        let is_owned_option = self
            .symbols
            .lookup(name)
            .and_then(|symbol| match &symbol.kind {
                SymKind::Variable {
                    type_: Some(Type::Option(inner)),
                    ..
                } => Some(!Self::is_copy_option_payload(inner)),
                _ => None,
            })
            .unwrap_or(false);
        if is_owned_option {
            self.reporter.report(
                Diagnostic::error(
                    ErrorCode::E0001,
                    "cannot copy an Option with a non-Copy payload; consume it once with unwrap or match",
                )
                .with_span(span),
            );
        }
    }

    fn is_copy_option_payload(ty: &Type) -> bool {
        matches!(
            ty,
            Type::I8
                | Type::I16
                | Type::I32
                | Type::I64
                | Type::U8
                | Type::U16
                | Type::U32
                | Type::U64
                | Type::F32
                | Type::F64
                | Type::Bool
                | Type::Char
                | Type::Ptr
                | Type::Void
        )
    }

    fn contains_borrowed_storage_value(&self, expression: &Expr) -> bool {
        let contains = |expressions: &[Expr]| {
            expressions
                .iter()
                .any(|value| self.contains_borrowed_storage_value(value))
        };
        match expression {
            Expr::BorrowRef { .. } => true,
            Expr::Identifier { name, .. } => self.symbols.lookup(name).is_some_and(|symbol| {
                matches!(
                    &symbol.kind,
                    SymKind::Variable {
                        borrowed_value: true,
                        ..
                    }
                )
            }),
            Expr::Array { elements, .. }
            | Expr::List { elements, .. }
            | Expr::SetLiteral { elements, .. }
            | Expr::Tuple { elements, .. } => contains(elements),
            Expr::ArrayRepeat { value, .. }
            | Expr::Spread {
                expression: value, ..
            } => self.contains_borrowed_storage_value(value),
            Expr::Dictionary { entries, .. } => entries
                .iter()
                .any(|(_, value)| self.contains_borrowed_storage_value(value)),
            Expr::StructLiteral { fields, .. } => fields
                .iter()
                .any(|(_, value)| self.contains_borrowed_storage_value(value)),
            Expr::Ternary {
                then_expr,
                else_expr,
                ..
            } => {
                self.contains_borrowed_storage_value(then_expr)
                    || self.contains_borrowed_storage_value(else_expr)
            }
            Expr::IfExpr {
                then_body,
                elif_branches,
                else_branch,
                ..
            } => {
                self.contains_borrowed_storage_value(then_body)
                    || elif_branches
                        .iter()
                        .any(|branch| self.contains_borrowed_storage_value(&branch.body))
                    || else_branch
                        .as_deref()
                        .is_some_and(|value| self.contains_borrowed_storage_value(value))
            }
            Expr::MatchExpr { arms, .. } => arms.iter().any(|arm| {
                arm.body
                    .statements
                    .last()
                    .is_some_and(|statement| match statement {
                        Stmt::Expression(value) => self.contains_borrowed_storage_value(value),
                        _ => false,
                    })
            }),
            Expr::Index { target, .. } => {
                self.contains_borrowed_storage_value(target)
                    && self.indexed_value_is_non_copy(target)
            }
            Expr::FunctionCall {
                target, arguments, ..
            } => {
                self.call_returns_borrowed_from_receiver(target)
                    || self.call_captures_borrowed_argument(target, arguments)
            }
            // A cast changes the static type but does not extend the storage
            // lifetime of the underlying value. Preserve borrow provenance so
            // `&str as ptr` (or a chained pointer/integer cast) cannot escape.
            Expr::Binary {
                left,
                operator: BinaryOp::As,
                ..
            } => {
                if !self.contains_borrowed_storage_value(left) {
                    return false;
                }
                // `&ptr` borrows the slot containing a Copy pointer. Casting
                // it reads/copies that pointer value; it does not return the
                // address of the borrowed slot. BorrowRef expressions such as
                // `&local as ptr` still carry the local's lifetime.
                if let Expr::Identifier { name, .. } = left.as_ref()
                    && let Some(symbol) = self.symbols.lookup(name)
                    && let SymKind::Variable {
                        type_: Some(type_), ..
                    } = &symbol.kind
                    && Self::is_copy_value_type(type_)
                {
                    return false;
                }
                true
            }
            Expr::Assignment { value, .. } => self.contains_borrowed_storage_value(value),
            Expr::NullCoalesce { left, right, .. } => {
                self.contains_borrowed_storage_value(left)
                    || self.contains_borrowed_storage_value(right)
            }
            // An inline borrow passed to a call is not stored by the caller.
            // Borrowed-returning calls are rejected at their declaration.
            _ => false,
        }
    }

    fn contains_borrowed_raw_pointer_cast(&self, expression: &Expr) -> bool {
        match expression {
            Expr::Binary {
                left,
                operator: BinaryOp::As,
                right,
                ..
            } => {
                (matches!(right.as_ref(), Expr::Identifier { name, .. } if name == "ptr")
                    && self.contains_borrowed_storage_value(left))
                    || self.contains_borrowed_raw_pointer_cast(left)
                    || self.contains_borrowed_raw_pointer_cast(right)
            }
            Expr::Binary { left, right, .. } | Expr::NullCoalesce { left, right, .. } => {
                self.contains_borrowed_raw_pointer_cast(left)
                    || self.contains_borrowed_raw_pointer_cast(right)
            }
            Expr::Unary { operand, .. }
            | Expr::Await {
                expression: operand,
                ..
            }
            | Expr::Async {
                expression: operand,
                ..
            }
            | Expr::Spread {
                expression: operand,
                ..
            }
            | Expr::ErrorProp {
                expression: operand,
                ..
            }
            | Expr::BorrowRef {
                expression: operand,
                ..
            } => self.contains_borrowed_raw_pointer_cast(operand),
            Expr::Assignment { target, value, .. } => {
                self.contains_borrowed_raw_pointer_cast(target)
                    || self.contains_borrowed_raw_pointer_cast(value)
            }
            Expr::FunctionCall {
                target, arguments, ..
            } => {
                self.contains_borrowed_raw_pointer_cast(target)
                    || arguments
                        .iter()
                        .any(|argument| self.contains_borrowed_raw_pointer_cast(argument))
            }
            Expr::PropertyAccess { object, .. } | Expr::OptionalChain { target: object, .. } => {
                self.contains_borrowed_raw_pointer_cast(object)
            }
            Expr::Array { elements, .. }
            | Expr::List { elements, .. }
            | Expr::SetLiteral { elements, .. }
            | Expr::Tuple { elements, .. }
            | Expr::StringInterp {
                parts: elements, ..
            } => elements
                .iter()
                .any(|element| self.contains_borrowed_raw_pointer_cast(element)),
            Expr::ArrayRepeat { value, count, .. } => {
                self.contains_borrowed_raw_pointer_cast(value)
                    || self.contains_borrowed_raw_pointer_cast(count)
            }
            Expr::Dictionary { entries, .. } => entries
                .iter()
                .any(|(_, value)| self.contains_borrowed_raw_pointer_cast(value)),
            Expr::StructLiteral { fields, .. } => fields
                .iter()
                .any(|(_, value)| self.contains_borrowed_raw_pointer_cast(value)),
            Expr::Closure { body, .. } => self.contains_borrowed_raw_pointer_cast(body),
            Expr::Index { target, index, .. } => {
                self.contains_borrowed_raw_pointer_cast(target)
                    || self.contains_borrowed_raw_pointer_cast(index)
            }
            Expr::RangeSlice {
                target, start, end, ..
            } => {
                self.contains_borrowed_raw_pointer_cast(target)
                    || start
                        .as_deref()
                        .is_some_and(|value| self.contains_borrowed_raw_pointer_cast(value))
                    || end
                        .as_deref()
                        .is_some_and(|value| self.contains_borrowed_raw_pointer_cast(value))
            }
            Expr::Ternary {
                cond,
                then_expr,
                else_expr,
                ..
            } => {
                self.contains_borrowed_raw_pointer_cast(cond)
                    || self.contains_borrowed_raw_pointer_cast(then_expr)
                    || self.contains_borrowed_raw_pointer_cast(else_expr)
            }
            Expr::MatchExpr {
                expression, arms, ..
            } => {
                self.contains_borrowed_raw_pointer_cast(expression)
                    || arms.iter().any(|arm| {
                        arm.guard
                            .as_ref()
                            .is_some_and(|guard| self.contains_borrowed_raw_pointer_cast(guard))
                            || arm.body.statements.iter().any(|statement| match statement {
                                Stmt::Expression(value) => {
                                    self.contains_borrowed_raw_pointer_cast(value)
                                }
                                _ => false,
                            })
                    })
            }
            Expr::IfExpr {
                condition,
                then_body,
                elif_branches,
                else_branch,
                ..
            } => {
                self.contains_borrowed_raw_pointer_cast(condition)
                    || self.contains_borrowed_raw_pointer_cast(then_body)
                    || elif_branches.iter().any(|branch| {
                        self.contains_borrowed_raw_pointer_cast(&branch.condition)
                            || self.contains_borrowed_raw_pointer_cast(&branch.body)
                    })
                    || else_branch
                        .as_deref()
                        .is_some_and(|value| self.contains_borrowed_raw_pointer_cast(value))
            }
            Expr::Loop { body, .. } | Expr::AsyncBlock { body, .. } => {
                body.statements.iter().any(|statement| match statement {
                    Stmt::Expression(value) => self.contains_borrowed_raw_pointer_cast(value),
                    Stmt::Variable(variable) => {
                        self.contains_borrowed_raw_pointer_cast(&variable.value)
                    }
                    Stmt::TypedVariable(variable) => {
                        self.contains_borrowed_raw_pointer_cast(&variable.value)
                    }
                    Stmt::Return(Some(value)) => self.contains_borrowed_raw_pointer_cast(value),
                    Stmt::Defer(deferred) => {
                        self.contains_borrowed_raw_pointer_cast(&deferred.call)
                    }
                    _ => false,
                })
            }
            Expr::Literal { .. } | Expr::Identifier { .. } => false,
        }
    }

    fn call_returns_borrowed_from_receiver(&self, target: &Expr) -> bool {
        let Expr::PropertyAccess {
            object, property, ..
        } = target
        else {
            return false;
        };
        if property != "get" {
            return false;
        }
        self.indexed_expression_type(object)
            .and_then(|container| match container {
                Type::List(element)
                | Type::Array(element, _)
                | Type::Slice(element)
                | Type::Set(element)
                | Type::Queue(element)
                | Type::Stack(element)
                | Type::Deque(element)
                | Type::LinkedList(element)
                | Type::Chan(element)
                | Type::Box_(element) => Some(*element),
                Type::Dict(_, value) => Some(*value),
                _ => None,
            })
            .is_some_and(|element| !self.is_copy_in_current_context(&element))
    }

    fn indexed_value_is_non_copy(&self, target: &Expr) -> bool {
        let container_type = match target {
            Expr::Identifier { name, .. } => self.symbols.lookup(name).and_then(|symbol| {
                if let SymKind::Variable { type_, .. } = &symbol.kind {
                    type_.clone()
                } else {
                    None
                }
            }),
            Expr::Index { target, .. } => {
                if !self.indexed_value_is_non_copy(target) {
                    return false;
                }
                self.indexed_expression_type(target)
            }
            _ => None,
        };
        container_type
            .and_then(|type_| match type_ {
                Type::List(element)
                | Type::Array(element, _)
                | Type::Slice(element)
                | Type::Set(element)
                | Type::Queue(element)
                | Type::Stack(element)
                | Type::Deque(element)
                | Type::LinkedList(element)
                | Type::Chan(element)
                | Type::Box_(element) => Some(*element),
                Type::Dict(_, value) => Some(*value),
                Type::Str => Some(Type::Str),
                _ => None,
            })
            .is_some_and(|element| !self.is_copy_in_current_context(&element))
    }

    fn is_copy_in_current_context(&self, type_: &Type) -> bool {
        Self::is_copy_value_type(type_)
            || match type_ {
                Type::Named(name) | Type::TypeParam(name) => {
                    self.copy_type_parameters.contains(name)
                        || self.current_class_type_parameter_has_copy_constraint(type_)
                }
                _ => false,
            }
    }

    fn indexed_expression_type(&self, expression: &Expr) -> Option<Type> {
        match expression {
            Expr::Identifier { name, .. } => self.symbols.lookup(name).and_then(|symbol| {
                if let SymKind::Variable { type_, .. } = &symbol.kind {
                    type_.clone()
                } else {
                    None
                }
            }),
            Expr::Index { target, .. } => {
                let container = self.indexed_expression_type(target)?;
                match container {
                    Type::List(element)
                    | Type::Array(element, _)
                    | Type::Slice(element)
                    | Type::Set(element)
                    | Type::Queue(element)
                    | Type::Stack(element)
                    | Type::Deque(element)
                    | Type::LinkedList(element)
                    | Type::Chan(element)
                    | Type::Box_(element) => Some(*element),
                    Type::Dict(_, value) => Some(*value),
                    Type::Str => Some(Type::Str),
                    _ => None,
                }
            }
            Expr::PropertyAccess {
                object, property, ..
            } => {
                let class_name = match self.indexed_expression_type(object)? {
                    Type::Named(name) => name,
                    _ => return None,
                };
                let symbol = self.symbols.lookup(&class_name)?;
                let SymKind::Class(class) = &symbol.kind else {
                    return None;
                };
                class.members.iter().find_map(|member| match member {
                    ClassMember::Field(field) if field.name == *property => {
                        Some(Type::from_ast_type(&field.type_))
                    }
                    _ => None,
                })
            }
            _ => None,
        }
    }

    fn call_captures_borrowed_argument(&self, target: &Expr, arguments: &[Expr]) -> bool {
        if !arguments
            .iter()
            .any(|argument| self.contains_borrowed_storage_value(argument))
        {
            return false;
        }

        let is_explicit_raw_pointer_cast = |argument: &Expr| {
            matches!(
                argument,
                Expr::Binary {
                    operator: BinaryOp::As,
                    right,
                    ..
                } if matches!(right.as_ref(), Expr::Identifier { name, .. } if name == "ptr")
            )
        };

        let parameters_capture = |parameters: &[Parameter]| {
            arguments.iter().enumerate().any(|(index, argument)| {
                let parameter = parameters
                    .get(index)
                    .or_else(|| parameters.last().filter(|parameter| parameter.variadic));
                let Some(parameter) = parameter else {
                    return self.contains_borrowed_storage_value(argument);
                };
                let passes_borrow = self.contains_borrowed_storage_value(argument);
                let erases_lifetime = is_explicit_raw_pointer_cast(argument)
                    && matches!(&parameter.type_, AstType::Ptr { .. });
                passes_borrow
                    && (erases_lifetime || !self.parameter_accepts_borrowed_argument(parameter))
            })
        };

        if let Expr::Identifier { name, .. } = target {
            let storing_builtins = [
                "push",
                "list_push",
                "list_set",
                "by_set_add",
                "by_channel_send",
                "by_buffer_write_str",
                "ok",
                "some",
                "box",
            ];
            if let Some(symbol) = self.symbols.lookup(name) {
                match &symbol.kind {
                    SymKind::Function(function) => {
                        // An extern body is outside the checked Byle program,
                        // so its parameter mode cannot prove that a borrow is
                        // not retained. Until FFI has explicit lifetime
                        // contracts, reject borrowed arguments unconditionally.
                        if function.is_extern {
                            return arguments.iter().enumerate().any(|(index, argument)| {
                                if !self.contains_borrowed_storage_value(argument) {
                                    return false;
                                }
                                let explicit_raw_pointer = is_explicit_raw_pointer_cast(argument);
                                let pointer_parameter =
                                    function.params.get(index).is_some_and(|parameter| {
                                        parameter.name == "ptr"
                                            || matches!(&parameter.type_, AstType::Ptr { .. })
                                    });
                                !(explicit_raw_pointer && pointer_parameter)
                            });
                        }
                        if function.params.is_empty() {
                            return storing_builtins.contains(&name.as_str());
                        }
                        return parameters_capture(&function.params);
                    }
                    SymKind::Class(class) => {
                        if let Some(constructor) = class.members.iter().find_map(|member| {
                            if let ClassMember::Constructor(constructor) = member {
                                Some(constructor)
                            } else {
                                None
                            }
                        }) {
                            return parameters_capture(&constructor.params);
                        }
                        let fields: Vec<&AstType> = class
                            .members
                            .iter()
                            .filter_map(|member| match member {
                                ClassMember::Field(field) => Some(&field.type_),
                                _ => None,
                            })
                            .collect();
                        return arguments.iter().zip(fields).any(|(argument, field_type)| {
                            self.contains_borrowed_storage_value(argument)
                                && !self.contains_borrowed_type(field_type)
                        });
                    }
                    SymKind::Struct(_) | SymKind::Enum(_) => return true,
                    _ => return true,
                }
            }
            return true;
        }

        if let Expr::PropertyAccess {
            object, property, ..
        } = target
        {
            if property == "get"
                && matches!(
                    self.indexed_expression_type(object),
                    Some(Type::List(_) | Type::Array(_, _) | Type::Slice(_) | Type::Dict(_, _))
                )
            {
                return false;
            }
            let receiver_symbol = match object.as_ref() {
                Expr::Identifier { name, .. } => self.symbols.lookup(name),
                _ => None,
            };
            if let Some(symbol) = receiver_symbol {
                let receiver_type_name = match &symbol.kind {
                    SymKind::Variable {
                        type_: Some(Type::Named(name)),
                        ..
                    } => Some(name.as_str()),
                    SymKind::Class(class) => Some(class.name.as_str()),
                    _ => None,
                };
                if let Some(type_name) = receiver_type_name
                    && let Some(type_symbol) = self.symbols.lookup(type_name)
                {
                    match &type_symbol.kind {
                        SymKind::Enum(enumeration)
                            if enumeration
                                .variants
                                .iter()
                                .any(|variant| variant.name == *property) =>
                        {
                            return true;
                        }
                        SymKind::Class(class) => {
                            if let Some(method) = class.members.iter().find_map(|member| {
                                if let ClassMember::Method(method) = member
                                    && method.name == *property
                                {
                                    Some(method)
                                } else {
                                    None
                                }
                            }) {
                                return parameters_capture(&method.params);
                            }
                        }
                        _ => {}
                    }
                }
            }

            // Resolve user-defined methods before treating familiar names as
            // runtime I/O helpers; a user method named `print` may retain args.
            if ["print", "println", "print_err"].contains(&property.as_str()) {
                return false;
            }

            // A method with no checked declaration has no no-escape contract.
            // Permit only known synchronous observers; new APIs must either
            // have a checked method signature/body or be explicitly audited.
            let non_retaining_observers = [
                "print",
                "println",
                "print_err",
                "contains",
                "starts_with",
                "ends_with",
                "find",
                "index_of",
            ];
            return !non_retaining_observers.contains(&property.as_str());
        }

        // Indirect calls have no checked no-escape contract yet.
        true
    }

    fn check_block(&mut self, block: &Block) {
        for stmt in &block.statements {
            self.check_stmt(stmt);
        }
    }

    fn is_copy_value_type(type_: &Type) -> bool {
        match type_ {
            Type::I8
            | Type::I16
            | Type::I32
            | Type::I64
            | Type::U8
            | Type::U16
            | Type::U32
            | Type::U64
            | Type::F32
            | Type::F64
            | Type::Bool
            | Type::Char
            | Type::Void
            | Type::Ptr
            | Type::Function(_) => true,
            Type::Option(inner) | Type::Error(inner) | Type::Array(inner, _) => {
                Self::is_copy_value_type(inner)
            }
            Type::Tuple(elements) => elements.iter().all(Self::is_copy_value_type),
            // Unknown/named and container types are conservatively treated as owned.
            _ => false,
        }
    }

    fn returns_borrowed_this_field(expr: &Expr) -> bool {
        matches!(
            expr,
            Expr::PropertyAccess { object, .. } if matches!(
                object.as_ref(),
                Expr::Identifier { name, .. } if name == "this" || name == "self"
            )
        )
    }

    fn expression_borrows_this_field(&self, expr: &Expr) -> bool {
        if Self::returns_borrowed_this_field(expr) {
            return true;
        }
        if let Expr::Identifier { name, .. } = expr
            && let Some(symbol) = self.symbols.lookup(name)
            && let SymKind::Variable {
                borrowed_from_this_field,
                ..
            } = &symbol.kind
        {
            return *borrowed_from_this_field;
        }
        false
    }

    fn current_class_type_parameter_has_copy_constraint(&self, type_: &Type) -> bool {
        let name = match type_ {
            Type::Named(name) | Type::TypeParam(name) => name,
            _ => return false,
        };
        self.current_class
            .as_deref()
            .and_then(|class_name| self.symbols.lookup(class_name))
            .is_some_and(|symbol| match &symbol.kind {
                SymKind::Class(class) => class.type_params.iter().any(|param| {
                    param.name == *name
                        && matches!(
                            &param.constraint,
                            Some(AstType::User { name, .. }) if name == "Copy"
                        )
                }),
                _ => false,
            })
    }

    fn update_borrowed_field_assignment(&mut self, expr: &Expr) {
        let (target, value) = match expr {
            Expr::Assignment { target, value, .. } => (target.as_ref(), value.as_ref()),
            Expr::Binary {
                left,
                operator: BinaryOp::Assign,
                right,
                ..
            } => (left.as_ref(), right.as_ref()),
            _ => return,
        };
        let Expr::Identifier { name, .. } = target else {
            return;
        };
        let borrowed_from_this_field = self.expression_borrows_this_field(value);
        let is_borrowed_value = self.contains_borrowed_storage_value(value);
        if let Some(symbol) = self.symbols.lookup_mut(name)
            && let SymKind::Variable {
                borrowed_from_this_field: origin,
                borrowed_value,
                ..
            } = &mut symbol.kind
        {
            *origin = borrowed_from_this_field;
            *borrowed_value = is_borrowed_value;
        }
    }

    fn bind_pattern(&mut self, pattern: &Pattern, match_type: Option<&Type>) {
        match pattern {
            Pattern::Identifier { name, .. } => {
                let inferred = match_type.cloned();
                let _ = self
                    .symbols
                    .insert(name.clone(), Symbol::new_var(name.clone(), inferred, false));
            }
            Pattern::EnumVariant {
                enum_name,
                variant,
                args,
                span,
            } => {
                // Special case: some(v) / none for Option<T> patterns
                if enum_name == "Option"
                    && let Some(mt) = match_type
                    && let Type::Option(inner) = mt
                {
                    if variant == "Some" {
                        for arg in args {
                            self.bind_pattern(arg, Some(inner));
                        }
                    } else {
                        // None variant: no payload, nothing to bind
                    }
                    return;
                }
                // Special case: ok(v) / error(e) for Result<T, E> patterns
                if enum_name == "Result"
                    && let Some(mt) = match_type
                {
                    if let Type::Generic(name, params) = mt
                        && name == "Result"
                        && !params.is_empty()
                    {
                        let ok_type = &params[0]; // T in Result<T, E>
                        if variant == "Ok" {
                            for arg in args {
                                self.bind_pattern(arg, Some(ok_type));
                            }
                        } else {
                            let err_type = if params.len() >= 2 {
                                &params[1]
                            } else {
                                &Type::Str
                            };
                            for arg in args {
                                self.bind_pattern(arg, Some(err_type));
                            }
                        }
                        return;
                    }
                    // Also handle Type::Error(inner) which represents T!
                    if let Type::Error(inner) = mt {
                        if variant == "Ok" {
                            for arg in args {
                                self.bind_pattern(arg, Some(inner));
                            }
                        } else {
                            for arg in args {
                                self.bind_pattern(arg, Some(&Type::Str));
                            }
                        }
                        return;
                    }
                }
                // Look up the enum and variant to get actual payload types
                let enum_decl = self.symbols.lookup(enum_name).and_then(|sym| {
                    if let SymKind::Enum(edef) = sym.kind.clone() {
                        Some(edef)
                    } else {
                        None
                    }
                });
                if let Some(edef) = enum_decl
                    && let Some(vdef) = edef.variants.iter().find(|v| &v.name == variant)
                {
                    let payload_types: Vec<Type> = vdef
                        .payload
                        .iter()
                        .map(|t| self.resolve_ast_type(t))
                        .collect();
                    if args.len() != payload_types.len() {
                        self.reporter.report(
                            Diagnostic::error(
                                ErrorCode::E0001,
                                format!(
                                    "enum pattern '{}.{}' expects {} payload binding(s), got {}",
                                    enum_name,
                                    variant,
                                    payload_types.len(),
                                    args.len()
                                ),
                            )
                            .with_span(*span),
                        );
                    }
                    for (i, arg) in args.iter().enumerate() {
                        let arg_type = payload_types.get(i).cloned();
                        self.bind_pattern(arg, arg_type.as_ref());
                    }
                    return;
                }
                // Fallback: pass parent scrutinee type (less precise)
                for arg in args {
                    self.bind_pattern(arg, match_type);
                }
            }
            Pattern::Tuple { elements, span } => {
                self.reporter.report(
                    Diagnostic::error(
                        ErrorCode::E0001,
                        "tuple patterns in match are not supported yet",
                    )
                    .with_span(*span),
                );
                if let Some(Type::Tuple(types)) = match_type {
                    for (i, elem) in elements.iter().enumerate() {
                        let elem_type = types.get(i).cloned();
                        self.bind_pattern(elem, elem_type.as_ref());
                    }
                } else {
                    for elem in elements {
                        self.bind_pattern(elem, match_type);
                    }
                }
            }
            Pattern::Or { patterns, .. } => {
                for p in patterns {
                    self.bind_pattern(p, match_type);
                }
            }
            Pattern::IsType { span, .. } => {
                self.reporter.report(
                    Diagnostic::error(ErrorCode::E0001, "type-test patterns are not supported yet")
                        .with_span(*span),
                );
            }
            Pattern::Range { .. } => {} // range patterns checked via comparison
            _ => {}
        }
    }

    fn check_match_exhaustiveness(&mut self, match_type: &Type, arms: &[MatchArm], span: Span) {
        let finite_domain: Option<(String, Vec<String>)> = match match_type {
            Type::Bool => Some((
                "bool".to_string(),
                vec!["true".to_string(), "false".to_string()],
            )),
            Type::Option(_) => Some((
                "Option".to_string(),
                vec!["Some".to_string(), "None".to_string()],
            )),
            Type::Generic(name, _) if name == "Option" => Some((
                "Option".to_string(),
                vec!["Some".to_string(), "None".to_string()],
            )),
            Type::Error(_) => Some((
                "Result".to_string(),
                vec!["Ok".to_string(), "Err".to_string()],
            )),
            Type::Generic(name, _) if name == "Result" => Some((
                "Result".to_string(),
                vec!["Ok".to_string(), "Err".to_string()],
            )),
            Type::Named(name) => self
                .symbols
                .lookup(name)
                .and_then(|symbol| match &symbol.kind {
                    SymKind::Enum(enumeration) => Some((
                        name.clone(),
                        enumeration
                            .variants
                            .iter()
                            .map(|variant| variant.name.clone())
                            .collect(),
                    )),
                    _ => None,
                }),
            _ => None,
        };

        let mut covered = std::collections::HashSet::new();
        let mut catch_all = false;
        for arm in arms {
            let finite_domain_complete = finite_domain.as_ref().is_some_and(|(_, variants)| {
                variants.iter().all(|variant| covered.contains(variant))
            });
            if catch_all || finite_domain_complete {
                self.reporter.report(
                    Diagnostic::error(
                        ErrorCode::E0005,
                        "unreachable match arm after a catch-all pattern",
                    )
                    .with_span(arm.span),
                );
                continue;
            }
            if arm.guard.is_some() {
                continue;
            }

            let covered_by_arm = if let Some((domain_name, variants)) = &finite_domain {
                variants
                    .iter()
                    .filter(|variant| pattern_covers_domain(&arm.pattern, domain_name, variant))
                    .cloned()
                    .collect::<Vec<_>>()
            } else {
                Vec::new()
            };
            let is_catch_all = pattern_is_catch_all(&arm.pattern);
            if is_catch_all {
                catch_all = true;
            }
            if !is_catch_all
                && !covered_by_arm.is_empty()
                && covered_by_arm
                    .iter()
                    .all(|variant| covered.contains(variant))
            {
                self.reporter.report(
                    Diagnostic::error(ErrorCode::E0005, "unreachable duplicate match pattern")
                        .with_span(arm.span),
                );
            }
            covered.extend(covered_by_arm);
        }

        let missing = finite_domain.as_ref().and_then(|(domain_name, variants)| {
            (!catch_all)
                .then(|| {
                    variants
                        .iter()
                        .filter(|variant| !covered.contains(*variant))
                        .cloned()
                        .collect::<Vec<_>>()
                })
                .filter(|missing| !missing.is_empty())
                .map(|missing| (domain_name.clone(), missing))
        });
        let open_domain_missing = finite_domain.is_none() && !catch_all;
        if let Some((domain, variants)) = missing {
            self.reporter.report(
                Diagnostic::error(
                    ErrorCode::E0004,
                    format!(
                        "match on {domain} is missing patterns: {}",
                        variants.join(", ")
                    ),
                )
                .with_span(span),
            );
        } else if open_domain_missing {
            self.reporter.report(
                Diagnostic::error(
                    ErrorCode::E0004,
                    "match requires a wildcard or identifier arm to cover remaining values",
                )
                .with_span(span),
            );
        }
    }

    fn check_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Variable(v) => {
                self.reject_copy_of_owned_option(&v.value, v.span);
                self.check_variable(v);
            }
            Stmt::TypedVariable(v) => {
                self.reject_copy_of_owned_option(&v.value, v.span);
                self.check_variable(v);
            }
            Stmt::Constant(c) => {
                self.infer_expr(&c.value);
                self.check_const_expr(&c.value, &c.name);
            }
            Stmt::Expression(e) => {
                if let Expr::FunctionCall {
                    target,
                    arguments,
                    span,
                    ..
                } = e
                    && matches!(target.as_ref(), Expr::Identifier { name, .. } if name == "__byle_super__")
                {
                    if self.in_constructor && self.allow_super_constructor_call {
                        self.allow_super_constructor_call = false;
                        self.check_super_constructor_call(arguments, *span);
                    } else {
                        self.reporter.report(
                            Diagnostic::error(
                                ErrorCode::E0009,
                                "super(...) is only valid once as the first statement of a constructor",
                            )
                            .with_span(*span),
                        );
                    }
                    return;
                }
                let borrowed_assignment = match e {
                    Expr::Assignment { value, span, .. } => {
                        self.contains_borrowed_storage_value(value).then_some(*span)
                    }
                    Expr::Binary {
                        operator: BinaryOp::Assign,
                        right,
                        span,
                        ..
                    } => self.contains_borrowed_storage_value(right).then_some(*span),
                    _ => None,
                };
                if let Some(span) = borrowed_assignment {
                    self.reporter.report(
                        Diagnostic::error(
                            ErrorCode::E0001,
                            "borrowed references cannot be stored by assignment yet; pass the borrow directly to a call",
                        )
                        .with_span(span),
                    );
                }
                if let Expr::FunctionCall {
                    target,
                    arguments,
                    span,
                    ..
                } = e
                    && self.call_captures_borrowed_argument(target, arguments)
                {
                    self.reporter.report(
                        Diagnostic::error(
                            ErrorCode::E0001,
                            "this call has no verified non-escaping borrow parameter; pass an owned value (clone) or call a function that declares a borrow",
                        )
                        .with_span(*span),
                    );
                }
                self.infer_expr(e);
                self.update_borrowed_field_assignment(e);
            }
            Stmt::Return(e) => {
                if self.in_constructor {
                    self.reporter.report(Diagnostic::error(
                        ErrorCode::E0001,
                        "constructors cannot return before initialization completes",
                    ));
                }
                if let Some(e) = e {
                    let returns_borrowed_value = self.contains_borrowed_storage_value(e);
                    let expr_type = self.infer_expr(e);
                    if returns_borrowed_value {
                        self.reporter.report(Diagnostic::error(
                            ErrorCode::E0001,
                            "cannot return a borrowed value as owned; clone it first",
                        ));
                    }
                    if self.expression_borrows_this_field(e)
                        && !Self::is_copy_value_type(&expr_type)
                        && !self.current_class_type_parameter_has_copy_constraint(&expr_type)
                    {
                        self.reporter.report(Diagnostic::error(
                            ErrorCode::E0001,
                            "cannot return an owned field borrowed from 'this'; clone it first",
                        ));
                    }
                    let is_none_literal = matches!(
                        e.as_ref(),
                        Expr::Literal {
                            value: Literal::None,
                            ..
                        }
                    );
                    let is_ok_or_error = if let Expr::FunctionCall { target, .. } = e.as_ref() {
                        Self::target_name(target).is_some_and(|n| n == "ok" || n == "error")
                    } else {
                        false
                    };
                    let fallible_return_matches = if is_ok_or_error
                        && let Some(expected) = self.current_return_type.as_ref()
                    {
                        let target_is_ok = if let Expr::FunctionCall { target, .. } = e.as_ref() {
                            Self::target_name(target) == Some("ok")
                        } else {
                            false
                        };
                        match (&expr_type, expected) {
                            (
                                Type::Generic(actual_name, actual),
                                Type::Generic(expected_name, expected),
                            ) if actual_name == "Result"
                                && expected_name == "Result"
                                && actual.len() == 2
                                && expected.len() == 2 =>
                            {
                                actual[1] == expected[1]
                                    && (!target_is_ok || actual[0].can_assign_to(&expected[0]))
                            }
                            (Type::Generic(actual_name, actual), Type::Error(expected_value))
                                if actual_name == "Result" && actual.len() == 2 =>
                            {
                                actual[1] == Type::Str
                                    && (!target_is_ok || actual[0].can_assign_to(expected_value))
                            }
                            _ => false,
                        }
                    } else {
                        false
                    };
                    let skip_type_check = is_none_literal || fallible_return_matches;
                    if let Some(expected) = self.current_return_type.as_ref()
                        && *expected != Type::Void
                        && !self.current_return_is_generic
                        && !expr_type.can_assign_to(expected)
                        && !skip_type_check
                    {
                        // Plain value → Option<T> coercion: `return tokens[pos]` (fn returns T?)
                        let coerces = match expected {
                            Type::Option(inner) => &expr_type == inner.as_ref(),
                            _ => false,
                        };
                        if !coerces {
                            self.reporter.report(Diagnostic::error(
                                ErrorCode::E0001,
                                format!(
                                    "expected return type '{}', found '{}'",
                                    expected, expr_type
                                ),
                            ));
                        }
                    }
                }
            }
            Stmt::Break(e, _) => {
                if let Some(e) = e {
                    self.infer_expr(e);
                }
            }
            Stmt::Continue(_) => {}
            Stmt::If(s) => {
                let cond_type = self.infer_expr(&s.condition);
                // `if opt:` with identifier condition — unwrap inside the body:
                // `if y: val = y` sees y as i32, not i32?.
                let restore: Option<(String, Type, bool)> =
                    if let Expr::Identifier { name, .. } = &*s.condition {
                        if let Type::Option(inner) = &cond_type {
                            let (_prev_ty, is_mut) = match self.symbols.lookup(name) {
                                Some(sym) => {
                                    if let SymKind::Variable {
                                        type_, is_mutable, ..
                                    } = &sym.kind
                                    {
                                        (type_.clone(), *is_mutable)
                                    } else {
                                        (None, false)
                                    }
                                }
                                None => (None, false),
                            };
                            let _ = self.symbols.insert(
                                name.clone(),
                                Symbol::new_var(name.clone(), Some((**inner).clone()), is_mut),
                            );
                            Some((name.clone(), Type::Option(inner.clone()), is_mut))
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                self.check_block(&s.body);
                if let Some((name, ty, is_mut)) = restore {
                    let _ = self
                        .symbols
                        .insert(name.clone(), Symbol::new_var(name, Some(ty), is_mut));
                }
                for el in &s.elif_branches {
                    self.check_block(&el.body);
                }
                if let Some(el) = &s.else_branch {
                    self.check_block(el);
                }
            }
            Stmt::BindingIf(b) => {
                let val_type = self.infer_expr(&b.value);
                self.symbols.push_scope();
                let _ = self.symbols.insert(
                    b.name.clone(),
                    Symbol::new_var(b.name.clone(), Some(val_type), false),
                );
                self.check_block(&b.body);
                self.symbols.pop_scope();
                if let Some(el) = &b.else_branch {
                    self.check_block(el);
                }
            }
            Stmt::While(w) => {
                self.infer_expr(&w.condition);
                self.check_block(&w.body);
                if let Some(el) = &w.else_branch {
                    self.check_block(el);
                }
            }
            Stmt::WhileBind(w) => {
                let iter_type = self.infer_expr(&w.iterable);
                self.symbols.push_scope();
                let var_type = match &iter_type {
                    Type::List(inner) => inner.as_ref().clone(),
                    Type::Option(inner) => inner.as_ref().clone(),
                    _ => iter_type.clone(),
                };
                let _ = self.symbols.insert(
                    w.name.clone(),
                    Symbol::new_var(w.name.clone(), Some(var_type), false),
                );
                self.check_block(&w.body);
                self.symbols.pop_scope();
            }
            Stmt::For(f) => {
                let iter_type = self.infer_expr(&f.iterable);
                let var_type = match &iter_type {
                    Type::List(inner) => inner.as_ref().clone(),
                    _ => Type::I32,
                };
                self.symbols.push_scope();
                let _ = self.symbols.insert(
                    f.variable.clone(),
                    crate::symbol_table::Symbol::new_var(f.variable.clone(), Some(var_type), false),
                );
                self.check_block(&f.body);
                self.symbols.pop_scope();
                if let Some(el) = &f.else_branch {
                    self.check_block(el);
                }
            }
            Stmt::Match(m) => {
                let scrutinee_type = self.infer_expr(&m.expression);
                self.check_match_exhaustiveness(&scrutinee_type, &m.arms, m.span);
                for arm in &m.arms {
                    self.symbols.push_scope();
                    self.bind_pattern(&arm.pattern, Some(&scrutinee_type));
                    if let Some(g) = &arm.guard {
                        self.infer_expr(g);
                    }
                    self.check_block(&arm.body);
                    self.symbols.pop_scope();
                }
            }
            Stmt::Defer(d) => {
                if let Expr::FunctionCall {
                    target,
                    arguments,
                    span,
                    ..
                } = d.call.as_ref()
                    && self.call_captures_borrowed_argument(target, arguments)
                {
                    self.reporter.report(
                        Diagnostic::error(
                            ErrorCode::E0001,
                            "this call has no verified non-escaping borrow parameter; pass an owned value (clone) or call a function that declares a borrow",
                        )
                        .with_span(*span),
                    );
                }
                self.infer_expr(&d.call);
            }
            Stmt::Guard(g) => {
                self.infer_expr(&g.condition);
                // `guard opt else: ...` — unwrap the optional for the rest of the scope.
                if let Expr::Identifier { name, .. } = &*g.condition {
                    let info = self.symbols.lookup(name).and_then(|sym| {
                        if let SymKind::Variable {
                            type_: Some(Type::Option(inner)),
                            is_mutable,
                            ..
                        } = &sym.kind
                        {
                            Some(((**inner).clone(), *is_mutable))
                        } else {
                            None
                        }
                    });
                    if let Some((inner_ty, is_mut)) = info {
                        let _ = self.symbols.insert(
                            name.clone(),
                            Symbol::new_var(name.clone(), Some(inner_ty), is_mut),
                        );
                    }
                }
                self.check_block(&g.body);
            }
            Stmt::Unsafe(u) => {
                self.check_block(&u.body);
            }
        }
    }

    fn infer_expr(&mut self, expr: &Expr) -> Type {
        match expr {
            Expr::Literal { value, .. } => match value {
                Literal::Integer(n) => {
                    if *n > i32::MAX as i64 || *n < i32::MIN as i64 {
                        Type::I64
                    } else {
                        Type::I32
                    }
                }
                Literal::Float(_) => Type::F64,
                Literal::String(_) => Type::Str,
                Literal::Boolean(_) => Type::Bool,
                Literal::Char(_) => Type::Char,
                Literal::None => Type::Option(Box::new(Type::Void)),
                Literal::Null => Type::Ptr,
            },
            Expr::Identifier { name, span } => {
                if name == "__byle_super__" {
                    if let Some(class_name) = &self.current_class
                        && let Some(symbol) = self.symbols.lookup(class_name)
                        && let SymKind::Class(class) = &symbol.kind
                        && let Some(parent) = &class.parent
                        && let Some((parent_name, _)) = parent.nominal_base()
                    {
                        return Type::Named(parent_name.to_string());
                    }
                    self.reporter.report(
                        Diagnostic::error(ErrorCode::E0009, "'super' requires a parent class")
                            .with_span(*span),
                    );
                    return Type::Void;
                }
                let lookup_name = if let Some(stripped) = name.strip_prefix('_') {
                    if self.symbols.lookup(stripped).is_some() {
                        stripped.to_string()
                    } else {
                        name.clone()
                    }
                } else {
                    name.clone()
                };
                if let Some(closure_scope) = self.closure_scope_indices.last().copied()
                    && self
                        .symbols
                        .lookup_scope_index(&lookup_name)
                        .is_some_and(|definition_scope| definition_scope < closure_scope)
                    && self
                        .symbols
                        .lookup(&lookup_name)
                        .is_some_and(|symbol| matches!(&symbol.kind, SymKind::Variable { .. }))
                {
                    self.reporter.report(
                        Diagnostic::error(
                            ErrorCode::E0001,
                            format!(
                                "closure capture of local variable '{}' is not supported yet",
                                lookup_name
                            ),
                        )
                        .with_span(*span),
                    );
                    return Type::Void;
                }
                if let Some(sym) = self.symbols.lookup(&lookup_name) {
                    match sym.kind.clone() {
                        SymKind::Variable { type_: Some(t), .. } => t,
                        SymKind::Constant(t) => t,
                        SymKind::Function(f) => {
                            if f.params.iter().any(|parameter| parameter.variadic) {
                                self.reporter.report(
                                    Diagnostic::error(
                                        ErrorCode::E0001,
                                        "variadic functions cannot be used as values yet",
                                    )
                                    .with_span(*span),
                                );
                                return Type::Void;
                            }
                            let params = f
                                .params
                                .iter()
                                .map(|p| self.resolve_ast_type(&p.type_))
                                .collect();
                            let ret = f
                                .return_type
                                .as_ref()
                                .map(|t| self.resolve_ast_type(t))
                                .unwrap_or(Type::Void);
                            Type::Function(FunctionType {
                                is_async: f.is_async,
                                is_const: f.is_const,
                                params,
                                return_: Box::new(ret),
                                fallible: false,
                            })
                        }
                        SymKind::Class(c) => Type::Named(c.name),
                        SymKind::Struct(s) => Type::Named(s.name),
                        SymKind::Enum(e) => Type::Named(e.name),
                        SymKind::Variable { type_: None, .. } => {
                            self.reporter.report(
                                Diagnostic::error(
                                    ErrorCode::E0009,
                                    format!("cannot infer type of '{}'", name),
                                )
                                .with_span(*span),
                            );
                            Type::I32
                        }
                        _ => Type::I32,
                    }
                } else if is_namespace(name) {
                    Type::I32
                } else {
                    self.reporter.report(
                        Diagnostic::error(ErrorCode::E0009, format!("undefined symbol '{}'", name))
                            .with_span(*span),
                    );
                    Type::I32
                }
            }
            Expr::Binary {
                left,
                right,
                operator,
                span,
            } => {
                let indexed_setter = if matches!(operator, BinaryOp::Assign)
                    && let Expr::Index { target, index, .. } = left.as_ref()
                {
                    let target_type = self.infer_expr(target);
                    let receiver = match &target_type {
                        Type::Named(name) => Some((name.clone(), Vec::new())),
                        Type::Generic(name, arguments) => Some((name.clone(), arguments.clone())),
                        _ => None,
                    };
                    receiver.map(|(name, arguments)| {
                        let index_type = self.infer_expr(index);
                        (name, arguments, index_type)
                    })
                } else {
                    None
                };
                let lt = if indexed_setter.is_some() {
                    Type::Void
                } else {
                    self.infer_expr(left)
                };
                if matches!(operator, BinaryOp::As) {
                    if let Expr::Identifier { name, .. } = right.as_ref() {
                        match name.as_str() {
                            "i8" => return Type::I8,
                            "i16" => return Type::I16,
                            "i32" => return Type::I32,
                            "i64" => return Type::I64,
                            "u8" => return Type::U8,
                            "u16" => return Type::U16,
                            "u32" => return Type::U32,
                            "u64" => return Type::U64,
                            "f32" => return Type::F32,
                            "f64" => return Type::F64,
                            "bool" => return Type::Bool,
                            "char" => return Type::Char,
                            "str" => return Type::Str,
                            "ptr" => return Type::Ptr,
                            _ => {
                                let type_ast = AstType::User {
                                    name: name.clone(),
                                    span: *span,
                                };
                                return self.resolve_ast_type(&type_ast);
                            }
                        }
                    } else {
                        return Type::I32;
                    }
                }
                // `is` type test: resolve right side as type name, not value expression
                if matches!(operator, BinaryOp::Is) {
                    if let Expr::Identifier { name, .. } = right.as_ref() {
                        let _right_type = self.resolve_ast_type(&AstType::User {
                            name: name.clone(),
                            span: *span,
                        });
                    }
                    return Type::Bool;
                }
                // Operator overloading: check if left type has an op_X method
                let rt = self.infer_expr(right);
                if let Some((class_name, class_arguments, index_type)) = indexed_setter {
                    self.check_class_operator(
                        &class_name,
                        &class_arguments,
                        "op_index_set",
                        &[index_type, rt],
                        OperatorReturnRule::Void,
                        *span,
                    );
                    return Type::Void;
                }
                let overloaded_op_name = match operator {
                    BinaryOp::Add => Some("op_add"),
                    BinaryOp::Sub => Some("op_sub"),
                    BinaryOp::Mul => Some("op_mul"),
                    BinaryOp::Div => Some("op_div"),
                    BinaryOp::Rem => Some("op_mod"),
                    BinaryOp::Eq => Some("op_eq"),
                    BinaryOp::Neq => Some("op_ne"),
                    BinaryOp::Lt => Some("op_lt"),
                    BinaryOp::Gt => Some("op_gt"),
                    BinaryOp::Le => Some("op_le"),
                    BinaryOp::Ge => Some("op_ge"),
                    _ => None,
                };
                let overload_receiver = match &lt {
                    Type::Named(name) => Some((name.as_str(), Vec::new())),
                    Type::Generic(name, arguments) => Some((name.as_str(), arguments.clone())),
                    _ => None,
                };
                if let Some(op_name) = overloaded_op_name
                    && let Some((class_name, class_arguments)) = overload_receiver
                    && let Some(class) = self.symbols.lookup(class_name).and_then(|symbol| {
                        if let SymKind::Class(class) = &symbol.kind {
                            Some(class.clone())
                        } else {
                            None
                        }
                    })
                    && let Some(method) = self.find_class_method(&class, op_name)
                {
                    let class_bindings: HashMap<String, Type> = class
                        .type_params
                        .iter()
                        .zip(class_arguments)
                        .map(|(parameter, argument)| (parameter.name.clone(), argument))
                        .collect();
                    let explicit_params: Vec<_> = method
                        .params
                        .iter()
                        .filter(|parameter| parameter.name != "this" && parameter.name != "self")
                        .collect();
                    if explicit_params.len() != 1 {
                        self.reporter.report(
                            Diagnostic::error(
                                ErrorCode::E0001,
                                format!(
                                    "operator method '{op_name}' must declare exactly one operand parameter"
                                ),
                            )
                            .with_span(*span),
                        );
                    }
                    if let Some(parameter) = explicit_params.first() {
                        let expected = self.resolve_ast_type_inner(
                            &parameter.type_,
                            &mut std::collections::HashSet::new(),
                            &class_bindings,
                        );
                        if !self.types_match(&rt, &expected) {
                            self.reporter.report(
                                Diagnostic::error(
                                    ErrorCode::E0001,
                                    format!(
                                        "operator '{op_name}' expects operand of type '{expected}', found '{rt}'"
                                    ),
                                )
                                .with_span(*span),
                            );
                        }
                    }
                    let Some(ret_type) = &method.return_type else {
                        self.reporter.report(
                            Diagnostic::error(
                                ErrorCode::E0001,
                                format!(
                                    "operator method '{op_name}' must declare a non-void return type"
                                ),
                            )
                            .with_span(*span),
                        );
                        return Type::Void;
                    };
                    let result = self.resolve_ast_type_inner(
                        ret_type,
                        &mut std::collections::HashSet::new(),
                        &class_bindings,
                    );
                    if result == Type::Void {
                        self.reporter.report(
                            Diagnostic::error(
                                ErrorCode::E0001,
                                format!(
                                    "operator method '{op_name}' must declare a non-void return type"
                                ),
                            )
                            .with_span(*span),
                        );
                    }
                    if matches!(
                        operator,
                        BinaryOp::Eq
                            | BinaryOp::Neq
                            | BinaryOp::Lt
                            | BinaryOp::Gt
                            | BinaryOp::Le
                            | BinaryOp::Ge
                    ) && result != Type::Bool
                    {
                        self.reporter.report(
                            Diagnostic::error(
                                ErrorCode::E0001,
                                format!(
                                    "comparison operator method '{op_name}' must return 'bool', found '{result}'"
                                ),
                            )
                            .with_span(*span),
                        );
                    }
                    return result;
                }
                if matches!(operator, BinaryOp::Assign)
                    && matches!(left.as_ref(), Expr::Identifier { .. })
                {
                    self.reject_copy_of_owned_option(right, *span);
                }
                match operator {
                    BinaryOp::Add
                    | BinaryOp::Sub
                    | BinaryOp::Mul
                    | BinaryOp::Div
                    | BinaryOp::Rem
                    | BinaryOp::Pow
                    | BinaryOp::AddPercent
                    | BinaryOp::SubPercent
                    | BinaryOp::MulPercent
                    | BinaryOp::BitAnd
                    | BinaryOp::BitOr
                    | BinaryOp::BitXor
                    | BinaryOp::Shl
                    | BinaryOp::Shr => {
                        if lt == Type::Str || rt == Type::Str {
                            Type::Str
                        } else if lt == Type::F64 || rt == Type::F64 {
                            Type::F64
                        } else if lt == Type::I64 || rt == Type::I64 {
                            Type::I64
                        } else if lt == Type::F32 || rt == Type::F32 {
                            Type::F32
                        } else {
                            Type::I32
                        }
                    }
                    BinaryOp::Eq
                    | BinaryOp::Neq
                    | BinaryOp::Lt
                    | BinaryOp::Gt
                    | BinaryOp::Le
                    | BinaryOp::Ge
                    | BinaryOp::And
                    | BinaryOp::Or
                    | BinaryOp::Is => Type::Bool,
                    BinaryOp::As => {
                        unreachable!("As is handled before infer_expr(right)")
                    }
                    BinaryOp::Assign
                    | BinaryOp::AddAssign
                    | BinaryOp::SubAssign
                    | BinaryOp::MulAssign
                    | BinaryOp::DivAssign
                    | BinaryOp::RemAssign
                    | BinaryOp::BitAndAssign
                    | BinaryOp::BitOrAssign
                    | BinaryOp::BitXorAssign
                    | BinaryOp::ShlAssign
                    | BinaryOp::ShrAssign => {
                        self.report_assignment_type_mismatch(&rt, &lt, *span);
                        if let Expr::PropertyAccess {
                            object, property, ..
                        } = left.as_ref()
                        {
                            let obj_ty = self.infer_expr(object);
                            // Inside a constructor, this.field = value is permitted (field initialization)
                            let is_this_ref = matches!(object.as_ref(), Expr::Identifier { name, .. } if name == "this" || name == "self");
                            if !(self.in_constructor && is_this_ref)
                                && let Type::Named(class_name) = &obj_ty
                                && let Some(sym) = self.symbols.lookup(class_name.as_str())
                                && let SymKind::Class(class_decl) = &sym.kind
                            {
                                let is_mutable = self.is_field_mutable(class_decl, property);
                                if !is_mutable {
                                    self.reporter.report(Diagnostic::error(
                                        ErrorCode::E0001,
                                        format!(
                                            "cannot assign to immutable field '{}' in class '{}'",
                                            property, class_name
                                        ),
                                    ));
                                }
                            }
                        }
                        rt
                    }
                    BinaryOp::Range | BinaryOp::RangeInclusive | BinaryOp::RangeExclusive => {
                        Type::Void
                    }
                }
            }
            Expr::Unary {
                operator,
                operand,
                span,
            } => {
                let ot = self.infer_expr(operand);
                let receiver = match &ot {
                    Type::Named(name) => Some((name.as_str(), Vec::new())),
                    Type::Generic(name, arguments) => Some((name.as_str(), arguments.clone())),
                    _ => None,
                };
                let overload = match operator {
                    UnaryOp::Neg => Some(("op_neg", OperatorReturnRule::AnyNonVoid)),
                    UnaryOp::Not => Some(("op_not", OperatorReturnRule::Bool)),
                    UnaryOp::BitNot => None,
                };
                if let (Some((class_name, class_arguments)), Some((method, rule))) =
                    (receiver, overload)
                {
                    return self.check_class_operator(
                        class_name,
                        &class_arguments,
                        method,
                        &[],
                        rule,
                        *span,
                    );
                }
                match operator {
                    UnaryOp::Neg => ot,
                    UnaryOp::Not => Type::Bool,
                    UnaryOp::BitNot => ot,
                }
            }
            Expr::Assignment {
                target,
                value,
                span,
                ..
            } => {
                if matches!(target.as_ref(), Expr::Identifier { .. }) {
                    self.reject_copy_of_owned_option(value, *span);
                }
                let ty = self.infer_expr(value);
                if let Expr::Index {
                    target: indexed_target,
                    index,
                    ..
                } = target.as_ref()
                {
                    let indexed_type = self.infer_expr(indexed_target);
                    let receiver = match &indexed_type {
                        Type::Named(name) => Some((name.as_str(), Vec::new())),
                        Type::Generic(name, arguments) => Some((name.as_str(), arguments.clone())),
                        _ => None,
                    };
                    if let Some((class_name, class_arguments)) = receiver {
                        let index_type = self.infer_expr(index);
                        self.check_class_operator(
                            class_name,
                            &class_arguments,
                            "op_index_set",
                            &[index_type, ty.clone()],
                            OperatorReturnRule::Void,
                            *span,
                        );
                    }
                }
                if let Expr::Identifier { name, .. } = target.as_ref() {
                    if self.symbols.lookup(name).is_none() {
                        let _ = self.symbols.insert(
                            name.clone(),
                            Symbol::new_auto(name.clone(), Some(ty.clone())),
                        );
                    } else if let Some(expected) =
                        self.symbols
                            .lookup(name)
                            .and_then(|symbol| match &symbol.kind {
                                SymKind::Variable {
                                    type_: Some(type_), ..
                                } => Some(type_.clone()),
                                SymKind::Constant(type_) => Some(type_.clone()),
                                _ => None,
                            })
                    {
                        self.report_assignment_type_mismatch(&ty, &expected, *span);
                    }
                } else if let Expr::Tuple {
                    elements: target_elems,
                    ..
                } = target.as_ref()
                {
                    let elem_types = if let Type::Tuple(types) = &ty {
                        if types.len() != target_elems.len() {
                            self.reporter.report(
                                Diagnostic::error(
                                    ErrorCode::E0001,
                                    format!(
                                        "tuple destructuring expects {} value(s), found {}",
                                        target_elems.len(),
                                        types.len()
                                    ),
                                )
                                .with_span(*span),
                            );
                        }
                        types.clone()
                    } else {
                        self.reporter.report(
                            Diagnostic::error(
                                ErrorCode::E0001,
                                format!("tuple destructuring requires a tuple value, found '{ty}'"),
                            )
                            .with_span(*span),
                        );
                        Vec::new()
                    };
                    for (i, target_elem) in target_elems.iter().enumerate() {
                        let Expr::Identifier { name, .. } = target_elem else {
                            continue;
                        };
                        let Some(elem_ty) = elem_types.get(i) else {
                            continue;
                        };
                        if let Some(expected) =
                            self.symbols
                                .lookup(name)
                                .and_then(|symbol| match &symbol.kind {
                                    SymKind::Variable {
                                        type_: Some(type_), ..
                                    } => Some(type_.clone()),
                                    SymKind::Constant(type_) => Some(type_.clone()),
                                    _ => None,
                                })
                        {
                            self.report_assignment_type_mismatch(elem_ty, &expected, *span);
                        } else {
                            let _ = self.symbols.insert(
                                name.clone(),
                                Symbol::new_auto(name.clone(), Some(elem_ty.clone())),
                            );
                        }
                    }
                }
                ty
            }
            Expr::FunctionCall {
                target,
                arguments,
                span,
                ..
            } => {
                if arguments
                    .iter()
                    .any(|argument| self.contains_borrowed_raw_pointer_cast(argument))
                    && self.call_captures_borrowed_argument(target, arguments)
                {
                    self.reporter.report(
                        Diagnostic::error(
                            ErrorCode::E0001,
                            "this call has no verified non-escaping borrow parameter; pass an owned value (clone) or call a function that declares a borrow",
                        )
                        .with_span(*span),
                    );
                }
                let mut method_return_override = None;
                if let Expr::PropertyAccess {
                    object,
                    property,
                    span,
                } = target.as_ref()
                    && matches!(object.as_ref(), Expr::Identifier { name, .. } if name == "__byle_super__")
                {
                    let mut cursor = self
                        .current_class
                        .as_ref()
                        .and_then(|name| self.symbols.lookup(name))
                        .and_then(|symbol| match &symbol.kind {
                            SymKind::Class(class) => class
                                .parent
                                .as_ref()
                                .and_then(AstType::nominal_base)
                                .map(|(name, _)| name.to_string()),
                            _ => None,
                        });
                    let mut found = false;
                    while let Some(class_name) = cursor {
                        let class = self.symbols.lookup(&class_name).and_then(|symbol| {
                            if let SymKind::Class(class) = &symbol.kind {
                                Some(class.clone())
                            } else {
                                None
                            }
                        });
                        let Some(class) = class else { break };
                        if class.members.iter().any(|member| {
                            matches!(member, ClassMember::Method(method) if method.name == *property)
                        }) {
                            found = true;
                            break;
                        }
                        cursor = class
                            .parent
                            .as_ref()
                            .and_then(AstType::nominal_base)
                            .map(|(name, _)| name.to_string());
                    }
                    if !found {
                        self.reporter.report(
                            Diagnostic::error(
                                ErrorCode::E0009,
                                format!("parent method '{}' not found", property),
                            )
                            .with_span(*span),
                        );
                    }
                }
                let fn_type = if let Expr::Identifier { name, .. } = target.as_ref()
                    && let Some(SymKind::Function(function)) =
                        self.symbols.lookup(name).map(|symbol| symbol.kind.clone())
                    && function.params.iter().any(|parameter| parameter.variadic)
                {
                    // Direct calls get their variadic shape from the function
                    // declaration below; FunctionType has no variadic marker.
                    Type::Function(FunctionType {
                        is_async: function.is_async,
                        is_const: function.is_const,
                        params: function
                            .params
                            .iter()
                            .map(|parameter| self.resolve_ast_type(&parameter.type_))
                            .collect(),
                        return_: Box::new(
                            function
                                .return_type
                                .as_ref()
                                .map(|return_type| self.resolve_ast_type(return_type))
                                .unwrap_or(Type::Void),
                        ),
                        fallible: false,
                    })
                } else {
                    self.infer_expr(target)
                };
                let argument_types: Vec<Type> =
                    arguments.iter().map(|arg| self.infer_expr(arg)).collect();
                let arg_count = arguments.len();
                if Self::target_name(target) == Some("some") {
                    for argument in arguments {
                        self.reject_copy_of_owned_option(argument, *span);
                    }
                }
                if let Expr::PropertyAccess {
                    object,
                    property,
                    span,
                } = target.as_ref()
                    && let Type::List(element_type) = self.infer_expr(object)
                {
                    let expected_args = match property.as_str() {
                        "pop" | "pop_first" => Some(0),
                        "remove_at" => Some(1),
                        _ => None,
                    };
                    if let Some(expected_args) = expected_args {
                        if arg_count != expected_args {
                            self.reporter.report(
                                Diagnostic::error(
                                    ErrorCode::E0001,
                                    format!(
                                        "list method '{property}' expects {expected_args} argument(s), got {arg_count}"
                                    ),
                                )
                                .with_span(*span),
                            );
                        }
                        if property == "remove_at"
                            && let Some(index_type) = argument_types.first()
                            && !matches!(
                                index_type,
                                Type::I8
                                    | Type::I16
                                    | Type::I32
                                    | Type::I64
                                    | Type::U8
                                    | Type::U16
                                    | Type::U32
                                    | Type::U64
                            )
                        {
                            self.reporter.report(
                                Diagnostic::error(
                                    ErrorCode::E0001,
                                    format!(
                                        "list method 'remove_at' expects an integer index, found '{index_type}'"
                                    ),
                                )
                                .with_span(*span),
                            );
                        }
                        return Type::Option(element_type);
                    }
                }
                let enum_variant_payload = if let Expr::PropertyAccess {
                    object: enum_object,
                    property,
                    span,
                } = target.as_ref()
                    && let Expr::Identifier {
                        name: enum_name, ..
                    } = enum_object.as_ref()
                {
                    self.symbols
                        .lookup(enum_name)
                        .and_then(|symbol| match &symbol.kind {
                            SymKind::Enum(enumeration) => enumeration
                                .variants
                                .iter()
                                .find(|variant| variant.name == *property)
                                .map(|variant| {
                                    (
                                        enum_name.clone(),
                                        property.clone(),
                                        *span,
                                        variant.payload.clone(),
                                    )
                                }),
                            _ => None,
                        })
                } else {
                    None
                };
                if let Some((enum_name, property, span, payload)) = enum_variant_payload {
                    if arguments.len() != payload.len() {
                        self.reporter.report(
                            Diagnostic::error(
                                ErrorCode::E0001,
                                format!(
                                    "enum variant '{}.{}' expects {} payload value(s), got {}",
                                    enum_name,
                                    property,
                                    payload.len(),
                                    arguments.len()
                                ),
                            )
                            .with_span(span),
                        );
                    }
                    for (index, (actual, expected_ast)) in
                        argument_types.iter().zip(payload.iter()).enumerate()
                    {
                        let expected = self.resolve_ast_type(expected_ast);
                        if !self.types_match(actual, &expected) {
                            self.reporter.report(
                                Diagnostic::error(
                                    ErrorCode::E0001,
                                    format!(
                                        "payload {} of '{}.{}' expects '{}', found '{}'",
                                        index + 1,
                                        enum_name,
                                        property,
                                        expected,
                                        actual
                                    ),
                                )
                                .with_span(span),
                            );
                        }
                    }
                }
                if let Expr::PropertyAccess {
                    object,
                    property,
                    span,
                } = target.as_ref()
                    && !matches!(object.as_ref(), Expr::Identifier { name, .. } if name == "__byle_super__")
                    && let Some((class_name, class_type_arguments)) = match self.infer_expr(object)
                    {
                        Type::Named(name) => Some((name, Vec::new())),
                        Type::Generic(name, arguments) => Some((name, arguments)),
                        _ => None,
                    }
                    && let Some(class) = self.symbols.lookup(&class_name).and_then(|symbol| {
                        if let SymKind::Class(class) = &symbol.kind {
                            Some(class.clone())
                        } else {
                            None
                        }
                    })
                    && let Some(method) = self.find_class_method(&class, property)
                {
                    let explicit_params: Vec<_> = method
                        .params
                        .iter()
                        .filter(|parameter| parameter.name != "this" && parameter.name != "self")
                        .collect();
                    let required_params = explicit_params
                        .iter()
                        .filter(|parameter| parameter.default.is_none())
                        .count();
                    if arguments.len() < required_params || arguments.len() > explicit_params.len()
                    {
                        self.reporter.report(
                            Diagnostic::error(
                                ErrorCode::E0001,
                                format!(
                                    "method '{property}' expects {}-{} argument(s), got {}",
                                    required_params,
                                    explicit_params.len(),
                                    arguments.len()
                                ),
                            )
                            .with_span(*span),
                        );
                    }
                    let mut type_bindings: HashMap<String, Type> = class
                        .type_params
                        .iter()
                        .zip(class_type_arguments)
                        .map(|(parameter, argument)| (parameter.name.clone(), argument))
                        .collect();
                    let method_type_parameters: std::collections::HashSet<_> = method
                        .type_params
                        .iter()
                        .map(|parameter| parameter.name.as_str())
                        .collect();
                    for (parameter, actual) in explicit_params.iter().zip(&argument_types) {
                        if let Some((name, previous, actual)) = bind_struct_type_parameters(
                            &parameter.type_,
                            actual,
                            &method_type_parameters,
                            &mut type_bindings,
                            self,
                        ) {
                            self.reporter.report(
                                Diagnostic::error(
                                    ErrorCode::E0001,
                                    format!(
                                        "generic parameter '{name}' of method '{property}' has conflicting argument types '{previous}' and '{actual}'"
                                    ),
                                )
                                .with_span(*span),
                            );
                        }
                    }
                    for parameter in &method.type_params {
                        match type_bindings.get(&parameter.name) {
                            None => self.reporter.report(
                                Diagnostic::error(
                                    ErrorCode::E0001,
                                    format!(
                                        "cannot infer generic parameter '{}' required by method '{}'",
                                        parameter.name, property
                                    ),
                                )
                                .with_span(*span),
                            ),
                            Some(actual)
                                if matches!(
                                    &parameter.constraint,
                                    Some(AstType::User { name, .. }) if name == "Copy"
                                ) && !Self::is_copy_value_type(actual) =>
                            {
                                self.reporter.report(
                                    Diagnostic::error(
                                        ErrorCode::E0001,
                                        format!(
                                            "generic parameter '{}' of method '{}' requires Copy, found '{}'",
                                            parameter.name, property, actual
                                        ),
                                    )
                                    .with_span(*span),
                                );
                            }
                            _ => {}
                        }
                    }
                    for (index, (parameter, actual)) in
                        explicit_params.into_iter().zip(&argument_types).enumerate()
                    {
                        let expected = self.resolve_ast_type_inner(
                            &parameter.type_,
                            &mut std::collections::HashSet::new(),
                            &type_bindings,
                        );
                        if !self.types_match(actual, &expected)
                            && !matches!(
                                &expected,
                                Type::Option(inner) if self.types_match(actual, inner)
                            )
                        {
                            self.reporter.report(
                                Diagnostic::error(
                                    ErrorCode::E0001,
                                    format!(
                                        "argument {} to method '{}' expects '{}', found '{}'",
                                        index + 1,
                                        property,
                                        expected,
                                        actual
                                    ),
                                )
                                .with_span(*span),
                            );
                        }
                    }
                    method_return_override = method.return_type.as_ref().map(|return_type| {
                        self.resolve_ast_type_inner(
                            return_type,
                            &mut std::collections::HashSet::new(),
                            &type_bindings,
                        )
                    });
                }
                match fn_type {
                    Type::Function(ft) => {
                        let generic_function = Self::target_name(target)
                            .and_then(|name| self.symbols.lookup(name))
                            .and_then(|symbol| match &symbol.kind {
                                SymKind::Function(function) if !function.type_params.is_empty() => {
                                    Some(function.clone())
                                }
                                _ => None,
                            });
                        let direct_generic_function = generic_function.is_some();
                        // For user-defined functions, check arg count against params
                        // Builtins have empty params, so use hardcoded expected count
                        if !ft.params.is_empty() {
                            let has_variadic = Self::target_name(target)
                                .and_then(|name| self.symbols.lookup(name))
                                .and_then(|sym| {
                                    if let SymKind::Function(f) = &sym.kind {
                                        Some(f.params.last().map(|p| p.variadic).unwrap_or(false))
                                    } else {
                                        None
                                    }
                                })
                                .unwrap_or(false);
                            let required_count = Self::target_name(target)
                                .and_then(|name| self.symbols.lookup(name))
                                .and_then(|sym| {
                                    if let SymKind::Function(f) = &sym.kind {
                                        Some(
                                            f.params
                                                .iter()
                                                .filter(|p| p.default.is_none() && !p.variadic)
                                                .count(),
                                        )
                                    } else {
                                        None
                                    }
                                })
                                .unwrap_or(ft.params.len());
                            let max_count = if has_variadic {
                                usize::MAX
                            } else {
                                ft.params.len()
                            };
                            if arg_count < required_count || arg_count > max_count {
                                let name = Self::target_name(target).unwrap_or("function");
                                if has_variadic {
                                    self.reporter.report(Diagnostic::error(
                                        ErrorCode::E0001,
                                        format!(
                                            "'{}' expects at least {} argument(s), got {}",
                                            name, required_count, arg_count
                                        ),
                                    ));
                                } else {
                                    self.reporter.report(Diagnostic::error(
                                        ErrorCode::E0001,
                                        format!(
                                            "'{}' expects {}-{} argument(s), got {}",
                                            name,
                                            required_count,
                                            ft.params.len(),
                                            arg_count
                                        ),
                                    ));
                                }
                            }
                        } else {
                            // Builtin — check with hardcoded expected counts
                            if let Some(name) = Self::target_name(target)
                                && let Some(exp) = Self::builtin_expected_args(name)
                            {
                                if name == "input" {
                                    if arg_count > 1 {
                                        self.reporter.report(Diagnostic::error(
                                            ErrorCode::E0001,
                                            format!(
                                                "'{}' expects 0 or 1 argument(s), got {}",
                                                name, arg_count
                                            ),
                                        ));
                                    }
                                } else if name == "range" {
                                    if !(1..=2).contains(&arg_count) {
                                        self.reporter.report(Diagnostic::error(
                                            ErrorCode::E0001,
                                            format!(
                                                "'{}' expects 1 or 2 argument(s), got {}",
                                                name, arg_count
                                            ),
                                        ));
                                    }
                                } else if arg_count != exp {
                                    self.reporter.report(Diagnostic::error(
                                        ErrorCode::E0001,
                                        format!(
                                            "'{}' expects {} argument(s), got {}",
                                            name, exp, arg_count
                                        ),
                                    ));
                                }
                            }
                        }
                        if !direct_generic_function {
                            let target_name = Self::target_name(target).unwrap_or("function");
                            for (index, (actual, expected)) in
                                argument_types.iter().zip(&ft.params).enumerate()
                            {
                                let contract_compatible = match (actual, expected) {
                                    (Type::Named(class_name), Type::Named(contract_name))
                                        if matches!(
                                            self.symbols
                                                .lookup(contract_name)
                                                .map(|symbol| &symbol.kind),
                                            Some(SymKind::Contract(_))
                                        ) =>
                                    {
                                        self.class_implements_contract(class_name, contract_name)
                                    }
                                    _ => false,
                                };
                                let compatible = self.types_match(actual, expected)
                                    || contract_compatible
                                    || matches!(expected, Type::Option(inner) if self.types_match(actual, inner));
                                if !compatible {
                                    self.reporter.report(
                                        Diagnostic::error(
                                            ErrorCode::E0001,
                                            format!(
                                                "argument {} to '{}' expects '{}', found '{}'",
                                                index + 1,
                                                target_name,
                                                expected,
                                                actual
                                            ),
                                        )
                                        .with_span(*span),
                                    );
                                }
                            }
                        } else if let Some(function) = generic_function {
                            let type_parameters: std::collections::HashSet<_> = function
                                .type_params
                                .iter()
                                .map(|parameter| parameter.name.as_str())
                                .collect();
                            let mut bindings = HashMap::new();
                            for (parameter, actual) in function.params.iter().zip(&argument_types) {
                                if let Some((name, previous, actual)) = bind_struct_type_parameters(
                                    &parameter.type_,
                                    actual,
                                    &type_parameters,
                                    &mut bindings,
                                    self,
                                ) {
                                    self.reporter.report(
                                        Diagnostic::error(
                                            ErrorCode::E0001,
                                            format!(
                                                "generic parameter '{name}' has conflicting argument types '{previous}' and '{actual}'"
                                            ),
                                        )
                                        .with_span(*span),
                                    );
                                }
                            }
                            let target_name = Self::target_name(target).unwrap_or("function");
                            for (index, (parameter, actual)) in
                                function.params.iter().zip(&argument_types).enumerate()
                            {
                                let expected = self.resolve_ast_type_inner(
                                    &parameter.type_,
                                    &mut std::collections::HashSet::new(),
                                    &bindings,
                                );
                                if !self.types_match(actual, &expected)
                                    && !matches!(
                                        &expected,
                                        Type::Option(inner) if self.types_match(actual, inner)
                                    )
                                {
                                    self.reporter.report(
                                        Diagnostic::error(
                                            ErrorCode::E0001,
                                            format!(
                                                "argument {} to '{}' expects '{}', found '{}'",
                                                index + 1,
                                                target_name,
                                                expected,
                                                actual
                                            ),
                                        )
                                        .with_span(*span),
                                    );
                                }
                            }
                        }
                        // Check call-site coercion: ^ required for move params, & required for mutable borrow params
                        if let Some(name) = Self::target_name(target)
                            && let Some(sym) = self.symbols.lookup(name)
                            && let SymKind::Function(fdecl) = &sym.kind
                        {
                            let fdecl = fdecl.clone();
                            if let Some((variadic_index, variadic_parameter)) = fdecl
                                .params
                                .iter()
                                .enumerate()
                                .find(|(_, parameter)| parameter.variadic)
                            {
                                let expected = match &variadic_parameter.type_ {
                                    AstType::Borrow { inner, .. }
                                    | AstType::Mutable { inner, .. } => inner.as_ref(),
                                    type_ => type_,
                                };
                                let expected_type = self.resolve_ast_type(expected);
                                for index in variadic_index..arguments.len() {
                                    if let Some(actual) = argument_types.get(index)
                                        && !self.types_match(actual, &expected_type)
                                    {
                                        self.reporter.report(Diagnostic::error(
                                            ErrorCode::E0001,
                                            format!(
                                                "argument {} to '{}' expects '{}', found '{}'",
                                                index + 1,
                                                name,
                                                expected_type,
                                                actual
                                            ),
                                        ));
                                    }
                                }
                            }
                            for (i, arg) in arguments.iter().enumerate() {
                                let Some(param) = fdecl.params.get(i).or_else(|| {
                                    fdecl.params.last().filter(|parameter| parameter.variadic)
                                }) else {
                                    continue;
                                };
                                let contract_name = match &param.type_ {
                                    AstType::User { name, .. }
                                        if self.symbols.lookup(name).is_some_and(|symbol| {
                                            matches!(symbol.kind, SymKind::Contract(_))
                                        }) =>
                                    {
                                        Some(name.as_str())
                                    }
                                    _ => None,
                                };
                                if let Some(contract_name) = contract_name {
                                    let conforms = match argument_types.get(i) {
                                        Some(Type::Named(class_name)) => self
                                            .class_implements_contract(class_name, contract_name),
                                        _ => false,
                                    };
                                    if !conforms {
                                        self.reporter.report(Diagnostic::error(
                                            ErrorCode::E0001,
                                            format!(
                                                "argument {} to '{}' must implement contract '{}'",
                                                i + 1,
                                                name,
                                                contract_name
                                            ),
                                        ));
                                    }
                                }
                                let has_borrow =
                                    matches!(arg, Expr::BorrowRef { mutable: false, .. });
                                let has_mut_borrow =
                                    matches!(arg, Expr::BorrowRef { mutable: true, .. });
                                // Unwrap borrow/mutable wrappers to inspect the underlying type
                                // (e.g. `&str` should behave like a copy type `str`).
                                let inner_type: &AstType = match &param.type_ {
                                    AstType::Borrow { inner, .. }
                                    | AstType::Mutable { inner, .. } => inner,
                                    t => t,
                                };
                                if matches!(argument_types.get(i), Some(Type::Option(payload)) if !Self::is_copy_option_payload(payload))
                                {
                                    self.reporter.report(
                                        Diagnostic::error(
                                            ErrorCode::E0001,
                                            format!("argument {} to '{}' has an Option with a non-Copy payload; passing owned Options to functions is not supported yet", i + 1, name),
                                        )
                                        .with_span(*span),
                                    );
                                }
                                let type_name = match inner_type {
                                    AstType::User { name, .. }
                                    | AstType::Primitive { name, .. } => Some(name.as_str()),
                                    AstType::Set { .. }
                                    | AstType::Queue { .. }
                                    | AstType::Stack { .. }
                                    | AstType::Deque { .. }
                                    | AstType::LinkedList { .. }
                                    | AstType::List { .. }
                                    | AstType::Array { .. }
                                    | AstType::Chan { .. }
                                    | AstType::Bytes { .. } => Some("__array__"),
                                    AstType::Ptr { .. } => Some("ptr"),
                                    _ => None,
                                };
                                let is_copy_type = type_name.is_some_and(|n| n != "void" && n != "any" && n != "__array__")
                                            || matches!(inner_type, AstType::Set { .. } | AstType::Queue { .. } | AstType::Stack { .. } | AstType::Deque { .. } | AstType::LinkedList { .. } | AstType::List { .. } | AstType::Array { .. } | AstType::Chan { .. } | AstType::Bytes { .. })
                                            // Option<T> / Result<T,E> are small {disc, payload} structs — pass by value.
                                            // (HIR desugars `T?` → Generic{"Option"}, so match both forms.)
                                            || matches!(inner_type, AstType::Optional { .. })
                                            || matches!(inner_type, AstType::Generic { name, .. } if name == "Option" || name == "Result");
                                match param.mode {
                                    ParamMode::Borrow if !has_borrow && !is_copy_type => {
                                        self.reporter.report(
                                                    Diagnostic::error(ErrorCode::E0001,
                                                        format!("argument {} to '{}' requires '&' (borrow), got plain value", i + 1, name))
                                                );
                                    }
                                    ParamMode::MutableBorrow if !has_mut_borrow => {
                                        self.reporter.report(
                                                    Diagnostic::error(ErrorCode::E0001,
                                                        format!("argument {} to '{}' requires '^&' (mutable borrow), got plain value or '&'", i + 1, name))
                                                );
                                    }
                                    ParamMode::Move if has_borrow || has_mut_borrow => {
                                        self.reporter.report(
                                                    Diagnostic::error(ErrorCode::E0001,
                                                        format!("argument {} to '{}' cannot use '&' or '^&' with move parameter (ownership expected)", i + 1, name))
                                                );
                                    }
                                    _ => {}
                                }
                            }
                        }
                        // Override return type for builtins
                        if let Some(name) = Self::target_name(target) {
                            match name {
                                "print" | "println" | "print_err" | "sleep" | "assert"
                                | "assert_eq" | "assert_ne" | "assert_str" => Type::Void,
                                "len" => Type::I32,
                                "to_str" | "to_decimal" => Type::Str,
                                "to_i32" | "to_i64" | "to_i16" | "to_i8" => Type::I32,
                                "to_u32" | "to_u64" | "to_u16" | "to_u8" => Type::I32,
                                "to_f64" | "to_f32" => Type::F64,
                                "to_char" => Type::Char,
                                "to_bool" => Type::Bool,
                                "input" => Type::Str,
                                "range" => Type::List(Box::new(Type::I32)),
                                "list_new" => Type::List(Box::new(Type::I32)),
                                "ceil" | "floor" | "round" => Type::F64,
                                "read_str" => Type::Str,
                                "open" | "write_str" | "close" => Type::I32,
                                "now" => Type::I64,
                                "substr" | "to_upper" | "to_lower" | "trim" | "replace" => {
                                    Type::Str
                                }
                                "char_at" => Type::I32,
                                "ord" => Type::I32,
                                "contains" | "is_digit" | "is_alpha" | "is_alnum"
                                | "is_whitespace" | "is_upper" | "is_lower" => Type::I32,
                                "json_parse" => {
                                    Type::Dict(Box::new(Type::Str), Box::new(Type::I64))
                                }
                                "json_stringify" | "json_stringify_str" => Type::Str,
                                "serialize" => Type::Str,
                                "type" => Type::Named("TypeInfo".to_string()),
                                "by_struct_to_json" => Type::Str,
                                "by_json_to_struct" => Type::I32,
                                "by_ptr_read_i32" => Type::I32,
                                "by_ptr_read_ptr" => Type::Ptr,
                                "by_spawn_thread" | "by_join_thread" | "by_parallel_for" => {
                                    Type::I64
                                }
                                "by_channel_new" => Type::Chan(Box::new(Type::I64)),
                                "by_channel_send" | "by_channel_recv" | "by_channel_len"
                                | "by_channel_free" => Type::I64,
                                "by_channel_close" => Type::Void,
                                "str_builder_new" => Type::Str,
                                "str_builder_append" | "str_builder_free" => Type::Void,
                                "str_builder_to_str" => Type::Str,
                                "by_bytes_new" | "by_bytes_from_hex" => Type::Bytes,
                                "by_bytes_get" | "by_bytes_set" => Type::I32,
                                "by_bytes_to_hex" | "by_bytes_to_base64" => Type::Str,
                                "by_bytes_free" => Type::Void,
                                "ok" => {
                                    if arguments.len() == 1 {
                                        let arg_type = self.infer_expr(&arguments[0]);
                                        Type::Generic(
                                            "Result".to_string(),
                                            vec![arg_type, Type::Str],
                                        )
                                    } else {
                                        Type::Generic(
                                            "Result".to_string(),
                                            vec![Type::I32, Type::Str],
                                        )
                                    }
                                }
                                "some" => {
                                    if arguments.len() == 1 {
                                        let arg_type = self.infer_expr(&arguments[0]);
                                        Type::Option(Box::new(arg_type))
                                    } else {
                                        Type::Option(Box::new(Type::I32))
                                    }
                                }
                                "box" => {
                                    if arguments.len() == 1 {
                                        let arg_type = self.infer_expr(&arguments[0]);
                                        Type::Box_(Box::new(arg_type))
                                    } else {
                                        Type::Box_(Box::new(Type::I32))
                                    }
                                }
                                "error" => {
                                    if arguments.len() == 1 {
                                        let error_type = self.infer_expr(&arguments[0]);
                                        if error_type != Type::Str {
                                            self.reporter.report(Diagnostic::error(
                                                ErrorCode::E0001,
                                                format!(
                                                    "error payload must be 'str', found '{error_type}'"
                                                ),
                                            ));
                                        }
                                    }
                                    Type::Generic("Result".to_string(), vec![Type::Void, Type::Str])
                                }
                                _ => method_return_override.clone().unwrap_or(*ft.return_),
                            }
                        } else {
                            method_return_override.clone().unwrap_or(*ft.return_)
                        }
                    }
                    Type::Named(ref class_name) => {
                        if let Some(return_type) = method_return_override.clone() {
                            return return_type;
                        }
                        // Constructor call: Class(args) returns Class type only when target is Identifier for the Class
                        let is_class_ident = matches!(target.as_ref(), Expr::Identifier { name, .. } if name == class_name);
                        if is_class_ident
                            && let Some(sym) = self.symbols.lookup(class_name.as_str())
                            && let SymKind::Class(c) = &sym.kind
                        {
                            if self.abstract_classes.contains(class_name) {
                                self.reporter.report(Diagnostic::error(
                                    ErrorCode::E0001,
                                    format!("cannot instantiate abstract class '{class_name}'"),
                                ));
                            }
                            let mut ctor_opt = c.members.iter().find_map(|m| {
                                if let ClassMember::Constructor(f) = m {
                                    Some(f.clone())
                                } else {
                                    None
                                }
                            });
                            // If subclass has empty default ctor but inherits from parent, check parent's ctor
                            if let Some(ref ctor) = ctor_opt
                                && ctor.params.is_empty()
                                && arg_count > 0
                                && c.parent.is_some()
                                && let Some((parent_name, _)) =
                                    c.parent.as_ref().and_then(AstType::nominal_base)
                                && let Some(parent_sym) = self.symbols.lookup(parent_name)
                                && let SymKind::Class(pc) = &parent_sym.kind
                                && let Some(p_ctor) = pc.members.iter().find_map(|m| {
                                    if let ClassMember::Constructor(f) = m {
                                        Some(f.clone())
                                    } else {
                                        None
                                    }
                                })
                            {
                                ctor_opt = Some(p_ctor);
                            }
                            if let Some(ctor) = ctor_opt {
                                let required =
                                    ctor.params.iter().filter(|p| p.default.is_none()).count();
                                let max = ctor.params.len();
                                if arg_count < required || arg_count > max {
                                    self.reporter.report(Diagnostic::error(
                                        ErrorCode::E0001,
                                        format!(
                                            "'{}' expects {}-{} argument(s), got {}",
                                            class_name, required, max, arg_count
                                        ),
                                    ));
                                }
                                // Infer class type parameters from positional constructor
                                // arguments just as class literals do. Without this, a
                                // bounded class could be instantiated through `Class(arg)`
                                // while bypassing its declared constraints.
                                let class_parameters: std::collections::HashSet<&str> = c
                                    .type_params
                                    .iter()
                                    .map(|parameter| parameter.name.as_str())
                                    .collect();
                                let mut bindings = HashMap::new();
                                for (parameter, actual) in
                                    ctor.params.iter().zip(argument_types.iter())
                                {
                                    if let Some((name, previous, actual)) =
                                        bind_struct_type_parameters(
                                            &parameter.type_,
                                            actual,
                                            &class_parameters,
                                            &mut bindings,
                                            self,
                                        )
                                    {
                                        self.reporter.report(Diagnostic::error(
                                            ErrorCode::E0001,
                                            format!(
                                                "generic parameter '{}' is inferred inconsistently as '{}' and '{}'",
                                                name, previous, actual
                                            ),
                                        ));
                                    }
                                }
                                for (parameter, actual) in
                                    ctor.params.iter().zip(argument_types.iter())
                                {
                                    let expected = self.resolve_ast_type_inner(
                                        &parameter.type_,
                                        &mut std::collections::HashSet::new(),
                                        &bindings,
                                    );
                                    if !self.types_match(actual, &expected) {
                                        self.reporter.report(Diagnostic::error(
                                            ErrorCode::E0001,
                                            format!(
                                                "constructor argument '{}' expects '{}', found '{}'",
                                                parameter.name, expected, actual
                                            ),
                                        ));
                                    }
                                }
                                for parameter in &c.type_params {
                                    let Some(actual) = bindings.get(&parameter.name) else {
                                        self.reporter.report(Diagnostic::error(
                                            ErrorCode::E0001,
                                            format!(
                                                "cannot infer generic parameter '{}' for constructor call to '{}'",
                                                parameter.name, class_name
                                            ),
                                        ));
                                        continue;
                                    };
                                    if matches!(
                                        &parameter.constraint,
                                        Some(AstType::User { name, .. }) if name == "Copy"
                                    ) && !Self::is_copy_value_type(actual)
                                    {
                                        self.reporter.report(Diagnostic::error(
                                            ErrorCode::E0001,
                                            format!(
                                                "generic parameter '{}' requires Copy, found '{}'",
                                                parameter.name, actual
                                            ),
                                        ));
                                    }
                                }
                                if !c.type_params.is_empty()
                                    && c.type_params
                                        .iter()
                                        .all(|parameter| bindings.contains_key(&parameter.name))
                                {
                                    return Type::Generic(
                                        c.name.clone(),
                                        c.type_params
                                            .iter()
                                            .filter_map(|parameter| {
                                                bindings.get(&parameter.name).cloned()
                                            })
                                            .collect(),
                                    );
                                }
                            }
                        }
                        fn_type.clone()
                    }
                    _ => {
                        if let Expr::PropertyAccess {
                            object, property, ..
                        } = target.as_ref()
                        {
                            if let Expr::Identifier { name, .. } = object.as_ref()
                                && let Some(sym) = self.symbols.lookup(name)
                                && let SymKind::Enum(e) = &sym.kind
                                && e.variants.iter().any(|v| v.name == *property)
                            {
                                return Type::Named(e.name.clone());
                            }
                            // d.get(k) / l.get(i) — return the value/element type
                            {
                                let obj_ty = self.infer_expr(object);
                                if property == "clone"
                                    && matches!(
                                        obj_ty,
                                        Type::Str | Type::List(_) | Type::Dict(_, _)
                                    )
                                {
                                    if arg_count != 0 {
                                        self.reporter.report(Diagnostic::error(
                                            ErrorCode::E0001,
                                            format!(
                                                "{}.clone() expects no arguments, got {arg_count}",
                                                obj_ty
                                            ),
                                        ));
                                    }
                                    return obj_ty;
                                }
                                let (class_name, class_type_arguments) = match &obj_ty {
                                    Type::Named(name) => (name.as_str(), &[][..]),
                                    Type::Generic(name, arguments) => {
                                        (name.as_str(), arguments.as_slice())
                                    }
                                    _ => ("", &[][..]),
                                };
                                if !class_name.is_empty()
                                    && let Some(class) =
                                        self.symbols.lookup(class_name).and_then(|symbol| {
                                            match &symbol.kind {
                                                SymKind::Class(class) => Some(class.clone()),
                                                _ => None,
                                            }
                                        })
                                    && let Some(method) = self.find_class_method(&class, property)
                                {
                                    let mut type_bindings: HashMap<String, Type> = class
                                        .type_params
                                        .iter()
                                        .zip(class_type_arguments)
                                        .map(|(parameter, argument)| {
                                            (parameter.name.clone(), argument.clone())
                                        })
                                        .collect();
                                    let method_type_parameters: std::collections::HashSet<_> =
                                        method
                                            .type_params
                                            .iter()
                                            .map(|parameter| parameter.name.as_str())
                                            .collect();
                                    let explicit_params: Vec<_> = method
                                        .params
                                        .iter()
                                        .filter(|parameter| {
                                            parameter.name != "this" && parameter.name != "self"
                                        })
                                        .collect();
                                    for (parameter, actual) in
                                        explicit_params.iter().zip(&argument_types)
                                    {
                                        if let Some((name, previous, actual)) =
                                            bind_struct_type_parameters(
                                                &parameter.type_,
                                                actual,
                                                &method_type_parameters,
                                                &mut type_bindings,
                                                self,
                                            )
                                        {
                                            self.reporter.report(Diagnostic::error(
                                                ErrorCode::E0001,
                                                format!(
                                                    "generic parameter '{name}' of method '{property}' has conflicting argument types '{previous}' and '{actual}'"
                                                ),
                                            ));
                                        }
                                    }
                                    return method
                                        .return_type
                                        .as_ref()
                                        .map(|ty| {
                                            self.resolve_ast_type_inner(
                                                ty,
                                                &mut std::collections::HashSet::new(),
                                                &type_bindings,
                                            )
                                        })
                                        .unwrap_or(Type::Void);
                                }
                                match (&obj_ty, property.as_str()) {
                                    (Type::Dict(_, v), "get") => return (**v).clone(),
                                    (Type::List(e), "get") | (Type::Array(e, _), "get") => {
                                        return (**e).clone();
                                    }
                                    (Type::Option(payload), "unwrap" | "unwrap_or") => {
                                        return (**payload).clone();
                                    }
                                    (Type::List(e), "pop" | "pop_first" | "remove_at") => {
                                        return Type::Option(e.clone());
                                    }
                                    _ => {}
                                }
                            }
                            // Conversion methods called as v.to_str() etc.
                            match property.as_str() {
                                "to_str" | "to_decimal" => return Type::Str,
                                "to_i32" | "to_i64" | "to_i16" | "to_i8" => return Type::I32,
                                "to_u32" | "to_u64" | "to_u16" | "to_u8" => return Type::I32,
                                "to_f64" | "to_f32" => return Type::F64,
                                "to_char" => return Type::Char,
                                "to_bool" => return Type::Bool,
                                // Collection methods
                                "values" | "items" | "keys" | "chunk" => {
                                    return Type::List(Box::new(Type::I64));
                                }
                                "first" | "last" | "index_of" => return Type::I32,
                                "sort" | "clear" => return Type::Void,
                                "union"
                                | "intersection"
                                | "difference"
                                | "symmetric_difference" => return Type::Set(Box::new(Type::I64)),
                                "is_subset" => return Type::I32,
                                "to_list" | "to_stack" | "to_queue" => {
                                    return Type::List(Box::new(Type::I64));
                                }
                                "split" => return Type::List(Box::new(Type::Str)),
                                _ => {}
                            }
                        }
                        Type::I32
                    }
                }
            }
            Expr::PropertyAccess {
                object,
                property,
                span,
            } => {
                let obj_type = self.infer_expr(object);
                self.check_member_visibility(&obj_type, property, *span);
                // Collection value accessors: d.get(k) → value type, l.get(i) → elem type
                match (&obj_type, property.as_str()) {
                    (Type::Dict(_, v), "get") => return (**v).clone(),
                    (Type::List(e), "get") | (Type::Array(e, _), "get") => return (**e).clone(),
                    _ => {}
                }
                // Check class, struct, enum or object field/member lookup
                let name = match &obj_type {
                    Type::Named(name) => name.as_str(),
                    Type::Generic(name, _) => name.as_str(),
                    _ => "",
                };
                if !name.is_empty()
                    && let Some(sym) = self.symbols.lookup(name)
                {
                    let sym_kind = sym.kind.clone();
                    match sym_kind {
                        SymKind::Class(c) => {
                            if let Some(method) = self.find_class_method(&c, property) {
                                let bindings: HashMap<String, Type> = match &obj_type {
                                    Type::Generic(_, arguments) => c
                                        .type_params
                                        .iter()
                                        .zip(arguments)
                                        .map(|(parameter, argument)| {
                                            (parameter.name.clone(), argument.clone())
                                        })
                                        .collect(),
                                    _ => HashMap::new(),
                                };
                                return method
                                    .return_type
                                    .as_ref()
                                    .map(|ty| {
                                        self.resolve_ast_type_inner(
                                            ty,
                                            &mut std::collections::HashSet::new(),
                                            &bindings,
                                        )
                                    })
                                    .unwrap_or(Type::Void);
                            }
                            if let Some(ty) = self.get_class_member_type(&c, property) {
                                return ty;
                            }
                        }
                        SymKind::Contract(contract) => {
                            if let Some(method) = contract
                                .methods
                                .iter()
                                .find(|method| method.name == *property)
                            {
                                let params = method
                                    .params
                                    .iter()
                                    .map(|param| self.resolve_ast_type(&param.type_))
                                    .collect();
                                let return_type = method
                                    .return_type
                                    .as_ref()
                                    .map(|ty| self.resolve_ast_type(ty))
                                    .unwrap_or(Type::Void);
                                return Type::Function(FunctionType {
                                    is_async: false,
                                    is_const: false,
                                    params,
                                    return_: Box::new(return_type),
                                    fallible: false,
                                });
                            }
                        }
                        SymKind::Struct(s) => {
                            if let Some(f) = s.fields.iter().find(|f| f.name == *property) {
                                return self.resolve_ast_type(&f.type_);
                            }
                        }
                        SymKind::Enum(e) if e.variants.iter().any(|v| v.name == *property) => {
                            return Type::Named(e.name.clone());
                        }
                        _ => {}
                    }
                }
                if let Type::Object(fields) = &obj_type
                    && let Some((_, ty)) = fields.iter().find(|(n, _)| n == property)
                {
                    return ty.clone();
                }
                // Resolve builtin conversions and collection accessors only
                // after declared members, so a user field such as `items` or
                // `to_str` keeps its declared type.
                match property.as_str() {
                    "to_str" => return Type::Str,
                    "to_i32" | "to_i64" | "to_i16" | "to_i8" => return Type::I32,
                    "to_u32" | "to_u64" | "to_u16" | "to_u8" => return Type::I32,
                    "to_f64" | "to_f32" => return Type::F64,
                    "to_char" => return Type::Char,
                    "to_bool" => return Type::Bool,
                    "to_decimal" => return Type::Str,
                    "values" | "items" | "keys" | "chunk" => {
                        return Type::List(Box::new(Type::I64));
                    }
                    "first" | "last" | "index_of" => return Type::I32,
                    "sort" | "clear" => return Type::Void,
                    "union" | "intersection" | "difference" | "symmetric_difference" => {
                        return Type::Set(Box::new(Type::I64));
                    }
                    "is_subset" => return Type::I32,
                    "to_list" | "to_stack" | "to_queue" => return Type::List(Box::new(Type::I64)),
                    "split" => return Type::List(Box::new(Type::Str)),
                    _ => {}
                }
                Type::I32
            }
            Expr::SetLiteral {
                collection_name,
                elements,
                ..
            } => {
                let elem_type = if elements.is_empty() {
                    Type::I32
                } else {
                    self.infer_expr(&elements[0])
                };
                match collection_name.as_str() {
                    "set" => Type::Set(Box::new(elem_type)),
                    "queue" => Type::Queue(Box::new(elem_type)),
                    "stack" => Type::Stack(Box::new(elem_type)),
                    "deque" => Type::Deque(Box::new(elem_type)),
                    "linked_list" => Type::LinkedList(Box::new(elem_type)),
                    _ => Type::Set(Box::new(elem_type)),
                }
            }
            Expr::List { elements, .. } => {
                if elements.is_empty() {
                    return Type::List(Box::new(Type::I32));
                }
                Type::List(Box::new(self.infer_expr(&elements[0])))
            }
            Expr::Array { elements, .. } => {
                let et = if elements.is_empty() {
                    Type::I32
                } else {
                    let first_type = self.infer_expr(&elements[0]);
                    for e in elements.iter().skip(1) {
                        self.infer_expr(e);
                    }
                    first_type
                };
                Type::Array(Box::new(et), elements.len())
            }
            Expr::ArrayRepeat { value, count, .. } => {
                let val_type = self.infer_expr(value);
                let cnt_type = self.infer_expr(count);
                let size = if let Type::I32 = cnt_type {
                    // count must be a compile-time constant i32; runtime value will produce correct array size
                    0
                } else if let Type::I64 = cnt_type {
                    0
                } else {
                    self.reporter.report(Diagnostic::error(
                        ErrorCode::E0001,
                        "array repeat count must be an integer",
                    ));
                    0
                };
                let element_type = val_type;
                Type::Array(Box::new(element_type), size)
            }
            Expr::Dictionary { entries, .. } => {
                if entries.is_empty() {
                    return Type::Dict(Box::new(Type::Str), Box::new(Type::I32));
                }
                let first_type = self.infer_expr(&entries[0].1);
                for (_, val) in entries.iter().skip(1) {
                    self.infer_expr(val);
                }
                Type::Dict(Box::new(Type::Str), Box::new(first_type))
            }
            Expr::StructLiteral {
                struct_name,
                type_args,
                fields,
                span,
            } => {
                let mut inferred_class_type = None;
                if let Some(symbol) = self.symbols.lookup(struct_name).cloned()
                    && let SymKind::Struct(structure) = symbol.kind
                {
                    let mut provided = std::collections::HashSet::new();
                    let mut actual_field_types: HashMap<String, Type> = HashMap::new();
                    let type_parameters: std::collections::HashSet<&str> = structure
                        .type_params
                        .iter()
                        .map(|parameter| parameter.name.as_str())
                        .collect();
                    let mut generic_bindings: HashMap<String, Type> = HashMap::new();
                    if !type_args.is_empty() {
                        if type_args.len() != structure.type_params.len() {
                            self.reporter.report(
                                Diagnostic::error(
                                    ErrorCode::E0001,
                                    format!(
                                        "struct literal '{}' expects {} type argument(s), got {}",
                                        struct_name,
                                        structure.type_params.len(),
                                        type_args.len()
                                    ),
                                )
                                .with_span(*span),
                            );
                        }
                        for (parameter, argument) in structure.type_params.iter().zip(type_args) {
                            generic_bindings
                                .insert(parameter.name.clone(), self.resolve_ast_type(argument));
                        }
                    }
                    let mut inconsistent_parameters = std::collections::HashSet::new();
                    for (field_name, value) in fields {
                        let actual_type = self.infer_expr(value);
                        if !provided.insert(field_name.as_str()) {
                            self.reporter.report(
                                Diagnostic::error(
                                    ErrorCode::E0001,
                                    format!("field '{}' is initialized more than once", field_name),
                                )
                                .with_span(*span),
                            );
                            continue;
                        }
                        let Some(declared_field) = structure
                            .fields
                            .iter()
                            .find(|field| field.name == *field_name)
                        else {
                            self.reporter.report(
                                Diagnostic::error(
                                    ErrorCode::E0001,
                                    format!(
                                        "struct '{}' has no field '{}'",
                                        struct_name, field_name
                                    ),
                                )
                                .with_span(*span),
                            );
                            continue;
                        };
                        if let Some((parameter, previous, actual)) = bind_struct_type_parameters(
                            &declared_field.type_,
                            &actual_type,
                            &type_parameters,
                            &mut generic_bindings,
                            self,
                        ) {
                            inconsistent_parameters.insert(parameter.clone());
                            self.reporter.report(
                                Diagnostic::error(
                                    ErrorCode::E0001,
                                    format!(
                                        "generic field type '{}' is inferred inconsistently as '{}' and '{}'",
                                        parameter, previous, actual
                                    ),
                                )
                                .with_span(*span),
                            );
                        }
                        actual_field_types.insert(field_name.clone(), actual_type);
                    }
                    for field in &structure.fields {
                        if !provided.contains(field.name.as_str()) {
                            self.reporter.report(
                                Diagnostic::error(
                                    ErrorCode::E0001,
                                    format!(
                                        "missing required field '{}' in struct literal '{}'",
                                        field.name, struct_name
                                    ),
                                )
                                .with_span(*span),
                            );
                        }
                    }
                    let unresolved_parameters: Vec<_> = structure
                        .type_params
                        .iter()
                        .filter(|parameter| !generic_bindings.contains_key(&parameter.name))
                        .collect();
                    for parameter in &unresolved_parameters {
                        self.reporter.report(
                            Diagnostic::error(
                                ErrorCode::E0001,
                                format!(
                                    "cannot infer generic type parameter '{}' for struct literal '{}'",
                                    parameter.name, struct_name
                                ),
                            )
                            .with_span(*span),
                        );
                    }
                    for parameter in &structure.type_params {
                        if matches!(
                            &parameter.constraint,
                            Some(AstType::User { name, .. }) if name == "Copy"
                        ) && generic_bindings
                            .get(&parameter.name)
                            .is_some_and(|actual| !Self::is_copy_value_type(actual))
                        {
                            let actual = generic_bindings
                                .get(&parameter.name)
                                .expect("checked above");
                            self.reporter.report(
                                Diagnostic::error(
                                    ErrorCode::E0001,
                                    format!(
                                        "generic parameter '{}' requires Copy, found '{}'",
                                        parameter.name, actual
                                    ),
                                )
                                .with_span(*span),
                            );
                        }
                    }
                    if unresolved_parameters.is_empty() {
                        for field in &structure.fields {
                            let Some(actual_type) = actual_field_types.get(&field.name) else {
                                continue;
                            };
                            if ast_type_mentions_any_user_type(
                                &field.type_,
                                &inconsistent_parameters,
                            ) {
                                continue;
                            }
                            let expected_type = self.resolve_ast_type_inner(
                                &field.type_,
                                &mut std::collections::HashSet::new(),
                                &generic_bindings,
                            );
                            if !self.types_match(actual_type, &expected_type) {
                                self.reporter.report(
                                    Diagnostic::error(
                                        ErrorCode::E0001,
                                        format!(
                                            "field '{}' of struct '{}' expects '{}', found '{}'",
                                            field.name, struct_name, expected_type, actual_type
                                        ),
                                    )
                                    .with_span(*span),
                                );
                            }
                        }
                        if !structure.type_params.is_empty() {
                            inferred_class_type = Some(Type::Generic(
                                struct_name.clone(),
                                structure
                                    .type_params
                                    .iter()
                                    .map(|parameter| generic_bindings[&parameter.name].clone())
                                    .collect(),
                            ));
                        }
                    }
                } else if let Some(symbol) = self.symbols.lookup(struct_name).cloned()
                    && let SymKind::Class(class) = symbol.kind
                {
                    fn class_fields(
                        class: &ClassDecl,
                        symbols: &SymbolTable,
                        visited: &mut std::collections::HashSet<String>,
                    ) -> Vec<byc_core::ast::Field> {
                        if !visited.insert(class.name.clone()) {
                            return Vec::new();
                        }
                        let mut fields = class
                            .parent
                            .as_ref()
                            .and_then(AstType::nominal_base)
                            .map(|(name, _)| name)
                            .and_then(|parent| symbols.lookup(parent))
                            .and_then(|parent| match &parent.kind {
                                SymKind::Class(parent) => {
                                    Some(class_fields(parent, symbols, visited))
                                }
                                _ => None,
                            })
                            .unwrap_or_default();
                        for member in &class.members {
                            if let ClassMember::Field(field) = member {
                                if let Some(inherited) =
                                    fields.iter_mut().find(|f| f.name == field.name)
                                {
                                    *inherited = field.clone();
                                } else {
                                    fields.push(field.clone());
                                }
                            }
                        }
                        fields
                    }

                    let declared =
                        class_fields(&class, &self.symbols, &mut std::collections::HashSet::new());
                    let provided: std::collections::HashSet<&str> =
                        fields.iter().map(|(name, _)| name.as_str()).collect();
                    let mut seen = std::collections::HashSet::new();
                    let mut actual_types = HashMap::new();
                    let type_parameters: std::collections::HashSet<&str> = class
                        .type_params
                        .iter()
                        .map(|parameter| parameter.name.as_str())
                        .collect();
                    let mut generic_bindings = HashMap::new();
                    if !type_args.is_empty() {
                        if type_args.len() != class.type_params.len() {
                            self.reporter.report(
                                Diagnostic::error(
                                    ErrorCode::E0001,
                                    format!(
                                        "class literal '{}' expects {} type argument(s), got {}",
                                        struct_name,
                                        class.type_params.len(),
                                        type_args.len()
                                    ),
                                )
                                .with_span(*span),
                            );
                        }
                        for (parameter, argument) in class.type_params.iter().zip(type_args) {
                            generic_bindings
                                .insert(parameter.name.clone(), self.resolve_ast_type(argument));
                        }
                    }
                    let mut inconsistent_parameters = std::collections::HashSet::new();
                    for (field_name, value) in fields {
                        let actual = self.infer_expr(value);
                        if !seen.insert(field_name.as_str()) {
                            self.reporter.report(
                                Diagnostic::error(
                                    ErrorCode::E0001,
                                    format!("field '{}' is initialized more than once", field_name),
                                )
                                .with_span(*span),
                            );
                            continue;
                        }
                        if let Some(field) = declared.iter().find(|field| field.name == *field_name)
                        {
                            self.check_member_visibility(
                                &Type::Named(struct_name.clone()),
                                field_name,
                                *span,
                            );
                            if let Some((parameter, previous, actual)) = bind_struct_type_parameters(
                                &field.type_,
                                &actual,
                                &type_parameters,
                                &mut generic_bindings,
                                self,
                            ) {
                                inconsistent_parameters.insert(parameter.clone());
                                self.reporter.report(
                                    Diagnostic::error(
                                        ErrorCode::E0001,
                                        format!(
                                            "generic class field type '{}' is inferred inconsistently as '{}' and '{}'",
                                            parameter, previous, actual
                                        ),
                                    )
                                    .with_span(*span),
                                );
                            }
                            actual_types.insert(field_name.clone(), (actual, field.type_.clone()));
                        } else {
                            self.reporter.report(
                                Diagnostic::error(
                                    ErrorCode::E0001,
                                    format!(
                                        "class '{}' has no field '{}'",
                                        struct_name, field_name
                                    ),
                                )
                                .with_span(*span),
                            );
                        }
                    }
                    for parameter in &class.type_params {
                        if !generic_bindings.contains_key(&parameter.name) {
                            self.reporter.report(
                                Diagnostic::error(
                                    ErrorCode::E0001,
                                    format!(
                                        "cannot infer generic type parameter '{}' for class literal '{}'",
                                        parameter.name, struct_name
                                    ),
                                )
                                .with_span(*span),
                            );
                        }
                        if matches!(
                            &parameter.constraint,
                            Some(AstType::User { name, .. }) if name == "Copy"
                        ) && generic_bindings
                            .get(&parameter.name)
                            .is_some_and(|actual| !Self::is_copy_value_type(actual))
                        {
                            let actual = generic_bindings
                                .get(&parameter.name)
                                .expect("checked above");
                            self.reporter.report(
                                Diagnostic::error(
                                    ErrorCode::E0001,
                                    format!(
                                        "generic parameter '{}' requires Copy, found '{}'",
                                        parameter.name, actual
                                    ),
                                )
                                .with_span(*span),
                            );
                        }
                    }
                    if !class.type_params.is_empty()
                        && class
                            .type_params
                            .iter()
                            .all(|parameter| generic_bindings.contains_key(&parameter.name))
                    {
                        inferred_class_type = Some(Type::Generic(
                            struct_name.clone(),
                            class
                                .type_params
                                .iter()
                                .map(|parameter| generic_bindings[&parameter.name].clone())
                                .collect(),
                        ));
                    }
                    for field in &declared {
                        if !provided.contains(field.name.as_str()) && field.default.is_none() {
                            self.reporter.report(
                                Diagnostic::error(
                                    ErrorCode::E0001,
                                    format!(
                                        "missing required field '{}' in class literal '{}'",
                                        field.name, struct_name
                                    ),
                                )
                                .with_span(*span),
                            );
                        }
                        if let Some((actual, field_type)) = actual_types.get(&field.name) {
                            if ast_type_mentions_any_user_type(field_type, &inconsistent_parameters)
                            {
                                continue;
                            }
                            let expected = self.resolve_ast_type_inner(
                                field_type,
                                &mut std::collections::HashSet::new(),
                                &generic_bindings,
                            );
                            if !self.types_match(actual, &expected) {
                                self.reporter.report(
                                    Diagnostic::error(
                                        ErrorCode::E0001,
                                        format!(
                                            "field '{}' of class '{}' expects '{}', found '{}'",
                                            field.name, struct_name, expected, actual
                                        ),
                                    )
                                    .with_span(*span),
                                );
                            }
                        }
                    }
                } else {
                    for (_, value) in fields {
                        self.infer_expr(value);
                    }
                    if self.symbols.lookup(struct_name).is_none() {
                        self.reporter.report(
                            Diagnostic::error(
                                ErrorCode::E0009,
                                format!("undefined struct or class '{}'", struct_name),
                            )
                            .with_span(*span),
                        );
                    }
                }
                inferred_class_type.unwrap_or_else(|| Type::Named(struct_name.clone()))
            }
            Expr::Tuple { elements, .. } => {
                Type::Tuple(elements.iter().map(|e| self.infer_expr(e)).collect())
            }
            Expr::Closure { params, body, .. } => {
                self.symbols.push_scope();
                self.closure_scope_indices
                    .push(self.symbols.scope_count().saturating_sub(1));
                let mut param_types = Vec::new();
                for (pname, ptype) in params {
                    let t = ptype
                        .as_ref()
                        .map(|a| self.resolve_ast_type(a))
                        .unwrap_or(Type::I32);
                    let _ = self.symbols.insert(
                        pname.clone(),
                        Symbol::new_var(pname.clone(), Some(t.clone()), false),
                    );
                    param_types.push(t);
                }
                let ret = self.infer_expr(body);
                self.closure_scope_indices.pop();
                self.symbols.pop_scope();
                Type::Function(FunctionType {
                    is_async: false,
                    is_const: false,
                    params: param_types,
                    return_: Box::new(ret),
                    fallible: false,
                })
            }
            Expr::Await { expression, .. } => {
                // Await on an async function returns the declared return type,
                // not i64 (the task handle). If not an async call, return the
                // awaited expression's type.
                if let Expr::FunctionCall { target, .. } = expression.as_ref()
                    && let Expr::Identifier { name, .. } = target.as_ref()
                    && let Some(sym) = self.symbols.lookup(name)
                    && let SymKind::Function(f) = sym.kind.clone()
                    && f.is_async
                {
                    // Return the declared return type from the AST
                    return f
                        .return_type
                        .as_ref()
                        .map(|rt| self.resolve_ast_type(rt))
                        .unwrap_or(Type::I64);
                }
                self.infer_expr(expression)
            }
            Expr::Async { .. } | Expr::AsyncBlock { .. } => {
                // async expr returns a task handle (i64), not a function
                Type::I64
            }
            Expr::Spread { expression, .. } => self.infer_expr(expression),
            Expr::Index {
                target,
                index,
                span,
            } => {
                let tt = self.infer_expr(target);
                let index_type = self.infer_expr(index);
                match tt {
                    Type::List(et) => *et,
                    Type::Array(et, _) => *et,
                    Type::Str => Type::Str,
                    Type::Dict(_, vt) => *vt,
                    Type::Slice(et) => *et,
                    Type::Named(class_name) => self.check_class_operator(
                        &class_name,
                        &[],
                        "op_index",
                        &[index_type],
                        OperatorReturnRule::AnyNonVoid,
                        *span,
                    ),
                    Type::Generic(class_name, arguments) => self.check_class_operator(
                        &class_name,
                        &arguments,
                        "op_index",
                        &[index_type],
                        OperatorReturnRule::AnyNonVoid,
                        *span,
                    ),
                    _ => Type::I32,
                }
            }
            Expr::RangeSlice {
                target, start, end, ..
            } => {
                let tt = self.infer_expr(target);
                if let Some(s) = start {
                    self.infer_expr(s);
                }
                if let Some(e) = end {
                    self.infer_expr(e);
                }
                match tt {
                    Type::List(et) => Type::List(et),
                    Type::Str => Type::Str,
                    Type::Array(inner, _) => Type::Slice(inner),
                    _ => Type::List(Box::new(Type::I32)),
                }
            }
            Expr::OptionalChain {
                target, property, ..
            } => {
                let target_type = self.infer_expr(target);
                if let Type::Option(inner) = &target_type
                    && let Type::Named(struct_name) = inner.as_ref()
                    && let Some(sym) = self.symbols.lookup(struct_name)
                    && let SymKind::Struct(s) = sym.kind.clone()
                    && let Some(field) = s.fields.iter().find(|f| f.name == *property)
                {
                    return Type::Option(Box::new(self.resolve_ast_type(&field.type_)));
                }
                Type::Option(Box::new(Type::I32))
            }
            Expr::Loop { body, .. } => {
                self.check_block(body);
                Type::Void
            }
            Expr::ErrorProp { expression, .. } => {
                if self.in_constructor {
                    self.reporter.report(Diagnostic::error(
                        ErrorCode::E0001,
                        "constructors cannot propagate errors; use a fallible factory function",
                    ));
                }
                let inner = self.infer_expr(expression);
                match inner {
                    Type::Error(t) => *t,
                    Type::Generic(name, args) if name == "Result" && args.len() == 2 => {
                        args[0].clone()
                    }
                    _ => inner,
                }
            }
            Expr::StringInterp { parts, .. } => {
                for part in parts {
                    let part_type = self.infer_expr(part);
                    if !matches!(
                        part_type,
                        Type::I8
                            | Type::I16
                            | Type::I32
                            | Type::I64
                            | Type::U8
                            | Type::U16
                            | Type::U32
                            | Type::U64
                            | Type::F32
                            | Type::F64
                            | Type::Bool
                            | Type::Char
                            | Type::Str
                    ) {
                        self.reporter.report(Diagnostic::error(
                            ErrorCode::E0001,
                            format!(
                                "string interpolation does not support `{part_type:?}`; convert it to `str` explicitly"
                            ),
                        ));
                    }
                }
                Type::Str
            }
            Expr::IfExpr { .. } => unreachable!("desugared in HIR"),
            Expr::Ternary {
                cond,
                then_expr,
                else_expr,
                span,
            } => {
                let cond_type = self.infer_expr(cond);
                if !matches!(cond_type, Type::Bool) {
                    self.reporter.report(
                        Diagnostic::error(
                            ErrorCode::E0001,
                            format!("ternary condition must be bool, got {:?}", cond_type),
                        )
                        .with_span(*span),
                    );
                }
                let then_type = self.infer_expr(then_expr);
                let else_type = self.infer_expr(else_expr);
                if then_type != else_type {
                    self.reporter.report(
                        Diagnostic::error(
                            ErrorCode::E0001,
                            format!(
                                "ternary branches must have same type, got {:?} and {:?}",
                                then_type, else_type
                            ),
                        )
                        .with_span(*span),
                    );
                }
                then_type
            }
            Expr::BorrowRef { expression, .. } => self.infer_expr(expression),
            Expr::NullCoalesce { left, right, span } => {
                let left_type = self.infer_expr(left);
                let right_type = self.infer_expr(right);
                let inner = match &left_type {
                    Type::Option(inner) => Some(inner.as_ref()),
                    Type::Generic(name, args) if name == "Option" && args.len() == 1 => {
                        Some(&args[0])
                    }
                    _ => None,
                };
                if let Some(inner) = inner {
                    if *inner != right_type {
                        self.reporter.report(
                            Diagnostic::error(
                                ErrorCode::E0001,
                                format!(
                                    "'??' default value type mismatch: expected {:?}, got {:?}",
                                    inner, right_type
                                ),
                            )
                            .with_span(*span),
                        );
                    }
                    inner.clone()
                } else {
                    self.reporter.report(
                        Diagnostic::error(
                            ErrorCode::E0001,
                            format!("'??' requires Option type on left, got {:?}", left_type),
                        )
                        .with_span(*span),
                    );
                    right_type
                }
            }
            Expr::MatchExpr {
                expression,
                arms,
                span,
            } => {
                let scrutinee_type = self.infer_expr(expression);
                self.check_match_exhaustiveness(&scrutinee_type, arms, *span);
                let mut arm_types = Vec::new();
                for arm in arms {
                    self.symbols.push_scope();
                    self.bind_pattern(&arm.pattern, Some(&scrutinee_type));
                    if let Some(g) = &arm.guard {
                        self.infer_expr(g);
                    }
                    self.check_block(&arm.body);
                    // Last statement's expression type determines arm value type
                    match arm.body.statements.last() {
                        Some(Stmt::Expression(expression)) => {
                            arm_types.push(self.infer_expr(expression));
                        }
                        Some(_) | None => arm_types.push(Type::Void),
                    }
                    self.symbols.pop_scope();
                }
                // Unify all arm types
                let result_type = arm_types.first().cloned().unwrap_or(Type::Void);
                for at in &arm_types {
                    if *at != result_type {
                        self.reporter.report(
                            Diagnostic::error(
                                ErrorCode::E0001,
                                format!(
                                    "match arms must have same type, got {:?} and {:?}",
                                    result_type, at
                                ),
                            )
                            .with_span(*span),
                        );
                    }
                }
                result_type
            }
        }
    }

    fn resolve_ast_type(&mut self, ast: &AstType) -> Type {
        self.validate_type_arities(ast);
        self.resolve_ast_type_inner(ast, &mut std::collections::HashSet::new(), &HashMap::new())
    }

    fn validate_type_arities(&mut self, ast: &AstType) {
        match ast {
            AstType::User { name, span } => {
                let expected = self
                    .symbols
                    .lookup(name)
                    .and_then(|symbol| match &symbol.kind {
                        SymKind::TypeAlias(alias) => Some(alias.type_params.len()),
                        SymKind::Class(class) => Some(class.type_params.len()),
                        SymKind::Struct(structure) => Some(structure.type_params.len()),
                        SymKind::Enum(enumeration) => Some(enumeration.type_params.len()),
                        _ => None,
                    })
                    .or(match name.as_str() {
                        "set" | "list" | "Option" | "box" => Some(1),
                        "dict" => Some(2),
                        _ => None,
                    });
                if let Some(expected) = expected
                    && expected > 0
                {
                    self.report_type_arity(name, expected, 0, *span);
                }
            }
            AstType::Generic { name, args, span } => {
                let expected = if name == "Result" {
                    Some(2)
                } else {
                    self.symbols
                        .lookup(name)
                        .and_then(|symbol| match &symbol.kind {
                            SymKind::TypeAlias(alias) => Some(alias.type_params.len()),
                            SymKind::Class(class) => Some(class.type_params.len()),
                            SymKind::Struct(structure) => Some(structure.type_params.len()),
                            SymKind::Enum(enumeration) => Some(enumeration.type_params.len()),
                            _ => None,
                        })
                        .or(match name.as_str() {
                            "set" | "list" | "Option" | "box" => Some(1),
                            "dict" => Some(2),
                            _ => None,
                        })
                };
                if let Some(expected) = expected
                    && expected != args.len()
                {
                    self.report_type_arity(name, expected, args.len(), *span);
                }
                if name == "Result" && args.len() == 2 {
                    let error_type = self.resolve_ast_type_inner(
                        &args[1],
                        &mut std::collections::HashSet::new(),
                        &HashMap::new(),
                    );
                    if error_type != Type::Str {
                        let key = (
                            "Result error type".to_string(),
                            span.file_id,
                            span.start.offset,
                            span.end.offset,
                        );
                        if self.reported_type_arities.insert(key) {
                            self.reporter.report(
                                Diagnostic::error(
                                    ErrorCode::E0001,
                                    format!(
                                        "Result currently requires `str` as its error type, found `{error_type}`"
                                    ),
                                )
                                .with_span(*span),
                            );
                        }
                    }
                }
                for arg in args {
                    self.validate_type_arities(arg);
                }
            }
            AstType::Optional { inner, .. }
            | AstType::Error { inner, .. }
            | AstType::Mutable { inner, .. }
            | AstType::Borrow { inner, .. }
            | AstType::Set { inner, .. }
            | AstType::Queue { inner, .. }
            | AstType::Stack { inner, .. }
            | AstType::Deque { inner, .. }
            | AstType::LinkedList { inner, .. }
            | AstType::List { inner, .. }
            | AstType::Array { inner, .. }
            | AstType::Slice { inner, .. }
            | AstType::Chan { inner, .. } => self.validate_type_arities(inner),
            AstType::Dict { key, value, .. } => {
                self.validate_type_arities(key);
                self.validate_type_arities(value);
            }
            AstType::FnPtr {
                params, return_, ..
            } => {
                for param in params {
                    self.validate_type_arities(param);
                }
                self.validate_type_arities(return_);
            }
            AstType::Primitive { .. } | AstType::Ptr { .. } | AstType::Bytes { .. } => {}
        }
    }

    fn report_type_arity(&mut self, name: &str, expected: usize, actual: usize, span: Span) {
        let key = (
            name.to_string(),
            span.file_id,
            span.start.offset,
            span.end.offset,
        );
        if self.reported_type_arities.insert(key) {
            self.reporter.report(
                Diagnostic::error(
                    ErrorCode::E0001,
                    format!(
                        "type '{name}' expects {expected} type argument(s), but {actual} provided"
                    ),
                )
                .with_span(span),
            );
        }
    }

    fn resolve_ast_type_inner(
        &self,
        ast: &AstType,
        resolving_aliases: &mut std::collections::HashSet<String>,
        type_bindings: &HashMap<String, Type>,
    ) -> Type {
        match ast {
            AstType::Primitive { name, .. } => self
                .symbols
                .lookup_type(name)
                .unwrap_or(Type::Named(name.clone())),
            AstType::User { name, .. } => {
                // Known type aliases
                if name == "int" {
                    return Type::I32;
                }
                if let Some(bound_type) = type_bindings.get(name) {
                    return bound_type.clone();
                }
                if let Some(symbol) = self.symbols.lookup(name)
                    && let SymKind::TypeAlias(alias) = &symbol.kind
                    && alias.type_params.is_empty()
                {
                    if !resolving_aliases.insert(name.clone()) {
                        return Type::Named(name.clone());
                    }
                    let resolved =
                        self.resolve_ast_type_inner(&alias.type_, resolving_aliases, type_bindings);
                    resolving_aliases.remove(name);
                    return resolved;
                }
                self.symbols
                    .lookup_type(name)
                    .unwrap_or(Type::Named(name.clone()))
            }
            AstType::Generic { name, args, .. } => {
                if let Some(symbol) = self.symbols.lookup(name)
                    && let SymKind::TypeAlias(alias) = &symbol.kind
                    && alias.type_params.len() == args.len()
                {
                    if !resolving_aliases.insert(name.clone()) {
                        return Type::Named(name.clone());
                    }
                    let bindings = alias
                        .type_params
                        .iter()
                        .zip(args)
                        .map(|(param, arg)| {
                            (
                                param.name.clone(),
                                self.resolve_ast_type_inner(arg, resolving_aliases, type_bindings),
                            )
                        })
                        .collect::<HashMap<_, _>>();
                    let resolved =
                        self.resolve_ast_type_inner(&alias.type_, resolving_aliases, &bindings);
                    resolving_aliases.remove(name);
                    return resolved;
                }
                match name.as_str() {
                    "set" => {
                        if let Some(inner) = args.first() {
                            Type::Set(Box::new(self.resolve_ast_type_inner(
                                inner,
                                resolving_aliases,
                                type_bindings,
                            )))
                        } else {
                            Type::Set(Box::new(Type::I32))
                        }
                    }
                    "list" => {
                        if let Some(inner) = args.first() {
                            Type::List(Box::new(self.resolve_ast_type_inner(
                                inner,
                                resolving_aliases,
                                type_bindings,
                            )))
                        } else {
                            Type::List(Box::new(Type::I32))
                        }
                    }
                    "dict" => {
                        let k = args
                            .first()
                            .map(|k| {
                                self.resolve_ast_type_inner(k, resolving_aliases, type_bindings)
                            })
                            .unwrap_or(Type::Str);
                        let v = args
                            .get(1)
                            .map(|v| {
                                self.resolve_ast_type_inner(v, resolving_aliases, type_bindings)
                            })
                            .unwrap_or(Type::I64);
                        Type::Dict(Box::new(k), Box::new(v))
                    }
                    "Option" => {
                        if let Some(inner) = args.first() {
                            Type::Option(Box::new(self.resolve_ast_type_inner(
                                inner,
                                resolving_aliases,
                                type_bindings,
                            )))
                        } else {
                            Type::Option(Box::new(Type::Void))
                        }
                    }
                    "tuple" => Type::Tuple(
                        args.iter()
                            .map(|a| {
                                self.resolve_ast_type_inner(a, resolving_aliases, type_bindings)
                            })
                            .collect(),
                    ),
                    "box" => {
                        if let Some(inner) = args.first() {
                            Type::Box_(Box::new(self.resolve_ast_type_inner(
                                inner,
                                resolving_aliases,
                                type_bindings,
                            )))
                        } else {
                            Type::Box_(Box::new(Type::I32))
                        }
                    }
                    _ => Type::Generic(
                        name.clone(),
                        args.iter()
                            .map(|a| {
                                self.resolve_ast_type_inner(a, resolving_aliases, type_bindings)
                            })
                            .collect(),
                    ),
                }
            }
            AstType::Optional { inner, .. } => Type::Option(Box::new(self.resolve_ast_type_inner(
                inner,
                resolving_aliases,
                type_bindings,
            ))),
            AstType::Error { inner, .. } => Type::Error(Box::new(self.resolve_ast_type_inner(
                inner,
                resolving_aliases,
                type_bindings,
            ))),
            AstType::Dict { key, value, .. } => Type::Dict(
                Box::new(self.resolve_ast_type_inner(key, resolving_aliases, type_bindings)),
                Box::new(self.resolve_ast_type_inner(value, resolving_aliases, type_bindings)),
            ),
            AstType::FnPtr {
                params, return_, ..
            } => Type::Function(FunctionType {
                is_async: false,
                is_const: false,
                params: params
                    .iter()
                    .map(|p| self.resolve_ast_type_inner(p, resolving_aliases, type_bindings))
                    .collect(),
                return_: Box::new(self.resolve_ast_type_inner(
                    return_,
                    resolving_aliases,
                    type_bindings,
                )),
                fallible: false,
            }),
            AstType::Mutable { inner, .. } | AstType::Borrow { inner, .. } => {
                self.resolve_ast_type_inner(inner, resolving_aliases, type_bindings)
            }
            AstType::Ptr { .. } => Type::Ptr,
            AstType::Set { inner, .. } => Type::Set(Box::new(self.resolve_ast_type_inner(
                inner,
                resolving_aliases,
                type_bindings,
            ))),
            AstType::Queue { inner, .. } => Type::Queue(Box::new(self.resolve_ast_type_inner(
                inner,
                resolving_aliases,
                type_bindings,
            ))),
            AstType::Stack { inner, .. } => Type::Stack(Box::new(self.resolve_ast_type_inner(
                inner,
                resolving_aliases,
                type_bindings,
            ))),
            AstType::Deque { inner, .. } => Type::Deque(Box::new(self.resolve_ast_type_inner(
                inner,
                resolving_aliases,
                type_bindings,
            ))),
            AstType::LinkedList { inner, .. } => Type::LinkedList(Box::new(
                self.resolve_ast_type_inner(inner, resolving_aliases, type_bindings),
            )),
            AstType::List { inner, .. } => Type::List(Box::new(self.resolve_ast_type_inner(
                inner,
                resolving_aliases,
                type_bindings,
            ))),
            AstType::Array { inner, size, .. } => Type::Array(
                Box::new(self.resolve_ast_type_inner(inner, resolving_aliases, type_bindings)),
                *size,
            ),
            AstType::Slice { inner, .. } => Type::Slice(Box::new(self.resolve_ast_type_inner(
                inner,
                resolving_aliases,
                type_bindings,
            ))),
            AstType::Chan { inner, .. } => Type::Chan(Box::new(self.resolve_ast_type_inner(
                inner,
                resolving_aliases,
                type_bindings,
            ))),
            AstType::Bytes { .. } => Type::Bytes,
        }
    }

    fn types_match(&self, a: &Type, b: &Type) -> bool {
        if a == b {
            return true;
        }
        match (a, b) {
            (
                Type::Generic(actual_name, actual_args),
                Type::Generic(expected_name, expected_args),
            ) if actual_name == expected_name
                && actual_args.len() == expected_args.len()
                && actual_name.eq_ignore_ascii_case("Result")
                && actual_args.first() == Some(&Type::Void)
                && actual_args
                    .iter()
                    .skip(1)
                    .zip(expected_args.iter().skip(1))
                    .all(|(actual, expected)| self.types_match(actual, expected)) =>
            {
                return true;
            }
            (Type::I32, Type::I64)
            | (Type::I64, Type::I32)
            | (Type::I32, Type::F64)
            | (Type::F64, Type::I32) => return true,
            (Type::Option(actual), Type::Option(expected))
                if **actual == Type::Void || self.types_match(actual, expected) =>
            {
                return true;
            }
            (Type::Error(actual), Type::Error(expected))
                if **actual == Type::Void || self.types_match(actual, expected) =>
            {
                return true;
            }
            (Type::List(actual), Type::Slice(expected))
            | (Type::Slice(actual), Type::List(expected))
                if actual == expected =>
            {
                return true;
            }
            (Type::F32, Type::F64) | (Type::F64, Type::F32) => return true,
            (Type::I8, Type::I16) | (Type::I16, Type::I8) => return true,
            (Type::I8, Type::I32)
            | (Type::I32, Type::I8)
            | (Type::I8, Type::I64)
            | (Type::I64, Type::I8)
            | (Type::I16, Type::I32)
            | (Type::I32, Type::I16)
            | (Type::I16, Type::I64)
            | (Type::I64, Type::I16) => return true,
            // Unsigned ↔ signed of same width
            (Type::U8, Type::I8) | (Type::I8, Type::U8) => return true,
            (Type::U16, Type::I16) | (Type::I16, Type::U16) => return true,
            (Type::U32, Type::I32) | (Type::I32, Type::U32) => return true,
            (Type::U64, Type::I64) | (Type::I64, Type::U64) => return true,
            // Signed ↔ unsigned wider
            (Type::U8, Type::I16) | (Type::I16, Type::U8) => return true,
            (Type::U8, Type::I32) | (Type::I32, Type::U8) => return true,
            (Type::U8, Type::I64) | (Type::I64, Type::U8) => return true,
            (Type::U16, Type::I32) | (Type::I32, Type::U16) => return true,
            (Type::U16, Type::I64) | (Type::I64, Type::U16) => return true,
            (Type::U32, Type::I64) | (Type::I64, Type::U32) => return true,
            // Unsigned ↔ wider unsigned
            (Type::U8, Type::U16) | (Type::U16, Type::U8) => return true,
            (Type::U8, Type::U32) | (Type::U32, Type::U8) => return true,
            (Type::U8, Type::U64) | (Type::U64, Type::U8) => return true,
            (Type::U16, Type::U32) | (Type::U32, Type::U16) => return true,
            (Type::U16, Type::U64) | (Type::U64, Type::U16) => return true,
            (Type::U32, Type::U64) | (Type::U64, Type::U32) => return true,
            // Narrower signed → unsigned (need zero-extend)
            (Type::I8, Type::U16) | (Type::U16, Type::I8) => return true,
            (Type::I8, Type::U32) | (Type::U32, Type::I8) => return true,
            (Type::I8, Type::U64) | (Type::U64, Type::I8) => return true,
            (Type::I16, Type::U32) | (Type::U32, Type::I16) => return true,
            (Type::I16, Type::U64) | (Type::U64, Type::I16) => return true,
            (Type::I32, Type::U64) | (Type::U64, Type::I32) => return true,
            // Collection literal coercion: set{...} → Queue<T>, set{...} → Stack<T>
            (Type::Set(a), Type::Queue(b)) | (Type::Queue(a), Type::Set(b)) if a == b => {
                return true;
            }
            (Type::Set(a), Type::Stack(b)) | (Type::Stack(a), Type::Set(b)) if a == b => {
                return true;
            }
            // List<T> → [T, N] (array) assignment compatibility
            (Type::List(a), Type::Array(b, _)) | (Type::Array(b, _), Type::List(a)) if a == b => {
                return true;
            }
            // Empty array [] matches any [T, N] (zero-init)
            (Type::Array(ia, 0), Type::Array(_, _)) | (Type::Array(_, _), Type::Array(ia, 0))
                if **ia == Type::I32 =>
            {
                return true;
            }
            _ => {}
        }
        false
    }

    fn report_assignment_type_mismatch(&mut self, actual: &Type, expected: &Type, span: Span) {
        let compatible = self.types_match(actual, expected)
            || matches!(expected, Type::Option(inner) if self.types_match(actual, inner));
        if !compatible {
            self.reporter.report(
                Diagnostic::error(
                    ErrorCode::E0001,
                    format!("cannot assign value of type '{actual}' to '{expected}'"),
                )
                .with_span(span),
            );
        }
    }
}

fn bind_struct_type_parameters(
    ast: &AstType,
    actual: &Type,
    parameters: &std::collections::HashSet<&str>,
    bindings: &mut HashMap<String, Type>,
    checker: &TypeChecker,
) -> Option<(String, Type, Type)> {
    fn bind(
        name: &str,
        actual: &Type,
        bindings: &mut HashMap<String, Type>,
        checker: &TypeChecker,
    ) -> Option<(String, Type, Type)> {
        if let Some(previous) = bindings.get(name) {
            (!checker.types_match(previous, actual))
                .then(|| (name.to_string(), previous.clone(), actual.clone()))
        } else {
            bindings.insert(name.to_string(), actual.clone());
            None
        }
    }

    match ast {
        AstType::User { name, .. } if parameters.contains(name.as_str()) => {
            bind(name, actual, bindings, checker)
        }
        AstType::Generic { name, .. } if parameters.contains(name.as_str()) => {
            bind(name, actual, bindings, checker)
        }
        AstType::Optional { inner, .. } => match actual {
            Type::Option(actual) => {
                bind_struct_type_parameters(inner, actual, parameters, bindings, checker)
            }
            _ => None,
        },
        AstType::Error { inner, .. } => match actual {
            Type::Error(actual) => {
                bind_struct_type_parameters(inner, actual, parameters, bindings, checker)
            }
            _ => None,
        },
        AstType::Dict { key, value, .. } => match actual {
            Type::Dict(actual_key, actual_value) => bind_struct_type_parameters(
                key, actual_key, parameters, bindings, checker,
            )
            .or_else(|| {
                bind_struct_type_parameters(value, actual_value, parameters, bindings, checker)
            }),
            _ => None,
        },
        AstType::FnPtr {
            params: ast_params,
            return_,
            ..
        } => match actual {
            Type::Function(actual_fn) if ast_params.len() == actual_fn.params.len() => {
                for (ast_param, actual_param) in ast_params.iter().zip(&actual_fn.params) {
                    if let Some(conflict) = bind_struct_type_parameters(
                        ast_param,
                        actual_param,
                        parameters,
                        bindings,
                        checker,
                    ) {
                        return Some(conflict);
                    }
                }
                bind_struct_type_parameters(
                    return_,
                    &actual_fn.return_,
                    parameters,
                    bindings,
                    checker,
                )
            }
            _ => None,
        },
        AstType::Mutable { inner, .. } | AstType::Borrow { inner, .. } => {
            bind_struct_type_parameters(inner, actual, parameters, bindings, checker)
        }
        AstType::Set { inner, .. } => match actual {
            Type::Set(actual) => {
                bind_struct_type_parameters(inner, actual, parameters, bindings, checker)
            }
            _ => None,
        },
        AstType::Queue { inner, .. } => match actual {
            Type::Queue(actual) => {
                bind_struct_type_parameters(inner, actual, parameters, bindings, checker)
            }
            _ => None,
        },
        AstType::Stack { inner, .. } => match actual {
            Type::Stack(actual) => {
                bind_struct_type_parameters(inner, actual, parameters, bindings, checker)
            }
            _ => None,
        },
        AstType::Deque { inner, .. } => match actual {
            Type::Deque(actual) => {
                bind_struct_type_parameters(inner, actual, parameters, bindings, checker)
            }
            _ => None,
        },
        AstType::LinkedList { inner, .. } => match actual {
            Type::LinkedList(actual) => {
                bind_struct_type_parameters(inner, actual, parameters, bindings, checker)
            }
            _ => None,
        },
        AstType::List { inner, .. } => match actual {
            Type::List(actual) => {
                bind_struct_type_parameters(inner, actual, parameters, bindings, checker)
            }
            _ => None,
        },
        AstType::Array { inner, size, .. } => match actual {
            Type::Array(actual, actual_size) if size == actual_size => {
                bind_struct_type_parameters(inner, actual, parameters, bindings, checker)
            }
            _ => None,
        },
        AstType::Slice { inner, .. } => match actual {
            Type::Slice(actual) => {
                bind_struct_type_parameters(inner, actual, parameters, bindings, checker)
            }
            _ => None,
        },
        AstType::Chan { inner, .. } => match actual {
            Type::Chan(actual) => {
                bind_struct_type_parameters(inner, actual, parameters, bindings, checker)
            }
            _ => None,
        },
        AstType::Generic { name, args, .. } => match (name.as_str(), actual) {
            ("Option", Type::Option(inner)) | ("option", Type::Option(inner)) => {
                args.first().and_then(|arg| {
                    bind_struct_type_parameters(arg, inner, parameters, bindings, checker)
                })
            }
            ("list", Type::List(inner)) | ("List", Type::List(inner)) => {
                args.first().and_then(|arg| {
                    bind_struct_type_parameters(arg, inner, parameters, bindings, checker)
                })
            }
            ("set", Type::Set(inner)) => args.first().and_then(|arg| {
                bind_struct_type_parameters(arg, inner, parameters, bindings, checker)
            }),
            ("queue", Type::Queue(inner)) => args.first().and_then(|arg| {
                bind_struct_type_parameters(arg, inner, parameters, bindings, checker)
            }),
            ("stack", Type::Stack(inner)) => args.first().and_then(|arg| {
                bind_struct_type_parameters(arg, inner, parameters, bindings, checker)
            }),
            ("deque", Type::Deque(inner)) => args.first().and_then(|arg| {
                bind_struct_type_parameters(arg, inner, parameters, bindings, checker)
            }),
            ("linked_list", Type::LinkedList(inner)) => args.first().and_then(|arg| {
                bind_struct_type_parameters(arg, inner, parameters, bindings, checker)
            }),
            ("chan", Type::Chan(inner)) if args.len() == 1 => {
                bind_struct_type_parameters(&args[0], inner, parameters, bindings, checker)
            }
            ("box", Type::Box_(inner)) if args.len() == 1 => {
                bind_struct_type_parameters(&args[0], inner, parameters, bindings, checker)
            }
            ("dict", Type::Dict(actual_key, actual_value)) if args.len() == 2 => {
                bind_struct_type_parameters(&args[0], actual_key, parameters, bindings, checker)
                    .or_else(|| {
                        bind_struct_type_parameters(
                            &args[1],
                            actual_value,
                            parameters,
                            bindings,
                            checker,
                        )
                    })
            }
            ("tuple", Type::Tuple(actual_items)) if args.len() == actual_items.len() => {
                for (arg, actual_item) in args.iter().zip(actual_items) {
                    if let Some(conflict) =
                        bind_struct_type_parameters(arg, actual_item, parameters, bindings, checker)
                    {
                        return Some(conflict);
                    }
                }
                None
            }
            (actual_name, Type::Generic(name, actual_args))
                if actual_name == name && args.len() == actual_args.len() =>
            {
                for (arg, actual_arg) in args.iter().zip(actual_args) {
                    if let Some(conflict) =
                        bind_struct_type_parameters(arg, actual_arg, parameters, bindings, checker)
                    {
                        return Some(conflict);
                    }
                }
                None
            }
            _ => None,
        },
        AstType::User { .. }
        | AstType::Primitive { .. }
        | AstType::Ptr { .. }
        | AstType::Bytes { .. } => None,
    }
}

fn ast_type_mentions_any_user_type(
    ast: &AstType,
    names: &std::collections::HashSet<String>,
) -> bool {
    match ast {
        AstType::User { name, .. } | AstType::Generic { name, .. } if names.contains(name) => true,
        AstType::Generic { args, .. } => args
            .iter()
            .any(|argument| ast_type_mentions_any_user_type(argument, names)),
        AstType::Optional { inner, .. }
        | AstType::Error { inner, .. }
        | AstType::Mutable { inner, .. }
        | AstType::Borrow { inner, .. }
        | AstType::Set { inner, .. }
        | AstType::Queue { inner, .. }
        | AstType::Stack { inner, .. }
        | AstType::Deque { inner, .. }
        | AstType::LinkedList { inner, .. }
        | AstType::List { inner, .. }
        | AstType::Array { inner, .. }
        | AstType::Slice { inner, .. }
        | AstType::Chan { inner, .. } => ast_type_mentions_any_user_type(inner, names),
        AstType::Dict { key, value, .. } => {
            ast_type_mentions_any_user_type(key, names)
                || ast_type_mentions_any_user_type(value, names)
        }
        AstType::FnPtr {
            params, return_, ..
        } => {
            params
                .iter()
                .any(|parameter| ast_type_mentions_any_user_type(parameter, names))
                || ast_type_mentions_any_user_type(return_, names)
        }
        AstType::User { .. }
        | AstType::Primitive { .. }
        | AstType::Ptr { .. }
        | AstType::Bytes { .. } => false,
    }
}

/// Check if a name is a known module namespace for namespaced APIs.
fn is_namespace(name: &str) -> bool {
    matches!(
        name,
        "parallel"
            | "thread"
            | "assert"
            | "json"
            | "math"
            | "str"
            | "tcp"
            | "crypto"
            | "process"
            | "regex"
            | "date_time"
            | "date"
            | "time"
            | "console"
            | "random"
            | "dict"
            | "str_builder"
            | "fs"
            | "set"
            | "file"
    )
}

pub mod tests;
