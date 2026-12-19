use crate::mir::*;
use byc_core::ast::*;

fn option_heap_size(ty: &MirType) -> u64 {
    match ty {
        MirType::I1 | MirType::I8 | MirType::U8 | MirType::Bool => 1,
        MirType::I16 | MirType::U16 => 2,
        MirType::I32 | MirType::U32 | MirType::F32 | MirType::Char => 4,
        MirType::I64 | MirType::U64 | MirType::F64 | MirType::Str | MirType::Ptr(_) => 8,
        MirType::Array(element, count) => option_heap_size(element).saturating_mul(*count as u64),
        MirType::Slice(_) => 16,
        MirType::Struct(_, fields) if !fields.is_empty() => fields
            .iter()
            .fold(0_u64, |size, (_, field)| {
                size.saturating_add(option_heap_size(field))
                    .saturating_add(7)
            })
            .max(64),
        _ => 64,
    }
}

fn option_field_needs_drop(ty: &MirType) -> bool {
    is_move_type(ty)
        || matches!(ty, MirType::Struct(_, fields) if fields.iter().any(|(_, field)| option_field_needs_drop(field)))
}

fn zero_option_owned_fields(ctx: &mut LowerCtx, base: usize, ty: &MirType) {
    let MirType::Struct(_, fields) = ty else {
        return;
    };
    for (index, (_, field_type)) in fields.iter().enumerate() {
        if !option_field_needs_drop(field_type) {
            continue;
        }
        let field = ctx.alloc_local(
            "_option_move_field",
            MirType::Ptr(Box::new(field_type.clone())),
        );
        ctx.current_block.insts.push(MirInst::FieldPtr {
            dest: field,
            ptr: base,
            field_index: index,
            struct_type: Box::new(ty.clone()),
        });
        if matches!(field_type, MirType::Struct(_, _)) {
            zero_option_owned_fields(ctx, field, field_type);
        } else {
            ctx.current_block.insts.push(MirInst::Store {
                dest: field,
                value: MirValue::Constant(MirConstant::Null),
            });
        }
    }
}

#[derive(Clone)]
pub struct LowerCtx {
    pub(crate) next_local: usize,
    pub(crate) locals: std::collections::HashMap<String, usize>,
    pub(crate) current_block: MirBasicBlock,
    pub(crate) blocks: Vec<MirBasicBlock>,
    pub(crate) block_counter: usize,
    pub(crate) string_locals: Vec<usize>,
    pub(crate) local_types: std::collections::HashMap<usize, MirType>,
    pub(crate) break_targets: Vec<String>,
    pub(crate) continue_targets: Vec<String>,
    pub(crate) loop_defer_depths: Vec<usize>,
    pub(crate) struct_defs: std::collections::HashMap<String, Vec<(String, MirType)>>,
    pub(crate) tail_if_as_return: bool,
    pub(crate) match_result_local: Option<usize>,
    pub(crate) is_fallible: bool,
    pub(crate) return_type: MirType,
    pub(crate) deferred_exprs: Vec<Expr>,
    pub(crate) scoped_block_value: Option<usize>,
    pub(crate) break_flag_local: Option<usize>,
    pub(crate) if_result_alloca: Option<usize>,
    pub(crate) last_stmt_was_if: bool,
    /// Locals that are mutable borrow parameters (^&T) — reads/writes
    /// must go through a pointer (double-load / store-through-ptr).
    pub(crate) ref_param_locals: std::collections::HashSet<usize>,
    pub(crate) super_parent: Option<String>,
    /// Current class method; `new` initializes fields rather than replacing them.
    pub(crate) current_method_name: Option<String>,
}

impl LowerCtx {
    pub(crate) fn new() -> Self {
        Self {
            next_local: 0,
            locals: std::collections::HashMap::new(),
            current_block: MirBasicBlock::new("entry"),
            blocks: Vec::new(),
            block_counter: 0,
            string_locals: Vec::new(),
            local_types: std::collections::HashMap::new(),
            break_targets: Vec::new(),
            continue_targets: Vec::new(),
            loop_defer_depths: Vec::new(),
            struct_defs: std::collections::HashMap::new(),
            tail_if_as_return: false,
            match_result_local: None,
            is_fallible: false,
            return_type: MirType::Void,
            deferred_exprs: Vec::new(),
            scoped_block_value: None,
            break_flag_local: None,
            if_result_alloca: None,
            last_stmt_was_if: false,
            ref_param_locals: std::collections::HashSet::new(),
            super_parent: None,
            current_method_name: None,
        }
    }

