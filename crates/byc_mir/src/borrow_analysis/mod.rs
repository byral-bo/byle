use crate::mir::*;
use byc_core::ast::ParamMode;
/// Borrow/ownership analysis pass.
///
/// Tracks move/borrow state for each value:
/// - Copy types (primitives): passed by value, no tracking needed
/// - Move types (heap-allocated): single owner, freed when scope exits
///
/// Classification:
/// - Copy: I1, I8, I16, I32, I64, F32, F64, Bool, Char, Void, Ptr
/// - Move: Str, List, Struct, Dict, Array
///
/// This pass inserts `by_free` calls for Move values at scope exit
/// (end of basic block) and when a Move local is overwritten.
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

#[derive(Clone, Copy, PartialEq)]
enum BorrowState {
    Available,
    Shared(u32),
    Exclusive,
}

struct BorrowContext<'a> {
    move_locals: &'a BTreeSet<usize>,
    local_names: &'a HashMap<usize, String>,
    local_types: &'a HashMap<usize, MirType>,
    func_map: &'a HashMap<String, Vec<ParamMode>>,
    load_map: &'a HashMap<usize, usize>,
    borrow_origin_map: &'a HashMap<usize, usize>,
    field_roots: &'a HashMap<usize, usize>,
    borrowed_param_locals: &'a BTreeSet<usize>,
    enum_defs: &'a [MirEnumDef],
    aggregate_names: &'a [String],
}

pub struct BorrowAnalysis {
    errors: Vec<String>,
}

impl Default for BorrowAnalysis {
    fn default() -> Self {
        Self::new()
    }
}

impl BorrowAnalysis {
    pub fn new() -> Self {
        Self { errors: Vec::new() }
    }

    pub fn errors(&self) -> &[String] {
        &self.errors
    }

    pub fn run(&mut self, module: &mut MirModule) {
        // Build a function param_modes lookup map for is_move_func.
        // Clone to avoid borrow conflicts with mutable iteration.
        let func_map: std::collections::HashMap<String, Vec<ParamMode>> = module
            .functions
            .iter()
            .map(|f| (f.name.clone(), f.param_modes.clone()))
            .collect();
        let enum_defs = module.enum_defs.clone();
        let mut aggregate_names = module.aggregate_names.clone();
        aggregate_names.extend(enum_defs.iter().map(|definition| definition.name.clone()));
        aggregate_names.sort();
        aggregate_names.dedup();
        let mut aggregate_types = BTreeMap::new();
        let mut enum_payload_glue_names = BTreeSet::new();
        for function in &module.functions {
            let local_types = self.build_local_types(function);
            for ty in local_types.values() {
                collect_list_aggregate_types(ty, &mut aggregate_types);
                collect_aggregate_drop_types(
                    ty,
                    &aggregate_names,
                    &mut aggregate_types,
                    &mut enum_payload_glue_names,
                );
            }
        }
        for enum_def in &enum_defs {
            for variant in &enum_def.variants {
                for payload in &variant.payload {
                    collect_aggregate_drop_types(
                        payload,
                        &aggregate_names,
                        &mut aggregate_types,
                        &mut enum_payload_glue_names,
                    );
                }
            }
        }
        for func in &mut module.functions {
            self.process_function(func, &func_map, &enum_defs, &aggregate_names);
        }
        for (name, aggregate_type) in aggregate_types {
            if (is_known_aggregate(&name, &aggregate_names)
                || owned_option_aggregate_name(&aggregate_type, &aggregate_names).is_some())
                && (enum_payload_glue_names.contains(&name)
                    || type_needs_drop(&aggregate_type, &aggregate_names, &enum_defs))
            {
                module.functions.push(aggregate_drop_glue(
                    aggregate_type,
                    &aggregate_names,
                    &enum_defs,
                ));
            }
        }
    }

    fn borrow_origin(local: usize, origins: &HashMap<usize, usize>) -> usize {
        let mut current = local;
        let mut visited = BTreeSet::new();
        while visited.insert(current) {
            let Some(&next) = origins.get(&current) else {
                break;
            };
            current = next;
        }
        current
    }

    /// Compute predecessors for each basic block.
    fn build_preds(func: &MirFunction) -> Vec<Vec<usize>> {
        let n = func.basic_blocks.len();
        let mut preds = vec![vec![]; n];
        let mut succs: Vec<Vec<usize>> = vec![vec![]; n];

        // Build successor map from terminators
        for (i, block) in func.basic_blocks.iter().enumerate() {
            let succ = Self::terminator_successors(&block.terminator, &func.basic_blocks);
            for s in succ {
                succs[i].push(s);
            }
        }
        // Invert to get predecessors
        for (i, succ) in succs.iter().enumerate() {
            for &s in succ {
                if s < n {
                    preds[s].push(i);
                }
            }
        }
        preds
    }

    /// Get successor block indices from a terminator.
    fn terminator_successors(term: &MirTerminator, blocks: &[MirBasicBlock]) -> Vec<usize> {
        match term {
            MirTerminator::Br(label) => blocks
                .iter()
                .position(|b| b.label == *label)
                .map(|i| vec![i])
                .unwrap_or_default(),
            MirTerminator::CondBr {
                true_block,
                false_block,
                ..
            } => {
                let mut v = Vec::new();
                if let Some(i) = blocks.iter().position(|b| b.label == *true_block) {
                    v.push(i);
                }
                if let Some(i) = blocks.iter().position(|b| b.label == *false_block) {
                    v.push(i);
                }
                v
            }
            MirTerminator::Return(_) | MirTerminator::Unreachable => vec![],
        }
    }

