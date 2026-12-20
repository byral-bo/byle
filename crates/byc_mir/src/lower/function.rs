use super::*;

fn is_ref_param(p: &Parameter) -> bool {
    p.mode == ParamMode::MutableBorrow
        || matches!(&p.type_, AstType::Borrow { .. } | AstType::Mutable { .. })
}

/// User structs/classes/enums are passed by POINTER by the backend ABI, so the
/// callee must bind them as `Ptr(Struct)` locals (like `this` / `^T` params) —
/// binding them by value type-puns the pointer bits as the struct value.
/// Option/Result keep by-value semantics (payload conventions).
fn is_ptr_struct_param(base: &MirType) -> bool {
    matches!(base, MirType::Struct(n, _) if !n.starts_with("Option__") && !n.starts_with("Result"))
}

fn positional_constructor_fields(constructor: &FunctionDecl) -> Option<Vec<String>> {
    if constructor.body.as_ref()?.statements.len() != constructor.params.len() {
        return None;
    }
    constructor
        .body
        .as_ref()?
        .statements
        .iter()
        .zip(&constructor.params)
        .map(|(statement, parameter)| {
            let Stmt::Expression(Expr::Assignment {
                target,
                value,
                operator: None,
                ..
            }) = statement
            else {
                return None;
            };
            let Expr::PropertyAccess {
                object, property, ..
            } = target.as_ref()
            else {
                return None;
            };
            let Expr::Identifier { name: receiver, .. } = object.as_ref() else {
                return None;
            };
            let Expr::Identifier { name: source, .. } = value.as_ref() else {
                return None;
            };
            (receiver == "this" && source == &parameter.name).then(|| property.clone())
        })
        .collect()
}

impl super::Lowerer {
    pub(crate) fn lower_parent_initializer(
        &self,
        mut ctx: LowerCtx,
        class_name: &str,
        body: &Block,
    ) -> LowerCtx {
        let Some(parent_name) = self
            .class_parent_map
            .borrow()
            .get(class_name)
            .cloned()
            .flatten()
        else {
            return ctx;
        };
        let constructor = self
            .function_decls
            .borrow()
            .get(&format!("{parent_name}::__byle_ctor"))
            .cloned();
        let Some(constructor) = constructor else {
            return ctx;
        };
        let explicit_super_args = body.statements.iter().find_map(|statement| {
            let Stmt::Expression(Expr::FunctionCall {
                target, arguments, ..
            }) = statement
            else {
                return None;
            };
            matches!(target.as_ref(), Expr::Identifier { name, .. } if name == "__byle_super__")
                .then_some(arguments.as_slice())
        });
        if explicit_super_args.is_none()
            && constructor
                .params
                .iter()
                .any(|parameter| parameter.default.is_none())
        {
            // The semantic checker reports a missing required super call.
            return ctx;
        }

        // A positional field-copy parent constructor has no behavior beyond
        // assigning its parameters. Lower those assignments directly into the
        // child storage so owned values transfer into their final fields once.
        if let Some(fields) = positional_constructor_fields(&constructor) {
            let supplied = explicit_super_args.unwrap_or(&[]);
            let mut values = Vec::with_capacity(constructor.params.len());
            for (index, parameter) in constructor.params.iter().enumerate() {
                let value = if let Some(argument) = supplied.get(index) {
                    ctx = self.lower_expr(ctx, argument);
                    ctx.next_local - 1
                } else if let Some(default) = &parameter.default {
                    let mut saved_bindings = Vec::new();
                    for (prior, value) in constructor.params[..index].iter().zip(&values) {
                        let MirValue::Local(local) = value else {
                            continue;
                        };
                        let previous = ctx.locals.insert(prior.name.clone(), *local);
                        saved_bindings.push((prior.name.clone(), previous));
                    }
                    ctx = self.lower_expr(ctx, default);
                    let value = ctx.next_local - 1;
                    for (name, previous) in saved_bindings.into_iter().rev() {
                        if let Some(local) = previous {
                            ctx.locals.insert(name, local);
                        } else {
                            ctx.locals.remove(&name);
                        }
                    }
                    value
                } else {
                    return ctx;
                };
                values.push(MirValue::Local(value));
            }

            let mut saved_bindings = Vec::new();
            for (parameter, value) in constructor.params.iter().zip(&values) {
                let MirValue::Local(local) = value else {
                    continue;
                };
                let previous = ctx.locals.insert(parameter.name.clone(), *local);
                saved_bindings.push((parameter.name.clone(), previous));
            }
            for (field, parameter) in fields.into_iter().zip(&constructor.params) {
                let statement = Stmt::Expression(Expr::Assignment {
                    target: Box::new(Expr::PropertyAccess {
                        object: Box::new(Expr::Identifier {
                            name: "this".into(),
                            span: constructor.span,
                        }),
                        property: field,
                        span: constructor.span,
                    }),
                    operator: None,
                    value: Box::new(Expr::Identifier {
                        name: parameter.name.clone(),
                        span: constructor.span,
                    }),
                    span: constructor.span,
                });
                ctx = self.lower_stmt(ctx, &statement);
            }
            for (name, previous) in saved_bindings.into_iter().rev() {
                if let Some(local) = previous {
                    ctx.locals.insert(name, local);
                } else {
                    ctx.locals.remove(&name);
                }
            }
            return ctx;
        }

        let Some(&this_local) = ctx.locals.get("this") else {
            return ctx;
        };
        let this_type = ctx
            .local_types
            .get(&this_local)
            .cloned()
            .unwrap_or(MirType::I8);
        let this_arg = if matches!(this_type, MirType::Ptr(_)) {
            this_local
        } else {
            let pointer =
                ctx.alloc_local("_parent_this", MirType::Ptr(Box::new(this_type.clone())));
            ctx.current_block.insts.push(MirInst::AddressOf {
                dest: pointer,
                local_id: this_local,
            });
            pointer
        };
        let supplied = explicit_super_args.unwrap_or(&[]);
        let mut args = Vec::with_capacity(constructor.params.len());
        for argument in supplied {
            ctx = self.lower_expr(ctx, argument);
            args.push(MirValue::Local(ctx.next_local - 1));
        }
        for (index, parameter) in constructor.params.iter().enumerate().skip(args.len()) {
            let Some(default) = &parameter.default else {
                return ctx;
            };
            let mut saved_bindings = Vec::new();
            for (prior, value) in constructor.params[..index].iter().zip(&args) {
                let MirValue::Local(local) = value else {
                    continue;
                };
                let previous = ctx.locals.insert(prior.name.clone(), *local);
                saved_bindings.push((prior.name.clone(), previous));
            }
            ctx = self.lower_expr(ctx, default);
            args.push(MirValue::Local(ctx.next_local - 1));
            for (name, previous) in saved_bindings.into_iter().rev() {
                if let Some(local) = previous {
                    ctx.locals.insert(name, local);
                } else {
                    ctx.locals.remove(&name);
                }
            }
        }
        ctx.current_block.insts.push(MirInst::Call {
            dest: None,
            name: format!("{parent_name}::__byle_init"),
            args: {
                let mut parent_args = vec![MirValue::Local(this_arg)];
                parent_args.extend(args);
                parent_args
            },
        });
        ctx
    }

