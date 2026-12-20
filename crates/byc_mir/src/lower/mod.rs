use crate::mir::*;
use byc_core::ast::*;
use std::cell::RefCell;

pub(super) fn abstract_class_as_class(class: &AbstractClassDecl) -> ClassDecl {
    ClassDecl {
        name: class.name.clone(),
        is_final: false,
        type_params: class.type_params.clone(),
        parent: class.parent.clone(),
        contracts: class.contracts.clone(),
        members: class.members.clone(),
        span: class.span,
    }
}

fn field_copy_constructor_fields(class: &ClassDecl) -> Option<Vec<String>> {
    let constructor = class.members.iter().find_map(|member| match member {
        ClassMember::Constructor(constructor) => Some(constructor),
        _ => None,
    })?;
    let fields: Vec<_> = class
        .members
        .iter()
        .filter_map(|member| match member {
            ClassMember::Field(field) => Some(field),
            _ => None,
        })
        .collect();
    if constructor.params.len() != fields.len()
        || constructor.body.statements.len() != fields.len()
        || constructor
            .params
            .iter()
            .zip(&fields)
            .any(|(parameter, field)| {
                parameter.name != field.name
                    // Positional lowering may fill omitted values from field
                    // defaults, so it is equivalent only when constructor and
                    // field defaults are exactly the same AST expression.
                    || parameter.default.as_deref() != field.default.as_deref()
            })
    {
        return None;
    }
    let assigns_own_field = |statement: &Stmt, expected: &str| {
        let Stmt::Expression(expression) = statement else {
            return false;
        };
        let (target, value) = match expression {
            Expr::Assignment {
                target,
                value,
                operator: None,
                ..
            }
            | Expr::Binary {
                left: target,
                right: value,
                operator: BinaryOp::Assign,
                ..
            } => (target, value),
            _ => return false,
        };
        let Expr::PropertyAccess {
            object, property, ..
        } = target.as_ref()
        else {
            return false;
        };
        let Expr::Identifier { name: receiver, .. } = object.as_ref() else {
            return false;
        };
        let Expr::Identifier { name: source, .. } = value.as_ref() else {
            return false;
        };
        receiver == "this" && property == expected && source == expected
    };
    constructor
        .body
        .statements
        .iter()
        .zip(&fields)
        .all(|(statement, field)| assigns_own_field(statement, &field.name))
        .then(|| fields.into_iter().map(|field| field.name.clone()).collect())
}

thread_local! {
    static TYPE_ALIAS_CACHE: RefCell<std::collections::HashMap<String, TypeAlias>> = RefCell::new(std::collections::HashMap::new());
}

pub mod ctx;
pub use self::ctx::*;
pub mod expr;
pub mod function;
pub mod helpers;
use self::helpers::*;
pub mod stmt;
pub mod types;
use self::types::*;

/// Lower a type-checked BYLE program to MIR.
pub struct Lowerer {
    fn_returns: RefCell<std::collections::HashMap<String, MirType>>,
    /// Maps async function name → declared return type (before replacing with i64)
    async_fn_returns: RefCell<std::collections::HashMap<String, MirType>>,
    struct_defs: RefCell<std::collections::HashMap<String, Vec<(String, MirType)>>>,
    class_constructor_map: RefCell<std::collections::HashMap<String, String>>,
    const_values: RefCell<std::collections::HashMap<String, Expr>>,
    /// Method dispatch table: class_name -> (method_name -> mangled_function_name).
    /// Built during lower_program by scanning ClassMember::Method entries.
    /// Used to lower `obj.method(args)` into `Call ClassName::method(obj, args...)`.
    method_table:
        RefCell<std::collections::HashMap<String, std::collections::HashMap<String, String>>>,
    /// Static method mangled names (no `this` param).
    static_methods: RefCell<std::collections::HashSet<String>>,
    /// Maps each class to its optional parent class name, used to walk the
    /// inheritance chain when resolving method calls (polymorphism/override).
    class_parent_map: RefCell<std::collections::HashMap<String, Option<String>>>,
    /// Generic class parent AST types, used to specialize inheritance when a
    /// generic class is instantiated (for example `Child<i32> :: Parent<T>`).
    generic_class_parents: RefCell<std::collections::HashMap<String, Option<AstType>>>,
    /// Concrete generic class arguments recorded at instantiation sites.
    generic_class_type_substitutions:
        RefCell<std::collections::HashMap<String, std::collections::HashMap<String, MirType>>>,
    /// Contract declarations in source order; field 0 of the generated
    /// contract-object layout is the receiver pointer, following fields are
    /// method pointers in this order.
    contract_methods: RefCell<std::collections::HashMap<String, Vec<ContractMethod>>>,
    /// Enum variant index map: enum_name -> (variant_name -> index)
    enum_variants:
        RefCell<std::collections::HashMap<String, std::collections::HashMap<String, usize>>>,
    enum_payload_types: RefCell<std::collections::HashMap<(String, String), Vec<MirType>>>,
    /// Counter for generating unique closure function names.
    closure_counter: RefCell<usize>,
    /// Closure functions generated during lowering.
    closure_functions: RefCell<Vec<MirFunction>>,
    /// Counter for generating unique async wrapper function names.
    async_counter: RefCell<usize>,
    /// Async wrapper functions generated during lowering.
    async_functions: RefCell<Vec<MirFunction>>,
    /// Generic struct templates (structs with type_params).
    generic_struct_templates: RefCell<std::collections::HashMap<String, StructDecl>>,
    /// Generic function templates (functions with type_params).
    generic_function_templates: RefCell<std::collections::HashMap<String, FunctionDecl>>,
    /// Generic class methods keyed by class name, for monomorphization during struct literal lowering.
    generic_class_methods: RefCell<std::collections::HashMap<String, Vec<FunctionDecl>>>,
    /// Generic classes whose constructor consists exactly of positional field
    /// copies; these can lower through generic struct literals without changing
    /// observable constructor behavior.
    generic_positional_class_fields: RefCell<std::collections::HashMap<String, Vec<String>>>,
    /// All function declarations (for default-value resolution at call sites).
    function_decls: RefCell<std::collections::HashMap<String, FunctionDecl>>,
    /// Specialized MIR functions generated by monomorphization.
    specialized_mir_functions: RefCell<Vec<MirFunction>>,
    /// Field defaults: class_name → (field_name → default_expr)
    field_defaults:
        RefCell<std::collections::HashMap<String, std::collections::HashMap<String, Expr>>>,
}