    /// Forward dataflow: compute alive_in for each block using intersection at joins.
    /// A local is alive entering a block only if it's alive at the exit of ALL predecessors.
    /// Compute alive_in for each block using forward dataflow with intersection at joins.
    /// Uses a pure processing function that does NOT check aliveness (no error reporting).
    fn compute_alive_in(
        &self,
        func: &MirFunction,
        param_locals: &BTreeSet<usize>,
        context: &BorrowContext<'_>,
    ) -> (Vec<BTreeSet<usize>>, Vec<BTreeSet<usize>>) {
        let n = func.basic_blocks.len();
        let preds = Self::build_preds(func);

        let mut alive_in: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); n];
        // Initialize alive_out to ALL move-type locals (TOP of lattice).
        // With intersection-at-joins semantics, TOP ensures that a local which
        // is alive on at least one predecessor survives through the merge.
        // Without this, loop back-edges cause false use-after-move errors:
        // the body's alive_out starts empty, so the header intersection drops
        // all locals from the entry block, making them dead inside the loop.
        let mut alive_out: Vec<BTreeSet<usize>> =
            (0..n).map(|_| context.move_locals.clone()).collect();
        let mut worklist: VecDeque<usize> = (0..n).collect();

        while let Some(b) = worklist.pop_front() {
            let block = &func.basic_blocks[b];

            // Compute alive_in[b] from predecessors
            if b == 0 {
                let mut entry_alive = BTreeSet::new();
                for &p in param_locals {
                    if context.move_locals.contains(&p) {
                        entry_alive.insert(p);
                    }
                }
                alive_in[b] = entry_alive;
            } else if let Some(pred_list) = preds.get(b) {
                if pred_list.is_empty() {
                    alive_in[b].clear();
                } else {
                    let mut intersection: Option<BTreeSet<usize>> = None;
                    for &p in pred_list {
                        if let Some(out) = alive_out.get(p) {
                            match &intersection {
                                None => intersection = Some(out.clone()),
                                Some(current) => {
                                    intersection =
                                        Some(current.intersection(out).cloned().collect());
                                }
                            }
                        }
                    }
                    alive_in[b] = intersection.unwrap_or_default();
                }
            }

            // Compute alive_out by processing instructions (no error checking)
            let mut alive = alive_in[b].clone();
            Self::compute_alive_out(block, &mut alive, context);
            let new_out = alive;

            if new_out != alive_out[b] {
                alive_out[b] = new_out;
                let succs = Self::terminator_successors(&block.terminator, &func.basic_blocks);
                for s in succs {
                    if !worklist.contains(&s) {
                        worklist.push_back(s);
                    }
                }
            }
        }

        (alive_in, alive_out)
    }

    fn instruction_uses_local(inst: &MirInst, local: usize) -> bool {
        let value_uses = |value: &MirValue| matches!(value, MirValue::Local(id) if *id == local);
        match inst {
            MirInst::Alloca { .. } | MirInst::FnAddr { .. } => false,
            MirInst::Store { value, .. } | MirInst::Cast { value, .. } => value_uses(value),
            MirInst::Load { src, .. } => *src == local,
            MirInst::BinaryOp { left, right, .. } => value_uses(left) || value_uses(right),
            MirInst::UnaryOp { operand, .. } => value_uses(operand),
            MirInst::Call { args, .. } | MirInst::CallIndirect { args, .. } => {
                args.iter().any(value_uses)
                    || matches!(inst, MirInst::CallIndirect { fn_ptr, .. } if *fn_ptr == local)
            }
            MirInst::DropIfOwned { local: marker } => *marker == local,
            MirInst::PtrOffset { ptr, index, .. } => *ptr == local || value_uses(index),
            MirInst::PtrStore {
                ptr, index, value, ..
            } => *ptr == local || value_uses(index) || value_uses(value),
            MirInst::FieldPtr { ptr, .. } => *ptr == local,
            MirInst::ArrayElemPtr { ptr, index, .. } => *ptr == local || value_uses(index),
            MirInst::Memcpy {
                dest_ptr_local,
                src_alloca_local,
                ..
            } => *dest_ptr_local == local || *src_alloca_local == local,
            MirInst::AddressOf { local_id, .. } => *local_id == local,
            MirInst::SliceMake { ptr, len, .. } => value_uses(ptr) || value_uses(len),
            MirInst::AsyncSpawn { arg, .. } => value_uses(arg),
            MirInst::AsyncAwait { handle, .. } => *handle == local,
        }
    }

    fn local_is_used_from(func: &MirFunction, start: usize, local: usize) -> bool {
        let mut visited = BTreeSet::new();
        let mut worklist = VecDeque::from([start]);
        while let Some(block_idx) = worklist.pop_front() {
            if block_idx >= func.basic_blocks.len() || !visited.insert(block_idx) {
                continue;
            }
            let block = &func.basic_blocks[block_idx];
            if block
                .insts
                .iter()
                .any(|inst| Self::instruction_uses_local(inst, local))
            {
                return true;
            }
            if let MirTerminator::Return(value) = &block.terminator
                && matches!(value, MirValue::Local(id) if *id == local)
            {
                return true;
            }
            worklist.extend(Self::terminator_successors(
                &block.terminator,
                &func.basic_blocks,
            ));
        }
        false
    }

    fn instruction_defines_local(inst: &MirInst, local: usize) -> bool {
        match inst {
            MirInst::Alloca { dest, .. }
            | MirInst::Load { dest, .. }
            | MirInst::BinaryOp { dest, .. }
            | MirInst::UnaryOp { dest, .. }
            | MirInst::PtrOffset { dest, .. }
            | MirInst::FieldPtr { dest, .. }
            | MirInst::ArrayElemPtr { dest, .. }
            | MirInst::Cast { dest, .. }
            | MirInst::FnAddr { dest, .. }
            | MirInst::AddressOf { dest, .. }
            | MirInst::SliceMake { dest, .. }
            | MirInst::AsyncSpawn { dest, .. }
            | MirInst::AsyncAwait { dest, .. } => *dest == local,
            MirInst::Call { dest, .. } | MirInst::CallIndirect { dest, .. } => *dest == Some(local),
            MirInst::Store { dest, .. } => *dest == local,
            MirInst::Memcpy { .. } | MirInst::PtrStore { .. } | MirInst::DropIfOwned { .. } => {
                false
            }
        }
    }

    fn local_used_after_instruction(
        func: &MirFunction,
        block_idx: usize,
        inst_idx: usize,
        local: usize,
    ) -> bool {
        let mut worklist = VecDeque::from([(block_idx, inst_idx + 1)]);
        // A loop can return to the mutation's block. Visit it once from the
        // instruction after the mutation and once from its beginning; tracking
        // only block IDs misses uses before the mutation on the next iteration.
        let mut visited = BTreeSet::new();
        while let Some((current_block, start)) = worklist.pop_front() {
            if current_block >= func.basic_blocks.len() || !visited.insert((current_block, start)) {
                continue;
            }
            let block = &func.basic_blocks[current_block];
            let mut overwritten = false;
            for inst in block.insts.iter().skip(start) {
                if !matches!(inst, MirInst::DropIfOwned { .. })
                    && Self::instruction_uses_local(inst, local)
                {
                    return true;
                }
                if Self::instruction_defines_local(inst, local) {
                    overwritten = true;
                    break;
                }
            }
            if overwritten {
                continue;
            }
            let terminator_uses_local = match &block.terminator {
                MirTerminator::Return(MirValue::Local(id)) => *id == local,
                MirTerminator::CondBr {
                    cond: MirValue::Local(id),
                    ..
                } => *id == local,
                _ => false,
            };
            if terminator_uses_local {
                return true;
            }
            for successor in Self::terminator_successors(&block.terminator, &func.basic_blocks) {
                worklist.push_back((successor, 0));
            }
        }
        false
    }

    fn check_collection_borrow_invalidation(
        &mut self,
        func: &MirFunction,
        load_map: &HashMap<usize, usize>,
        local_names: &HashMap<usize, String>,
    ) {
        let mut borrow_parents: HashMap<usize, usize> = HashMap::new();
        let mut canonical_handles: HashMap<usize, usize> = HashMap::new();
        let mut borrow_indices: HashMap<usize, Option<i64>> = HashMap::new();
        let mut integer_constants: HashMap<usize, i64> = HashMap::new();

        // MIR lowers literal indices through one or more local casts. Recover
        // those constants so mutation of a different slot need not invalidate
        // a borrowed element from the same list.
        loop {
            let before = integer_constants.len();
            for block in &func.basic_blocks {
                for inst in &block.insts {
                    match inst {
                        MirInst::Store {
                            dest,
                            value: MirValue::Constant(MirConstant::I32(value)),
                        } => {
                            integer_constants.insert(*dest, i64::from(*value));
                        }
                        MirInst::Store {
                            dest,
                            value: MirValue::Constant(MirConstant::I64(value)),
                        } => {
                            integer_constants.insert(*dest, *value);
                        }
                        MirInst::Cast {
                            dest,
                            value: MirValue::Local(source),
                            ..
                        }
                        | MirInst::Load { dest, src: source } => {
                            if let Some(value) = integer_constants.get(source).copied() {
                                integer_constants.insert(*dest, value);
                            }
                        }
                        _ => {}
                    }
                }
            }
            if integer_constants.len() == before {
                break;
            }
        }

        loop {
            let previous_len =
                borrow_parents.len() + canonical_handles.len() + borrow_indices.len();
            for block in &func.basic_blocks {
                for inst in &block.insts {
                    match inst {
                        MirInst::Call {
                            dest: Some(dest),
                            name,
                            args,
                        } if name == "by_list_get" || name == "by_dict_get" => {
                            if let Some(MirValue::Local(container)) = args.first() {
                                let parent = canonical_handles
                                    .get(container)
                                    .or_else(|| load_map.get(container))
                                    .copied()
                                    .unwrap_or(*container);
                                borrow_parents.insert(*dest, parent);
                                canonical_handles.entry(*dest).or_insert(*dest);
                                let index = args.get(1).and_then(|value| match value {
                                    MirValue::Local(index) => integer_constants.get(index).copied(),
                                    MirValue::Constant(MirConstant::I32(index)) => {
                                        Some(i64::from(*index))
                                    }
                                    MirValue::Constant(MirConstant::I64(index)) => Some(*index),
                                    _ => None,
                                });
                                borrow_indices.insert(*dest, index);
                            }
                        }
                        MirInst::Cast {
                            dest,
                            value: MirValue::Local(source),
                            ..
                        }
                        | MirInst::Load { dest, src: source }
                        | MirInst::Store {
                            dest,
                            value: MirValue::Local(source),
                        } => {
                            if let Some(parent) = borrow_parents.get(source).copied() {
                                borrow_parents.insert(*dest, parent);
                            }
                            if let Some(handle) = canonical_handles.get(source).copied() {
                                canonical_handles.insert(*dest, handle);
                            } else if let Some(handle) = load_map.get(source).copied() {
                                canonical_handles.entry(*dest).or_insert(handle);
                            }
                            if let Some(index) = borrow_indices.get(source).copied() {
                                borrow_indices.insert(*dest, index);
                            }
                        }
                        _ => {}
                    }
                }
            }
            if borrow_parents.len() + canonical_handles.len() + borrow_indices.len() == previous_len
            {
                break;
            }
        }

        // A local reassigned from different control-flow blocks can have
        // multiple live origins at a join. The linear propagation above keeps
        // the last visited origin, which is insufficient for branches. Retain
        // every borrowed origin assigned to such a local; this is conservative
        // when paths are mutually exclusive, but prevents missing an invalid
        // alias on the path where the reassignment did not happen.
        let mut stores_by_local: HashMap<usize, Vec<(usize, usize)>> = HashMap::new();
        for (block_idx, block) in func.basic_blocks.iter().enumerate() {
            for inst in &block.insts {
                if let MirInst::Store {
                    dest,
                    value: MirValue::Local(source),
                } = inst
                {
                    stores_by_local
                        .entry(*dest)
                        .or_default()
                        .push((block_idx, *source));
                }
            }
        }
        let mut branch_borrow_parents: HashMap<usize, BTreeSet<usize>> = HashMap::new();
        for (&local, stores) in &stores_by_local {
            let store_blocks: BTreeSet<_> = stores.iter().map(|(block, _)| *block).collect();
            if store_blocks.len() < 2 {
                continue;
            }
            // The alias may refer to different slots on different paths, so
            // an index from the last visited block cannot prove non-aliasing.
            borrow_indices.insert(local, None);
            for &(_, source) in stores {
                if let Some(&parent) = borrow_parents.get(&source) {
                    branch_borrow_parents
                        .entry(local)
                        .or_default()
                        .insert(parent);
                }
            }
        }

        for (block_idx, block) in func.basic_blocks.iter().enumerate() {
            for (inst_idx, inst) in block.insts.iter().enumerate() {
                let MirInst::Call { name, args, .. } = inst else {
                    continue;
                };
                if !matches!(
                    name.as_str(),
                    "by_list_set_owned"
                        | "by_list_set"
                        | "by_list_free"
                        | "by_list_free_owned"
                        | "by_list_push"
                        | "by_list_insert"
                        | "by_list_reserve"
                        | "by_list_extend"
                        | "by_list_clear"
                        | "by_list_clear_owned"
                        | "by_list_pop_first"
                        | "by_list_remove_at"
                        | "by_list_remove_value"
                        | "by_list_pop"
                        | "by_list_reverse"
                        | "by_list_sort"
                        | "by_dict_set"
                        | "by_dict_remove"
                        | "by_dict_free"
                ) {
                    continue;
                }
                let Some(MirValue::Local(collection)) = args.first() else {
                    continue;
                };
                let target = canonical_handles
                    .get(collection)
                    .or_else(|| load_map.get(collection))
                    .copied()
                    .unwrap_or(*collection);
                // Only element replacement preserves the address and order of
                // other slots. `remove_at` shifts later elements, so even a
                // different constant index may invalidate a borrowed pointer.
                let targeted_index = if matches!(name.as_str(), "by_list_set_owned" | "by_list_set")
                {
                    args.get(1).and_then(|value| match value {
                        MirValue::Local(index) => integer_constants.get(index).copied(),
                        MirValue::Constant(MirConstant::I32(index)) => Some(i64::from(*index)),
                        MirValue::Constant(MirConstant::I64(index)) => Some(*index),
                        _ => None,
                    })
                } else {
                    None
                };

                // Mutating a container invalidates aliases of its elements and
                // recursively invalidates aliases derived from those elements.
                // An alias to the container itself remains valid when only its
                // contents change, so preserve the parent/child relationship.
                let mut invalidated_handles = BTreeSet::from([target]);
                let mut invalidated_aliases = BTreeSet::new();
                loop {
                    let before = invalidated_handles.len();
                    for (&alias, &parent) in &borrow_parents {
                        let mut parents = BTreeSet::from([parent]);
                        if let Some(branch_parents) = branch_borrow_parents.get(&alias) {
                            parents.extend(branch_parents.iter().copied());
                        }
                        if parents
                            .iter()
                            .any(|parent| invalidated_handles.contains(parent))
                        {
                            let invalidated_parent = parents
                                .iter()
                                .find(|parent| invalidated_handles.contains(parent))
                                .copied()
                                .unwrap_or(parent);
                            if invalidated_parent == target
                                && matches!(name.as_str(), "by_list_set_owned" | "by_list_set")
                                && targeted_index.is_some()
                                && borrow_indices
                                    .get(&alias)
                                    .copied()
                                    .flatten()
                                    .is_some_and(|index| Some(index) != targeted_index)
                            {
                                continue;
                            }
                            invalidated_aliases.insert(alias);
                            if let Some(handle) = canonical_handles.get(&alias) {
                                invalidated_handles.insert(*handle);
                            }
                        }
                    }
                    if invalidated_handles.len() == before {
                        break;
                    }
                }
                for alias in invalidated_aliases {
                    if Self::local_used_after_instruction(func, block_idx, inst_idx, alias) {
                        let alias_name = local_names
                            .get(&alias)
                            .map(String::as_str)
                            .unwrap_or("borrowed collection element");
                        self.errors.push(format!(
                            "cannot mutate collection while borrowed alias `{alias_name}` is used later"
                        ));
                        break;
                    }
                }
            }
        }
    }

    /// Compute alive_out for a block by processing instructions and terminator.
    /// Does NOT check aliveness (no error reporting) — only tracks alive/dead state.
    fn compute_alive_out(
        block: &MirBasicBlock,
        alive: &mut BTreeSet<usize>,
        context: &BorrowContext<'_>,
    ) {
        for inst in &block.insts {
            match inst {
                // Alloca reserves storage; it does not initialize an owner.
                MirInst::Alloca { .. } => {}
                MirInst::Load { dest, .. } => {
                    Self::mark_initialized_owner(*dest, alive, context);
                }
                MirInst::Cast { dest, value, .. } => {
                    if let MirValue::Local(src) = value {
                        let source_is_move = context.local_types.get(src).is_some_and(is_move_type);
                        let destination_is_move =
                            context.local_types.get(dest).is_some_and(is_move_type);
                        if source_is_move && destination_is_move {
                            alive.remove(src);
                            if let Some(&original) = context.load_map.get(src) {
                                alive.remove(&original);
                            }
                        }
                    }
                    Self::mark_initialized_owner(*dest, alive, context);
                }
                MirInst::Store { dest, value } => {
                    if let MirValue::Local(src) = value {
                        let borrowed_match_result =
                            is_result_match_temp(*dest, context.local_names, context.local_types)
                                || is_enum_match_temp(
                                    *dest,
                                    context.local_names,
                                    context.local_types,
                                    context.enum_defs,
                                )
                                || (is_aggregate_match_temp(
                                    *dest,
                                    context.local_names,
                                    context.local_types,
                                    context.aggregate_names,
                                    context.enum_defs,
                                ) && !is_option_match_temp(
                                    *dest,
                                    context.local_names,
                                    context.local_types,
                                ));
                        if !borrowed_match_result {
                            alive.remove(src);
                        }
                        // Also mark the original source of a Load alias as consumed, if still alive
                        if !borrowed_match_result
                            && let Some(&orig) = context.load_map.get(src)
                            && alive.contains(&orig)
                        {
                            alive.remove(&orig);
                        }
                    }
                    Self::mark_initialized_owner(*dest, alive, context);
                }
                MirInst::Call { dest, name, args } => {
                    // MOVE-BY-DEFAULT: args are consumed unless the param is Borrow/MutableBorrow
                    // Functions NOT in func_map (runtime externs like by_list_push) NEVER consume
                    // their arguments — they only borrow. Must match process_inst logic below.
                    let modes = context.func_map.get(name);
                    for (i, arg) in args.iter().enumerate() {
                        if let MirValue::Local(l) = arg {
                            let is_borrow = modes.is_some_and(|m| {
                                i < m.len()
                                    && (m[i] == ParamMode::Borrow
                                        || m[i] == ParamMode::MutableBorrow)
                            });
                            let runtime_consumes = matches!(
                                (name.as_str(), i),
                                ("by_list_set_owned", 2)
                                    | ("by_list_push", 1)
                                    | ("by_list_insert", 2)
                            );
                            if (modes.is_some() && !is_borrow) || runtime_consumes {
                                alive.remove(l);
                                // Also mark the original source of a Load alias as consumed, if still alive
                                if let Some(&orig) = context.load_map.get(l)
                                    && alive.contains(&orig)
                                {
                                    alive.remove(&orig);
                                }
                            }
                        }
                    }
                    if let Some(d) = dest {
                        Self::mark_initialized_owner(*d, alive, context);
                    }
                }
                _ => {}
            }
        }
        // Terminator: return removes the returned local (caller takes ownership)
        if let MirTerminator::Return(MirValue::Local(l)) = &block.terminator {
            alive.remove(l);
        }
    }

    fn process_function(
        &mut self,
        func: &mut MirFunction,
        func_map: &std::collections::HashMap<String, Vec<ParamMode>>,
        enum_defs: &[MirEnumDef],
        aggregate_names: &[String],
    ) {
        let move_locals = self.find_move_locals(func, enum_defs, aggregate_names);
        let local_names = self.build_local_names(func);
        let local_types = self.build_local_types(func);

        // Identify parameter locals: locals that receive a Param value via Store
        let param_locals: BTreeSet<usize> = func
            .basic_blocks
            .iter()
            .flat_map(|b| b.insts.iter())
            .filter_map(|inst| {
                if let MirInst::Store {
                    dest,
                    value: MirValue::Param(_),
                } = inst
                {
                    Some(*dest)
                } else {
                    None
                }
            })
            .collect();
        // Borrowed parameters remain owned by the caller. Explicit `^param`
        // parameters transfer ownership into this function and must be dropped
        // here when they are neither returned nor transferred onward.
        let borrowed_param_locals: BTreeSet<usize> = func
            .basic_blocks
            .iter()
            .flat_map(|block| block.insts.iter())
            .filter_map(|inst| {
                let MirInst::Store {
                    dest,
                    value: MirValue::Param(index),
                } = inst
                else {
                    return None;
                };
                (func.param_modes.get(*index).copied() != Some(ParamMode::Move)).then_some(*dest)
            })
            .collect();

        // Identify locals initialized from string constants (literals).
        // These point to static data (.rodata) and must NOT be freed.
        let string_literal_locals: BTreeSet<usize> = func
            .basic_blocks
            .iter()
            .flat_map(|b| b.insts.iter())
            .filter_map(|inst| match inst {
                MirInst::Store {
                    dest,
                    value: MirValue::Constant(MirConstant::String(_)),
                } => Some(*dest),
                _ => None,
            })
            .collect();

        // Track Load-only destinations (aliases): these are temps that hold the
        // same pointer as their source. They should NOT be freed independently,
        // otherwise the original and the alias cause a double-free.
        let load_only: BTreeSet<usize> = func
            .basic_blocks
            .iter()
            .flat_map(|b| b.insts.iter())
            .filter_map(|inst| {
                if let MirInst::Load { dest, .. } = inst {
                    Some(*dest)
                } else {
                    None
                }
            })
            .collect();

        // Track locals that hold borrowed references from list/dict get operations.
        // by_list_get returns a pointer INTO the list's internal buffer — NOT an owned
        // value. Freeing these would corrupt the list and cause use-after-free.
        let get_results_raw: BTreeSet<usize> = func
            .basic_blocks
            .iter()
            .flat_map(|b| b.insts.iter())
            .filter_map(|inst| {
                if let MirInst::Call { dest, name, .. } = inst
                    && (name == "by_list_get" || name == "by_dict_get")
                {
                    return *dest;
                }
                None
            })
            .collect();
        let list_get_results: BTreeSet<usize> = func
            .basic_blocks
            .iter()
            .flat_map(|b| b.insts.iter())
            .filter_map(|inst| {
                if let MirInst::Cast { dest, value, .. } = inst
                    && let MirValue::Local(src) = value
                    && get_results_raw.contains(src)
                {
                    return Some(*dest);
                }
                if let MirInst::Call { dest, name, .. } = inst
                    && (name == "by_list_get" || name == "by_dict_get")
                {
                    return *dest;
                }
                None
            })
            .collect();

        // Follow aliases created by loads/casts to identify owned values that
        // escape directly or inside an aggregate returned by this function.
        let mut alias_sources = HashMap::new();
        let mut field_roots = HashMap::new();
        for block in &func.basic_blocks {
            for inst in &block.insts {
                match inst {
                    MirInst::Load { dest, src } => {
                        alias_sources.insert(*dest, *src);
                    }
                    MirInst::Cast {
                        dest,
                        value: MirValue::Local(src),
                        ..
                    } => {
                        alias_sources.insert(*dest, *src);
                    }
                    MirInst::Store {
                        dest,
                        value: MirValue::Local(src),
                    } if local_types.get(dest).is_some_and(|ty| {
                        is_tracked_aggregate_type(ty, enum_defs, aggregate_names)
                    }) =>
                    {
                        alias_sources.insert(*dest, *src);
                    }
                    MirInst::FieldPtr { dest, ptr, .. } => {
                        field_roots.insert(*dest, *ptr);
                    }
                    _ => {}
                }
            }
        }
        let mut escaping_values = BTreeSet::new();
        let preds = Self::build_preds(func);
        let mut escaping_values_by_return: HashMap<usize, BTreeSet<usize>> = HashMap::new();
        for (return_idx, block) in func.basic_blocks.iter().enumerate() {
            let MirTerminator::Return(MirValue::Local(returned)) = &block.terminator else {
                continue;
            };

            // Limit escape provenance to the value returned by this specific
            // block. A function-wide union is unsound when sibling branches
            // return different values: ownership escaping on the success path
            // must not suppress cleanup on an early-error path.
            let mut return_escapes = BTreeSet::new();
            let mut aggregate_worklist = VecDeque::new();
            let mut value = *returned;
            let mut visited = BTreeSet::new();
            while visited.insert(value) {
                if move_locals.contains(&value) {
                    return_escapes.insert(value);
                }
                if local_types.get(&value).is_some_and(|ty| {
                    matches!(ty, MirType::Struct(_, _))
                        || is_tracked_aggregate_type(ty, enum_defs, aggregate_names)
                }) {
                    aggregate_worklist.push_back(value);
                }
                let Some(previous) = alias_sources.get(&value) else {
                    break;
                };
                value = *previous;
            }
            // Walk fields recursively, but only through stores in blocks that
            // can reach this return. This keeps a success-only aggregate store
            // from making its field values appear to escape on a sibling error
            // return.
            let mut can_reach_return = BTreeSet::from([return_idx]);
            let mut reverse_worklist = VecDeque::from([return_idx]);
            while let Some(successor) = reverse_worklist.pop_front() {
                for &predecessor in &preds[successor] {
                    if can_reach_return.insert(predecessor) {
                        reverse_worklist.push_back(predecessor);
                    }
                }
            }
            let mut visited_aggregate_roots = BTreeSet::new();
            while let Some(root) = aggregate_worklist.pop_front() {
                if !visited_aggregate_roots.insert(root) {
                    continue;
                }
                for (store_block_idx, store_block) in func.basic_blocks.iter().enumerate() {
                    if !can_reach_return.contains(&store_block_idx) {
                        continue;
                    }
                    for inst in &store_block.insts {
                        let MirInst::Store {
                            dest,
                            value: MirValue::Local(source),
                        } = inst
                        else {
                            continue;
                        };
                        if field_roots.get(dest) != Some(&root) {
                            continue;
                        }
                        let mut field_value = *source;
                        let mut visited_aliases = BTreeSet::new();
                        while visited_aliases.insert(field_value) {
                            if move_locals.contains(&field_value) {
                                return_escapes.insert(field_value);
                            }
                            if local_types.get(&field_value).is_some_and(|ty| {
                                is_tracked_aggregate_type(ty, enum_defs, aggregate_names)
                            }) {
                                aggregate_worklist.push_back(field_value);
                            }
                            let Some(previous) = alias_sources.get(&field_value) else {
                                break;
                            };
                            field_value = *previous;
                        }
                    }
                }
            }
            escaping_values.extend(return_escapes.iter().copied());
            escaping_values_by_return.insert(return_idx, return_escapes);
        }

        // Track ^&T ref param dereference results: these are borrowed values,
        // NOT owned — they must NOT be freed at function exit.
        let ref_deref_results: BTreeSet<usize> = func
            .basic_blocks
            .iter()
            .flat_map(|b| b.insts.iter())
            .filter_map(|inst| {
                if let MirInst::Call { dest, name, .. } = inst
                    && (name == "by_ptr_read_ptr" || name == "by_ptr_read_i32")
                {
                    return *dest;
                }
                None
            })
            .collect();

        // Keep the existing conservative rule for locals whose pointer is
        // copied by a Load. Some lowering paths still produce aliases whose
        // lifetime/escape behavior is not fully modeled; freeing their source
        // here regresses collection, module and clone E2E programs.
        let mut load_sources: BTreeSet<usize> = BTreeSet::new();
        let owned_result_payloads: BTreeSet<usize> = func
            .basic_blocks
            .iter()
            .flat_map(|block| block.insts.iter())
            .filter_map(|inst| match inst {
                MirInst::Alloca { dest, name, .. } if name.starts_with("__byle_owned_result_") => {
                    Some(*dest)
                }
                _ => None,
            })
            .collect();
        // Track Load aliases so moves through a temporary also consume the
        // original owner. Borrow-only loads remain non-owning aliases.
        let mut load_map: HashMap<usize, usize> = HashMap::new();
        let mut field_loaded: BTreeSet<usize> = BTreeSet::new();
        // First pass: find all FieldPtr targets
        let field_ptrs: BTreeSet<usize> = func
            .basic_blocks
            .iter()
            .flat_map(|b| b.insts.iter())
            .filter_map(|inst| {
                if let MirInst::FieldPtr { dest, .. } = inst {
                    Some(*dest)
                } else {
                    None
                }
            })
            .collect();
        let field_roots: HashMap<usize, usize> = func
            .basic_blocks
            .iter()
            .flat_map(|block| block.insts.iter())
            .filter_map(|inst| match inst {
                MirInst::FieldPtr { dest, ptr, .. } => Some((*dest, *ptr)),
                _ => None,
            })
            .collect();
        for block in &func.basic_blocks {
            for inst in &block.insts {
                if let MirInst::Load { dest, src } = inst
                    && (move_locals.contains(dest)
                        || (move_locals.contains(src)
                            && local_types.get(dest).is_some_and(|ty| {
                                matches!(ty, MirType::Struct(name, _) if name.starts_with("Option__"))
                            })))
                {
                    load_sources.insert(*src);
                    load_map.insert(*dest, *src);
                    // Values loaded from struct fields should NOT be freed (field still owns them)
                    if field_ptrs.contains(src) {
                        field_loaded.insert(*dest);
                    }
                }
                if let MirInst::Cast {
                    dest,
                    value: MirValue::Local(src),
                    ..
                } = inst
                    && move_locals.contains(src)
                {
                    let owner = load_map.get(src).copied().unwrap_or(*src);
                    load_map.insert(*dest, owner);
                }
            }
        }

        self.check_collection_borrow_invalidation(func, &load_map, &local_names);

        // Address temporaries passed for `&x`/`^&x` must be associated with
        // the source local. Keep this separate from `load_map`, whose move
        // ownership semantics intentionally do not model ordinary addresses.
        let mut borrow_origin_map = HashMap::new();
        for block in &func.basic_blocks {
            for inst in &block.insts {
                match inst {
                    MirInst::AddressOf { dest, local_id } => {
                        borrow_origin_map.insert(*dest, *local_id);
                    }
                    MirInst::Load { dest, src }
                        if borrowed_param_locals.contains(src)
                            && matches!(local_types.get(src), Some(MirType::Ptr(_))) =>
                    {
                        borrow_origin_map.insert(*dest, *src);
                    }
                    _ => {}
                }
            }
        }

        let context = BorrowContext {
            move_locals: &move_locals,
            local_names: &local_names,
            local_types: &local_types,
            func_map,
            load_map: &load_map,
            borrow_origin_map: &borrow_origin_map,
            field_roots: &field_roots,
            borrowed_param_locals: &borrowed_param_locals,
            enum_defs,
            aggregate_names,
        };

        let (alive_in, alive_out) = self.compute_alive_in(func, &param_locals, &context);

        let mut to_insert: Vec<(usize, usize)> = Vec::new();

        let mut borrow_states: HashMap<usize, BorrowState> = HashMap::new();

        for (block_idx, block) in func.basic_blocks.iter().enumerate() {
            let mut alive = if block_idx < alive_in.len() {
                alive_in[block_idx].clone()
            } else {
                BTreeSet::new()
            };
            // Reset borrow states at block boundary (conservative: borrows don't cross blocks)
            if block_idx > 0 {
                borrow_states.clear();
            }

            for inst in &block.insts {
                if Self::is_drop_if_owned_marker(inst) {
                    continue;
                }
                self.process_inst(inst, &mut alive, &context, &mut borrow_states);
            }

            // A bound Result payload can own heap data for the duration of its
            // match arm. Resolve this marker after move/return tracking so moved
            // or returned payloads transfer ownership while consumed payloads
            // are freed on every arm path.
            for inst in &block.insts {
                if let MirInst::DropIfOwned { local } = inst
                    && alive.remove(local)
                    && !borrowed_param_locals.contains(local)
                    && !escaping_values.contains(local)
                    && !string_literal_locals.contains(local)
                {
                    to_insert.push((block_idx, *local));
                }
            }

            // Handle terminator
            match &block.terminator {
                MirTerminator::Return(value) => {
                    let return_escapes = escaping_values_by_return.get(&block_idx);
                    if let MirValue::Local(l) = value {
                        // Return transfers ownership to the caller. The returned
                        // local doesn't need to be "alive" — it could be a newly
                        // allocated value (e.g., constructor returning `this`).
                        alive.remove(l);
                    }
                    // Free all remaining alive locals at function exit (except params, Load aliases,
                    // load sources (their pointer is held by the alias), and string literals).
                    // `alive` is path-specific here: a local may escape through an aggregate on
                    // a sibling return path but still be owned and require cleanup on this one.
                    for l in &alive {
                        let is_owned_enum = local_types.get(l).is_some_and(|ty| {
                            is_tracked_aggregate_type(ty, enum_defs, aggregate_names)
                        });
                        if !borrowed_param_locals.contains(l)
                            && (!load_only.contains(l) || owned_result_payloads.contains(l))
                            && (!load_sources.contains(l)
                                || owned_result_payloads.contains(l)
                                || is_owned_enum)
                            && !string_literal_locals.contains(l)
                            && !field_loaded.contains(l)
                            && !list_get_results.contains(l)
                            && !return_escapes.is_some_and(|values| values.contains(l))
                            && !ref_deref_results.contains(l)
                        {
                            to_insert.push((block_idx, *l));
                        }
                    }
                }
                MirTerminator::CondBr {
                    cond: MirValue::Local(l),
                    ..
                } => self.check_alive(*l, &alive, &move_locals, &local_names, &local_types, "read"),
                _ => {}
            }
        }

        // A merge uses intersection so a later read is rejected if any incoming
        // edge has moved the owner. When the value is dead after the merge, free
        // it on each surviving incoming edge instead of leaking it there. Split
        // conditional edges through tiny trampoline blocks so cleanup executes
        // only on the edge that still owns the value.
        let preds = Self::build_preds(func);
        let mut edge_drops = BTreeSet::new();
        for (join_idx, join_preds) in preds.iter().enumerate() {
            if join_preds.len() < 2 {
                continue;
            }
            for &pred_idx in join_preds {
                let successors = Self::terminator_successors(
                    &func.basic_blocks[pred_idx].terminator,
                    &func.basic_blocks,
                );
                if !successors.contains(&join_idx) {
                    continue;
                }
                for local in alive_out[pred_idx].difference(&alive_in[join_idx]) {
                    let is_owned_enum = local_types.get(local).is_some_and(|ty| {
                        is_tracked_aggregate_type(ty, enum_defs, aggregate_names)
                    });
                    if borrowed_param_locals.contains(local)
                        || string_literal_locals.contains(local)
                        || escaping_values.contains(local)
                        || load_only.contains(local)
                        || (load_sources.contains(local) && !is_owned_enum)
                        || field_loaded.contains(local)
                        || list_get_results.contains(local)
                        || ref_deref_results.contains(local)
                        || owned_result_payloads.contains(local)
                        || Self::local_is_used_from(func, join_idx, *local)
                    {
                        continue;
                    }
                    edge_drops.insert((pred_idx, join_idx, *local));
                }
            }
        }
        let mut drops_by_edge: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
        for (pred_idx, join_idx, local) in edge_drops {
            drops_by_edge
                .entry((pred_idx, join_idx))
                .or_default()
                .push(local);
        }
        let mut trampoline_index = 0usize;
        for ((pred_idx, join_idx), locals) in drops_by_edge {
            let target_label = func.basic_blocks[join_idx].label.clone();
            let successors = Self::terminator_successors(
                &func.basic_blocks[pred_idx].terminator,
                &func.basic_blocks,
            );
            if successors.len() == 1 {
                to_insert.extend(locals.into_iter().map(|local| (pred_idx, local)));
                continue;
            }

            let trampoline_label = loop {
                let candidate = format!("{}_ownership_drop_{trampoline_index}", func.name);
                trampoline_index += 1;
                if !func
                    .basic_blocks
                    .iter()
                    .any(|block| block.label == candidate)
                {
                    break candidate;
                }
            };
            match &mut func.basic_blocks[pred_idx].terminator {
                MirTerminator::Br(target) if *target == target_label => {
                    *target = trampoline_label.clone();
                }
                MirTerminator::CondBr {
                    true_block,
                    false_block,
                    ..
                } => {
                    if *true_block == target_label {
                        *true_block = trampoline_label.clone();
                    }
                    if *false_block == target_label {
                        *false_block = trampoline_label.clone();
                    }
                }
                _ => continue,
            }
            let trampoline_idx = func.basic_blocks.len();
            func.basic_blocks.push(MirBasicBlock {
                label: trampoline_label,
                insts: Vec::new(),
                terminator: MirTerminator::Br(target_label),
            });
            to_insert.extend(locals.into_iter().map(|local| (trampoline_idx, local)));
        }

        // Insert by_free instructions at return points
        to_insert.sort();
        let mut per_block: Vec<Vec<usize>> = Vec::new();
        for (block_idx, local) in to_insert {
            while per_block.len() <= block_idx {
                per_block.push(Vec::new());
            }
            per_block[block_idx].push(local);
        }
        let mut next_local = func.local_count;
        for (block_idx, locals) in per_block.iter().enumerate() {
            if block_idx >= func.basic_blocks.len() {
                continue;
            }
            let block = &mut func.basic_blocks[block_idx];
            block
                .insts
                .retain(|inst| !Self::is_drop_if_owned_marker(inst));
            for local in locals {
                if let Some(inner_name) = local_types
                    .get(local)
                    .and_then(|ty| owned_option_aggregate_name(ty, aggregate_names))
                {
                    let disc_ptr = next_local;
                    let disc = disc_ptr + 1;
                    let payload_ptr = disc + 1;
                    let payload = payload_ptr + 1;
                    let payload_address = payload + 1;
                    let callback = payload_address + 1;
                    next_local += 6;
                    let option_type = local_types[local].clone();
                    block.insts.extend([
                        MirInst::Alloca {
                            dest: disc_ptr,
                            type_: MirType::I32,
                            name: "_drop_option_disc_ptr".into(),
                        },
                        MirInst::Alloca {
                            dest: disc,
                            type_: MirType::I32,
                            name: "_drop_option_disc".into(),
                        },
                        MirInst::Alloca {
                            dest: payload_ptr,
                            type_: MirType::I64,
                            name: "_drop_option_payload_ptr".into(),
                        },
                        MirInst::Alloca {
                            dest: payload,
                            type_: MirType::I64,
                            name: "_drop_option_payload".into(),
                        },
                        MirInst::Alloca {
                            dest: payload_address,
                            type_: MirType::Ptr(Box::new(MirType::U8)),
                            name: "_drop_option_payload_address".into(),
                        },
                        MirInst::Alloca {
                            dest: callback,
                            type_: MirType::Ptr(Box::new(MirType::Void)),
                            name: "_drop_option_aggregate_callback".into(),
                        },
                        MirInst::FieldPtr {
                            dest: disc_ptr,
                            ptr: *local,
                            field_index: 0,
                            struct_type: Box::new(option_type.clone()),
                        },
                        MirInst::Load {
                            dest: disc,
                            src: disc_ptr,
                        },
                        MirInst::FieldPtr {
                            dest: payload_ptr,
                            ptr: *local,
                            field_index: 1,
                            struct_type: Box::new(option_type),
                        },
                        MirInst::Load {
                            dest: payload,
                            src: payload_ptr,
                        },
                        MirInst::Cast {
                            dest: payload_address,
                            value: MirValue::Local(payload),
                            to_type: MirType::Ptr(Box::new(MirType::U8)),
                        },
                        MirInst::FnAddr {
                            dest: callback,
                            name: aggregate_drop_glue_name(inner_name),
                        },
                        MirInst::Call {
                            dest: None,
                            name: "by_enum_drop_payload_with".into(),
                            args: vec![
                                MirValue::Local(disc),
                                MirValue::Constant(MirConstant::I32(1)),
                                MirValue::Local(payload_address),
                                MirValue::Local(callback),
                            ],
                        },
                    ]);
                    continue;
                }
                if let Some(result_type) = local_types
                    .get(local)
                    .filter(|ty| result_payload_type(ty).is_some())
                {
                    let success_kind = result_payload_type(result_type)
                        .map(result_drop_kind)
                        .unwrap_or(0);
                    let disc_ptr = next_local;
                    let disc = disc_ptr + 1;
                    let payload_ptr = disc + 1;
                    let payload = payload_ptr + 1;
                    next_local += 4;
                    let abi_result_type = MirType::Struct(
                        "Result".to_string(),
                        vec![
                            ("disc".to_string(), MirType::I32),
                            ("payload".to_string(), MirType::I64),
                        ],
                    );
                    block.insts.extend([
                        MirInst::Alloca {
                            dest: disc_ptr,
                            type_: MirType::I32,
                            name: "_drop_result_disc_ptr".to_string(),
                        },
                        MirInst::Alloca {
                            dest: disc,
                            type_: MirType::I32,
                            name: "_drop_result_disc".to_string(),
                        },
                        MirInst::Alloca {
                            dest: payload_ptr,
                            type_: MirType::I64,
                            name: "_drop_result_payload_ptr".to_string(),
                        },
                        MirInst::Alloca {
                            dest: payload,
                            type_: MirType::I64,
                            name: "_drop_result_payload".to_string(),
                        },
                        MirInst::FieldPtr {
                            dest: disc_ptr,
                            ptr: *local,
                            field_index: 0,
                            struct_type: Box::new(abi_result_type.clone()),
                        },
                        MirInst::Load {
                            dest: disc,
                            src: disc_ptr,
                        },
                        MirInst::FieldPtr {
                            dest: payload_ptr,
                            ptr: *local,
                            field_index: 1,
                            struct_type: Box::new(abi_result_type),
                        },
                        MirInst::Load {
                            dest: payload,
                            src: payload_ptr,
                        },
                        MirInst::Call {
                            dest: None,
                            name: "by_result_drop".to_string(),
                            args: vec![
                                MirValue::Local(disc),
                                MirValue::Local(payload),
                                MirValue::Constant(MirConstant::I32(success_kind)),
                            ],
                        },
                    ]);
                    continue;
                }
                if let Some(MirType::Struct(enum_name, fields)) = local_types.get(local)
                    && let Some(enum_def) = enum_defs.iter().find(|def| def.name == *enum_name)
                {
                    let enum_type = MirType::Struct(enum_name.clone(), fields.clone());
                    append_enum_field_drop(
                        block,
                        &mut next_local,
                        *local,
                        &enum_type,
                        enum_def,
                        aggregate_names,
                    );
                    continue;
                }
                if let Some(aggregate_type @ MirType::Struct(aggregate_name, _)) =
                    local_types.get(local)
                    && is_known_aggregate(aggregate_name, aggregate_names)
                    && type_needs_drop(aggregate_type, aggregate_names, enum_defs)
                {
                    append_aggregate_drop(
                        block,
                        &mut next_local,
                        *local,
                        aggregate_type,
                        aggregate_names,
                        enum_defs,
                    );
                    continue;
                }
                if let Some(MirType::List(element)) = local_types.get(local)
                    && let MirType::Struct(aggregate_name, _) = element.as_ref()
                    && is_known_aggregate(aggregate_name, aggregate_names)
                    && !enum_defs
                        .iter()
                        .any(|definition| definition.name == *aggregate_name)
                    && type_needs_drop(element, aggregate_names, enum_defs)
                {
                    let callback = next_local;
                    next_local += 1;
                    block.insts.extend([
                        MirInst::Alloca {
                            dest: callback,
                            type_: MirType::Ptr(Box::new(MirType::Void)),
                            name: "_drop_list_element_callback".to_string(),
                        },
                        MirInst::FnAddr {
                            dest: callback,
                            name: aggregate_drop_glue_name(aggregate_name),
                        },
                        MirInst::Call {
                            dest: None,
                            name: "by_list_free_with".to_string(),
                            args: vec![MirValue::Local(*local), MirValue::Local(callback)],
                        },
                    ]);
                    continue;
                }
                let (free_name, mut free_args) = match local_types.get(local) {
                    Some(MirType::List(element)) => {
                        let drop_kind = list_element_drop_kind(element, aggregate_names, enum_defs);
                        if drop_kind != 0 {
                            (
                                "by_list_free_owned",
                                vec![
                                    MirValue::Local(*local),
                                    MirValue::Constant(MirConstant::I32(drop_kind)),
                                ],
                            )
                        } else {
                            ("by_list_free", vec![MirValue::Local(*local)])
                        }
                    }
                    Some(MirType::Dict(_, _)) => ("by_dict_free", vec![MirValue::Local(*local)]),
                    Some(MirType::Set(_)) => ("by_set_free", vec![MirValue::Local(*local)]),
                    Some(MirType::Queue(_)) => ("by_queue_free", vec![MirValue::Local(*local)]),
                    Some(MirType::Stack(_)) => ("by_stack_free", vec![MirValue::Local(*local)]),
                    Some(MirType::Deque(_)) => ("by_deque_free", vec![MirValue::Local(*local)]),
                    Some(MirType::LinkedList(_)) => {
                        ("by_linked_list_free", vec![MirValue::Local(*local)])
                    }
                    Some(MirType::Chan(_)) => ("by_channel_free", vec![MirValue::Local(*local)]),
                    _ => ("by_free", vec![MirValue::Local(*local)]),
                };
                block.insts.push(MirInst::Call {
                    dest: None,
                    name: free_name.to_string(),
                    args: std::mem::take(&mut free_args),
                });
            }
        }
        func.local_count = next_local;
    }

    fn is_drop_if_owned_marker(inst: &MirInst) -> bool {
        matches!(inst, MirInst::DropIfOwned { .. })
    }

    /// Process a single MIR instruction, updating the alive set.
    fn process_inst(
        &mut self,
        inst: &MirInst,
        alive: &mut BTreeSet<usize>,
        context: &BorrowContext<'_>,
        borrow_states: &mut HashMap<usize, BorrowState>,
    ) {
        let BorrowContext {
            move_locals,
            local_names,
            local_types,
            func_map,
            load_map,
            borrow_origin_map,
            ..
        } = context;
        match inst {
            // Alloca reserves storage; ownership begins at the initializing
            // Store, Load, Call or Cast, never at the slot declaration itself.
            MirInst::Alloca { .. } => {}
            MirInst::Load { dest, src } => {
                // A field pointer is only an address; validate its owning
                // aggregate when the pointer is actually dereferenced. A
                // method receiver is a borrowed parameter: its caller keeps
                // it alive for the whole call, so it is not tracked as a local
                // owner in this function.
                let owner = context.field_roots.get(src).copied().unwrap_or(*src);
                let is_borrowed_receiver = local_names
                    .get(&owner)
                    .is_some_and(|name| name == "this" || name == "self");
                if !context.borrowed_param_locals.contains(&owner) && !is_borrowed_receiver {
                    self.check_alive(owner, alive, move_locals, local_names, local_types, "read");
                }
                Self::mark_initialized_owner(*dest, alive, context);
            }
            MirInst::BinaryOp { left, right, .. } => {
                if let MirValue::Local(l) = left {
                    self.check_alive(*l, alive, move_locals, local_names, local_types, "read");
                }
                if let MirValue::Local(r) = right {
                    self.check_alive(*r, alive, move_locals, local_names, local_types, "read");
                }
            }
            MirInst::UnaryOp {
                operand: MirValue::Local(l),
                ..
            } => self.check_alive(*l, alive, move_locals, local_names, local_types, "read"),
            MirInst::Cast { dest, value, .. } => {
                // Cast between move types (e.g., list<T> → list<U>) transfers ownership:
                // the source is consumed (moved) and the dest owns the value.
                if let MirValue::Local(src) = value {
                    let src_is_move = local_types.get(src).is_some_and(is_move_type);
                    let dst_is_move = local_types.get(dest).is_some_and(is_move_type);
                    if src_is_move && dst_is_move {
                        self.check_alive(
                            *src,
                            alive,
                            move_locals,
                            local_names,
                            local_types,
                            "move",
                        );
                        if alive.contains(src) {
                            alive.remove(src);
                        }
                        let orig = *load_map.get(src).unwrap_or(src);
                        if alive.contains(&orig) && *src != orig {
                            self.check_alive(
                                orig,
                                alive,
                                move_locals,
                                local_names,
                                local_types,
                                "move",
                            );
                            alive.remove(&orig);
                        }
                    } else {
                        self.check_alive(
                            *src,
                            alive,
                            move_locals,
                            local_names,
                            local_types,
                            "read",
                        );
                    }
                }
                Self::mark_initialized_owner(*dest, alive, context);
            }
            MirInst::Store { dest, value } => {
                if let MirValue::Local(src) = value {
                    let borrowed_match_result =
                        is_result_match_temp(*dest, local_names, local_types)
                            || is_enum_match_temp(
                                *dest,
                                local_names,
                                local_types,
                                context.enum_defs,
                            )
                            || (is_aggregate_match_temp(
                                *dest,
                                local_names,
                                local_types,
                                context.aggregate_names,
                                context.enum_defs,
                            ) && !is_option_match_temp(*dest, local_names, local_types));
                    if !borrowed_match_result {
                        self.check_alive(
                            *src,
                            alive,
                            move_locals,
                            local_names,
                            local_types,
                            "move",
                        );
                        alive.remove(src);
                    }
                    // Also mark the original source of a Load alias as consumed, if still alive
                    if !borrowed_match_result
                        && let Some(&orig) = load_map.get(src)
                        && alive.contains(&orig)
                    {
                        self.check_alive(
                            orig,
                            alive,
                            move_locals,
                            local_names,
                            local_types,
                            "move",
                        );
                        alive.remove(&orig);
                    }
                }
                Self::mark_initialized_owner(*dest, alive, context);
            }
            MirInst::Call { dest, name, args } => {
                // MOVE-BY-DEFAULT: args are consumed unless the param is Borrow/MutableBorrow
                let modes = func_map.get(name);
                for (i, arg) in args.iter().enumerate() {
                    if let MirValue::Local(l) = arg {
                        let mode = modes.and_then(|m| m.get(i).copied());
                        match mode {
                            Some(ParamMode::Borrow) => {
                                self.check_alive(
                                    *l,
                                    alive,
                                    move_locals,
                                    local_names,
                                    local_types,
                                    "borrow",
                                );
                                let orig = Self::borrow_origin(*l, borrow_origin_map);
                                let state = borrow_states
                                    .get(&orig)
                                    .copied()
                                    .unwrap_or(BorrowState::Available);
                                match state {
                                    BorrowState::Exclusive => {
                                        self.errors.push(format!(
                                            "cannot borrow `{}` immutably — it is already mutably borrowed",
                                            local_names.get(&orig).cloned().unwrap_or_default()
                                        ));
                                    }
                                    _ => {
                                        let count = if let BorrowState::Shared(c) = state {
                                            c + 1
                                        } else {
                                            1
                                        };
                                        borrow_states.insert(orig, BorrowState::Shared(count));
                                    }
                                }
                            }
                            Some(ParamMode::MutableBorrow) => {
                                self.check_alive(
                                    *l,
                                    alive,
                                    move_locals,
                                    local_names,
                                    local_types,
                                    "mut borrow",
                                );
                                let orig = Self::borrow_origin(*l, borrow_origin_map);
                                let state = borrow_states
                                    .get(&orig)
                                    .copied()
                                    .unwrap_or(BorrowState::Available);
                                match state {
                                    BorrowState::Available => {
                                        borrow_states.insert(orig, BorrowState::Exclusive);
                                    }
                                    BorrowState::Shared(c) => {
                                        self.errors.push(format!(
                                            "cannot mutably borrow `{}` — it is already borrowed immutably ({} borrows active)",
                                            local_names.get(&orig).cloned().unwrap_or_default(), c
                                        ));
                                    }
                                    BorrowState::Exclusive => {
                                        self.errors.push(format!(
                                            "cannot mutably borrow `{}` — it is already mutably borrowed",
                                            local_names.get(&orig).cloned().unwrap_or_default()
                                        ));
                                    }
                                }
                            }
                            _ => {
                                // Builtins NOT in func_map: assume they DON'T consume Move args
                                let runtime_consumes = matches!(
                                    (name.as_str(), i),
                                    ("by_list_set_owned", 2)
                                        | ("by_list_push", 1)
                                        | ("by_list_insert", 2)
                                );
                                if modes.is_some() || runtime_consumes {
                                    // MOVE (default for user-defined functions)
                                    self.check_alive(
                                        *l,
                                        alive,
                                        move_locals,
                                        local_names,
                                        local_types,
                                        "move",
                                    );
                                    if alive.contains(l) {
                                        alive.remove(l);
                                    }
                                    let orig = *load_map.get(l).unwrap_or(l);
                                    if alive.contains(&orig) && *l != orig {
                                        self.check_alive(
                                            orig,
                                            alive,
                                            move_locals,
                                            local_names,
                                            local_types,
                                            "move",
                                        );
                                        alive.remove(&orig);
                                    }
                                    // A move releases all borrows on the source
                                    borrow_states.remove(&orig);
                                } else if (name == "by_ptr_write_ptr" || name == "by_ptr_write_i32")
                                    && i == 1
                                {
                                    // by_ptr_write_ptr/i32 transfers ownership of the value arg (index 1)
                                    // through the pointer — the caller is no longer responsible for it.
                                    self.check_alive(
                                        *l,
                                        alive,
                                        move_locals,
                                        local_names,
                                        local_types,
                                        "move",
                                    );
                                    if alive.contains(l) {
                                        alive.remove(l);
                                    }
                                    let orig = *load_map.get(l).unwrap_or(l);
                                    if alive.contains(&orig) && *l != orig {
                                        self.check_alive(
                                            orig,
                                            alive,
                                            move_locals,
                                            local_names,
                                            local_types,
                                            "move",
                                        );
                                        alive.remove(&orig);
                                    }
                                    borrow_states.remove(&orig);
                                } else if modes.is_none() {
                                    // Runtime/extern calls borrow arguments unless a specific
                                    // ABI operation above transfers ownership. Still validate
                                    // that borrowed values are live: skipping these checks lets
                                    // stale owners reach helpers such as strlen/print.
                                    self.check_alive(
                                        *l,
                                        alive,
                                        move_locals,
                                        local_names,
                                        local_types,
                                        "borrow",
                                    );
                                }
                            }
                        }
                    }
                }
                // Release borrows after call (borrows are released when call returns)
                for (i, arg) in args.iter().enumerate() {
                    if let MirValue::Local(l) = arg {
                        let mode = modes.and_then(|m| m.get(i).copied());
                        if matches!(mode, Some(ParamMode::Borrow | ParamMode::MutableBorrow)) {
                            let orig = Self::borrow_origin(*l, borrow_origin_map);
                            borrow_states.remove(&orig);
                        }
                    }
                }
                if let Some(d) = dest
                    && move_locals.contains(d)
                {
                    alive.insert(*d);
                }
            }
            MirInst::PtrOffset { ptr, .. } => {
                self.check_alive(*ptr, alive, move_locals, local_names, local_types, "read");
            }
            MirInst::PtrStore { ptr, value, .. } => {
                self.check_alive(*ptr, alive, move_locals, local_names, local_types, "read");
                if let MirValue::Local(id) = value {
                    self.check_alive(*id, alive, move_locals, local_names, local_types, "read");
                }
            }
            MirInst::Memcpy {
                dest_ptr_local,
                src_alloca_local,
                ..
            } => {
                self.check_alive(
                    *dest_ptr_local,
                    alive,
                    move_locals,
                    local_names,
                    local_types,
                    "read",
                );
                self.check_alive(
                    *src_alloca_local,
                    alive,
                    move_locals,
                    local_names,
                    local_types,
                    "read",
                );
            }
            MirInst::FieldPtr { .. } => {}
            MirInst::AsyncAwait { handle, .. } => {
                self.check_alive(
                    *handle,
                    alive,
                    move_locals,
                    local_names,
                    local_types,
                    "read",
                );
            }
            _ => {}
        }
    }

    fn mark_initialized_owner(
        local: usize,
        alive: &mut BTreeSet<usize>,
        context: &BorrowContext<'_>,
    ) {
        if context.move_locals.contains(&local) {
            alive.insert(local);
        } else if let Some(root) = context.field_roots.get(&local)
            && context.move_locals.contains(root)
        {
            alive.insert(*root);
        }
    }

    fn check_alive(
        &mut self,
        local: usize,
        alive: &BTreeSet<usize>,
        move_locals: &BTreeSet<usize>,
        local_names: &HashMap<usize, String>,
        _local_types: &HashMap<usize, MirType>,
        context: &str,
    ) {
        if !move_locals.contains(&local) {
            return;
        }
        if !alive.contains(&local) {
            let name = local_names
                .get(&local)
                .cloned()
                .unwrap_or_else(|| format!("%{}", local));
            self.errors.push(format!(
                "use-after-move: cannot {} `{}` (local #{}) — value has been moved",
                context, name, local
            ));
        }
    }

    fn build_local_types(&self, func: &MirFunction) -> HashMap<usize, MirType> {
        let mut types = HashMap::new();
        for block in &func.basic_blocks {
            for inst in &block.insts {
                if let MirInst::Alloca { dest, type_, .. } = inst {
                    types.insert(*dest, type_.clone());
                }
            }
        }
        types
    }

    fn build_local_names(&self, func: &MirFunction) -> HashMap<usize, String> {
        let mut names = HashMap::new();
        for block in &func.basic_blocks {
            for inst in &block.insts {
                if let MirInst::Alloca { dest, name, .. } = inst {
                    names.insert(*dest, name.clone());
                }
            }
        }
        names
    }

    fn find_move_locals(
        &self,
        func: &MirFunction,
        enum_defs: &[MirEnumDef],
        aggregate_names: &[String],
    ) -> BTreeSet<usize> {
        let mut move_locals = BTreeSet::new();
        let local_names = self.build_local_names(func);
        let local_types = self.build_local_types(func);
        // Collect list_get/dict_get result locals — these are borrowed references
        // into the list/dict internal buffer, NOT owned values. Never free them.
        let get_results: BTreeSet<usize> = func
            .basic_blocks
            .iter()
            .flat_map(|b| b.insts.iter())
            .filter_map(|inst| {
                if let MirInst::Call { dest, name, .. } = inst
                    && (name == "by_list_get" || name == "by_dict_get")
                {
                    return *dest;
                }
                None
            })
            .collect();
        // Also track Cast destinations from list_get results — these are str/struct
        // temps that hold the (casted) borrowed reference. Must NOT be freed.
        let cast_from_get: BTreeSet<usize> = func
            .basic_blocks
            .iter()
            .flat_map(|b| b.insts.iter())
            .filter_map(|inst| {
                if let MirInst::Cast { dest, value, .. } = inst
                    && let MirValue::Local(src) = value
                    && get_results.contains(src)
                {
                    return Some(*dest);
                }
                None
            })
            .collect();
        // Enum payload fields are borrowed views into the enum's inline storage.
        // A cast to the declared payload type must not create a second owner;
        // the enum's discriminant-aware destructor remains responsible for it.
        let enum_payload_field_ptrs: BTreeSet<usize> = func
            .basic_blocks
            .iter()
            .flat_map(|block| block.insts.iter())
            .filter_map(|inst| match inst {
                MirInst::FieldPtr {
                    dest,
                    field_index,
                    struct_type,
                    ..
                } if *field_index > 0
                    && matches!(struct_type.as_ref(), MirType::Struct(name, _) if enum_defs.iter().any(|def| def.name == *name)) =>
                {
                    Some(*dest)
                }
                _ => None,
            })
            .collect();
        let enum_payload_loads: BTreeSet<usize> = func
            .basic_blocks
            .iter()
            .flat_map(|block| block.insts.iter())
            .filter_map(|inst| match inst {
                MirInst::Load { dest, src } if enum_payload_field_ptrs.contains(src) => Some(*dest),
                _ => None,
            })
            .collect();
        let enum_payload_casts: BTreeSet<usize> = func
            .basic_blocks
            .iter()
            .flat_map(|block| block.insts.iter())
            .filter_map(|inst| match inst {
                MirInst::Cast {
                    dest,
                    value: MirValue::Local(src),
                    ..
                } if enum_payload_loads.contains(src) => Some(*dest),
                _ => None,
            })
            .collect();
        // Carry the borrowed provenance through local casts, stores and reloads.
        // Otherwise `item = items[index]` becomes a second owner and its cleanup
        // frees a handle still owned by the collection (or double-frees it).
        let mut borrowed_collection_aliases: BTreeSet<usize> =
            get_results.union(&cast_from_get).copied().collect();
        loop {
            let before = borrowed_collection_aliases.len();
            for block in &func.basic_blocks {
                for inst in &block.insts {
                    match inst {
                        MirInst::Cast {
                            dest,
                            value: MirValue::Local(src),
                            ..
                        }
                        | MirInst::Load { dest, src }
                            if borrowed_collection_aliases.contains(src) =>
                        {
                            borrowed_collection_aliases.insert(*dest);
                        }
                        MirInst::Store {
                            dest,
                            value: MirValue::Local(src),
                        } if borrowed_collection_aliases.contains(src) => {
                            borrowed_collection_aliases.insert(*dest);
                        }
                        _ => {}
                    }
                }
            }
            if borrowed_collection_aliases.len() == before {
                break;
            }
        }
        let exclude: BTreeSet<usize> = borrowed_collection_aliases
            .into_iter()
            .chain(enum_payload_loads)
            .chain(enum_payload_casts)
            .collect();
        let loaded_field_ptrs: BTreeSet<usize> = func
            .basic_blocks
            .iter()
            .flat_map(|block| block.insts.iter())
            .filter_map(|inst| match inst {
                MirInst::Load { src, .. } => Some(*src),
                _ => None,
            })
            .collect();
        let mut result_aliases = HashMap::new();
        let mut inspected_results = BTreeSet::new();
        for block in &func.basic_blocks {
            for inst in &block.insts {
                match inst {
                    MirInst::Load { dest, src } => {
                        result_aliases.insert(*dest, *src);
                    }
                    MirInst::Store {
                        dest,
                        value: MirValue::Local(src),
                    } if is_result_match_temp(*dest, &local_names, &local_types) => {
                        result_aliases.insert(*dest, *src);
                    }
                    MirInst::FieldPtr {
                        dest,
                        ptr,
                        struct_type,
                        ..
                    } if result_payload_type(struct_type).is_some()
                        && loaded_field_ptrs.contains(dest) =>
                    {
                        // A result field read (match/error propagation) consumes
                        // the tagged aggregate; its extracted payload owns the
                        // active resource from this point onward.
                        inspected_results.insert(*ptr);
                    }
                    _ => {}
                }
            }
        }
        let mut inspected_result_aliases = BTreeSet::new();
        for mut local in inspected_results {
            let mut visited = BTreeSet::new();
            while visited.insert(local) {
                inspected_result_aliases.insert(local);
                let Some(source) = result_aliases.get(&local) else {
                    break;
                };
                local = *source;
            }
        }
        for block in &func.basic_blocks {
            for inst in &block.insts {
                if let MirInst::Alloca { dest, name, type_ } = inst {
                    // Skip string constants (global string refs — not heap-allocated)
                    if name.starts_with("_lit_const") {
                        continue;
                    }
                    // Skip list_get/dict_get results and their casts (borrowed, not owned)
                    if exclude.contains(dest) {
                        continue;
                    }
                    let is_owned_enum = matches!(type_, MirType::Struct(name, _) if enum_defs.iter().any(|def| def.name == *name));
                    let owned_option =
                        owned_option_aggregate_name(type_, aggregate_names).is_some();
                    let is_owned_aggregate = type_needs_drop(type_, aggregate_names, enum_defs)
                        && (!owned_option || !name.starts_with('_'));
                    let is_owned_option = !name.starts_with('_') && owned_option;
                    if (is_move_type(type_)
                        || result_payload_type(type_).is_some()
                        || is_owned_enum
                        || is_owned_aggregate
                        || is_owned_option)
                        && !inspected_result_aliases.contains(dest)
                        && !(is_owned_enum && matches!(name.as_str(), "_mvtmp"))
                    {
                        move_locals.insert(*dest);
                    }
                }
            }
        }
        move_locals
    }
}