    pub(crate) fn collect_class_fields(
        c: &ClassDecl,
        program: &Program,
        struct_defs: &std::collections::HashMap<String, Vec<(String, MirType)>>,
    ) -> Vec<(String, MirType)> {
        Self::collect_class_fields_with_substitution(
            c,
            program,
            struct_defs,
            &std::collections::HashMap::new(),
        )
    }

    pub(crate) fn collect_class_fields_with_substitution(
        c: &ClassDecl,
        program: &Program,
        struct_defs: &std::collections::HashMap<String, Vec<(String, MirType)>>,
        substitutions: &std::collections::HashMap<String, MirType>,
    ) -> Vec<(String, MirType)> {
        let mut fields = Vec::new();
        if let Some((parent_name, parent_args)) = c.parent.as_ref().and_then(AstType::nominal_base)
        {
            if parent_args.is_empty()
                && let Some(parent_fields) = struct_defs.get(parent_name).filter(|f| !f.is_empty())
            {
                fields.extend(parent_fields.clone());
            } else {
                for decl in &program.declarations {
                    let parent_class = match decl {
                        Decl::Class(parent) if parent.name == parent_name => Some(parent.clone()),
                        Decl::AbstractClass(parent) if parent.name == parent_name => {
                            Some(super::abstract_class_as_class(parent))
                        }
                        _ => None,
                    };
                    if let Some(parent) = parent_class {
                        let parent_substitutions: std::collections::HashMap<String, MirType> =
                            parent
                                .type_params
                                .iter()
                                .zip(parent_args)
                                .map(|(parameter, argument)| {
                                    (
                                        parameter.name.clone(),
                                        ast_type_to_mir_with_subst(
                                            argument,
                                            Some(struct_defs),
                                            substitutions,
                                        ),
                                    )
                                })
                                .collect();
                        fields.extend(Self::collect_class_fields_with_substitution(
                            &parent,
                            program,
                            struct_defs,
                            &parent_substitutions,
                        ));
                        break;
                    }
                }
            }
        }
        for m in &c.members {
            if let ClassMember::Field(f) = m {
                let lowered = (
                    f.name.clone(),
                    ast_type_to_mir_with_subst(&f.type_, Some(struct_defs), substitutions),
                );
                if let Some(inherited) = fields.iter_mut().find(|(name, _)| name == &f.name) {
                    *inherited = lowered;
                } else {
                    fields.push(lowered);
                }
            }
        }
        fields
    }

    /// Walk a class's inheritance chain to resolve a method call.  Returns the
    /// mangled `Class::method` name of the most-derived class that declares the
    /// method (or None if no ancestor declares it).  This is what gives us
    /// polymorphism: subclasses override inherited methods by simply shadowing
    /// the entry in `method_table`.
    pub(crate) fn lookup_method_in_chain(
        &self,
        class_name: &str,
        method_name: &str,
        method_table: &std::collections::HashMap<String, std::collections::HashMap<String, String>>,
        parent_map: &std::collections::HashMap<String, Option<String>>,
    ) -> Option<String> {
        let mut current = class_name.to_string();
        loop {
            if let Some(methods) = method_table.get(&current)
                && let Some(mangled) = methods.get(method_name)
            {
                return Some(mangled.clone());
            }
            match parent_map.get(&current) {
                Some(Some(parent)) => current = parent.clone(),
                _ => break,
            }
        }
        None
    }