impl Default for Lowerer {
    fn default() -> Self {
        Self::new()
    }
}

impl Lowerer {
    pub fn new() -> Self {
        Self {
            fn_returns: RefCell::new(std::collections::HashMap::new()),
            async_fn_returns: RefCell::new(std::collections::HashMap::new()),
            struct_defs: RefCell::new(std::collections::HashMap::new()),
            class_constructor_map: RefCell::new(std::collections::HashMap::new()),
            const_values: RefCell::new(std::collections::HashMap::new()),
            method_table: RefCell::new(std::collections::HashMap::new()),
            static_methods: RefCell::new(std::collections::HashSet::new()),
            class_parent_map: RefCell::new(std::collections::HashMap::new()),
            generic_class_parents: RefCell::new(std::collections::HashMap::new()),
            generic_class_type_substitutions: RefCell::new(std::collections::HashMap::new()),
            contract_methods: RefCell::new(std::collections::HashMap::new()),
            enum_variants: RefCell::new(std::collections::HashMap::new()),
            enum_payload_types: RefCell::new(std::collections::HashMap::new()),
            closure_counter: RefCell::new(0),
            closure_functions: RefCell::new(Vec::new()),
            async_counter: RefCell::new(0),
            async_functions: RefCell::new(Vec::new()),
            generic_struct_templates: RefCell::new(std::collections::HashMap::new()),
            generic_function_templates: RefCell::new(std::collections::HashMap::new()),
            generic_class_methods: RefCell::new(std::collections::HashMap::new()),
            generic_positional_class_fields: RefCell::new(std::collections::HashMap::new()),
            function_decls: RefCell::new(std::collections::HashMap::new()),
            specialized_mir_functions: RefCell::new(Vec::new()),
            field_defaults: RefCell::new(std::collections::HashMap::new()),
        }
    }
    /// Lower a program to a MirModule.
    pub fn lower_program(&self, program: &Program) -> MirModule {
        // The parser synthesizes a zero-argument constructor for a class with
        // no fields. For a fieldless derived class, the language permits the
        // inherited constructor to be called through the derived type; make
        // that forwarding explicit in the lowering AST so its ABI matches the
        // constructor selected by semantic checking.
        let mut normalized_program = program.clone();
        let parent_constructors: std::collections::HashMap<_, _> = program
            .declarations
            .iter()
            .filter_map(|declaration| match declaration {
                Decl::Class(class) => class.members.iter().find_map(|member| match member {
                    ClassMember::Constructor(constructor) => {
                        Some((class.name.clone(), constructor.clone()))
                    }
                    _ => None,
                }),
                _ => None,
            })
            .collect();
        for declaration in &mut normalized_program.declarations {
            let Decl::Class(class) = declaration else {
                continue;
            };
            let Some((parent_name, _)) = class.parent.as_ref().and_then(AstType::nominal_base)
            else {
                continue;
            };
            if class
                .members
                .iter()
                .any(|member| matches!(member, ClassMember::Field(_)))
            {
                continue;
            }
            let Some(parent_constructor) = parent_constructors.get(parent_name) else {
                continue;
            };
            let Some(constructor) = class.members.iter_mut().find_map(|member| match member {
                ClassMember::Constructor(constructor)
                    if constructor.params.is_empty()
                        && constructor.span.start == class.span.start =>
                {
                    Some(constructor)
                }
                _ => None,
            }) else {
                continue;
            };
            constructor.params = parent_constructor.params.clone();
            let arguments = constructor
                .params
                .iter()
                .map(|parameter| Expr::Identifier {
                    name: parameter.name.clone(),
                    span: parameter.span,
                })
                .collect();
            constructor.body = Block {
                statements: vec![Stmt::Expression(Expr::FunctionCall {
                    target: Box::new(Expr::Identifier {
                        name: "__byle_super__".into(),
                        span: constructor.span,
                    }),
                    arguments,
                    type_args: Vec::new(),
                    span: constructor.span,
                })],
                span: constructor.span,
            };
        }
        let program = &normalized_program;
        // Pre-scan type alias definitions — must happen before function pre-scans
        // so that ast_type_to_mir can resolve alias names during fn_returns population.
        TYPE_ALIAS_CACHE.with(|cache| {
            let mut aliases = cache.borrow_mut();
            aliases.clear();
            for decl in &program.declarations {
                if let Decl::TypeAlias(t) = decl {
                    aliases.insert(t.name.clone(), t.clone());
                }
            }
        });

        // Pre-scan struct declarations to build struct definition map
        // Two-pass: first register all struct/class names, then resolve field types
        // with the complete map so nested struct references work.
        // Generic structs (those with type_params) are stored as templates for later
        // monomorphization and skipped from normal struct_defs registration.
        {
            let mut struct_defs = self.struct_defs.borrow_mut();
            let mut generic_templates = self.generic_struct_templates.borrow_mut();
            struct_defs.clear();
            generic_templates.clear();
            self.contract_methods.borrow_mut().clear();
            // Pass 1: insert all names with empty field lists
            for decl in &program.declarations {
                if let Decl::Contract(contract) = decl {
                    struct_defs.insert(contract.name.clone(), vec![]);
                    self.contract_methods
                        .borrow_mut()
                        .insert(contract.name.clone(), contract.methods.clone());
                }
                if let Decl::Struct(s) = decl {
                    if !s.type_params.is_empty() {
                        generic_templates.insert(s.name.clone(), s.clone());
                    } else {
                        struct_defs.insert(s.name.clone(), vec![]);
                    }
                }
                let class = match decl {
                    Decl::Class(class) => Some(class.clone()),
                    Decl::AbstractClass(class) => Some(abstract_class_as_class(class)),
                    _ => None,
                };
                if let Some(c) = class {
                    if !c.type_params.is_empty() {
                        // Generic class — store as struct template
                        generic_templates.insert(
                            c.name.clone(),
                            StructDecl {
                                name: c.name.clone(),
                                type_params: c.type_params.clone(),
                                fields: c
                                    .members
                                    .iter()
                                    .filter_map(|m| {
                                        if let ClassMember::Field(f) = m {
                                            Some(f.clone())
                                        } else {
                                            None
                                        }
                                    })
                                    .collect(),
                                span: c.span,
                            },
                        );
                    } else {
                        struct_defs.insert(c.name.clone(), vec![]);
                    }
                }
                if let Decl::Enum(e) = decl {
                    struct_defs.insert(e.name.clone(), vec![]);
                }
            }
            // Pass 2: resolve field types with full struct_defs map
            for decl in &program.declarations {
                if let Decl::Contract(contract) = decl {
                    let mut fields =
                        vec![("data".to_string(), MirType::Ptr(Box::new(MirType::Void)))];
                    fields.extend(
                        contract.methods.iter().map(|method| {
                            (method.name.clone(), MirType::Ptr(Box::new(MirType::I8)))
                        }),
                    );
                    struct_defs.insert(contract.name.clone(), fields);
                }
                if let Decl::Struct(s) = decl {
                    if !s.type_params.is_empty() {
                        continue; // Generic struct — skip, monomorphized on use
                    }
                    let fields: Vec<(String, MirType)> = s
                        .fields
                        .iter()
                        .map(|f| {
                            (
                                f.name.clone(),
                                ast_type_to_mir(&f.type_, Some(&struct_defs)),
                            )
                        })
                        .collect();
                    struct_defs.insert(s.name.clone(), fields);
                }
                let class = match decl {
                    Decl::Class(class) => Some(class.clone()),
                    Decl::AbstractClass(class) => Some(abstract_class_as_class(class)),
                    _ => None,
                };
                if let Some(c) = class {
                    if !c.type_params.is_empty() {
                        continue; // Generic class — monomorphized on use
                    }
                    let fields = Self::collect_class_fields(&c, program, &struct_defs);
                    struct_defs.insert(c.name.clone(), fields);
                }
                if let Decl::Enum(e) = decl {
                    let max_payloads = e
                        .variants
                        .iter()
                        .map(|variant| variant.payload.len())
                        .max()
                        .unwrap_or(0);
                    let mut fields = vec![("disc".to_string(), MirType::I32)];
                    fields.extend(
                        (0..max_payloads).map(|index| (format!("payload_{index}"), MirType::I64)),
                    );
                    struct_defs.insert(e.name.clone(), fields);
                }
            }
            // Materialize concrete generic parent layouts for non-generic
            // derived classes. Their fields are part of the child's physical
            // layout, even when the generic parent is never constructed by
            // itself in the source program.
            for declaration in &program.declarations {
                let child = match declaration {
                    Decl::Class(class) => Some(class.clone()),
                    Decl::AbstractClass(class) => Some(abstract_class_as_class(class)),
                    _ => None,
                };
                let Some(child) = child.filter(|class| class.type_params.is_empty()) else {
                    continue;
                };
                let Some((parent_name, parent_args)) =
                    child.parent.as_ref().and_then(AstType::nominal_base)
                else {
                    continue;
                };
                if parent_args.is_empty() {
                    continue;
                }
                let parent =
                    program
                        .declarations
                        .iter()
                        .find_map(|declaration| match declaration {
                            Decl::Class(class) if class.name == parent_name => Some(class.clone()),
                            Decl::AbstractClass(class) if class.name == parent_name => {
                                Some(abstract_class_as_class(class))
                            }
                            _ => None,
                        });
                let Some(parent) =
                    parent.filter(|parent| parent.type_params.len() == parent_args.len())
                else {
                    continue;
                };
                let concrete_args: Vec<_> = parent_args
                    .iter()
                    .map(|argument| ast_type_to_mir(argument, Some(&struct_defs)))
                    .collect();
                let substitutions: std::collections::HashMap<String, MirType> = parent
                    .type_params
                    .iter()
                    .zip(concrete_args.iter().cloned())
                    .map(|(parameter, argument)| (parameter.name.clone(), argument))
                    .collect();
                let concrete_name = make_concrete_name(parent_name, &concrete_args);
                let concrete_fields = Self::collect_class_fields_with_substitution(
                    &parent,
                    program,
                    &struct_defs,
                    &substitutions,
                );
                struct_defs.insert(concrete_name, concrete_fields);
            }
            // Register tuple return types in struct_defs
            for decl in &program.declarations {
                if let Decl::Function(f) = decl
                    && let Some(ref rt) = f.return_type
                    && let AstType::Generic { name, args, .. } = rt
                    && name == "tuple"
                {
                    let field_types: Vec<(String, MirType)> = args
                        .iter()
                        .enumerate()
                        .map(|(i, el)| (format!("_{}", i), ast_type_to_mir(el, Some(&struct_defs))))
                        .collect();
                    let type_suffix: String = args
                        .iter()
                        .map(|a| match a {
                            AstType::Primitive { name, .. } => name.clone(),
                            _ => "x".to_string(),
                        })
                        .collect();
                    let struct_name = format!("_tuple_{}_{}", field_types.len(), type_suffix);
                    struct_defs
                        .entry(struct_name)
                        .or_insert_with(|| field_types);
                }
            }
            // Register built-in TypeInfo struct for type introspection
            struct_defs
                .entry("TypeInfo".to_string())
                .or_insert_with(|| {
                    vec![
                        ("name".to_string(), MirType::Str),
                        ("kind".to_string(), MirType::Str),
                        ("size".to_string(), MirType::I32),
                    ]
                });
        }

        // Populate field defaults for classes
        {
            fn collect_defaults(
                class: &ClassDecl,
                program: &Program,
                visited: &mut std::collections::HashSet<String>,
            ) -> std::collections::HashMap<String, Expr> {
                if !visited.insert(class.name.clone()) {
                    return std::collections::HashMap::new();
                }
                let mut defaults = class
                    .parent
                    .as_ref()
                    .and_then(AstType::nominal_base)
                    .and_then(|(parent_name, _)| {
                        program.declarations.iter().find_map(|decl| match decl {
                            Decl::Class(parent) if parent.name == parent_name => {
                                Some(collect_defaults(parent, program, visited))
                            }
                            Decl::AbstractClass(parent) if parent.name == parent_name => {
                                let parent = abstract_class_as_class(parent);
                                Some(collect_defaults(&parent, program, visited))
                            }
                            _ => None,
                        })
                    })
                    .unwrap_or_default();
                for member in &class.members {
                    if let ClassMember::Field(field) = member
                        && let Some(default) = &field.default
                    {
                        defaults.insert(field.name.clone(), (**default).clone());
                    }
                }
                defaults
            }

            let mut fds = self.field_defaults.borrow_mut();
            fds.clear();
            for decl in &program.declarations {
                let class = match decl {
                    Decl::Class(class) => Some(class.clone()),
                    Decl::AbstractClass(class) => Some(abstract_class_as_class(class)),
                    _ => None,
                };
                if let Some(c) = class {
                    if !c.type_params.is_empty() {
                        continue;
                    }
                    let defaults =
                        collect_defaults(&c, program, &mut std::collections::HashSet::new());
                    fds.insert(c.name.clone(), defaults);
                }
            }
        }

        // Pre-scan module-level constants and immutable variables
        {
            let mut cv = self.const_values.borrow_mut();
            cv.clear();
            for decl in &program.declarations {
                match decl {
                    Decl::Constant(c) => {
                        cv.insert(c.name.clone(), *c.value.clone());
                    }
                    Decl::Variable(v)
                        // Immutable module-level variables are inlined like
                        // constants — their value never changes at runtime
                        if !v.is_mutable => {
                            cv.insert(v.name.clone(), *v.value.clone());
                        }
                    _ => {}
                }
            }
        }

        // Pre-scan enum variant indices
        {
            let mut pending_payload_types = Vec::new();
            let mut ev = self.enum_variants.borrow_mut();
            ev.clear();
            for decl in &program.declarations {
                if let Decl::Enum(e) = decl {
                    let mut variant_map = std::collections::HashMap::new();
                    for (idx, variant) in e.variants.iter().enumerate() {
                        variant_map.insert(variant.name.clone(), idx);
                        pending_payload_types.push((
                            e.name.clone(),
                            variant.name.clone(),
                            variant.payload.clone(),
                        ));
                    }
                    ev.insert(e.name.clone(), variant_map);
                }
            }
            // Register built-in Result enum (used by ok(v)/error(e) patterns)
            let mut result_variants = std::collections::HashMap::new();
            result_variants.insert("Ok".to_string(), 0);
            result_variants.insert("Err".to_string(), 1);
            ev.insert("Result".to_string(), result_variants);
            // Register built-in Option enum (used by some(v)/none patterns)
            let mut option_variants = std::collections::HashMap::new();
            option_variants.insert("None".to_string(), 0);
            option_variants.insert("Some".to_string(), 1);
            ev.insert("Option".to_string(), option_variants);
            // Also register Result in struct_defs so ast_type_to_mir can find its fields
            let mut struct_defs = self.struct_defs.borrow_mut();
            if !struct_defs.contains_key("Result") {
                struct_defs.insert(
                    "Result".to_string(),
                    vec![
                        ("disc".to_string(), MirType::I32),
                        ("payload".to_string(), MirType::I64),
                    ],
                );
            }
            drop(struct_defs);
            let struct_defs = self.struct_defs.borrow();
            let mut payload_types = self.enum_payload_types.borrow_mut();
            payload_types.clear();
            for (enum_name, variant_name, ast_types) in pending_payload_types {
                payload_types.insert(
                    (enum_name, variant_name),
                    ast_types
                        .iter()
                        .map(|ty| ast_type_to_mir(ty, Some(&struct_defs)))
                        .collect(),
                );
            }
        }

        // Pre-scan function declarations and class constructors to build a return-type map.
        // Generic functions (those with type_params) are stored as templates and
        // monomorphized lazily when concrete call sites are encountered.
        {
            let mut fn_returns = self.fn_returns.borrow_mut();
            let mut cc_map = self.class_constructor_map.borrow_mut();
            let mut method_table = self.method_table.borrow_mut();
            let mut class_parent_map = self.class_parent_map.borrow_mut();
            let mut generic_fn_templates = self.generic_function_templates.borrow_mut();
            let mut generic_class_methods = self.generic_class_methods.borrow_mut();
            let mut generic_positional_fields = self.generic_positional_class_fields.borrow_mut();
            self.function_decls.borrow_mut().clear();
            fn_returns.clear();
            cc_map.clear();
            method_table.clear();
            class_parent_map.clear();
            self.generic_class_parents.borrow_mut().clear();
            self.generic_class_type_substitutions.borrow_mut().clear();
            generic_fn_templates.clear();
            generic_class_methods.clear();
            generic_positional_fields.clear();
            for decl in &program.declarations {
                if let Decl::Function(f) = decl {
                    if !f.type_params.is_empty() {
                        // Generic function — store as template for lazy monomorphization
                        generic_fn_templates.insert(f.name.clone(), f.clone());
                        continue;
                    }
                    let struct_defs = self.struct_defs.borrow().clone();
                    let declared_ret = f
                        .return_type
                        .as_ref()
                        .map(|rt| ast_type_to_mir(rt, Some(&struct_defs)))
                        .unwrap_or(MirType::Void);
                    if f.is_async {
                        // async functions store the declared return type separately
                        self.async_fn_returns
                            .borrow_mut()
                            .insert(f.name.clone(), declared_ret);
                        // The actual call returns a task handle (i64)
                        fn_returns.insert(f.name.clone(), MirType::I64);
                    } else {
                        fn_returns.insert(f.name.clone(), declared_ret);
                    }
                    self.function_decls
                        .borrow_mut()
                        .insert(f.name.clone(), f.clone());
                }
                let class = match decl {
                    Decl::Class(class) => Some(class.clone()),
                    Decl::AbstractClass(class) => Some(abstract_class_as_class(class)),
                    _ => None,
                };
                if let Some(c) = class {
                    self.generic_class_parents
                        .borrow_mut()
                        .insert(c.name.clone(), c.parent.clone());
                    let concrete_parent =
                        c.parent
                            .as_ref()
                            .and_then(AstType::nominal_base)
                            .map(|(name, args)| {
                                if c.type_params.is_empty() && !args.is_empty() {
                                    let struct_defs = self.struct_defs.borrow();
                                    let concrete_args: Vec<_> = args
                                        .iter()
                                        .map(|argument| {
                                            ast_type_to_mir(argument, Some(&struct_defs))
                                        })
                                        .collect();
                                    make_concrete_name(name, &concrete_args)
                                } else {
                                    name.to_string()
                                }
                            });
                    class_parent_map.insert(c.name.clone(), concrete_parent);
                    if !c.type_params.is_empty() {
                        // Generic class — store methods as templates for lazy monomorphization
                        let mut class_methods = Vec::new();
                        for member in &c.members {
                            match member {
                                ClassMember::Method(method) => {
                                    let template_name = format!("{}::{}", c.name, method.name);
                                    generic_fn_templates.insert(template_name, method.clone());
                                    class_methods.push(method.clone());
                                }
                                ClassMember::Constructor(constructor) => {
                                    let constructor_name = format!("{}::__byle_ctor", c.name);
                                    self.function_decls.borrow_mut().insert(
                                        constructor_name.clone(),
                                        FunctionDecl {
                                            name: constructor_name,
                                            type_params: Vec::new(),
                                            params: constructor.params.clone(),
                                            return_type: None,
                                            is_async: false,
                                            is_const: false,
                                            is_static: false,
                                            is_abstract: false,
                                            is_extern: false,
                                            is_test: false,
                                            is_bench: false,
                                            visibility: Visibility::Public,
                                            body: Some(constructor.body.clone()),
                                            span: constructor.span,
                                        },
                                    );
                                }
                                _ => {}
                            }
                        }
                        generic_class_methods.insert(c.name.clone(), class_methods);
                        if let Some(fields) = field_copy_constructor_fields(&c) {
                            generic_positional_fields.insert(c.name.clone(), fields);
                        }
                    }
                    if c.members
                        .iter()
                        .any(|m| matches!(m, ClassMember::Constructor(_)))
                    {
                        for constructor in c.members.iter().filter_map(|member| match member {
                            ClassMember::Constructor(constructor) => Some(constructor),
                            _ => None,
                        }) {
                            let name = format!("{}::__byle_ctor", c.name);
                            self.function_decls
                                .borrow_mut()
                                .entry(name.clone())
                                .or_insert_with(|| FunctionDecl {
                                    name,
                                    type_params: Vec::new(),
                                    params: constructor.params.clone(),
                                    return_type: None,
                                    is_async: false,
                                    is_const: false,
                                    is_static: false,
                                    is_abstract: false,
                                    is_extern: false,
                                    is_test: false,
                                    is_bench: false,
                                    visibility: Visibility::Public,
                                    body: Some(constructor.body.clone()),
                                    span: constructor.span,
                                });
                        }
                        cc_map.insert(c.name.clone(), format!("{}::__byle_ctor", c.name));
                        for member in &c.members {
                            if let ClassMember::Constructor(_ctor) = member {
                                let defs = self.struct_defs.borrow();
                                let fields = defs.get(&c.name).cloned().unwrap_or_default();
                                fn_returns.insert(
                                    format!("{}::__byle_ctor", c.name),
                                    MirType::Struct(c.name.clone(), fields),
                                );
                            }
                        }
                    } else {
                        // No explicit constructor — auto-register a default one
                        cc_map.insert(c.name.clone(), format!("{}::__byle_ctor", c.name));
                        let defs = self.struct_defs.borrow();
                        let fields = defs.get(&c.name).cloned().unwrap_or_default();
                        fn_returns.insert(
                            format!("{}::__byle_ctor", c.name),
                            MirType::Struct(c.name.clone(), fields),
                        );
                    }
                    // Build method dispatch table for this class.
                    // Each method `fn foo()` inside `class C` becomes a free function
                    // named `C::foo` that takes `this: C` as its first parameter.
                    let mut methods: std::collections::HashMap<String, String> =
                        std::collections::HashMap::new();
                    let mut static_set = self.static_methods.borrow_mut();
                    for member in &c.members {
                        if let ClassMember::Method(m) = member {
                            let mangled = format!("{}::{}", c.name, m.name);
                            if !m.type_params.is_empty() {
                                generic_fn_templates.insert(mangled.clone(), m.clone());
                            }
                            methods.insert(m.name.clone(), mangled.clone());
                            let mut method_decl = m.clone();
                            method_decl.name = mangled.clone();
                            self.function_decls
                                .borrow_mut()
                                .entry(mangled.clone())
                                .or_insert(method_decl);
                            if m.is_static {
                                static_set.insert(mangled.clone());
                            }
                            let defs = self.struct_defs.borrow();
                            let ret_type = m
                                .return_type
                                .as_ref()
                                .map(|rt| ast_type_to_mir(rt, Some(&defs)))
                                .unwrap_or(MirType::Void);
                            fn_returns.insert(mangled, ret_type);
                        }
                        if let ClassMember::Property(p) = member {
                            let defs = self.struct_defs.borrow();
                            let prop_type = ast_type_to_mir(&p.type_, Some(&defs));
                            if p.getter.is_some() {
                                let mangled = format!("{}::get_{}", c.name, p.name);
                                methods.insert(format!("get_{}", p.name), mangled.clone());
                                fn_returns.insert(mangled, prop_type.clone());
                            }
                            if p.setter.is_some() {
                                let mangled = format!("{}::set_{}", c.name, p.name);
                                methods.insert(format!("set_{}", p.name), mangled.clone());
                                fn_returns.insert(mangled, MirType::Void);
                            }
                        }
                    }
                    if !methods.is_empty() {
                        method_table.insert(c.name.clone(), methods);
                    }
                }
            }
        }
        // A non-generic class can name a concrete instance of a generic base
        // (`class TextChild :: Child<str>`). Seed the base substitutions from
        // that declaration before specializing its constructor and methods.
        // Inferring them from fields is insufficient when the child declares
        // no fields of its own.
        let concrete_generic_parents: Vec<_> = program
            .declarations
            .iter()
            .filter_map(|declaration| match declaration {
                Decl::Class(class) => Some((&class.type_params, &class.parent)),
                Decl::AbstractClass(class) => Some((&class.type_params, &class.parent)),
                _ => None,
            })
            .filter(|(type_params, _)| type_params.is_empty())
            .filter_map(|(_, parent)| {
                let parent = parent.as_ref()?;
                let (parent_name, parent_args) = parent.nominal_base()?;
                if parent_args.is_empty() {
                    return None;
                }
                let template = self
                    .generic_struct_templates
                    .borrow()
                    .get(parent_name)
                    .cloned()?;
                if template.type_params.len() != parent_args.len() {
                    return None;
                }
                let struct_defs = self.struct_defs.borrow().clone();
                let substitutions: std::collections::HashMap<String, MirType> = template
                    .type_params
                    .iter()
                    .zip(parent_args)
                    .map(|(parameter, argument)| {
                        (
                            parameter.name.clone(),
                            ast_type_to_mir(argument, Some(&struct_defs)),
                        )
                    })
                    .collect();
                let concrete_args: Vec<_> = template
                    .type_params
                    .iter()
                    .filter_map(|parameter| substitutions.get(&parameter.name).cloned())
                    .collect();
                Some((
                    make_concrete_name(parent_name, &concrete_args),
                    parent_name.to_string(),
                    substitutions,
                ))
            })
            .collect();
        for (concrete_parent, base_name, substitutions) in concrete_generic_parents {
            self.generic_class_type_substitutions
                .borrow_mut()
                .insert(concrete_parent.clone(), substitutions.clone());
            let fields = self.collect_generic_class_instance_fields(
                &base_name,
                &substitutions,
                &mut std::collections::HashSet::new(),
            );
            self.struct_defs
                .borrow_mut()
                .insert(concrete_parent.clone(), fields);
            self.configure_generic_class_parent(&concrete_parent, &base_name);
            self.ensure_generic_class_methods(&concrete_parent);
        }

        let mut module = MirModule::new();

        // Collect any closure functions generated during previous lower_program calls
        {
            let cf = self.closure_functions.borrow();
            for func in cf.iter() {
                module.functions.push(func.clone());
            }
        }

        // Abstract classes cannot be instantiated, but their concrete methods
        // still participate in inherited dispatch from concrete subclasses.
        for decl in &program.declarations {
            if let Decl::AbstractClass(class) = decl {
                if !class.type_params.is_empty() {
                    continue; // Generic abstract methods are specialized lazily.
                }
                for member in &class.members {
                    if let ClassMember::Method(method) = member
                        && method.type_params.is_empty()
                        && method.body.is_some()
                        && let Some(func) = self.lower_method(method, &class.name)
                    {
                        module.functions.push(func);
                    }
                }
            }
        }

        for decl in &program.declarations {
            match decl {
                Decl::Function(f) => {
                    if !f.type_params.is_empty() {
                        continue; // Generic functions are monomorphized lazily
                    }
                    if let Some(func) = self.lower_function(f) {
                        module.functions.push(func);
                    }
                }
                Decl::Class(c) => {
                    if !c.type_params.is_empty() {
                        continue; // Generic class — monomorphized lazily
                    }
                    for member in &c.members {
                        if let ClassMember::Method(m) = member
                            && m.type_params.is_empty()
                            && let Some(func) = self.lower_method(m, &c.name)
                        {
                            module.functions.push(func);
                        }
                        if let ClassMember::Property(p) = member {
                            // Generate getter method: Class::get_prop(this) -> PropType
                            if let Some(getter_body) = &p.getter {
                                let getter_fn = FunctionDecl {
                                    name: format!("get_{}", p.name),
                                    type_params: vec![],
                                    params: vec![Parameter {
                                        name: "this".into(),
                                        type_: AstType::User {
                                            name: c.name.clone(),
                                            span: p.span,
                                        },
                                        default: None,
                                        variadic: false,
                                        mode: ParamMode::Move,
                                        span: p.span,
                                    }],
                                    return_type: Some(p.type_.clone()),
                                    is_async: false,
                                    is_const: false,
                                    is_static: false,
                                    is_abstract: false,
                                    is_extern: false,
                                    is_test: false,
                                    is_bench: false,
                                    visibility: Visibility::Public,
                                    body: Some(getter_body.clone()),
                                    span: p.span,
                                };
                                if let Some(func) = self.lower_method(&getter_fn, &c.name) {
                                    module.functions.push(func);
                                }
                            }
                            // Generate setter method: Class::set_prop(this, value) -> void
                            if let Some((set_param, setter_body)) = &p.setter {
                                let void_type = AstType::Primitive {
                                    name: "void".into(),
                                    span: p.span,
                                };
                                let setter_fn = FunctionDecl {
                                    name: format!("set_{}", p.name),
                                    type_params: vec![],
                                    params: vec![
                                        Parameter {
                                            name: "this".into(),
                                            type_: AstType::User {
                                                name: c.name.clone(),
                                                span: p.span,
                                            },
                                            default: None,
                                            variadic: false,
                                            mode: ParamMode::Move,
                                            span: p.span,
                                        },
                                        Parameter {
                                            name: set_param.clone(),
                                            type_: p.type_.clone(),
                                            default: None,
                                            variadic: false,
                                            mode: ParamMode::Move,
                                            span: p.span,
                                        },
                                    ],
                                    return_type: Some(void_type),
                                    is_async: false,
                                    is_const: false,
                                    is_static: false,
                                    is_abstract: false,
                                    is_extern: false,
                                    is_test: false,
                                    is_bench: false,
                                    visibility: Visibility::Public,
                                    body: Some(setter_body.clone()),
                                    span: p.span,
                                };
                                if let Some(func) = self.lower_method(&setter_fn, &c.name) {
                                    module.functions.push(func);
                                }
                            }
                        }
                        if let ClassMember::Constructor(ctor) = member {
                            let initializer = FunctionDecl {
                                name: "__byle_init".into(),
                                type_params: Vec::new(),
                                params: ctor.params.clone(),
                                return_type: None,
                                is_async: false,
                                is_const: false,
                                is_static: false,
                                is_abstract: false,
                                is_extern: false,
                                is_test: false,
                                is_bench: false,
                                visibility: Visibility::Private,
                                body: Some(ctor.body.clone()),
                                span: ctor.span,
                            };
                            if let Some(initializer) = self.lower_method(&initializer, &c.name) {
                                module.functions.push(initializer);
                            }

                            let mut mir_func = MirFunction::new(format!("{}::__byle_ctor", c.name));
                            {
                                let defs = self.struct_defs.borrow();
                                mir_func.params = ctor
                                    .params
                                    .iter()
                                    .map(|p| ast_type_to_mir(&p.type_, Some(&defs)))
                                    .collect();
                                mir_func.param_modes = ctor.params.iter().map(|p| p.mode).collect();
                                mir_func.return_type = if let Some(fields) = defs.get(&c.name) {
                                    MirType::Struct(c.name.clone(), fields.clone())
                                } else {
                                    MirType::Struct(c.name.clone(), vec![])
                                };
                            }
                            let mut ctx = LowerCtx::new();
                            ctx.struct_defs = self.struct_defs.borrow().clone();
                            ctx.current_method_name = Some("__byle_ctor".into());
                            // Allocate `this` local for the struct being constructed
                            // so that constructor body can use `this.field = value` syntax.
                            let this_type = if let Some(fields) = ctx.struct_defs.get(&c.name) {
                                MirType::Struct(c.name.clone(), fields.clone())
                            } else {
                                MirType::Struct(c.name.clone(), vec![])
                            };
                            let this_local = ctx.alloc_local("this", this_type.clone());
                            ctx.locals.insert("this".to_string(), this_local);
                            ctx.locals.insert("self".to_string(), this_local);
                            // Bind constructor params to locals
                            for (i, param) in ctor.params.iter().enumerate() {
                                let local = ctx.alloc_local(
                                    &param.name,
                                    ast_type_to_mir(&param.type_, Some(&ctx.struct_defs)),
                                );
                                ctx.current_block.insts.push(MirInst::Store {
                                    dest: local,
                                    value: MirValue::Param(i),
                                });
                                ctx.locals.insert(param.name.clone(), local);
                            }
                            ctx = self.lower_parent_initializer(ctx, &c.name, &ctor.body);
                            let last_is_tail = match ctor.body.statements.last() {
                                Some(Stmt::Expression(e)) => {
                                    !matches!(e, Expr::Assignment { .. })
                                        && !matches!(e, Expr::FunctionCall { target, .. }
                                            if matches!(target.as_ref(), Expr::Identifier { name, .. } if name == "__byle_super__"))
                                }
                                _ => false,
                            };
                            let tail_is_field_assign =
                                ctor.body.statements.last().is_some_and(|s| {
                                    if let Stmt::Expression(e) = s {
                                        match e {
                                            Expr::Assignment { target, .. } => {
                                                if let Expr::PropertyAccess { object, .. } =
                                                    target.as_ref()
                                                    && let Expr::Identifier { name, .. } =
                                                        object.as_ref()
                                                {
                                                    return name == "this";
                                                }
                                            }
                                            Expr::Binary {
                                                left,
                                                operator: BinaryOp::Assign,
                                                ..
                                            } => {
                                                if let Expr::PropertyAccess { object, .. } =
                                                    left.as_ref()
                                                    && let Expr::Identifier { name, .. } =
                                                        object.as_ref()
                                                {
                                                    return name == "this";
                                                }
                                            }
                                            _ => {}
                                        }
                                    }
                                    false
                                });
                            for stmt in &ctor.body.statements {
                                if matches!(
                                    stmt,
                                    Stmt::Expression(Expr::FunctionCall { target, .. })
                                        if matches!(target.as_ref(), Expr::Identifier { name, .. } if name == "__byle_super__")
                                ) {
                                    continue;
                                }
                                ctx = self.lower_stmt(ctx, stmt);
                            }
                            if ctx.current_block.terminator == MirTerminator::Unreachable {
                                if last_is_tail && !tail_is_field_assign {
                                    // Return the tail expression value (e.g., StructLiteral)
                                    let val_local = ctx.next_local - 1;
                                    ctx.emit_return(MirValue::Local(val_local));
                                } else {
                                    // Load struct value from alloca before returning
                                    // (MirValue::Local(this_local) is a pointer, but return type is Struct)
                                    let val_local = ctx.alloc_local("_retval", this_type.clone());
                                    ctx.current_block.insts.push(MirInst::Load {
                                        dest: val_local,
                                        src: this_local,
                                    });
                                    ctx.emit_return(MirValue::Local(val_local));
                                }
                            }
                            mir_func.local_count = ctx.next_local;
                            mir_func.basic_blocks = ctx.blocks;
                            module.functions.push(mir_func);
                        }
                    }
                }
                _ => {}
            }
        }

        // Collect closure functions generated during this lower_program call
        {
            let cf = self.closure_functions.borrow();
            for func in cf.iter() {
                if !module.functions.iter().any(|f| f.name == func.name) {
                    module.functions.push(func.clone());
                }
            }
        }

        // Collect async wrapper functions
        {
            let af = self.async_functions.borrow();
            for func in af.iter() {
                if !module.functions.iter().any(|f| f.name == func.name) {
                    module.functions.push(func.clone());
                }
            }
        }

        // Collect specialized monomorphized functions
        {
            let sf = self.specialized_mir_functions.borrow();
            for func in sf.iter() {
                if !module.functions.iter().any(|f| f.name == func.name) {
                    module.functions.push(func.clone());
                }
            }
        }

        // Generate implicit main() if no explicit main function exists
        if !module
            .functions
            .iter()
            .any(|f| f.name == "main" || f.name == "byle_main")
        {
            let mut main_stmts: Vec<Stmt> = Vec::new();
            let pg_span = program.span;
            for decl in &program.declarations {
                match decl {
                    Decl::Variable(v) => {
                        main_stmts.push(Stmt::Variable(v.clone()));
                    }
                    Decl::Expression(e) => {
                        main_stmts.push(Stmt::Expression(e.clone()));
                    }
                    _ => {}
                }
            }
            main_stmts.push(Stmt::Return(Some(Box::new(Expr::Literal {
                value: Literal::Integer(0),
                span: pg_span,
            }))));
            let int_type = AstType::Primitive {
                name: "i32".into(),
                span: pg_span,
            };
            let main_fn = FunctionDecl {
                name: "main".into(),
                type_params: vec![],
                params: vec![],
                return_type: Some(int_type),
                is_async: false,
                is_const: false,
                is_static: false,
                is_abstract: false,
                is_extern: false,
                is_test: false,
                is_bench: false,
                visibility: Visibility::Public,
                body: Some(Block {
                    statements: main_stmts,
                    span: pg_span,
                }),
                span: pg_span,
            };
            if let Some(mir_main) = self.lower_function(&main_fn) {
                module.functions.push(mir_main);
                // Collect closures generated during implicit main lowering
                let cf2 = self.closure_functions.borrow();
                for func in cf2.iter() {
                    if !module.functions.iter().any(|f| f.name == func.name) {
                        module.functions.push(func.clone());
                    }
                }
            }
        }

        module.links = program.links.clone();
        {
            let struct_defs = self.struct_defs.borrow();
            module.aggregate_names = program
                .declarations
                .iter()
                .filter_map(|decl| match decl {
                    Decl::Struct(decl) => Some(decl.name.clone()),
                    Decl::Class(decl) => Some(decl.name.clone()),
                    Decl::AbstractClass(decl) => Some(decl.name.clone()),
                    _ => None,
                })
                .collect();
            // Include concrete generic instantiations registered during lowering.
            let aggregate_bases = module.aggregate_names.clone();
            module.aggregate_names.extend(
                struct_defs
                    .keys()
                    .filter(|name| {
                        name.starts_with("_tuple_")
                            || aggregate_bases
                                .iter()
                                .any(|base| name.starts_with(&format!("{base}__")))
                    })
                    .cloned(),
            );
            module.aggregate_names.sort();
            module.aggregate_names.dedup();
            module.enum_defs = program
                .declarations
                .iter()
                .filter_map(|decl| {
                    let Decl::Enum(enum_decl) = decl else {
                        return None;
                    };
                    Some(MirEnumDef {
                        name: enum_decl.name.clone(),
                        variants: enum_decl
                            .variants
                            .iter()
                            .map(|variant| MirEnumVariant {
                                name: variant.name.clone(),
                                payload: variant
                                    .payload
                                    .iter()
                                    .map(|ty| ast_type_to_mir(ty, Some(&struct_defs)))
                                    .collect(),
                            })
                            .collect(),
                    })
                })
                .collect();
        }
        module
    }
}