fn result_payload_type(ty: &MirType) -> Option<&MirType> {
    let MirType::Struct(name, fields) = ty else {
        return None;
    };
    if name != "Result" && !name.starts_with("Result__") {
        return None;
    }
    fields
        .iter()
        .find(|(field, _)| field == "payload")
        .map(|(_, payload)| payload)
}

fn owned_option_aggregate_name<'a>(
    ty: &'a MirType,
    aggregate_names: &'a [String],
) -> Option<&'a str> {
    let MirType::Struct(name, _) = ty else {
        return None;
    };
    let inner = name.strip_prefix("Option__")?;
    fn owns_supported_payload(name: &str, aggregate_names: &[String]) -> bool {
        if let Some(nested) = name.strip_prefix("Option__") {
            return owns_supported_payload(nested, aggregate_names);
        }
        aggregate_names
            .iter()
            .any(|aggregate| name == aggregate || name.starts_with(&format!("{aggregate}__")))
    }
    owns_supported_payload(inner, aggregate_names).then_some(inner)
}

fn is_result_match_temp(
    local: usize,
    local_names: &HashMap<usize, String>,
    local_types: &HashMap<usize, MirType>,
) -> bool {
    local_names.get(&local).is_some_and(|name| name == "_mvtmp")
        && local_types
            .get(&local)
            .is_some_and(|ty| result_payload_type(ty).is_some())
}