    /// Lower an `async fn` declaration. Generates two MIR functions:
    ///   1. `_async_body_{name}` — the actual body (returns i64)
    ///   2. `{name}` — the wrapper that spawns and returns the task handle
    pub(crate) fn lower_async_fn(&self, f: &FunctionDecl, body: &Block) -> Option<MirFunction> {
        let struct_defs = self.struct_defs.borrow().clone();
        let body_fn_name = format!("_async_body_{}", f.name);
        let real_params: Vec<&Parameter> = f
            .params
            .iter()
            .filter(|p| !(p.name == "this" || p.name == "self"))
            .collect();
        let param_count = real_params.len();

        // The semantic checker rejects this case. Keep the lowerer defensive:
        // the runtime ABI accepts one i64 argument, so emitting a wrapper here
        // would silently discard every async argument after the first.
        if param_count > 1 {
            return None;
        }

        // === 1. Generate the async body function ===
        let mut body_func = MirFunction::new(&body_fn_name);
        body_func.params = vec![MirType::I64]; // receives the single argument as i64
        body_func.return_type = MirType::I64;

        let mut cctx = LowerCtx::new();
        cctx.struct_defs = struct_defs.clone();

        if param_count == 1 {
            // Single param: pass value directly as i64
            let ptype = ast_type_to_mir(&real_params[0].type_, Some(&struct_defs));
            let raw_val = cctx.alloc_local("_arg0", ptype.clone());
            cctx.current_block.insts.push(MirInst::Store {
                dest: raw_val,
                value: MirValue::Param(0),
            });
            if ptype != MirType::I64 {
                let cast_local = cctx.alloc_local(&real_params[0].name, ptype.clone());
                cctx.current_block.insts.push(MirInst::Cast {
                    dest: cast_local,
                    value: MirValue::Local(raw_val),
                    to_type: ptype,
                });
                cctx.locals.insert(real_params[0].name.clone(), cast_local);
            } else {
                cctx.locals.insert(real_params[0].name.clone(), raw_val);
            }
        }

        // Lower the body statements
        let last_is_tail = match body.statements.last() {
            Some(Stmt::Expression(e)) => {
                !matches!(e, Expr::Assignment { .. })
                    && !matches!(e, Expr::FunctionCall { target, .. }
                        if matches!(target.as_ref(), Expr::Identifier { name, .. } if name == "__byle_super__"))
            }
            _ => false,
        };
        let stmt_count = body.statements.len();
        for (i, stmt) in body.statements.iter().enumerate() {
            if i + 1 == stmt_count
                && let Stmt::If(_) = stmt
            {
                cctx.tail_if_as_return = true;
            }
            cctx = self.lower_stmt(cctx, stmt);
        }

        // Emit return — widen tail value to i64
        if cctx.current_block.terminator == MirTerminator::Unreachable {
            let tail_local = if last_is_tail {
                cctx.next_local.checked_sub(1)
            } else {
                None
            };
            if let Some(val_local) = tail_local {
                let val_type = cctx
                    .local_types
                    .get(&val_local)
                    .cloned()
                    .unwrap_or(MirType::I32);
                if val_type != MirType::I64 {
                    let widened = cctx.alloc_local("_aw", MirType::I64);
                    cctx.current_block.insts.push(MirInst::Cast {
                        dest: widened,
                        value: MirValue::Local(val_local),
                        to_type: MirType::I64,
                    });
                    cctx.emit_return(MirValue::Local(widened));
                } else {
                    cctx.emit_return(MirValue::Local(val_local));
                }
            } else {
                cctx.emit_return(MirValue::Constant(MirConstant::I64(0)));
            }
        }
        body_func.local_count = cctx.next_local;
        body_func.basic_blocks = cctx.blocks;
        self.async_functions.borrow_mut().push(body_func);

        // === 2. Generate the wrapper function (returns i64 task handle) ===
        let mut wrapper = MirFunction::new(&f.name);
        wrapper.params = f
            .params
            .iter()
            .map(|p| ast_type_to_mir(&p.type_, Some(&struct_defs)))
            .collect();
        wrapper.return_type = MirType::I64;

        let mut ctx = LowerCtx::new();
        ctx.struct_defs = struct_defs;

        // Bind wrapper params to locals (same as regular function lowering)
        for (i, param) in f.params.iter().enumerate() {
            let ptype = ast_type_to_mir(&param.type_, Some(&ctx.struct_defs));
            let local = ctx.alloc_local(&param.name, ptype);
            ctx.current_block.insts.push(MirInst::Store {
                dest: local,
                value: MirValue::Param(i),
            });
            ctx.locals.insert(param.name.clone(), local);
        }

        let dest = ctx.alloc_local("_async_h", MirType::I64);
        // Zero-argument functions pass the ABI's sentinel value; a single
        // argument is widened to the runtime's i64 callback ABI.
        let arg_val = if param_count == 1 {
            let pname = &real_params[0].name;
            if let Some(&local) = ctx.locals.get(pname) {
                let ptype = ast_type_to_mir(&real_params[0].type_, Some(&ctx.struct_defs));
                if ptype != MirType::I64 {
                    let widened = ctx.alloc_local("_pw", MirType::I64);
                    ctx.current_block.insts.push(MirInst::Cast {
                        dest: widened,
                        value: MirValue::Local(local),
                        to_type: MirType::I64,
                    });
                    MirValue::Local(widened)
                } else {
                    MirValue::Local(local)
                }
            } else {
                MirValue::Constant(MirConstant::I64(0))
            }
        } else {
            MirValue::Constant(MirConstant::I64(0))
        };
        ctx.current_block.insts.push(MirInst::AsyncSpawn {
            dest,
            function_name: body_fn_name,
            arg: arg_val,
        });
        ctx.emit_return(MirValue::Local(dest));
        wrapper.local_count = ctx.next_local;
        wrapper.basic_blocks = ctx.blocks;

        Some(wrapper)
    }

