use byc_mir::mir::*;
use inkwell::types::{BasicMetadataTypeEnum, BasicType, BasicTypeEnum, FunctionType};

use crate::codegen::Codegen;

impl<'ctx> Codegen<'ctx> {
    pub(crate) fn llvm_function_type(
        &self,
        return_type: &MirType,
        parameters: &[BasicMetadataTypeEnum<'ctx>],
        is_var_arg: bool,
    ) -> FunctionType<'ctx> {
        if matches!(return_type, MirType::Void) {
            self.context.void_type().fn_type(parameters, is_var_arg)
        } else {
            self.llvm_type(return_type).fn_type(parameters, is_var_arg)
        }
    }

    pub(crate) fn llvm_type(&self, mir_type: &MirType) -> BasicTypeEnum<'ctx> {
        match mir_type {
            MirType::I1 => self.context.bool_type().as_basic_type_enum(),
            MirType::I8 => self.context.i8_type().as_basic_type_enum(),
            MirType::U8 => self.context.i8_type().as_basic_type_enum(),
            MirType::I16 => self.context.i16_type().as_basic_type_enum(),
            MirType::U16 => self.context.i16_type().as_basic_type_enum(),
            MirType::I32 => self.context.i32_type().as_basic_type_enum(),
            MirType::U32 => self.context.i32_type().as_basic_type_enum(),
            MirType::I64 => self.context.i64_type().as_basic_type_enum(),
            MirType::U64 => self.context.i64_type().as_basic_type_enum(),
            MirType::F32 => self.context.f32_type().as_basic_type_enum(),
            MirType::F64 => self.context.f64_type().as_basic_type_enum(),
            MirType::Bool => self.context.i8_type().as_basic_type_enum(),
            MirType::Char => self.context.i32_type().as_basic_type_enum(),
            MirType::Str | MirType::Box(_) => self
                .context
                .ptr_type(Default::default())
                .as_basic_type_enum(),
            MirType::List(_)
            | MirType::Dict(_, _)
            | MirType::Set(_)
            | MirType::Queue(_)
            | MirType::Stack(_)
            | MirType::Deque(_)
            | MirType::LinkedList(_)
            | MirType::Chan(_)
            | MirType::Bytes => self
                .context
                .ptr_type(Default::default())
                .as_basic_type_enum(),
            MirType::Void => self.context.i32_type().as_basic_type_enum(),
            MirType::Ptr(_) => self
                .context
                .ptr_type(Default::default())
                .as_basic_type_enum(),
            MirType::Array(inner, size) => {
                let base = self.llvm_type(inner);
                base.array_type(*size as u32).as_basic_type_enum()
            }
            MirType::Struct(name, fields) => {
                // Result's generic payload type is tracked in MIR for pattern
                // bindings, while its runtime representation is always the same
                // `{ i32 discriminant, i64 payload }` pair. Keep one LLVM ABI type.
                let llvm_name = if name == "Result" || name.starts_with("Result__") {
                    "Result"
                } else {
                    name
                };
                // Reuse existing struct type to avoid creating duplicate types
                // with numbered suffixes (e.g. Token.1, Token.2, ...)
                let struct_ty = self.module.get_struct_type(llvm_name).unwrap_or_else(|| {
                    let new_ty = self.context.opaque_struct_type(llvm_name);
                    let field_types: Vec<BasicTypeEnum<'ctx>> = if llvm_name == "Result" {
                        vec![
                            self.context.i32_type().as_basic_type_enum(),
                            self.context.i64_type().as_basic_type_enum(),
                        ]
                    } else if let Some(enum_def) = self.enum_defs.get(llvm_name) {
                        let payload_slots = enum_def
                            .variants
                            .iter()
                            .map(|variant| variant.payload.len())
                            .max()
                            .unwrap_or(0);
                        std::iter::once(self.context.i32_type().as_basic_type_enum())
                            .chain(std::iter::repeat_n(
                                self.context.i64_type().as_basic_type_enum(),
                                payload_slots,
                            ))
                            .collect()
                    } else {
                        fields.iter().map(|(_, ty)| self.llvm_type(ty)).collect()
                    };
                    new_ty.set_body(&field_types, false);
                    new_ty
                });
                struct_ty.as_basic_type_enum()
            }
            MirType::Slice(inner) => {
                let inner_str = format!("{}", inner);
                let name = format!("__slice_{}", inner_str);
                let struct_ty = self.module.get_struct_type(&name).unwrap_or_else(|| {
                    let ty = self.context.opaque_struct_type(&name);
                    let ptr_ty = self.context.ptr_type(Default::default());
                    let len_ty = self.context.i64_type();
                    ty.set_body(&[ptr_ty.into(), len_ty.into()], false);
                    ty
                });
                struct_ty.as_basic_type_enum()
            }
        }
    }
}