fn is_option_match_temp(
    local: usize,
    local_names: &HashMap<usize, String>,
    local_types: &HashMap<usize, MirType>,
) -> bool {
    local_names.get(&local).is_some_and(|name| name == "_mvtmp")
        && local_types.get(&local).is_some_and(
            |ty| matches!(ty, MirType::Struct(name, _) if name.starts_with("Option__")),
        )
}

fn is_enum_match_temp(
    local: usize,
    local_names: &HashMap<usize, String>,
    local_types: &HashMap<usize, MirType>,
    enum_defs: &[MirEnumDef],
) -> bool {
    local_names.get(&local).is_some_and(|name| name == "_mvtmp")
        && local_types.get(&local).is_some_and(|ty| {
            matches!(ty, MirType::Struct(name, _) if enum_defs.iter().any(|def| def.name == *name))
        })
}

fn is_aggregate_match_temp(
    local: usize,
    local_names: &HashMap<usize, String>,
    local_types: &HashMap<usize, MirType>,
    aggregate_names: &[String],
    enum_defs: &[MirEnumDef],
) -> bool {
    local_names.get(&local).is_some_and(|name| name == "_mvtmp")
        && local_types
            .get(&local)
            .is_some_and(|ty| type_needs_drop(ty, aggregate_names, enum_defs))
}