    pub(crate) fn lower_function(&self, f: &FunctionDecl) -> Option<MirFunction> {
        let body = f.body.as_ref()?;
        // Handle async fn: generate body + wrapper that spawns on thread pool
        if f.is_async {
            return self.lower_async_fn(f, body);
        }
        // Pre-register Option types in struct_defs for all params
        {
            let mut struct_defs = self.struct_defs.borrow_mut();
            for p in &f.params {
                register_option_type(&p.type_, &mut struct_defs);
            }
            if let Some(rt) = &f.return_type {
                register_option_type(rt, &mut struct_defs);
            }
        }
        let struct_defs = self.struct_defs.borrow().clone();
        let mut mir_func = MirFunction::new(&f.name);
        mir_func.params = f
            .params
            .iter()
            .map(|p| {
                let base = if p.variadic {
                    MirType::List(Box::new(ast_type_to_mir(&p.type_, Some(&struct_defs))))
                } else {
                    ast_type_to_mir(&p.type_, Some(&struct_defs))
                };
                if is_ref_param(p) || is_ptr_struct_param(&base) {
                    MirType::Ptr(Box::new(base))
                } else {
                    base
                }
            })
            .collect();
        mir_func.param_modes = f.params.iter().map(|p| p.mode).collect();
        mir_func.return_type = f
            .return_type
            .as_ref()
            .map(|rt| ast_type_to_mir(rt, Some(&struct_defs)))
            .unwrap_or(MirType::Void);
        let is_fallible = f.return_type.as_ref().is_some_and(|rt| {
            matches!(rt, AstType::Error { .. })
                || matches!(rt, AstType::Generic { name, .. } if name == "Result")
        });
        mir_func.is_fallible = is_fallible;
        mir_func.is_const = f.is_const;

        let mut ctx = LowerCtx::new();
        ctx.struct_defs = self.struct_defs.borrow().clone();
        ctx.is_fallible = is_fallible;
        ctx.return_type = mir_func.return_type.clone();

        // Allocate and store params
        for (i, param) in f.params.iter().enumerate() {
            let ptype = if param.variadic {
                MirType::List(Box::new(ast_type_to_mir(
                    &param.type_,
                    Some(&ctx.struct_defs),
                )))
            } else {
                ast_type_to_mir(&param.type_, Some(&ctx.struct_defs))
            };
            let is_ref = is_ref_param(param) || is_ptr_struct_param(&ptype);
            let local_type = if is_ref {
                MirType::Ptr(Box::new(ptype.clone()))
            } else {
                ptype
            };
            let local = ctx.alloc_local(&param.name, local_type);
            if is_ref {
                ctx.ref_param_locals.insert(local);
            }
            ctx.current_block.insts.push(MirInst::Store {
                dest: local,
                value: MirValue::Param(i),
            });
            ctx.locals.insert(param.name.clone(), local);
        }

        // Lower body statements
        let last_is_tail = match body.statements.last() {
            Some(Stmt::Expression(e)) => {
                !matches!(e, Expr::Assignment { .. })
                    && !matches!(e, Expr::FunctionCall { target, .. }
                        if matches!(target.as_ref(), Expr::Identifier { name, .. } if name == "__byle_super__"))
            }
            _ => false,
        };
        let last_is_if_tail = matches!(body.statements.last(), Some(Stmt::If(_)));
        let last_is_match_tail = matches!(body.statements.last(), Some(Stmt::Match(_)));
        let stmt_count = body.statements.len();
        let tail_match_result = if last_is_match_tail && mir_func.return_type != MirType::Void {
            let result_local = ctx.alloc_local("_match_res", mir_func.return_type.clone());
            Some(result_local)
        } else {
            None
        };
        for (i, stmt) in body.statements.iter().enumerate() {
            // Only the TAIL match produces the function result — mid-function
            // statement matches must not write into (or fall through into)
            // the tail match's result local.
            ctx.match_result_local = if i + 1 == stmt_count {
                tail_match_result
            } else {
                None
            };
            if i + 1 == stmt_count && last_is_if_tail {
                ctx.tail_if_as_return = true;
            }
            ctx = self.lower_stmt(ctx, stmt);
        }

        // Default terminator: return void or tail expression value
        if ctx.current_block.terminator == MirTerminator::Unreachable {
            // Save tail value BEFORE deferred expressions (deferred may add more locals)
            let tail_local = if last_is_tail {
                // The tail expression's result is the last local before deferred

                ctx.next_local.checked_sub(1)
            } else {
                None
            };
            // Emit deferred calls in reverse LIFO order before implicit return
            let deferred = std::mem::take(&mut ctx.deferred_exprs);
            for expr in deferred.iter().rev() {
                ctx = self.lower_expr(ctx, expr);
            }
            if let Some(val_local) = tail_local {
                // If the tail expression is a void call (e.g., print()), return Void
                let is_void = ctx
                    .local_types
                    .get(&val_local)
                    .is_some_and(|t| *t == MirType::Void);
                if is_void {
                    ctx.emit_return(MirValue::Constant(MirConstant::Void));
                } else {
                    ctx.emit_return(MirValue::Local(val_local));
                    // Infer return type from the tail expression when no explicit type given
                    if mir_func.return_type == MirType::Void
                        && let Some(actual_type) = ctx.local_types.get(&val_local)
                    {
                        mir_func.return_type = actual_type.clone();
                    }
                }
            } else if last_is_match_tail {
                if let Some(result_local) = ctx.match_result_local {
                    let result_type = ctx
                        .local_types
                        .get(&result_local)
                        .cloned()
                        .unwrap_or(MirType::I32);
                    let load = ctx.alloc_local("_match_res_val", result_type);
                    ctx.current_block.insts.push(MirInst::Load {
                        dest: load,
                        src: result_local,
                    });
                    ctx.emit_return(MirValue::Local(load));
                } else {
                    ctx.emit_return(MirValue::Constant(MirConstant::Void));
                }
            } else if !last_is_if_tail {
                ctx.emit_return(MirValue::Constant(MirConstant::Void));
            }
        }

        for _b in &ctx.blocks {}
        mir_func.basic_blocks = ctx.blocks;
        mir_func.local_count = ctx.next_local;
        Some(mir_func)
    }