    pub(crate) fn alloc_local(&mut self, name: &str, type_: MirType) -> usize {
        let id = self.next_local;
        self.next_local += 1;
        self.current_block.insts.push(MirInst::Alloca {
            dest: id,
            type_: type_.clone(),
            name: name.to_string(),
        });
        self.local_types.insert(id, type_);
        id
    }

    pub(crate) fn fresh_block(&mut self) -> String {
        let label = format!("bb{}", self.block_counter);
        self.block_counter += 1;
        label
    }

    pub(crate) fn finish_block(&mut self, terminator: MirTerminator) {
        self.current_block.terminator = terminator;
        let label = self.fresh_block();
        let block = std::mem::replace(&mut self.current_block, MirBasicBlock::new(&label));
        self.blocks.push(block);
    }

    /// Emit a return, wrapping the value in a success result struct if the
    /// function is fallible. Used by both explicit `return` statements and
    /// tail-expression returns.
    /// Store-ready value for a variable of type `var_type` initialized from a
    /// value of type `val_type`. Wraps plain values into `Option<T>`
    /// (disc = 1, payload widened to I64) instead of blind-casting.
    pub(crate) fn coerce_store_value(
        &mut self,
        val_local: usize,
        val_type: MirType,
        var_type: MirType,
    ) -> MirValue {
        if val_type == var_type {
            return MirValue::Local(val_local);
        }
        let var_is_option = matches!(&var_type, MirType::Struct(n, _) if n.starts_with("Option__"));
        let val_is_option = matches!(&val_type, MirType::Struct(n, _) if n.starts_with("Option__"));
        if var_is_option && !val_is_option {
            return self.wrap_plain_as_option(val_local, val_type, var_type);
        }
        let var_is_result = matches!(&var_type, MirType::Struct(n, _) if n.starts_with("Result"));
        let val_is_result = matches!(&val_type, MirType::Struct(n, _) if n.starts_with("Result"));
        if var_is_result && !val_is_result {
            return self.wrap_plain_as_result(val_local, val_type, var_type);
        }
        let cast = self.alloc_local("_tcast", var_type.clone());
        self.current_block.insts.push(MirInst::Cast {
            dest: cast,
            value: MirValue::Local(val_local),
            to_type: var_type.clone(),
        });
        MirValue::Local(cast)
    }

    /// Build `Option<T>{ disc: 1, payload: widened(val) }` from a plain value.
    pub(crate) fn wrap_plain_as_option(
        &mut self,
        val_local: usize,
        val_type: MirType,
        var_type: MirType,
    ) -> MirValue {
        let opt_local = self.alloc_local("_wrapopt", var_type.clone());
        let disc_ptr = self.alloc_local("_wdp", MirType::I32);
        self.current_block.insts.push(MirInst::FieldPtr {
            dest: disc_ptr,
            ptr: opt_local,
            field_index: 0,
            struct_type: Box::new(var_type.clone()),
        });
        self.current_block.insts.push(MirInst::Store {
            dest: disc_ptr,
            value: MirValue::Constant(MirConstant::I32(1)),
        });
        let payload_ptr = self.alloc_local("_wpp", MirType::I64);
        self.current_block.insts.push(MirInst::FieldPtr {
            dest: payload_ptr,
            ptr: opt_local,
            field_index: 1,
            struct_type: Box::new(var_type.clone()),
        });
        let widened = if let MirType::Struct(_, _) = &val_type {
            let heap = self.alloc_local("_option_heap", MirType::I64);
            self.current_block.insts.push(MirInst::Call {
                dest: Some(heap),
                name: "by_alloc".to_string(),
                args: vec![MirValue::Constant(MirConstant::I64(
                    option_heap_size(&val_type).min(i64::MAX as u64) as i64,
                ))],
            });
            self.current_block.insts.push(MirInst::Memcpy {
                dest_ptr_local: heap,
                src_alloca_local: val_local,
                struct_type: Box::new(val_type.clone()),
            });
            let owner = super::expr::aggregate_storage_source(self, val_local);
            zero_option_owned_fields(self, owner, &val_type);
            MirValue::Local(heap)
        } else if val_type != MirType::I64 {
            let cast = self.alloc_local("_wpv", MirType::I64);
            self.current_block.insts.push(MirInst::Cast {
                dest: cast,
                value: MirValue::Local(val_local),
                to_type: MirType::I64,
            });
            MirValue::Local(cast)
        } else {
            MirValue::Local(val_local)
        };
        self.current_block.insts.push(MirInst::Store {
            dest: payload_ptr,
            value: widened,
        });
        MirValue::Local(opt_local)
    }