fn result_drop_kind(payload: &MirType) -> i32 {
    match payload {
        MirType::Str | MirType::Box(_) => 1,
        MirType::List(element) => {
            let child_kind = result_drop_kind(element);
            if child_kind == 0 { 2 } else { 100 + child_kind }
        }
        MirType::Dict(_, _) => 3,
        MirType::Set(_) => 4,
        MirType::Queue(_) => 5,
        MirType::Stack(_) => 6,
        MirType::Deque(_) => 7,
        MirType::LinkedList(_) => 8,
        MirType::Chan(_) => 9,
        _ => 0,
    }
}

fn collect_list_aggregate_types(ty: &MirType, found: &mut BTreeMap<String, MirType>) {
    match ty {
        MirType::List(element) => {
            if let MirType::Struct(name, _) = element.as_ref() {
                found.insert(name.clone(), element.as_ref().clone());
            }
            collect_list_aggregate_types(element, found);
        }
        MirType::Struct(_, fields) => {
            for (_, field_type) in fields {
                collect_list_aggregate_types(field_type, found);
            }
        }
        MirType::Dict(key, value) => {
            collect_list_aggregate_types(key, found);
            collect_list_aggregate_types(value, found);
        }
        MirType::Set(element)
        | MirType::Queue(element)
        | MirType::Stack(element)
        | MirType::Deque(element)
        | MirType::LinkedList(element)
        | MirType::Chan(element)
        | MirType::Box(element)
        | MirType::Ptr(element)
        | MirType::Array(element, _)
        | MirType::Slice(element) => collect_list_aggregate_types(element, found),
        _ => {}
    }
}

fn collect_aggregate_drop_types(
    ty: &MirType,
    aggregate_names: &[String],
    found: &mut BTreeMap<String, MirType>,
    glue_names: &mut BTreeSet<String>,
) {
    match ty {
        MirType::Struct(name, fields) => {
            if let Some(inner_name) = owned_option_aggregate_name(ty, aggregate_names) {
                found.insert(name.clone(), ty.clone());
                glue_names.insert(name.clone());
                glue_names.insert(inner_name.to_string());
                if inner_name.starts_with("Option__") {
                    let inner_type = MirType::Struct(
                        inner_name.to_string(),
                        vec![
                            ("disc".into(), MirType::I32),
                            ("payload".into(), MirType::I64),
                        ],
                    );
                    collect_aggregate_drop_types(&inner_type, aggregate_names, found, glue_names);
                }
            }
            if is_known_aggregate(name, aggregate_names) {
                found.insert(name.clone(), ty.clone());
                glue_names.insert(name.clone());
            }
            for (_, field_type) in fields {
                collect_aggregate_drop_types(field_type, aggregate_names, found, glue_names);
            }
        }
        MirType::Dict(key, value) => {
            collect_aggregate_drop_types(key, aggregate_names, found, glue_names);
            collect_aggregate_drop_types(value, aggregate_names, found, glue_names);
        }
        MirType::List(element)
        | MirType::Set(element)
        | MirType::Queue(element)
        | MirType::Stack(element)
        | MirType::Deque(element)
        | MirType::LinkedList(element)
        | MirType::Chan(element)
        | MirType::Box(element)
        | MirType::Array(element, _)
        | MirType::Slice(element) => {
            collect_aggregate_drop_types(element, aggregate_names, found, glue_names)
        }
        _ => {}
    }
}

fn append_option_payload_drop(
    block: &mut MirBasicBlock,
    next_local: &mut usize,
    option_ptr: usize,
    option_type: &MirType,
    payload_glue_name: &str,
) {
    let disc_ptr = *next_local;
    let disc = disc_ptr + 1;
    let payload_ptr = disc + 1;
    let payload = payload_ptr + 1;
    let payload_address = payload + 1;
    let callback = payload_address + 1;
    *next_local += 6;
    block.insts.extend([
        MirInst::Alloca {
            dest: disc_ptr,
            type_: MirType::I32,
            name: "_drop_nested_option_disc_ptr".into(),
        },
        MirInst::Alloca {
            dest: disc,
            type_: MirType::I32,
            name: "_drop_nested_option_disc".into(),
        },
        MirInst::Alloca {
            dest: payload_ptr,
            type_: MirType::I64,
            name: "_drop_nested_option_payload_ptr".into(),
        },
        MirInst::Alloca {
            dest: payload,
            type_: MirType::I64,
            name: "_drop_nested_option_payload".into(),
        },
        MirInst::Alloca {
            dest: payload_address,
            type_: MirType::Ptr(Box::new(MirType::U8)),
            name: "_drop_nested_option_payload_address".into(),
        },
        MirInst::Alloca {
            dest: callback,
            type_: MirType::Ptr(Box::new(MirType::Void)),
            name: "_drop_nested_option_callback".into(),
        },
        MirInst::FieldPtr {
            dest: disc_ptr,
            ptr: option_ptr,
            field_index: 0,
            struct_type: Box::new(option_type.clone()),
        },
        MirInst::Load {
            dest: disc,
            src: disc_ptr,
        },
        MirInst::FieldPtr {
            dest: payload_ptr,
            ptr: option_ptr,
            field_index: 1,
            struct_type: Box::new(option_type.clone()),
        },
        MirInst::Load {
            dest: payload,
            src: payload_ptr,
        },
        MirInst::Cast {
            dest: payload_address,
            value: MirValue::Local(payload),
            to_type: MirType::Ptr(Box::new(MirType::U8)),
        },
        MirInst::FnAddr {
            dest: callback,
            name: payload_glue_name.to_string(),
        },
        MirInst::Call {
            dest: None,
            name: "by_enum_drop_payload_with".into(),
            args: vec![
                MirValue::Local(disc),
                MirValue::Constant(MirConstant::I32(1)),
                MirValue::Local(payload_address),
                MirValue::Local(callback),
            ],
        },
    ]);
}

fn aggregate_drop_glue(
    aggregate_type: MirType,
    aggregate_names: &[String],
    enum_defs: &[MirEnumDef],
) -> MirFunction {
    let MirType::Struct(name, _) = &aggregate_type else {
        unreachable!("aggregate drop glue requires a struct type")
    };
    let mut function = MirFunction::new(aggregate_drop_glue_name(name));
    function.params = vec![aggregate_type.clone()];
    function.param_modes = vec![ParamMode::Borrow];
    function.local_count = 1;
    let mut block = MirBasicBlock::new("entry");
    block.insts.extend([
        MirInst::Alloca {
            dest: 0,
            type_: aggregate_type.clone(),
            name: "_drop_aggregate_value".to_string(),
        },
        MirInst::Store {
            dest: 0,
            value: MirValue::Param(0),
        },
    ]);
    let mut next_local = 1;
    if let Some(inner_name) = owned_option_aggregate_name(&aggregate_type, aggregate_names) {
        append_option_payload_drop(
            &mut block,
            &mut next_local,
            0,
            &aggregate_type,
            &aggregate_drop_glue_name(inner_name),
        );
    } else if let MirType::Struct(enum_name, _) = &aggregate_type
        && let Some(enum_def) = enum_defs
            .iter()
            .find(|definition| definition.name == *enum_name)
    {
        append_enum_field_drop(
            &mut block,
            &mut next_local,
            0,
            &aggregate_type,
            enum_def,
            aggregate_names,
        );
    } else {
        append_aggregate_drop(
            &mut block,
            &mut next_local,
            0,
            &aggregate_type,
            aggregate_names,
            enum_defs,
        );
    }
    block.insts.push(MirInst::Call {
        dest: None,
        name: "by_free".to_string(),
        args: vec![MirValue::Local(0)],
    });
    block.terminator = MirTerminator::Return(MirValue::Constant(MirConstant::Void));
    function.basic_blocks.push(block);
    function.local_count = next_local;
    function
}

fn list_element_drop_kind(
    element: &MirType,
    aggregate_names: &[String],
    enum_defs: &[MirEnumDef],
) -> i32 {
    match element {
        MirType::List(nested) => {
            let child_kind = list_element_drop_kind(nested, aggregate_names, enum_defs);
            if child_kind == 0 { 2 } else { 100 + child_kind }
        }
        MirType::Struct(name, fields)
            if is_known_aggregate(name, aggregate_names)
                && !enum_defs.iter().any(|definition| definition.name == *name)
                && !fields
                    .iter()
                    .any(|(_, field)| type_needs_drop(field, aggregate_names, enum_defs)) =>
        {
            // Scalar-only aggregates are stored as a by_alloc-backed pointer
            // in list storage. Their fields need no drop glue, but the backing
            // allocation still must be released.
            1
        }
        _ => result_drop_kind(element),
    }
}

fn is_known_aggregate(name: &str, aggregate_names: &[String]) -> bool {
    aggregate_names
        .iter()
        .any(|base| name == base || name.starts_with(&format!("{base}__")))
}

fn type_needs_drop(ty: &MirType, aggregate_names: &[String], enum_defs: &[MirEnumDef]) -> bool {
    // Option aggregates have discriminant-aware glue in `aggregate_drop_glue`
    // and `append_aggregate_drop`; they still need to participate in owner
    // tracking so locals and aggregate fields actually reach that cleanup.
    type_needs_drop_inner(ty, aggregate_names, enum_defs, &mut BTreeSet::new())
}

fn type_needs_drop_inner(
    ty: &MirType,
    aggregate_names: &[String],
    enum_defs: &[MirEnumDef],
    visited: &mut BTreeSet<String>,
) -> bool {
    if result_drop_kind(ty) != 0 {
        return true;
    }
    if owned_option_aggregate_name(ty, aggregate_names).is_some() {
        return true;
    }
    let MirType::Struct(name, fields) = ty else {
        return false;
    };
    if owned_option_aggregate_name(ty, aggregate_names).is_some() {
        return true;
    }
    if let Some(enum_def) = enum_defs.iter().find(|enum_def| enum_def.name == *name) {
        if !visited.insert(name.clone()) {
            return false;
        }
        return enum_def.variants.iter().any(|variant| {
            variant
                .payload
                .iter()
                .any(|payload| type_needs_drop_inner(payload, aggregate_names, enum_defs, visited))
        });
    }
    is_known_aggregate(name, aggregate_names)
        && fields.iter().any(|(_, field_type)| {
            type_needs_drop_inner(field_type, aggregate_names, enum_defs, visited)
        })
}

fn is_tracked_aggregate_type(
    ty: &MirType,
    enum_defs: &[MirEnumDef],
    aggregate_names: &[String],
) -> bool {
    matches!(ty, MirType::Struct(name, _) if enum_defs.iter().any(|def| def.name == *name))
        || type_needs_drop(ty, aggregate_names, enum_defs)
}