    pub(crate) fn collect_generic_class_instance_fields(
        &self,
        class_name: &str,
        substitutions: &std::collections::HashMap<String, MirType>,
        visiting: &mut std::collections::HashSet<String>,
    ) -> Vec<(String, MirType)> {
        if !visiting.insert(class_name.to_string()) {
            return Vec::new();
        }
        let template = self
            .generic_struct_templates
            .borrow()
            .get(class_name)
            .cloned();
        let Some(template) = template else {
            return self
                .struct_defs
                .borrow()
                .get(class_name)
                .cloned()
                .unwrap_or_default();
        };
        let parent = self
            .generic_class_parents
            .borrow()
            .get(class_name)
            .cloned()
            .flatten();
        let mut fields = Vec::new();
        if let Some((parent_name, parent_args)) = parent.as_ref().and_then(AstType::nominal_base) {
            if parent_args.is_empty() {
                fields.extend(
                    self.struct_defs
                        .borrow()
                        .get(parent_name)
                        .cloned()
                        .unwrap_or_default(),
                );
            } else if let Some(parent_template) = self
                .generic_struct_templates
                .borrow()
                .get(parent_name)
                .cloned()
                .filter(|parent| parent.type_params.len() == parent_args.len())
            {
                let struct_defs = self.struct_defs.borrow().clone();
                let parent_substitutions: std::collections::HashMap<String, MirType> =
                    parent_template
                        .type_params
                        .iter()
                        .zip(parent_args)
                        .map(|(parameter, argument)| {
                            (
                                parameter.name.clone(),
                                ast_type_to_mir_with_subst(
                                    argument,
                                    Some(&struct_defs),
                                    substitutions,
                                ),
                            )
                        })
                        .collect();
                fields.extend(self.collect_generic_class_instance_fields(
                    parent_name,
                    &parent_substitutions,
                    visiting,
                ));
            }
        }
        let struct_defs = self.struct_defs.borrow().clone();
        for field in &template.fields {
            let specialized = (
                field.name.clone(),
                ast_type_to_mir_with_subst(&field.type_, Some(&struct_defs), substitutions),
            );
            if let Some(inherited) = fields.iter_mut().find(|(name, _)| name == &specialized.0) {
                *inherited = specialized;
            } else {
                fields.push(specialized);
            }
        }
        visiting.remove(class_name);
        fields
    }

    pub(crate) fn configure_generic_class_parent(&self, concrete_name: &str, base_name: &str) {
        let substitutions = self
            .generic_class_type_substitutions
            .borrow()
            .get(concrete_name)
            .cloned()
            .unwrap_or_default();
        let parent = self
            .generic_class_parents
            .borrow()
            .get(base_name)
            .cloned()
            .flatten();
        let Some((parent_name, parent_args)) = parent.as_ref().and_then(AstType::nominal_base)
        else {
            self.class_parent_map
                .borrow_mut()
                .insert(concrete_name.to_string(), None);
            return;
        };
        if parent_args.is_empty() {
            self.class_parent_map
                .borrow_mut()
                .insert(concrete_name.to_string(), Some(parent_name.to_string()));
            return;
        }
        let struct_defs = self.struct_defs.borrow().clone();
        let parent_template = self
            .generic_struct_templates
            .borrow()
            .get(parent_name)
            .cloned();
        let Some(parent_template) =
            parent_template.filter(|template| template.type_params.len() == parent_args.len())
        else {
            return;
        };
        let parent_substitutions: std::collections::HashMap<String, MirType> = parent_template
            .type_params
            .iter()
            .zip(parent_args)
            .map(|(parameter, argument)| {
                (
                    parameter.name.clone(),
                    ast_type_to_mir_with_subst(argument, Some(&struct_defs), &substitutions),
                )
            })
            .collect();
        let concrete_parent_args: Vec<_> = parent_template
            .type_params
            .iter()
            .filter_map(|parameter| parent_substitutions.get(&parameter.name).cloned())
            .collect();
        let concrete_parent_name = make_concrete_name(parent_name, &concrete_parent_args);
        let parent_fields = self.collect_generic_class_instance_fields(
            parent_name,
            &parent_substitutions,
            &mut std::collections::HashSet::new(),
        );
        self.struct_defs
            .borrow_mut()
            .insert(concrete_parent_name.clone(), parent_fields);
        self.generic_class_type_substitutions
            .borrow_mut()
            .insert(concrete_parent_name.clone(), parent_substitutions);
        self.class_parent_map.borrow_mut().insert(
            concrete_name.to_string(),
            Some(concrete_parent_name.clone()),
        );
        self.ensure_generic_class_methods(&concrete_parent_name);
    }