    /// Build `Result{ disc: 0 (ok), payload: widened(val) }` from a plain value.
    pub(crate) fn wrap_plain_as_result(
        &mut self,
        val_local: usize,
        val_type: MirType,
        var_type: MirType,
    ) -> MirValue {
        let res_local = self.alloc_local("_wrapres", var_type.clone());
        let disc_ptr = self.alloc_local("_rdp", MirType::I32);
        self.current_block.insts.push(MirInst::FieldPtr {
            dest: disc_ptr,
            ptr: res_local,
            field_index: 0,
            struct_type: Box::new(var_type.clone()),
        });
        self.current_block.insts.push(MirInst::Store {
            dest: disc_ptr,
            value: MirValue::Constant(MirConstant::I32(0)),
        });
        let payload_ptr = self.alloc_local("_rpp", MirType::I64);
        self.current_block.insts.push(MirInst::FieldPtr {
            dest: payload_ptr,
            ptr: res_local,
            field_index: 1,
            struct_type: Box::new(var_type.clone()),
        });
        let widened = if val_type != MirType::I64 {
            let cast = self.alloc_local("_rpv", MirType::I64);
            self.current_block.insts.push(MirInst::Cast {
                dest: cast,
                value: MirValue::Local(val_local),
                to_type: MirType::I64,
            });
            MirValue::Local(cast)
        } else {
            MirValue::Local(val_local)
        };
        self.current_block.insts.push(MirInst::Store {
            dest: payload_ptr,
            value: widened,
        });
        MirValue::Local(res_local)
    }