fn append_aggregate_drop(
    block: &mut MirBasicBlock,
    next_local: &mut usize,
    base_ptr: usize,
    aggregate_type: &MirType,
    aggregate_names: &[String],
    enum_defs: &[MirEnumDef],
) {
    let MirType::Struct(_, fields) = aggregate_type else {
        return;
    };
    for (field_index, (_, field_type)) in fields.iter().enumerate().rev() {
        if !type_needs_drop_inner(field_type, aggregate_names, enum_defs, &mut BTreeSet::new()) {
            continue;
        }
        let field_ptr = *next_local;
        *next_local += 1;
        block.insts.push(MirInst::Alloca {
            dest: field_ptr,
            type_: MirType::Ptr(Box::new(field_type.clone())),
            name: format!("_drop_aggregate_field_{field_index}_ptr"),
        });
        block.insts.push(MirInst::FieldPtr {
            dest: field_ptr,
            ptr: base_ptr,
            field_index,
            struct_type: Box::new(aggregate_type.clone()),
        });

        if let Some(inner_name) = owned_option_aggregate_name(field_type, aggregate_names) {
            let disc_ptr = *next_local;
            let disc = disc_ptr + 1;
            let payload_ptr = disc + 1;
            let payload = payload_ptr + 1;
            let payload_address = payload + 1;
            let callback = payload_address + 1;
            *next_local += 6;
            block.insts.extend([
                MirInst::Alloca {
                    dest: disc_ptr,
                    type_: MirType::I32,
                    name: format!("_drop_option_field_{field_index}_disc_ptr"),
                },
                MirInst::Alloca {
                    dest: disc,
                    type_: MirType::I32,
                    name: format!("_drop_option_field_{field_index}_disc"),
                },
                MirInst::Alloca {
                    dest: payload_ptr,
                    type_: MirType::I64,
                    name: format!("_drop_option_field_{field_index}_payload_ptr"),
                },
                MirInst::Alloca {
                    dest: payload,
                    type_: MirType::I64,
                    name: format!("_drop_option_field_{field_index}_payload"),
                },
                MirInst::Alloca {
                    dest: payload_address,
                    type_: MirType::Ptr(Box::new(MirType::U8)),
                    name: format!("_drop_option_field_{field_index}_payload_address"),
                },
                MirInst::Alloca {
                    dest: callback,
                    type_: MirType::Ptr(Box::new(MirType::Void)),
                    name: format!("_drop_option_field_{field_index}_callback"),
                },
                MirInst::FieldPtr {
                    dest: disc_ptr,
                    ptr: field_ptr,
                    field_index: 0,
                    struct_type: Box::new(field_type.clone()),
                },
                MirInst::Load {
                    dest: disc,
                    src: disc_ptr,
                },
                MirInst::FieldPtr {
                    dest: payload_ptr,
                    ptr: field_ptr,
                    field_index: 1,
                    struct_type: Box::new(field_type.clone()),
                },
                MirInst::Load {
                    dest: payload,
                    src: payload_ptr,
                },
                MirInst::Cast {
                    dest: payload_address,
                    value: MirValue::Local(payload),
                    to_type: MirType::Ptr(Box::new(MirType::U8)),
                },
                MirInst::FnAddr {
                    dest: callback,
                    name: aggregate_drop_glue_name(inner_name),
                },
                MirInst::Call {
                    dest: None,
                    name: "by_enum_drop_payload_with".into(),
                    args: vec![
                        MirValue::Local(disc),
                        MirValue::Constant(MirConstant::I32(1)),
                        MirValue::Local(payload_address),
                        MirValue::Local(callback),
                    ],
                },
            ]);
            continue;
        }

        if let MirType::Struct(enum_name, enum_fields) = field_type
            && let Some(enum_def) = enum_defs.iter().find(|def| def.name == *enum_name)
        {
            append_enum_field_drop(
                block,
                next_local,
                field_ptr,
                &MirType::Struct(enum_name.clone(), enum_fields.clone()),
                enum_def,
                aggregate_names,
            );
            continue;
        }

        if let MirType::Struct(_, _) = field_type {
            append_aggregate_drop(
                block,
                next_local,
                field_ptr,
                field_type,
                aggregate_names,
                enum_defs,
            );
            continue;
        }

        let drop_kind = result_drop_kind(field_type);
        if drop_kind == 0 {
            continue;
        }
        let payload = *next_local;
        let payload_address = payload + 1;
        *next_local += 2;
        block.insts.extend([
            MirInst::Alloca {
                dest: payload,
                type_: field_type.clone(),
                name: format!("_drop_aggregate_field_{field_index}"),
            },
            MirInst::Alloca {
                dest: payload_address,
                type_: MirType::Ptr(Box::new(MirType::U8)),
                name: format!("_drop_aggregate_field_{field_index}_address"),
            },
            MirInst::Load {
                dest: payload,
                src: field_ptr,
            },
            MirInst::Cast {
                dest: payload_address,
                value: MirValue::Local(payload),
                to_type: MirType::Ptr(Box::new(MirType::U8)),
            },
            MirInst::Call {
                dest: None,
                name: "by_enum_drop_payload".to_string(),
                args: vec![
                    MirValue::Constant(MirConstant::I32(0)),
                    MirValue::Constant(MirConstant::I32(0)),
                    MirValue::Local(payload_address),
                    MirValue::Constant(MirConstant::I32(drop_kind)),
                ],
            },
        ]);
    }
}