    /// Ensure all methods of a concrete generic class are monomorphized and registered.
    /// `concrete_name` is like "Box__i32" — extract base, look up generic templates,
    /// monomorphize each method, and register in method_table.
    pub(crate) fn ensure_generic_class_methods(&self, concrete_name: &str) {
        // Extract base name: "Box__i32" → "Box"
        let base_name = match concrete_name.split("__").next() {
            Some(n) if n != concrete_name => n.to_string(),
            _ => return,
        };
        // Check if already monomorphized (method_table already has concrete_name)
        if self.method_table.borrow().contains_key(concrete_name) {
            return;
        }
        // Look up class methods from generic_class_methods
        let class_methods;
        let generic_templates;
        let struct_tpl;
        {
            let cm = self.generic_class_methods.borrow();
            class_methods = cm.get(&base_name).cloned().unwrap_or_default();
            generic_templates = self.generic_function_templates.borrow().clone();
            let st = self.generic_struct_templates.borrow();
            struct_tpl = st.get(&base_name).cloned();
        }
        if struct_tpl.is_none() {
            return;
        }
        let tpl = struct_tpl.unwrap();
        // Reconstruct concrete fields from struct_defs
        let concrete_fields = self
            .struct_defs
            .borrow()
            .get(concrete_name)
            .cloned()
            .unwrap_or_default();
        // Infer type substitution from field types
        let mut type_subst = self
            .generic_class_type_substitutions
            .borrow()
            .get(concrete_name)
            .cloned()
            .unwrap_or_default();
        for tf in &tpl.fields {
            if let Some(concrete_field) = concrete_fields.iter().find(|(n, _)| *n == tf.name) {
                // Check if template field type matches a type param name
                if let AstType::User { name, .. } = &tf.type_
                    && tpl.type_params.iter().any(|tp| tp.name == *name)
                {
                    type_subst
                        .entry(name.clone())
                        .or_insert_with(|| concrete_field.1.clone());
                }
            }
        }
        let mut full_type_subst = type_subst.clone();
        full_type_subst.insert(
            base_name.clone(),
            MirType::Struct(concrete_name.to_string(), concrete_fields.clone()),
        );

        self.generic_class_type_substitutions
            .borrow_mut()
            .insert(concrete_name.to_string(), type_subst.clone());
        self.configure_generic_class_parent(concrete_name, &base_name);
        let methods_to_register: Vec<_> = class_methods
            .iter()
            .map(|method| {
                (
                    method.name.clone(),
                    format!("{concrete_name}::{}", method.name),
                )
            })
            .collect();
        {
            let mut table = self.method_table.borrow_mut();
            let entry = table.entry(concrete_name.to_string()).or_default();
            for (method_name, specialized_name) in &methods_to_register {
                entry.insert(method_name.clone(), specialized_name.clone());
            }
        }

        // A derived class initializer resolves its parent constructor through
        // function_decls. Register the concrete signature and lower a matching
        // specialized initializer so `super(...)` has a real MIR target.
        let generic_constructor_name = format!("{base_name}::__byle_ctor");
        let generic_constructor = self
            .function_decls
            .borrow()
            .get(&generic_constructor_name)
            .cloned();
        if let Some(constructor) = generic_constructor {
            let specialized_constructor =
                clone_and_specialize_function(&constructor, &full_type_subst);
            let concrete_constructor_name = format!("{concrete_name}::__byle_ctor");
            self.function_decls
                .borrow_mut()
                .insert(concrete_constructor_name, specialized_constructor.clone());

            let mut initializer = specialized_constructor;
            initializer.name = "__byle_init".into();
            let initializer_name = format!("{concrete_name}::__byle_init");
            let already_lowered = self
                .specialized_mir_functions
                .borrow()
                .iter()
                .any(|function| function.name == initializer_name);
            if !already_lowered
                && let Some(function) = self.lower_method(&initializer, concrete_name)
            {
                self.specialized_mir_functions.borrow_mut().push(function);
            }
        }

        // For each method, monomorphize and register
        for method in &class_methods {
            let template_name = format!("{}::{}", base_name, method.name);
            let template = match generic_templates.get(&template_name) {
                Some(t) => t,
                None => continue,
            };
            let specialized_name = format!("{}::{}", concrete_name, method.name);
            let mut specialized_decl = clone_and_specialize_function(template, &full_type_subst);
            specialized_decl.name = method.name.clone(); // lower_method prepends class_name::
            if !method.type_params.is_empty() {
                // Substitute the enclosing class parameters now, then retain
                // the method parameters for call-site specialization.
                self.generic_function_templates
                    .borrow_mut()
                    .insert(specialized_name.clone(), specialized_decl);
                self.method_table
                    .borrow_mut()
                    .entry(concrete_name.to_string())
                    .or_default()
                    .insert(method.name.clone(), specialized_name);
                continue;
            }
            // Pre-register generic struct types in signature
            {
                let generic_struct_tpls = self.generic_struct_templates.borrow();
                let mut struct_defs = self.struct_defs.borrow_mut();
                if let Some(rt) = &template.return_type {
                    pre_register_generic_type(
                        rt,
                        &type_subst,
                        &generic_struct_tpls,
                        &mut struct_defs,
                    );
                }
                for p in &template.params {
                    pre_register_generic_type(
                        &p.type_,
                        &type_subst,
                        &generic_struct_tpls,
                        &mut struct_defs,
                    );
                }
            }
            // Compute and register return type
            let struct_defs = self.struct_defs.borrow();
            let ret_type = template
                .return_type
                .as_ref()
                .map(|rt| ast_type_to_mir_with_subst(rt, Some(&struct_defs), &type_subst))
                .unwrap_or(MirType::Void);
            drop(struct_defs);
            self.fn_returns
                .borrow_mut()
                .insert(specialized_name.clone(), ret_type);
            // Lower the specialized method
            if let Some(mir_func) = self.lower_method(&specialized_decl, concrete_name) {
                self.specialized_mir_functions.borrow_mut().push(mir_func);
            }
        }
        self.method_table
            .borrow_mut()
            .entry(concrete_name.to_string())
            .or_default();
    }