    pub(crate) fn emit_return(&mut self, value: MirValue) {
        if self.is_fallible {
            if let MirValue::Local(id) = &value
                && let Some(MirType::Struct(name, _)) = self.local_types.get(id)
                && name.starts_with("Result")
            {
                self.finish_block(MirTerminator::Return(value));
                return;
            }
            let result_struct = self.return_type.clone();
            let result_local = self.alloc_local("_ret", result_struct.clone());
            // Set disc = 0 (success/ok)
            let disc_ptr = self.alloc_local("_rsp", MirType::I32);
            self.current_block.insts.push(MirInst::FieldPtr {
                dest: disc_ptr,
                ptr: result_local,
                field_index: 0,
                struct_type: Box::new(result_struct.clone()),
            });
            self.current_block.insts.push(MirInst::Store {
                dest: disc_ptr,
                value: MirValue::Constant(MirConstant::I32(0)),
            });
            // Set payload (widened to I64)
            let payload_ptr = self.alloc_local("_rpp", MirType::I64);
            self.current_block.insts.push(MirInst::FieldPtr {
                dest: payload_ptr,
                ptr: result_local,
                field_index: 1,
                struct_type: Box::new(result_struct.clone()),
            });
            let widened = if let MirValue::Local(id) = &value {
                if self
                    .local_types
                    .get(id)
                    .map(|t| *t != MirType::I64)
                    .unwrap_or(true)
                {
                    let cast = self.alloc_local("_rpv", MirType::I64);
                    self.current_block.insts.push(MirInst::Cast {
                        dest: cast,
                        value,
                        to_type: MirType::I64,
                    });
                    MirValue::Local(cast)
                } else {
                    value
                }
            } else {
                value
            };
            self.current_block.insts.push(MirInst::Store {
                dest: payload_ptr,
                value: widened,
            });
            self.finish_block(MirTerminator::Return(MirValue::Local(result_local)));
        } else if let MirType::Struct(name, _) = &self.return_type {
            if name.starts_with("Option__") {
                let is_none_literal = matches!(
                    &value,
                    MirValue::Local(id)
                        if self.current_block.insts.iter().any(|inst| matches!(
                            inst,
                            MirInst::Store {
                                dest,
                                value: MirValue::Constant(MirConstant::Void),
                            } if dest == id
                        ))
                );
                if is_none_literal {
                    // `none` is lowered as void until its surrounding Option
                    // type is known. In a return context, construct the actual
                    // Option representation with the absent discriminant.
                    let opt_struct = self.return_type.clone();
                    let opt_local = self.alloc_local("_ret_none", opt_struct.clone());
                    let disc_ptr = self.alloc_local("_none_disc_ptr", MirType::I32);
                    self.current_block.insts.push(MirInst::FieldPtr {
                        dest: disc_ptr,
                        ptr: opt_local,
                        field_index: 0,
                        struct_type: Box::new(opt_struct.clone()),
                    });
                    self.current_block.insts.push(MirInst::Store {
                        dest: disc_ptr,
                        value: MirValue::Constant(MirConstant::I32(0)),
                    });
                    let payload_ptr = self.alloc_local("_none_payload_ptr", MirType::I64);
                    self.current_block.insts.push(MirInst::FieldPtr {
                        dest: payload_ptr,
                        ptr: opt_local,
                        field_index: 1,
                        struct_type: Box::new(opt_struct),
                    });
                    self.current_block.insts.push(MirInst::Store {
                        dest: payload_ptr,
                        value: MirValue::Constant(MirConstant::I64(0)),
                    });
                    self.finish_block(MirTerminator::Return(MirValue::Local(opt_local)));
                    return;
                }
                // Return value is already an Option — return as-is.
                if let MirValue::Local(id) = &value
                    && let Some(MirType::Struct(n, _)) = self.local_types.get(id)
                    && n.starts_with("Option__")
                {
                    self.finish_block(MirTerminator::Return(value));
                    return;
                }
                if let MirValue::Local(id) = &value
                    && let Some(MirType::Struct(_, _)) = self.local_types.get(id)
                {
                    let value_type = self.local_types[id].clone();
                    let wrapped =
                        self.wrap_plain_as_option(*id, value_type, self.return_type.clone());
                    self.finish_block(MirTerminator::Return(wrapped));
                    return;
                }
                // Wrap plain value: disc = 1 (Some), payload widened to I64.
                let opt_struct = self.return_type.clone();
                let opt_local = self.alloc_local("_ret_opt", opt_struct.clone());
                let disc_ptr = self.alloc_local("_osp", MirType::I32);
                self.current_block.insts.push(MirInst::FieldPtr {
                    dest: disc_ptr,
                    ptr: opt_local,
                    field_index: 0,
                    struct_type: Box::new(opt_struct.clone()),
                });
                self.current_block.insts.push(MirInst::Store {
                    dest: disc_ptr,
                    value: MirValue::Constant(MirConstant::I32(1)),
                });
                let payload_ptr = self.alloc_local("_opp", MirType::I64);
                self.current_block.insts.push(MirInst::FieldPtr {
                    dest: payload_ptr,
                    ptr: opt_local,
                    field_index: 1,
                    struct_type: Box::new(opt_struct.clone()),
                });
                let widened = if let MirValue::Local(id) = &value {
                    if self
                        .local_types
                        .get(id)
                        .map(|t| *t != MirType::I64)
                        .unwrap_or(true)
                    {
                        let cast = self.alloc_local("_opv", MirType::I64);
                        self.current_block.insts.push(MirInst::Cast {
                            dest: cast,
                            value,
                            to_type: MirType::I64,
                        });
                        MirValue::Local(cast)
                    } else {
                        value
                    }
                } else {
                    value
                };
                self.current_block.insts.push(MirInst::Store {
                    dest: payload_ptr,
                    value: widened,
                });
                self.finish_block(MirTerminator::Return(MirValue::Local(opt_local)));
            } else {
                self.finish_block(MirTerminator::Return(value));
            }
        } else {
            self.finish_block(MirTerminator::Return(value));
        }
    }
}