fn append_enum_field_drop(
    block: &mut MirBasicBlock,
    next_local: &mut usize,
    enum_ptr: usize,
    enum_type: &MirType,
    enum_def: &MirEnumDef,
    aggregate_names: &[String],
) {
    let MirType::Struct(_, fields) = enum_type else {
        return;
    };
    let disc_ptr = *next_local;
    let disc = disc_ptr + 1;
    *next_local += 2;
    block.insts.extend([
        MirInst::Alloca {
            dest: disc_ptr,
            type_: MirType::Ptr(Box::new(MirType::I32)),
            name: format!("_drop_{}_disc_ptr", enum_def.name),
        },
        MirInst::Alloca {
            dest: disc,
            type_: MirType::I32,
            name: format!("_drop_{}_disc", enum_def.name),
        },
        MirInst::FieldPtr {
            dest: disc_ptr,
            ptr: enum_ptr,
            field_index: 0,
            struct_type: Box::new(enum_type.clone()),
        },
        MirInst::Load {
            dest: disc,
            src: disc_ptr,
        },
    ]);

    for (variant_index, variant) in enum_def.variants.iter().enumerate() {
        for (payload_index, payload_type) in variant.payload.iter().enumerate() {
            if let MirType::Struct(aggregate_name, _) = payload_type
                && is_known_aggregate(aggregate_name, aggregate_names)
            {
                let payload_ptr = *next_local;
                let payload = payload_ptr + 1;
                let payload_address = payload + 1;
                let callback = payload_address + 1;
                *next_local += 4;
                block.insts.extend([
                    MirInst::Alloca {
                        dest: payload_ptr,
                        type_: MirType::Ptr(Box::new(MirType::I64)),
                        name: format!("_drop_{}_{}_ptr", variant.name, payload_index),
                    },
                    MirInst::Alloca {
                        dest: payload,
                        type_: MirType::I64,
                        name: format!("_drop_{}_{}", variant.name, payload_index),
                    },
                    MirInst::Alloca {
                        dest: payload_address,
                        type_: MirType::Ptr(Box::new(MirType::U8)),
                        name: format!("_drop_{}_{}_address", variant.name, payload_index),
                    },
                    MirInst::Alloca {
                        dest: callback,
                        type_: MirType::Ptr(Box::new(MirType::Void)),
                        name: format!("_drop_{}_{}_callback", variant.name, payload_index),
                    },
                    MirInst::FieldPtr {
                        dest: payload_ptr,
                        ptr: enum_ptr,
                        field_index: payload_index + 1,
                        struct_type: Box::new(enum_type.clone()),
                    },
                    MirInst::Load {
                        dest: payload,
                        src: payload_ptr,
                    },
                    MirInst::Cast {
                        dest: payload_address,
                        value: MirValue::Local(payload),
                        to_type: MirType::Ptr(Box::new(MirType::U8)),
                    },
                    MirInst::FnAddr {
                        dest: callback,
                        name: aggregate_drop_glue_name(aggregate_name),
                    },
                    MirInst::Call {
                        dest: None,
                        name: "by_enum_drop_payload_with".to_string(),
                        args: vec![
                            MirValue::Local(disc),
                            MirValue::Constant(MirConstant::I32(variant_index as i32)),
                            MirValue::Local(payload_address),
                            MirValue::Local(callback),
                        ],
                    },
                ]);
                continue;
            }
            let drop_kind = result_drop_kind(payload_type);
            if drop_kind == 0 {
                continue;
            }
            let payload_ptr = *next_local;
            let payload = payload_ptr + 1;
            let payload_address = payload + 1;
            *next_local += 3;
            let storage_type = fields
                .get(payload_index + 1)
                .map(|(_, ty)| ty.clone())
                .unwrap_or(MirType::I64);
            block.insts.extend([
                MirInst::Alloca {
                    dest: payload_ptr,
                    type_: MirType::Ptr(Box::new(storage_type.clone())),
                    name: format!("_drop_{}_{}_ptr", variant.name, payload_index),
                },
                MirInst::Alloca {
                    dest: payload,
                    type_: storage_type,
                    name: format!("_drop_{}_{}", variant.name, payload_index),
                },
                MirInst::Alloca {
                    dest: payload_address,
                    type_: MirType::Ptr(Box::new(MirType::U8)),
                    name: format!("_drop_{}_{}_address", variant.name, payload_index),
                },
                MirInst::FieldPtr {
                    dest: payload_ptr,
                    ptr: enum_ptr,
                    field_index: payload_index + 1,
                    struct_type: Box::new(enum_type.clone()),
                },
                MirInst::Load {
                    dest: payload,
                    src: payload_ptr,
                },
                MirInst::Cast {
                    dest: payload_address,
                    value: MirValue::Local(payload),
                    to_type: MirType::Ptr(Box::new(MirType::U8)),
                },
                MirInst::Call {
                    dest: None,
                    name: "by_enum_drop_payload".to_string(),
                    args: vec![
                        MirValue::Local(disc),
                        MirValue::Constant(MirConstant::I32(variant_index as i32)),
                        MirValue::Local(payload_address),
                        MirValue::Constant(MirConstant::I32(drop_kind)),
                    ],
                },
            ]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mir::is_move_type;

    #[test]
    fn unused_local_owned_option_is_tracked_for_scope_cleanup() {
        let option_type = MirType::Struct(
            "Option__OwnedItem".into(),
            vec![
                ("disc".into(), MirType::I32),
                ("payload".into(), MirType::I64),
            ],
        );
        let function = MirFunction {
            name: "discard_option".into(),
            params: vec![],
            param_modes: vec![],
            return_type: MirType::Void,
            is_fallible: false,
            is_const: false,
            basic_blocks: vec![MirBasicBlock {
                label: "entry".into(),
                insts: vec![
                    MirInst::Alloca {
                        dest: 0,
                        type_: option_type,
                        name: "item".into(),
                    },
                    MirInst::Call {
                        dest: Some(0),
                        name: "make_owned_option".into(),
                        args: vec![],
                    },
                ],
                terminator: MirTerminator::Return(MirValue::Constant(MirConstant::Void)),
            }],
            local_count: 1,
        };
        let tracked = BorrowAnalysis::new().find_move_locals(&function, &[], &["OwnedItem".into()]);
        assert!(tracked.contains(&0), "owned local Option must be tracked");

        let mut function = function;
        function.basic_blocks[0].insts.push(MirInst::Alloca {
            dest: 1,
            type_: MirType::Struct(
                "Option__OwnedItem".into(),
                vec![
                    ("disc".into(), MirType::I32),
                    ("payload".into(), MirType::I64),
                ],
            ),
            name: "_option_temp".into(),
        });
        function.basic_blocks[0].insts.extend([
            MirInst::Call {
                dest: Some(1),
                name: "make_owned_option".into(),
                args: vec![],
            },
            MirInst::Store {
                dest: 0,
                value: MirValue::Local(1),
            },
        ]);
        function.local_count = 2;
        let mut module = MirModule {
            functions: vec![function],
            aggregate_names: vec!["OwnedItem".into()],
            ..MirModule::new()
        };
        BorrowAnalysis::new().run(&mut module);
        assert!(module.functions[0].basic_blocks[0].insts.iter().any(|inst| {
            matches!(inst, MirInst::Call { name, .. } if name == "by_enum_drop_payload_with")
        }));
    }

    #[test]
    fn owned_enum_drop_dispatches_only_to_variant_payload_destructors() {
        let enum_type = MirType::Struct(
            "Payload".to_string(),
            vec![
                ("disc".to_string(), MirType::I32),
                ("payload_0".to_string(), MirType::I64),
            ],
        );
        let function = MirFunction {
            name: "main".to_string(),
            params: vec![],
            param_modes: vec![],
            return_type: MirType::Void,
            is_fallible: false,
            is_const: false,
            basic_blocks: vec![MirBasicBlock {
                label: "entry".to_string(),
                insts: vec![
                    MirInst::Alloca {
                        dest: 0,
                        type_: enum_type.clone(),
                        name: "value".to_string(),
                    },
                    MirInst::Call {
                        dest: Some(0),
                        name: "make_payload".to_string(),
                        args: vec![],
                    },
                ],
                terminator: MirTerminator::Return(MirValue::Constant(MirConstant::Void)),
            }],
            local_count: 1,
        };
        let mut module = MirModule {
            functions: vec![function],
            enum_defs: vec![MirEnumDef {
                name: "Payload".to_string(),
                variants: vec![
                    MirEnumVariant {
                        name: "Text".to_string(),
                        payload: vec![MirType::Str],
                    },
                    MirEnumVariant {
                        name: "Number".to_string(),
                        payload: vec![MirType::I32],
                    },
                ],
            }],
            ..MirModule::new()
        };

        BorrowAnalysis::new().run(&mut module);

        let insts = &module.functions[0].basic_blocks[0].insts;
        let drops: Vec<_> = insts
            .iter()
            .filter_map(|inst| match inst {
                MirInst::Call { name, args, .. } if name == "by_enum_drop_payload" => Some(args),
                _ => None,
            })
            .collect();
        assert_eq!(drops.len(), 1);
        assert_eq!(drops[0][1], MirValue::Constant(MirConstant::I32(0)));
        assert_eq!(drops[0][3], MirValue::Constant(MirConstant::I32(1)));
        assert!(
            insts
                .iter()
                .any(|inst| matches!(inst, MirInst::FieldPtr { field_index: 1, .. }))
        );
    }

    #[test]
    fn test_move_type_classification() {
        assert!(!is_move_type(&MirType::I32));
        assert!(!is_move_type(&MirType::F64));
        assert!(!is_move_type(&MirType::Bool));
        assert!(!is_move_type(&MirType::Ptr(Box::new(MirType::I32))));
        assert!(is_move_type(&MirType::Str));
        assert!(is_move_type(&MirType::List(Box::new(MirType::I32))));
        assert!(!is_move_type(&MirType::Struct("Point".to_string(), vec![])));
        assert!(!is_move_type(&MirType::Array(Box::new(MirType::I32), 0)));
    }

    #[test]
    fn only_result_aggregate_match_temporaries_are_borrowed() {
        let names = HashMap::from([(0, "_mvtmp".to_string()), (1, "_mvtmp".to_string())]);
        let types = HashMap::from([
            (
                0,
                MirType::Struct(
                    "Result__str".to_string(),
                    vec![
                        ("disc".to_string(), MirType::I32),
                        ("payload".to_string(), MirType::Str),
                    ],
                ),
            ),
            (1, MirType::Str),
        ]);

        assert!(is_result_match_temp(0, &names, &types));
        assert!(!is_result_match_temp(1, &names, &types));
    }

    #[test]
    fn discarded_result_inserts_variant_aware_runtime_drop() {
        let result_type = MirType::Struct(
            "Result__List_i32".to_string(),
            vec![
                ("disc".to_string(), MirType::I32),
                ("payload".to_string(), MirType::List(Box::new(MirType::I32))),
            ],
        );
        let func = MirFunction {
            name: "discard_result".to_string(),
            params: vec![],
            return_type: MirType::Void,
            is_fallible: false,
            is_const: false,
            basic_blocks: vec![MirBasicBlock {
                label: "entry".to_string(),
                insts: vec![
                    MirInst::Alloca {
                        dest: 0,
                        type_: result_type,
                        name: "discarded".to_string(),
                    },
                    MirInst::Call {
                        dest: Some(0),
                        name: "make_result".to_string(),
                        args: vec![],
                    },
                ],
                terminator: MirTerminator::Return(MirValue::Constant(MirConstant::Void)),
            }],
            local_count: 1,
            param_modes: vec![],
        };
        let mut module = MirModule {
            functions: vec![func],
            globals: vec![],
            links: vec![],
            enum_defs: vec![],
            aggregate_names: vec![],
        };

        BorrowAnalysis::new().run(&mut module);

        let insts = &module.functions[0].basic_blocks[0].insts;
        assert!(insts.iter().any(|inst| matches!(
            inst,
            MirInst::Call { name, args, .. }
                if name == "by_result_drop"
                    && args.len() == 3
                    && args[2] == MirValue::Constant(MirConstant::I32(2))
        )));
    }

    #[test]
    fn result_drop_kind_covers_native_owned_payload_families() {
        let cases = [
            (MirType::Str, 1),
            (MirType::Box(Box::new(MirType::I32)), 1),
            (MirType::List(Box::new(MirType::I32)), 2),
            (MirType::List(Box::new(MirType::Str)), 101),
            (
                MirType::List(Box::new(MirType::List(Box::new(MirType::Str)))),
                201,
            ),
            (
                MirType::Dict(Box::new(MirType::Str), Box::new(MirType::I32)),
                3,
            ),
            (MirType::Set(Box::new(MirType::I32)), 4),
            (MirType::Queue(Box::new(MirType::I32)), 5),
            (MirType::Stack(Box::new(MirType::I32)), 6),
            (MirType::Deque(Box::new(MirType::I32)), 7),
            (MirType::LinkedList(Box::new(MirType::I32)), 8),
            (MirType::Chan(Box::new(MirType::I32)), 9),
            (MirType::I64, 0),
        ];

        for (payload, expected_kind) in cases {
            assert_eq!(result_drop_kind(&payload), expected_kind, "{payload:?}");
        }
    }

    #[test]
    fn list_element_drop_kind_frees_only_supported_scalar_aggregates() {
        let names = vec!["Point".to_string(), "Owned".to_string()];
        let point = MirType::Struct("Point".to_string(), vec![("x".to_string(), MirType::I32)]);
        let owned = MirType::Struct(
            "Owned".to_string(),
            vec![("text".to_string(), MirType::Str)],
        );
        let enum_defs = vec![MirEnumDef {
            name: "Choice".to_string(),
            variants: vec![MirEnumVariant {
                name: "Empty".to_string(),
                payload: vec![],
            }],
        }];
        let choice = MirType::Struct(
            "Choice".to_string(),
            vec![("disc".to_string(), MirType::I32)],
        );

        assert_eq!(list_element_drop_kind(&point, &names, &enum_defs), 1);
        assert_eq!(list_element_drop_kind(&owned, &names, &enum_defs), 0);
        assert_eq!(
            list_element_drop_kind(&choice, &["Choice".to_string()], &enum_defs),
            0
        );
        assert_eq!(
            list_element_drop_kind(&MirType::List(Box::new(point)), &names, &enum_defs,),
            101
        );
    }

    #[test]
    fn owned_aggregate_lists_call_generated_element_drop_glue() {
        let element = MirType::Struct(
            "OwnedRecord".to_string(),
            vec![("text".to_string(), MirType::Str)],
        );
        let function = MirFunction {
            name: "main".to_string(),
            params: vec![],
            param_modes: vec![],
            return_type: MirType::Void,
            is_fallible: false,
            is_const: false,
            basic_blocks: vec![MirBasicBlock {
                label: "entry".to_string(),
                insts: vec![
                    MirInst::Alloca {
                        dest: 0,
                        type_: MirType::List(Box::new(element)),
                        name: "records".to_string(),
                    },
                    MirInst::Call {
                        dest: Some(0),
                        name: "by_list_new".to_string(),
                        args: vec![],
                    },
                ],
                terminator: MirTerminator::Return(MirValue::Constant(MirConstant::Void)),
            }],
            local_count: 1,
        };
        let mut module = MirModule {
            functions: vec![function],
            aggregate_names: vec!["OwnedRecord".to_string()],
            ..MirModule::new()
        };

        BorrowAnalysis::new().run(&mut module);

        let caller = &module.functions[0].basic_blocks[0].insts;
        assert!(caller.iter().any(|inst| matches!(
            inst,
            MirInst::Call { name, .. } if name == "by_list_free_with"
        )));
        assert!(caller.iter().any(|inst| matches!(
            inst,
            MirInst::FnAddr { name, .. } if name == "by_drop_aggregate_OwnedRecord"
        )));
        let glue = module
            .functions
            .iter()
            .find(|function| function.name == "by_drop_aggregate_OwnedRecord")
            .expect("generated aggregate drop helper");
        let glue_insts = &glue.basic_blocks[0].insts;
        assert!(glue_insts.iter().any(|inst| matches!(
            inst,
            MirInst::Call { name, args, .. }
                if name == "by_enum_drop_payload" && args[3] == MirValue::Constant(MirConstant::I32(1))
        )));
        assert!(glue_insts.iter().any(|inst| matches!(
            inst,
            MirInst::Call { name, args, .. }
                if name == "by_free" && args == &[MirValue::Local(0)]
        )));
    }

    #[test]
    fn uninitialized_result_slot_is_not_dropped() {
        let result_type = MirType::Struct(
            "Result__str".to_string(),
            vec![
                ("disc".to_string(), MirType::I32),
                ("payload".to_string(), MirType::Str),
            ],
        );
        let func = MirFunction {
            name: "uninitialized_result".to_string(),
            params: vec![],
            return_type: MirType::Void,
            is_fallible: false,
            is_const: false,
            basic_blocks: vec![MirBasicBlock {
                label: "entry".to_string(),
                insts: vec![MirInst::Alloca {
                    dest: 0,
                    type_: result_type,
                    name: "result_slot".to_string(),
                }],
                terminator: MirTerminator::Return(MirValue::Constant(MirConstant::Void)),
            }],
            local_count: 1,
            param_modes: vec![],
        };
        let mut module = MirModule {
            functions: vec![func],
            globals: vec![],
            links: vec![],
            enum_defs: vec![],
            aggregate_names: vec![],
        };

        BorrowAnalysis::new().run(&mut module);

        assert!(
            module.functions[0].basic_blocks[0].insts.iter().all(
                |inst| !matches!(inst, MirInst::Call { name, .. } if name == "by_result_drop")
            )
        );
    }

    #[test]
    fn owned_values_are_dropped_on_each_early_return_path() {
        let func = MirFunction {
            name: "early_return_cleanup".to_string(),
            params: vec![MirType::Bool],
            return_type: MirType::I32,
            is_fallible: false,
            is_const: false,
            basic_blocks: vec![
                MirBasicBlock {
                    label: "entry".to_string(),
                    insts: vec![
                        MirInst::Alloca {
                            dest: 0,
                            type_: MirType::Str,
                            name: "owned".to_string(),
                        },
                        MirInst::Call {
                            dest: Some(0),
                            name: "by_clone_str".to_string(),
                            args: vec![MirValue::Constant(MirConstant::String(
                                "branch".to_string(),
                            ))],
                        },
                        MirInst::Alloca {
                            dest: 1,
                            type_: MirType::Bool,
                            name: "early".to_string(),
                        },
                        MirInst::Store {
                            dest: 1,
                            value: MirValue::Param(0),
                        },
                    ],
                    terminator: MirTerminator::CondBr {
                        cond: MirValue::Local(1),
                        true_block: "early_return".to_string(),
                        false_block: "normal_return".to_string(),
                    },
                },
                MirBasicBlock {
                    label: "early_return".to_string(),
                    insts: vec![],
                    terminator: MirTerminator::Return(MirValue::Constant(MirConstant::I32(1))),
                },
                MirBasicBlock {
                    label: "normal_return".to_string(),
                    insts: vec![],
                    terminator: MirTerminator::Return(MirValue::Constant(MirConstant::I32(0))),
                },
            ],
            local_count: 2,
            param_modes: vec![ParamMode::Move],
        };
        let mut module = MirModule {
            functions: vec![func],
            globals: vec![],
            links: vec![],
            enum_defs: vec![],
            aggregate_names: vec![],
        };

        BorrowAnalysis::new().run(&mut module);

        let blocks = &module.functions[0].basic_blocks;
        for label in ["early_return", "normal_return"] {
            let block = blocks.iter().find(|block| block.label == label).unwrap();
            assert!(
                block
                    .insts
                    .iter()
                    .any(|inst| matches!(inst, MirInst::Call { name, args, .. }
                    if name == "by_free" && args == &[MirValue::Local(0)])),
                "owned local must be freed on {label}"
            );
        }
    }

    #[test]
    fn only_explicitly_moved_parameters_are_dropped_by_the_callee() {
        for (mode, should_drop) in [
            (ParamMode::Move, true),
            (ParamMode::Borrow, false),
            (ParamMode::MutableBorrow, false),
        ] {
            let func = MirFunction {
                name: "parameter_ownership".to_string(),
                params: vec![MirType::Str],
                return_type: MirType::Void,
                is_fallible: false,
                is_const: false,
                basic_blocks: vec![MirBasicBlock {
                    label: "entry".to_string(),
                    insts: vec![
                        MirInst::Alloca {
                            dest: 0,
                            type_: MirType::Str,
                            name: "value".to_string(),
                        },
                        MirInst::Store {
                            dest: 0,
                            value: MirValue::Param(0),
                        },
                    ],
                    terminator: MirTerminator::Return(MirValue::Constant(MirConstant::Void)),
                }],
                local_count: 1,
                param_modes: vec![mode],
            };
            let mut module = MirModule {
                functions: vec![func],
                globals: vec![],
                links: vec![],
                enum_defs: vec![],
                aggregate_names: vec![],
            };

            BorrowAnalysis::new().run(&mut module);

            let has_drop = module.functions[0].basic_blocks[0]
                .insts
                .iter()
                .any(|inst| {
                    matches!(inst, MirInst::Call { name, args, .. }
                    if name == "by_free" && args == &[MirValue::Local(0)])
                });
            assert_eq!(has_drop, should_drop, "parameter mode {mode:?}");
        }
    }

    #[test]
    fn returned_moved_parameter_escapes_without_being_freed() {
        let func = MirFunction {
            name: "return_owned_parameter".to_string(),
            params: vec![MirType::Str],
            return_type: MirType::Str,
            is_fallible: false,
            is_const: false,
            basic_blocks: vec![MirBasicBlock {
                label: "entry".to_string(),
                insts: vec![
                    MirInst::Alloca {
                        dest: 0,
                        type_: MirType::Str,
                        name: "value".to_string(),
                    },
                    MirInst::Store {
                        dest: 0,
                        value: MirValue::Param(0),
                    },
                ],
                terminator: MirTerminator::Return(MirValue::Local(0)),
            }],
            local_count: 1,
            param_modes: vec![ParamMode::Move],
        };
        let mut module = MirModule {
            functions: vec![func],
            globals: vec![],
            links: vec![],
            enum_defs: vec![],
            aggregate_names: vec![],
        };

        BorrowAnalysis::new().run(&mut module);

        assert!(
            module.functions[0].basic_blocks[0]
                .insts
                .iter()
                .all(|inst| !matches!(inst, MirInst::Call { name, .. } if name == "by_free"))
        );
    }

    #[test]
    fn owner_dead_after_merge_is_dropped_on_only_the_surviving_edge() {
        let consume = MirFunction {
            name: "consume_branch_value".to_string(),
            params: vec![MirType::Str],
            return_type: MirType::Void,
            is_fallible: false,
            is_const: false,
            basic_blocks: vec![MirBasicBlock {
                label: "entry".to_string(),
                insts: vec![MirInst::Alloca {
                    dest: 0,
                    type_: MirType::Str,
                    name: "value".to_string(),
                }],
                terminator: MirTerminator::Return(MirValue::Constant(MirConstant::Void)),
            }],
            local_count: 1,
            param_modes: vec![ParamMode::Move],
        };
        let main = MirFunction {
            name: "branch_cleanup".to_string(),
            params: vec![MirType::Bool],
            return_type: MirType::Void,
            is_fallible: false,
            is_const: false,
            basic_blocks: vec![
                MirBasicBlock {
                    label: "entry".to_string(),
                    insts: vec![
                        MirInst::Alloca {
                            dest: 0,
                            type_: MirType::Str,
                            name: "owned".to_string(),
                        },
                        MirInst::Call {
                            dest: Some(0),
                            name: "by_clone_str".to_string(),
                            args: vec![MirValue::Constant(MirConstant::String(
                                "branch".to_string(),
                            ))],
                        },
                        MirInst::Alloca {
                            dest: 1,
                            type_: MirType::Bool,
                            name: "condition".to_string(),
                        },
                        MirInst::Store {
                            dest: 1,
                            value: MirValue::Param(0),
                        },
                    ],
                    terminator: MirTerminator::CondBr {
                        cond: MirValue::Local(1),
                        true_block: "moves_owner".to_string(),
                        false_block: "merge".to_string(),
                    },
                },
                MirBasicBlock {
                    label: "moves_owner".to_string(),
                    insts: vec![MirInst::Call {
                        dest: None,
                        name: "consume_branch_value".to_string(),
                        args: vec![MirValue::Local(0)],
                    }],
                    terminator: MirTerminator::Br("merge".to_string()),
                },
                MirBasicBlock {
                    label: "merge".to_string(),
                    insts: vec![],
                    terminator: MirTerminator::Return(MirValue::Constant(MirConstant::Void)),
                },
            ],
            local_count: 2,
            param_modes: vec![ParamMode::Borrow],
        };
        let mut module = MirModule {
            functions: vec![consume, main],
            globals: vec![],
            links: vec![],
            enum_defs: vec![],
            aggregate_names: vec![],
        };

        let mut analysis = BorrowAnalysis::new();
        analysis.run(&mut module);

        let blocks = &module.functions[1].basic_blocks;
        let moved_edge = blocks
            .iter()
            .find(|block| block.label == "moves_owner")
            .unwrap();
        let entry = blocks.iter().find(|block| block.label == "entry").unwrap();
        let MirTerminator::CondBr { false_block, .. } = &entry.terminator else {
            panic!("entry must remain conditional");
        };
        assert_ne!(false_block, "merge", "the surviving edge must be split");
        let surviving_edge = blocks
            .iter()
            .find(|block| block.label == *false_block)
            .unwrap();
        assert_eq!(
            surviving_edge.terminator,
            MirTerminator::Br("merge".to_string())
        );
        assert!(!moved_edge.insts.iter().any(|inst| matches!(inst,
            MirInst::Call { name, args, .. } if name == "by_free" && args == &[MirValue::Local(0)]
        )));
        assert!(surviving_edge.insts.iter().any(|inst| matches!(inst,
            MirInst::Call { name, args, .. } if name == "by_free" && args == &[MirValue::Local(0)]
        )));
        assert!(analysis.errors().is_empty(), "{:?}", analysis.errors());
    }

    #[test]
    fn inspected_result_is_owned_by_its_match_arm_not_aggregate_drop() {
        let result_type = MirType::Struct(
            "Result__str".to_string(),
            vec![
                ("disc".to_string(), MirType::I32),
                ("payload".to_string(), MirType::Str),
            ],
        );
        let func = MirFunction {
            name: "inspect_result".to_string(),
            params: vec![],
            return_type: MirType::Void,
            is_fallible: false,
            is_const: false,
            basic_blocks: vec![MirBasicBlock {
                label: "entry".to_string(),
                insts: vec![
                    MirInst::Alloca {
                        dest: 0,
                        type_: result_type.clone(),
                        name: "matched".to_string(),
                    },
                    MirInst::FieldPtr {
                        dest: 1,
                        ptr: 0,
                        field_index: 0,
                        struct_type: Box::new(result_type),
                    },
                    MirInst::Alloca {
                        dest: 2,
                        type_: MirType::I32,
                        name: "discriminant".to_string(),
                    },
                    MirInst::Load { dest: 2, src: 1 },
                ],
                terminator: MirTerminator::Return(MirValue::Constant(MirConstant::Void)),
            }],
            local_count: 3,
            param_modes: vec![],
        };
        let mut module = MirModule {
            functions: vec![func],
            globals: vec![],
            links: vec![],
            enum_defs: vec![],
            aggregate_names: vec![],
        };

        BorrowAnalysis::new().run(&mut module);

        assert!(
            !module.functions[0].basic_blocks[0]
                .insts
                .iter()
                .any(|inst| matches!(
                    inst,
                    MirInst::Call { name, .. } if name == "by_result_drop"
                ))
        );
    }

    #[test]
    fn test_empty_module() {
        let mut module = MirModule {
            functions: vec![],
            globals: vec![],
            links: vec![],
            enum_defs: vec![],
            aggregate_names: vec![],
        };
        let mut analysis = BorrowAnalysis::new();
        analysis.run(&mut module); // should not panic
        assert!(module.functions.is_empty());
    }

    #[test]
    fn test_no_move_locals() {
        let func = MirFunction {
            name: "test".to_string(),
            params: vec![MirType::I32],
            return_type: MirType::I32,
            is_fallible: false,
            is_const: false,
            basic_blocks: vec![MirBasicBlock {
                label: "entry".to_string(),
                insts: vec![
                    MirInst::Alloca {
                        dest: 0,
                        type_: MirType::I32,
                        name: "x".to_string(),
                    },
                    MirInst::Store {
                        dest: 0,
                        value: MirValue::Constant(MirConstant::I32(42)),
                    },
                    MirInst::Load { dest: 1, src: 0 },
                ],
                terminator: MirTerminator::Return(MirValue::Local(1)),
            }],
            local_count: 2,
            param_modes: vec![],
        };
        let mut analysis = BorrowAnalysis::new();
        let original_len = func.basic_blocks[0].insts.len();
        let mut module = MirModule {
            functions: vec![func],
            globals: vec![],
            links: vec![],
            enum_defs: vec![],
            aggregate_names: vec![],
        };
        analysis.run(&mut module);
        // No instructions should be added (no Move types)
        assert_eq!(
            module.functions[0].basic_blocks[0].insts.len(),
            original_len
        );
    }

    #[test]
    fn test_borrow_by_default_in_mir() {
        // By default, function calls BORROW their args (not consume).
        // So using the value after a call is OK.
        let func = MirFunction {
            name: "test".to_string(),
            params: vec![],
            return_type: MirType::Void,
            is_fallible: false,
            is_const: false,
            basic_blocks: vec![MirBasicBlock {
                label: "entry".to_string(),
                insts: vec![
                    MirInst::Alloca {
                        dest: 0,
                        type_: MirType::Str,
                        name: "s".to_string(),
                    },
                    MirInst::Call {
                        dest: Some(0),
                        name: "by_clone_str".to_string(),
                        args: vec![MirValue::Constant(MirConstant::String("owned".to_string()))],
                    },
                    MirInst::Call {
                        dest: None,
                        name: "by_print".to_string(),
                        args: vec![MirValue::Local(0)],
                    },
                    // Store after call should NOT be a use-after-move (borrow-by-default)
                    MirInst::Store {
                        dest: 1,
                        value: MirValue::Local(0),
                    },
                ],
                terminator: MirTerminator::Return(MirValue::Local(1)),
            }],
            local_count: 2,
            param_modes: vec![],
        };
        let mut analysis = BorrowAnalysis::new();
        let mut module = MirModule {
            functions: vec![func],
            globals: vec![],
            links: vec![],
            enum_defs: vec![],
            aggregate_names: vec![],
        };
        analysis.run(&mut module);
        // Borrow-by-default: no errors expected
        assert!(
            analysis.errors().is_empty(),
            "Expected no errors, got: {:?}",
            analysis.errors()
        );
    }

    #[test]
    fn test_no_false_positive_on_copy_types() {
        let func = MirFunction {
            name: "test".to_string(),
            params: vec![],
            return_type: MirType::Void,
            is_fallible: false,
            is_const: false,
            basic_blocks: vec![MirBasicBlock {
                label: "entry".to_string(),
                insts: vec![
                    MirInst::Alloca {
                        dest: 0,
                        type_: MirType::I32,
                        name: "x".to_string(),
                    },
                    MirInst::Store {
                        dest: 0,
                        value: MirValue::Constant(MirConstant::I32(42)),
                    },
                    MirInst::Load { dest: 1, src: 0 },
                    MirInst::BinaryOp {
                        dest: 2,
                        op: MirBinaryOp::Add,
                        left: MirValue::Local(0),
                        right: MirValue::Local(1),
                    },
                ],
                terminator: MirTerminator::Return(MirValue::Local(2)),
            }],
            local_count: 3,
            param_modes: vec![],
        };
        let mut analysis = BorrowAnalysis::new();
        let mut module = MirModule {
            functions: vec![func],
            globals: vec![],
            links: vec![],
            enum_defs: vec![],
            aggregate_names: vec![],
        };
        analysis.run(&mut module);
        // I32 is Copy — no use-after-move errors expected
        assert_eq!(
            analysis.errors().len(),
            0,
            "Expected no errors, got: {:?}",
            analysis.errors()
        );
    }

    #[test]
    fn test_return_alive_not_error() {
        let func = MirFunction {
            name: "make_str".to_string(),
            params: vec![],
            return_type: MirType::Str,
            is_fallible: false,
            is_const: false,
            basic_blocks: vec![MirBasicBlock {
                label: "entry".to_string(),
                insts: vec![
                    MirInst::Alloca {
                        dest: 0,
                        type_: MirType::Str,
                        name: "s".to_string(),
                    },
                    MirInst::Call {
                        dest: Some(0),
                        name: "by_concat".to_string(),
                        args: vec![
                            MirValue::Constant(MirConstant::String("hello".to_string())),
                            MirValue::Constant(MirConstant::String("world".to_string())),
                        ],
                    },
                ],
                terminator: MirTerminator::Return(MirValue::Local(0)),
            }],
            local_count: 1,
            param_modes: vec![],
        };
        let mut analysis = BorrowAnalysis::new();
        let mut module = MirModule {
            functions: vec![func],
            globals: vec![],
            links: vec![],
            enum_defs: vec![],
            aggregate_names: vec![],
        };
        analysis.run(&mut module);
        // Returning a Str transfers ownership to caller — no error
        assert_eq!(
            analysis.errors().len(),
            0,
            "Expected no errors, got: {:?}",
            analysis.errors()
        );
    }

    #[test]
    fn discarded_cloned_string_is_freed_at_return() {
        let func = MirFunction {
            name: "discard_clone".to_string(),
            params: vec![],
            return_type: MirType::Void,
            is_fallible: false,
            is_const: false,
            basic_blocks: vec![MirBasicBlock {
                label: "entry".to_string(),
                insts: vec![
                    MirInst::Alloca {
                        dest: 0,
                        type_: MirType::Str,
                        name: "clone".to_string(),
                    },
                    MirInst::Call {
                        dest: Some(0),
                        name: "by_clone_str".to_string(),
                        args: vec![MirValue::Constant(MirConstant::String("owned".to_string()))],
                    },
                ],
                terminator: MirTerminator::Return(MirValue::Constant(MirConstant::Void)),
            }],
            local_count: 1,
            param_modes: vec![],
        };
        let mut module = MirModule {
            functions: vec![func],
            globals: vec![],
            links: vec![],
            enum_defs: vec![],
            aggregate_names: vec![],
        };

        BorrowAnalysis::new().run(&mut module);

        assert!(
            module.functions[0].basic_blocks[0]
                .insts
                .iter()
                .any(|inst| {
                    matches!(inst, MirInst::Call { name, args, .. }
                if name == "by_free" && args == &[MirValue::Local(0)])
                })
        );
    }

    #[test]
    fn cloned_string_in_returned_fallible_payload_is_not_freed_early() {
        let result_type = MirType::Struct(
            "Result".to_string(),
            vec![
                ("disc".to_string(), MirType::I32),
                ("payload".to_string(), MirType::I64),
            ],
        );
        let func = MirFunction {
            name: "return_error".to_string(),
            params: vec![],
            return_type: result_type.clone(),
            is_fallible: true,
            is_const: false,
            basic_blocks: vec![MirBasicBlock {
                label: "entry".to_string(),
                insts: vec![
                    MirInst::Alloca {
                        dest: 0,
                        type_: MirType::Str,
                        name: "error_text".to_string(),
                    },
                    MirInst::Call {
                        dest: Some(0),
                        name: "by_clone_str".to_string(),
                        args: vec![MirValue::Constant(MirConstant::String(
                            "failure".to_string(),
                        ))],
                    },
                    MirInst::DropIfOwned { local: 0 },
                    MirInst::Alloca {
                        dest: 4,
                        type_: MirType::Str,
                        name: "discarded_clone".to_string(),
                    },
                    MirInst::Call {
                        dest: Some(4),
                        name: "by_clone_str".to_string(),
                        args: vec![MirValue::Constant(MirConstant::String(
                            "unused".to_string(),
                        ))],
                    },
                    MirInst::Alloca {
                        dest: 1,
                        type_: result_type.clone(),
                        name: "result".to_string(),
                    },
                    MirInst::FieldPtr {
                        dest: 2,
                        ptr: 1,
                        field_index: 1,
                        struct_type: Box::new(result_type.clone()),
                    },
                    MirInst::Cast {
                        dest: 3,
                        value: MirValue::Local(0),
                        to_type: MirType::I64,
                    },
                    MirInst::Store {
                        dest: 2,
                        value: MirValue::Local(3),
                    },
                ],
                terminator: MirTerminator::Return(MirValue::Local(1)),
            }],
            local_count: 5,
            param_modes: vec![],
        };
        let mut module = MirModule {
            functions: vec![func],
            globals: vec![],
            links: vec![],
            enum_defs: vec![],
            aggregate_names: vec![],
        };

        BorrowAnalysis::new().run(&mut module);

        assert!(
            !module.functions[0].basic_blocks[0]
                .insts
                .iter()
                .any(|inst| {
                    matches!(inst, MirInst::Call { name, args, .. }
                if name == "by_free" && args == &[MirValue::Local(0)])
                })
        );
        assert!(
            module.functions[0].basic_blocks[0]
                .insts
                .iter()
                .any(|inst| {
                    matches!(inst, MirInst::Call { name, args, .. }
                if name == "by_free" && args == &[MirValue::Local(4)])
                })
        );
        assert!(
            !module.functions[0].basic_blocks[0]
                .insts
                .iter()
                .any(BorrowAnalysis::is_drop_if_owned_marker)
        );
    }

    #[test]
    fn consumed_result_error_payload_is_freed_at_arm_end() {
        let func = MirFunction {
            name: "consume_error".to_string(),
            params: vec![],
            return_type: MirType::Void,
            is_fallible: false,
            is_const: false,
            basic_blocks: vec![MirBasicBlock {
                label: "entry".to_string(),
                insts: vec![
                    MirInst::Alloca {
                        dest: 0,
                        type_: MirType::Str,
                        name: "__byle_owned_result_payload_0".to_string(),
                    },
                    MirInst::Call {
                        dest: Some(0),
                        name: "by_clone_str".to_string(),
                        args: vec![MirValue::Constant(MirConstant::String(
                            "failure".to_string(),
                        ))],
                    },
                    MirInst::DropIfOwned { local: 0 },
                ],
                terminator: MirTerminator::Return(MirValue::Constant(MirConstant::Void)),
            }],
            local_count: 1,
            param_modes: vec![],
        };
        let mut module = MirModule {
            functions: vec![func],
            globals: vec![],
            links: vec![],
            enum_defs: vec![],
            aggregate_names: vec![],
        };

        BorrowAnalysis::new().run(&mut module);

        let insts = &module.functions[0].basic_blocks[0].insts;
        assert!(insts.iter().any(|inst| matches!(inst,
            MirInst::Call { name, args, .. }
            if name == "by_free" && args == &[MirValue::Local(0)])));
        assert!(!insts.iter().any(BorrowAnalysis::is_drop_if_owned_marker));
    }

    #[test]
    fn consumed_result_list_payload_uses_list_destructor() {
        let func = MirFunction {
            name: "consume_success_payload".to_string(),
            params: vec![],
            return_type: MirType::Void,
            is_fallible: false,
            is_const: false,
            basic_blocks: vec![MirBasicBlock {
                label: "entry".to_string(),
                insts: vec![
                    MirInst::Alloca {
                        dest: 0,
                        type_: MirType::List(Box::new(MirType::I32)),
                        name: "__byle_owned_result_payload_0".to_string(),
                    },
                    MirInst::Call {
                        dest: Some(0),
                        name: "by_list_new".to_string(),
                        args: vec![],
                    },
                    MirInst::DropIfOwned { local: 0 },
                ],
                terminator: MirTerminator::Return(MirValue::Constant(MirConstant::Void)),
            }],
            local_count: 1,
            param_modes: vec![],
        };
        let mut module = MirModule {
            functions: vec![func],
            globals: vec![],
            links: vec![],
            enum_defs: vec![],
            aggregate_names: vec![],
        };

        BorrowAnalysis::new().run(&mut module);

        let insts = &module.functions[0].basic_blocks[0].insts;
        assert!(insts.iter().any(|inst| matches!(inst,
            MirInst::Call { name, args, .. }
            if name == "by_list_free" && args == &[MirValue::Local(0)])));
        assert!(!insts.iter().any(BorrowAnalysis::is_drop_if_owned_marker));
    }

    #[test]
    fn nested_aggregate_cleanup_emits_one_drop_per_owned_leaf() {
        let inner_type = MirType::Struct(
            "InnerText".to_string(),
            vec![
                ("text".to_string(), MirType::Str),
                ("count".to_string(), MirType::I32),
            ],
        );
        let outer_type = MirType::Struct(
            "OuterText".to_string(),
            vec![
                ("inner".to_string(), inner_type),
                ("label".to_string(), MirType::Str),
            ],
        );
        let function = MirFunction {
            name: "drop_nested_text".to_string(),
            params: vec![],
            param_modes: vec![],
            return_type: MirType::Void,
            is_fallible: false,
            is_const: false,
            basic_blocks: vec![MirBasicBlock {
                label: "entry".to_string(),
                insts: vec![
                    MirInst::Alloca {
                        dest: 0,
                        type_: outer_type,
                        name: "owned_outer".to_string(),
                    },
                    MirInst::Call {
                        dest: Some(0),
                        name: "make_outer".to_string(),
                        args: vec![],
                    },
                ],
                terminator: MirTerminator::Return(MirValue::Constant(MirConstant::Void)),
            }],
            local_count: 1,
        };
        let mut module = MirModule {
            functions: vec![function],
            globals: vec![],
            links: vec![],
            enum_defs: vec![],
            aggregate_names: vec!["InnerText".to_string(), "OuterText".to_string()],
        };

        BorrowAnalysis::new().run(&mut module);

        let drop_calls: Vec<_> = module.functions[0].basic_blocks[0]
            .insts
            .iter()
            .filter_map(|inst| match inst {
                MirInst::Call { name, args, .. } if name == "by_enum_drop_payload" => Some(args),
                _ => None,
            })
            .collect();
        assert_eq!(
            drop_calls.len(),
            2,
            "both owned str leaves must be dropped once"
        );
        assert!(
            drop_calls.iter().all(|args| {
                args.len() == 4 && args[3] == MirValue::Constant(MirConstant::I32(1))
            })
        );
    }

    #[test]
    fn aggregate_cleanup_drops_only_the_active_owned_enum_payload() {
        let payload_type = MirType::Struct(
            "Payload".to_string(),
            vec![
                ("disc".to_string(), MirType::I32),
                ("value".to_string(), MirType::I64),
            ],
        );
        let aggregate_type = MirType::Struct(
            "Envelope".to_string(),
            vec![("payload".to_string(), payload_type)],
        );
        let function = MirFunction {
            name: "drop_envelope".to_string(),
            params: vec![],
            param_modes: vec![],
            return_type: MirType::Void,
            is_fallible: false,
            is_const: false,
            basic_blocks: vec![MirBasicBlock {
                label: "entry".to_string(),
                insts: vec![
                    MirInst::Alloca {
                        dest: 0,
                        type_: aggregate_type,
                        name: "owned_envelope".to_string(),
                    },
                    MirInst::Call {
                        dest: Some(0),
                        name: "make_envelope".to_string(),
                        args: vec![],
                    },
                ],
                terminator: MirTerminator::Return(MirValue::Constant(MirConstant::Void)),
            }],
            local_count: 1,
        };
        let mut module = MirModule {
            functions: vec![function],
            enum_defs: vec![MirEnumDef {
                name: "Payload".to_string(),
                variants: vec![
                    MirEnumVariant {
                        name: "Text".to_string(),
                        payload: vec![MirType::Str],
                    },
                    MirEnumVariant {
                        name: "Number".to_string(),
                        payload: vec![MirType::I32],
                    },
                ],
            }],
            aggregate_names: vec!["Envelope".to_string()],
            ..MirModule::new()
        };

        BorrowAnalysis::new().run(&mut module);

        let drops: Vec<_> = module.functions[0].basic_blocks[0]
            .insts
            .iter()
            .filter_map(|inst| match inst {
                MirInst::Call { name, args, .. } if name == "by_enum_drop_payload" => Some(args),
                _ => None,
            })
            .collect();
        assert_eq!(drops.len(), 1);
        assert_eq!(drops[0][1], MirValue::Constant(MirConstant::I32(0)));
        assert_eq!(drops[0][3], MirValue::Constant(MirConstant::I32(1)));
    }

    #[test]
    fn enum_struct_payload_uses_recursive_generated_drop_glue() {
        let inner_enum_type = MirType::Struct(
            "InnerValue".to_string(),
            vec![
                ("disc".to_string(), MirType::I32),
                ("payload_0".to_string(), MirType::I64),
            ],
        );
        let payload_type = MirType::Struct(
            "PayloadRecord".to_string(),
            vec![
                ("value".to_string(), inner_enum_type.clone()),
                ("label".to_string(), MirType::Str),
            ],
        );
        let outer_enum_type = MirType::Struct(
            "OuterValue".to_string(),
            vec![
                ("disc".to_string(), MirType::I32),
                ("payload_0".to_string(), MirType::I64),
            ],
        );
        let function = MirFunction {
            name: "drop_outer_value".to_string(),
            params: vec![],
            param_modes: vec![],
            return_type: MirType::Void,
            is_fallible: false,
            is_const: false,
            basic_blocks: vec![MirBasicBlock {
                label: "entry".to_string(),
                insts: vec![
                    MirInst::Alloca {
                        dest: 0,
                        type_: outer_enum_type,
                        name: "owned_outer_value".to_string(),
                    },
                    MirInst::Call {
                        dest: Some(0),
                        name: "make_outer_value".to_string(),
                        args: vec![],
                    },
                ],
                terminator: MirTerminator::Return(MirValue::Constant(MirConstant::Void)),
            }],
            local_count: 1,
        };
        let mut module = MirModule {
            functions: vec![function],
            enum_defs: vec![
                MirEnumDef {
                    name: "InnerValue".to_string(),
                    variants: vec![MirEnumVariant {
                        name: "Text".to_string(),
                        payload: vec![MirType::Str],
                    }],
                },
                MirEnumDef {
                    name: "OuterValue".to_string(),
                    variants: vec![MirEnumVariant {
                        name: "Record".to_string(),
                        payload: vec![payload_type],
                    }],
                },
            ],
            aggregate_names: vec!["PayloadRecord".to_string()],
            ..MirModule::new()
        };

        BorrowAnalysis::new().run(&mut module);

        assert!(
            module.functions[0].basic_blocks[0]
                .insts
                .iter()
                .any(|inst| matches!(inst,
                MirInst::Call { name, .. } if name == "by_enum_drop_payload_with"))
        );
        let payload_glue = module
            .functions
            .iter()
            .find(|function| function.name == aggregate_drop_glue_name("PayloadRecord"))
            .expect("generated payload destructor");
        assert!(
            payload_glue.basic_blocks[0]
                .insts
                .iter()
                .any(|inst| matches!(inst,
                MirInst::Call { name, .. } if name == "by_enum_drop_payload"))
        );
        let inner_enum_glue = module
            .functions
            .iter()
            .find(|function| function.name == aggregate_drop_glue_name("InnerValue"))
            .expect("generated nested enum destructor");
        assert!(
            inner_enum_glue.basic_blocks[0]
                .insts
                .iter()
                .any(|inst| matches!(inst,
                MirInst::Call { name, .. } if name == "by_enum_drop_payload"))
        );
    }
}