    /// Specialize and lower a generic class constructor for one concrete class
    /// instantiation. The constructor owns the temporary `this` allocation and
    /// returns the completed aggregate, matching the regular constructor ABI.
    pub(crate) fn lower_generic_class_constructor(
        &self,
        constructor: &Constructor,
        concrete_name: &str,
        type_subst: &std::collections::HashMap<String, MirType>,
    ) -> Option<MirFunction> {
        let template = FunctionDecl {
            name: "__generic_constructor_template".into(),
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
        };
        let specialized = clone_and_specialize_function(&template, type_subst);
        let struct_defs = self.struct_defs.borrow().clone();
        let concrete_fields = struct_defs.get(concrete_name)?.clone();
        let this_type = MirType::Struct(concrete_name.to_owned(), concrete_fields);
        let mut function = MirFunction::new(format!("{concrete_name}::__byle_ctor"));
        function.params = specialized
            .params
            .iter()
            .map(|param| ast_type_to_mir(&param.type_, Some(&struct_defs)))
            .collect();
        function.param_modes = specialized.params.iter().map(|param| param.mode).collect();
        function.return_type = this_type.clone();

        let mut ctx = LowerCtx::new();
        ctx.struct_defs = struct_defs;
        ctx.current_method_name = Some("__byle_ctor".into());
        let this_local = ctx.alloc_local("this", this_type.clone());
        ctx.locals.insert("this".into(), this_local);
        ctx.locals.insert("self".into(), this_local);
        for (index, param) in specialized.params.iter().enumerate() {
            let local_type = ast_type_to_mir(&param.type_, Some(&ctx.struct_defs));
            let local = ctx.alloc_local(&param.name, local_type);
            ctx.current_block.insts.push(MirInst::Store {
                dest: local,
                value: MirValue::Param(index),
            });
            ctx.locals.insert(param.name.clone(), local);
        }

        let body = specialized.body.as_ref()?;
        ctx = self.lower_parent_initializer(ctx, concrete_name, body);
        for statement in &body.statements {
            if matches!(
                statement,
                Stmt::Expression(Expr::FunctionCall { target, .. })
                    if matches!(target.as_ref(), Expr::Identifier { name, .. } if name == "__byle_super__")
            ) {
                continue;
            }
            ctx = self.lower_stmt(ctx, statement);
        }
        if ctx.current_block.terminator == MirTerminator::Unreachable {
            let result = ctx.alloc_local("_ctor_result", this_type);
            ctx.current_block.insts.push(MirInst::Load {
                dest: result,
                src: this_local,
            });
            ctx.emit_return(MirValue::Local(result));
        }
        function.local_count = ctx.next_local;
        function.basic_blocks = ctx.blocks;
        Some(function)
    }

    /// Lower a class method. Like `lower_function`, but the method's MIR
    /// signature prepends an implicit `this` parameter of type
    /// `MirType::Struct(class_name, fields)` so the body can reference `this`
    /// and the method can be called as `ClassName::method(obj, args...)`.
    pub(crate) fn lower_method(&self, m: &FunctionDecl, class_name: &str) -> Option<MirFunction> {
        let body = m.body.as_ref()?;
        let struct_defs = self.struct_defs.borrow().clone();
        let mut mir_func = MirFunction::new(format!("{}::{}", class_name, m.name));
        let is_static = m.is_static;
        let this_type = struct_defs
            .get(class_name)
            .map(|fields| MirType::Struct(class_name.to_string(), fields.clone()))
            .unwrap_or(MirType::Struct(class_name.to_string(), vec![]));
        // Static methods don't get a `this` parameter; instance methods do.
        let mut ctx = LowerCtx::new();
        ctx.struct_defs = struct_defs.clone();
        ctx.current_method_name = Some(m.name.clone());
        ctx.super_parent = self
            .class_parent_map
            .borrow()
            .get(class_name)
            .cloned()
            .flatten();
        if is_static {
            // Static method: no `this`, just explicit params
            let mut params: Vec<MirType> = Vec::new();
            for p in &m.params {
                let base = ast_type_to_mir(&p.type_, Some(&struct_defs));
                if is_ref_param(p) || is_ptr_struct_param(&base) {
                    params.push(MirType::Ptr(Box::new(base)));
                } else {
                    params.push(base);
                }
            }
            mir_func.params = params;
            let param_modes: Vec<ParamMode> = m.params.iter().map(|p| p.mode).collect();
            mir_func.param_modes = param_modes;
        } else {
            let mut params: Vec<MirType> = vec![this_type.clone()];
            for (i, p) in m.params.iter().enumerate() {
                if i == 0 && (p.name == "this" || p.name == "self") {
                    continue;
                }
                let base = ast_type_to_mir(&p.type_, Some(&struct_defs));
                if is_ref_param(p) || is_ptr_struct_param(&base) {
                    params.push(MirType::Ptr(Box::new(base)));
                } else {
                    params.push(base);
                }
            }
            mir_func.params = params;
            let mut param_modes = vec![ParamMode::MutableBorrow];
            param_modes.extend(
                m.params
                    .iter()
                    .enumerate()
                    .filter(|(i, p)| !(*i == 0 && (p.name == "this" || p.name == "self")))
                    .map(|(_, p)| p.mode),
            );
            mir_func.param_modes = param_modes;
        }
        mir_func.return_type = m
            .return_type
            .as_ref()
            .map(|rt| ast_type_to_mir(rt, Some(&struct_defs)))
            .unwrap_or(MirType::Void);
        let is_fallible = m.return_type.as_ref().is_some_and(|rt| {
            matches!(rt, AstType::Error { .. })
                || matches!(rt, AstType::Generic { name, .. } if name == "Result")
        });
        mir_func.is_fallible = is_fallible;

        ctx.struct_defs = struct_defs;
        ctx.is_fallible = is_fallible;
        ctx.return_type = mir_func.return_type.clone();

        if is_static {
            // Static method: bind explicit params directly (no `this`)
            for (i, param) in m.params.iter().enumerate() {
                let base = ast_type_to_mir(&param.type_, Some(&ctx.struct_defs));
                let local_type = if is_ref_param(param) {
                    MirType::Ptr(Box::new(base))
                } else {
                    base
                };
                let local = ctx.alloc_local(&param.name, local_type.clone());
                if is_ref_param(param) {
                    ctx.ref_param_locals.insert(local);
                }
                ctx.current_block.insts.push(MirInst::Store {
                    dest: local,
                    value: MirValue::Param(i),
                });
                ctx.locals.insert(param.name.clone(), local);
            }
        } else {
            // Bind `this` (param 0) into a local so the body's `Expr::PropertyAccess`
            // on `this` resolves to a struct field.
            // Store as Ptr(Struct) so the codegen handles it as a by-reference parameter
            let this_local = ctx.alloc_local("this", MirType::Ptr(Box::new(this_type.clone())));
            ctx.current_block.insts.push(MirInst::Store {
                dest: this_local,
                value: MirValue::Param(0),
            });
            ctx.locals.insert("this".to_string(), this_local);
            ctx.locals.insert("self".to_string(), this_local);

            // Bind the explicit params (offset by 1 because of implicit `this`).
            let mut param_offset = 1usize;
            for (i, param) in m.params.iter().enumerate() {
                if i == 0 && (param.name == "this" || param.name == "self") {
                    continue;
                }
                let base = ast_type_to_mir(&param.type_, Some(&ctx.struct_defs));
                let is_ref = is_ref_param(param) || is_ptr_struct_param(&base);
                let local_type = if is_ref {
                    MirType::Ptr(Box::new(base))
                } else {
                    base
                };
                let local = ctx.alloc_local(&param.name, local_type);
                if is_ref {
                    ctx.ref_param_locals.insert(local);
                }
                ctx.current_block.insts.push(MirInst::Store {
                    dest: local,
                    value: MirValue::Param(param_offset),
                });
                ctx.locals.insert(param.name.clone(), local);
                param_offset += 1;
            }
        }

        if m.name == "__byle_init" {
            ctx = self.lower_parent_initializer(ctx, class_name, body);
        }

        // Lower body statements
        let last_is_tail = match body.statements.last() {
            Some(Stmt::Expression(e)) => {
                !matches!(e, Expr::Assignment { .. })
                    && !matches!(e, Expr::FunctionCall { target, .. }
                        if matches!(target.as_ref(), Expr::Identifier { name, .. } if name == "__byle_super__"))
            }
            _ => false,
        };
        let last_is_if_tail = matches!(body.statements.last(), Some(Stmt::If(_)));
        let last_is_match_tail = matches!(body.statements.last(), Some(Stmt::Match(_)));
        let stmt_count = body.statements.len();
        let tail_match_result = if last_is_match_tail && mir_func.return_type != MirType::Void {
            let result_local = ctx.alloc_local("_match_res", mir_func.return_type.clone());
            Some(result_local)
        } else {
            None
        };
        for (i, stmt) in body.statements.iter().enumerate() {
            if m.name == "__byle_init"
                && matches!(
                    stmt,
                    Stmt::Expression(Expr::FunctionCall { target, .. })
                        if matches!(target.as_ref(), Expr::Identifier { name, .. } if name == "__byle_super__")
                )
            {
                continue;
            }
            // Only the TAIL match produces the function result — mid-function
            // statement matches must not write into (or fall through into)
            // the tail match's result local.
            ctx.match_result_local = if i + 1 == stmt_count {
                tail_match_result
            } else {
                None
            };
            if i + 1 == stmt_count && last_is_if_tail {
                ctx.tail_if_as_return = true;
            }
            ctx = self.lower_stmt(ctx, stmt);
        }

        if ctx.current_block.terminator == MirTerminator::Unreachable {
            if last_is_tail {
                let val_local = ctx.next_local - 1;
                ctx.emit_return(MirValue::Local(val_local));
                // Infer return type from tail expression when no explicit type
                if mir_func.return_type == MirType::Void
                    && let Some(actual_type) = ctx.local_types.get(&val_local)
                {
                    mir_func.return_type = actual_type.clone();
                }
            } else if last_is_match_tail {
                if let Some(result_local) = ctx.match_result_local {
                    let result_type = ctx
                        .local_types
                        .get(&result_local)
                        .cloned()
                        .unwrap_or(MirType::I32);
                    let load = ctx.alloc_local("_match_res_val", result_type);
                    ctx.current_block.insts.push(MirInst::Load {
                        dest: load,
                        src: result_local,
                    });
                    ctx.emit_return(MirValue::Local(load));
                } else {
                    ctx.emit_return(MirValue::Constant(MirConstant::Void));
                }
            } else if !last_is_if_tail {
                ctx.emit_return(MirValue::Constant(MirConstant::Void));
            }
        }

        mir_func.basic_blocks = ctx.blocks;
        mir_func.local_count = ctx.next_local;
        Some(mir_func)
    }
}
