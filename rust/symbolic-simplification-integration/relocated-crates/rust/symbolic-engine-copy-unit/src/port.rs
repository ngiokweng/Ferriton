//! Differential observer for native ARM SymbolicEngine copy and assignment.
#![forbid(unsafe_code)]

use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::{
    MemoryState, Register, RegisterId, RegisterSource, RegisterState,
};
use ferriton_arm32_core::Arm32Cpu;
use ferriton_ast_foundation_observer::{
    AstContext, ComparisonOp, ContextHandle, ExpressionHandle, MemoryAccess, NodeHandle,
    RegistryCopyObservation, SymbolicExpression, SymbolicRegistry,
};
use ferriton_modes_core::Mode;
use ferriton_symbolic_variable_core::VariableKind;
use num_bigint::BigUint;
use num_traits::ToPrimitive;
use serde::{Serialize, Serializer, ser::SerializeMap};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::rc::{Rc, Weak};

const BASE: u64 = 0x1000;
type ExpressionWeak = Weak<RefCell<SymbolicExpression>>;

#[derive(Clone, Copy, PartialEq)]
enum Case {
    Register,
    Byte,
    Aligned,
    Array,
    Ids,
    Lifetime,
    AssignByte,
    AssignEmptyDestination,
    AssignPopulated,
    AssignEmptySource,
    SelfAssign,
    Path,
    Modes,
    Cross,
    Subregister,
    Expired,
}

impl Case {
    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "copy-register" => Self::Register,
            "copy-byte-memory" => Self::Byte,
            "copy-aligned-memory" => Self::Aligned,
            "copy-array-memory" => Self::Array,
            "copy-independent-ids" => Self::Ids,
            "copy-owner-lifetime" => Self::Lifetime,
            "assign-byte-state" => Self::AssignByte,
            "assign-array-empty-destination" => Self::AssignEmptyDestination,
            "assign-array-populated-destination" => Self::AssignPopulated,
            "assign-array-empty-source" => Self::AssignEmptySource,
            "assign-self" => Self::SelfAssign,
            "copy-path-state" => Self::Path,
            "assign-mode-context" => Self::Modes,
            "assign-cross-architecture" => Self::Cross,
            "copy-subregister" => Self::Subregister,
            "copy-expired-registry" => Self::Expired,
            _ => return None,
        })
    }
}

// Preserve the native observer's insertion order inside its returned JSON string.
struct Row(Vec<(&'static str, Value)>);

impl Row {
    fn new<const N: usize>(step: &'static str, fields: [(&'static str, Value); N]) -> Self {
        Self(
            std::iter::once(("step", json!(step)))
                .chain(fields)
                .collect(),
        )
    }

    fn raw(&mut self, engine: &SymbolicRegistry, capacity: usize) -> Result<(), String> {
        let state = engine.observe_copy();
        let array_match = state.array.as_ref().map(|array| {
            array_id(&state.array).is_some_and(|id| {
                state
                    .expressions
                    .get(&id)
                    .is_some_and(|entry| entry.ptr_eq(array))
            })
        });
        self.0.extend([
            ("next", json!(state.next)),
            ("register_capacity", json!(capacity)),
            (
                "expressions",
                json!(
                    state
                        .expressions
                        .iter()
                        .map(|(id, weak)| (id, weak.strong_count() != 0))
                        .collect::<Vec<_>>()
                ),
            ),
            (
                "variables",
                json!(
                    state
                        .variables
                        .iter()
                        .map(|(id, weak)| (id, weak.strong_count() != 0))
                        .collect::<Vec<_>>()
                ),
            ),
            ("registers", json!(state.registers)),
            (
                "bytes",
                json!(
                    state
                        .bytes
                        .iter()
                        .map(|(addr, weak)| Ok((*addr, live_id(weak)?)))
                        .collect::<Result<Vec<_>, String>>()?
                ),
            ),
            (
                "aligned",
                json!(
                    state
                        .aligned
                        .iter()
                        .map(|(addr, (size, weak))| Ok((*addr, *size, live_id(weak)?)))
                        .collect::<Result<Vec<_>, String>>()?
                ),
            ),
            ("array_registry_match", json!(array_match)),
        ]);
        Ok(())
    }
}

impl Serialize for Row {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (key, value) in &self.0 {
            map.serialize_entry(key, value)?;
        }
        map.end()
    }
}

fn live_id(weak: &ExpressionWeak) -> Result<u64, String> {
    Ok(weak
        .upgrade()
        .ok_or("Missing observed owner")?
        .borrow()
        .id())
}

fn array_id(array: &Option<ExpressionWeak>) -> Option<u64> {
    array
        .as_ref()
        .and_then(Weak::upgrade)
        .map(|expression| expression.borrow().id())
}

fn same(left: &Option<ExpressionWeak>, right: &Option<ExpressionWeak>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => left.ptr_eq(right),
        (None, None) => true,
        _ => false,
    }
}

fn expression_weak(
    engine: &SymbolicRegistry,
    expr: &ExpressionHandle,
) -> Result<ExpressionWeak, String> {
    engine
        .observe_copy()
        .expressions
        .remove(&expr.id())
        .ok_or_else(|| "Missing observed expression".into())
}

fn scalar(value: BigUint) -> Result<u64, String> {
    value
        .to_u64()
        .ok_or_else(|| "Expected a scalar value".into())
}

fn node(value: &NodeHandle) -> Result<Value, String> {
    Ok(json!([
        value.node_type() as u32,
        value.bitvector_size(),
        scalar(value.evaluate())?,
        value.is_symbolized()
    ]))
}

fn memory() -> Result<MemoryAccess, String> {
    MemoryAccess::new(BASE, 2)
}

fn state(
    rows: &mut Vec<Row>,
    step: &'static str,
    engine: &mut SymbolicRegistry,
    cpu: &mut (impl RegisterState + MemoryState),
    reg: &Register,
) -> Result<(), String> {
    let before = array_id(&engine.observe_copy().array);
    let register = node(&engine.register_ast(cpu, reg)?)?;
    let memory = node(&engine.memory_ast(cpu, &memory()?)?)?;
    let mut row = Row::new(
        step,
        [
            ("array_before_read", json!(before)),
            ("register", register),
            ("memory", memory),
            (
                "array_after_read",
                json!(array_id(&engine.observe_copy().array)),
            ),
        ],
    );
    row.raw(engine, cpu.register_count())?;
    let paths = engine
        .path_manager()
        .paths()
        .iter()
        .map(|path| {
            Ok(json!([
                path.comment(),
                path.thread_id(),
                scalar(path.taken_predicate()?.evaluate())?
            ]))
        })
        .collect::<Result<Vec<_>, String>>()?;
    row.0.push(("paths", json!(paths)));
    rows.push(row);
    Ok(())
}

fn relation(
    rows: &mut Vec<Row>,
    step: &'static str,
    source: &SymbolicRegistry,
    target: &SymbolicRegistry,
    reg: &Register,
) -> Result<(), String> {
    let left = source.observe_copy();
    let right = target.observe_copy();
    let register = |state: &RegistryCopyObservation| {
        state
            .registers
            .iter()
            .find(|(id, _)| *id == reg.get_parent().0 as usize)
            .and_then(|(_, id)| state.expressions.get(id))
            .cloned()
    };
    let aligned = left.aligned.len() == right.aligned.len()
        && left.aligned.iter().all(|(addr, (size, weak))| {
            right
                .aligned
                .get(addr)
                .is_some_and(|(other_size, other)| size == other_size && weak.ptr_eq(other))
        });
    rows.push(Row::new(
        step,
        [
            (
                "same_register",
                json!(same(&register(&left), &register(&right))),
            ),
            (
                "same_low_byte",
                json!(same(
                    &left.bytes.get(&BASE).cloned(),
                    &right.bytes.get(&BASE).cloned()
                )),
            ),
            ("same_aligned", json!(aligned)),
            ("same_array", json!(same(&left.array, &right.array))),
            (
                "same_context",
                json!(Rc::ptr_eq(
                    &source.path_manager().path_predicate()?.context(),
                    &target.path_manager().path_predicate()?.context()
                )),
            ),
        ],
    ));
    Ok(())
}

fn physical(
    rows: &mut Vec<Row>,
    step: &'static str,
    source: &mut (impl RegisterState + MemoryState),
    target: &mut (impl RegisterState + MemoryState),
    reg: &Register,
    target_reg: &Register,
) -> Result<(), String> {
    rows.push(Row::new(
        step,
        [
            (
                "source_register",
                json!(scalar(source.read_concrete_register_value(reg.get_id())?)?),
            ),
            (
                "target_register",
                json!(scalar(
                    target.read_concrete_register_value(target_reg.get_id())?
                )?),
            ),
            (
                "source_memory",
                json!(scalar(source.read_concrete_memory_value(BASE, 2)?)?),
            ),
            (
                "target_memory",
                json!(scalar(target.read_concrete_memory_value(BASE, 2)?)?),
            ),
        ],
    ));
    Ok(())
}

fn predicate(context: &ContextHandle, equal: bool) -> Result<NodeHandle, String> {
    AstContext::comparison(
        context,
        ComparisonOp::Equal,
        &AstContext::bitvector(context, BigUint::from(u8::from(equal)), 1)?,
        &AstContext::bitvector(context, BigUint::from(1u8), 1)?,
    )
}

fn comment(engine: &mut SymbolicRegistry, value: &str) -> Result<(), String> {
    let mut paths = engine.path_manager().paths().to_vec();
    paths
        .first_mut()
        .ok_or("Missing path")?
        .set_comment(value.into());
    let manager = engine.path_manager_mut();
    manager.clear();
    for path in paths {
        manager.push_path(&path);
    }
    Ok(())
}

fn observe<C: RegisterState + MemoryState, D: RegisterState + MemoryState>(
    mut cpu: C,
    mut old_cpu: D,
    reg: Register,
    view: Register,
    old_reg: Register,
    case: Case,
) -> Result<String, String> {
    let modes = AstContext::default_modes();
    let context = AstContext::shared(modes.clone());
    let mut source = SymbolicRegistry::new(modes.clone(), context.clone());
    cpu.write_concrete_register_value(reg.get_id(), &BigUint::from(0x1122_3344u32))?;
    cpu.write_concrete_memory_value(BASE, 2, &BigUint::from(0x2211u32))?;
    let mut rows = Vec::new();
    match case {
        Case::Expired => {
            let root = AstContext::bitvector(&context, BigUint::from(3u8), 8)?;
            let expression = source.new_expression(Some(&root), 2, String::new())?;
            let variable = source.new_variable(VariableKind::Undefined, 0, 8, String::new())?;
            let eid = expression.id();
            let vid = variable.borrow().get_id();
            drop(expression);
            drop(variable);
            let mut copy = source.clone();
            state(&mut rows, "source_before", &mut source, &mut cpu, &reg)?;
            state(&mut rows, "copy_before", &mut copy, &mut cpu, &reg)?;
            rows.push(Row::new(
                "copy_expression_first",
                [("error", json!(copy.expression(eid).err()))],
            ));
            rows.push(Row::new(
                "copy_expression_second",
                [("error", json!(copy.expression(eid).err()))],
            ));
            rows.push(Row::new(
                "source_expression_first",
                [("error", json!(source.expression(eid).err()))],
            ));
            rows.push(Row::new(
                "copy_variable_first",
                [("error", json!(copy.variable(vid).err()))],
            ));
            rows.push(Row::new(
                "copy_variable_second",
                [("error", json!(copy.variable(vid).err()))],
            ));
            copy.variables();
            rows.push(Row::new(
                "source_variable_after_copy_sweep",
                [("error", json!(source.variable(vid).err()))],
            ));
            state(&mut rows, "source_after", &mut source, &mut cpu, &reg)?;
            state(&mut rows, "copy_after", &mut copy, &mut cpu, &reg)?;
        }
        Case::Register | Case::Subregister => {
            let variable = source.symbolize_register(&mut cpu, &view, "shared-register".into())?;
            let mut copy = source.clone();
            relation(&mut rows, "identity", &source, &copy, &reg)?;
            state(&mut rows, "source_before", &mut source, &mut cpu, &view)?;
            state(&mut rows, "copy_before", &mut copy, &mut cpu, &view)?;
            copy.set_concrete_register_variable(
                &mut cpu,
                &variable,
                BigUint::from(0x5566_7788u32),
            )?;
            copy.symbolic_register(&cpu, &reg)?
                .ok_or("Missing register")?
                .set_comment("shared mutation".into());
            state(&mut rows, "source_mutated", &mut source, &mut cpu, &view)?;
            rows.push(Row::new(
                "expression_metadata",
                [(
                    "source_comment",
                    json!(
                        source
                            .symbolic_register(&cpu, &reg)?
                            .ok_or("Missing register")?
                            .comment()
                    ),
                )],
            ));
            copy.concretize_register(&cpu, &view);
            state(&mut rows, "copy_detached", &mut copy, &mut cpu, &view)?;
            state(&mut rows, "source_retained", &mut source, &mut cpu, &view)?;
        }
        Case::Byte | Case::Aligned | Case::Array => {
            modes
                .borrow_mut()
                .set_mode(Mode::AlignedMemory, case == Case::Aligned);
            modes
                .borrow_mut()
                .set_mode(Mode::MemoryArray, case == Case::Array);
            let variable = source.symbolize_memory(&mut cpu, &memory()?, "shared-memory".into())?;
            let mut copy = source.clone();
            relation(&mut rows, "identity", &source, &copy, &reg)?;
            state(&mut rows, "source_before", &mut source, &mut cpu, &reg)?;
            state(&mut rows, "copy_before", &mut copy, &mut cpu, &reg)?;
            copy.set_concrete_memory_variable(&mut cpu, &variable, BigUint::from(0x4433u32))?;
            state(&mut rows, "source_mutated", &mut source, &mut cpu, &reg)?;
            state(&mut rows, "copy_mutated", &mut copy, &mut cpu, &reg)?;
            let retained = copy.memory_ast(&cpu, &memory()?)?;
            let root = AstContext::bitvector(&context, BigUint::from(0x6655u32), 16)?;
            let replacement = copy.new_expression(Some(&root), 2, String::new())?;
            copy.assign_memory_expression(&mut cpu, &replacement, &memory()?)?;
            state(&mut rows, "copy_replaced", &mut copy, &mut cpu, &reg)?;
            state(&mut rows, "source_retained", &mut source, &mut cpu, &reg)?;
            relation(&mut rows, "split_identity", &source, &copy, &reg)?;
            copy.concretize_all_memory();
            state(&mut rows, "copy_cleared", &mut copy, &mut cpu, &reg)?;
            state(&mut rows, "source_after_clear", &mut source, &mut cpu, &reg)?;
            rows.push(Row::new("retained_read", [("node", node(&retained)?)]));
        }
        Case::Ids => {
            let _original = source.symbolize_register(&mut cpu, &reg, String::new())?;
            let mut copy = source.clone();
            let left = source.new_variable(VariableKind::Undefined, 0, 8, "left".into())?;
            let right = copy.new_variable(VariableKind::Undefined, 0, 8, "right".into())?;
            let ln = AstContext::variable(&context, left.clone())?;
            let rn = AstContext::variable(&context, right.clone())?;
            source.set_concrete_variable_value(&left, BigUint::from(0x5au8))?;
            let le = source.new_expression(Some(&ln), 2, String::new())?;
            let re = copy.new_expression(Some(&rn), 2, String::new())?;
            rows.push(Row::new(
                "collisions",
                [
                    (
                        "variable_ids",
                        json!([left.borrow().get_id(), right.borrow().get_id()]),
                    ),
                    ("same_variable", json!(Rc::ptr_eq(&left, &right))),
                    ("same_node", json!(ln.ptr_eq(&rn))),
                    ("expression_ids", json!([le.id(), re.id()])),
                    (
                        "same_expression",
                        json!(expression_weak(&source, &le)?.ptr_eq(&expression_weak(&copy, &re)?)),
                    ),
                    (
                        "right_value",
                        json!(scalar(copy.concrete_variable_value(&right)?)?),
                    ),
                ],
            ));
            copy.remove_volatile(&le)?;
            rows.push(Row::new(
                "independent_removal",
                [
                    ("source_exists", json!(source.expression_exists(le.id()))),
                    ("copy_exists", json!(copy.expression_exists(re.id()))),
                ],
            ));
            state(&mut rows, "source_after", &mut source, &mut cpu, &reg)?;
            state(&mut rows, "copy_after", &mut copy, &mut cpu, &reg)?;
        }
        Case::Lifetime => {
            source.symbolize_register(&mut cpu, &reg, String::new())?;
            source.symbolize_memory(&mut cpu, &memory()?, String::new())?;
            let mut copy = source.clone();
            let expr = source
                .symbolic_register(&cpu, &reg)?
                .ok_or("Missing register")?;
            let weak = expression_weak(&source, &expr)?;
            drop(expr);
            drop(source);
            state(
                &mut rows,
                "copy_after_source_drop",
                &mut copy,
                &mut cpu,
                &reg,
            )?;
            rows.push(Row::new(
                "owner_alive",
                [("expired", json!(weak.strong_count() == 0))],
            ));
            copy.concretize_all_registers(&cpu);
            copy.concretize_all_memory();
            let mut row = Row::new(
                "owner_released",
                [("expired", json!(weak.strong_count() == 0))],
            );
            row.raw(&copy, cpu.register_count())?;
            rows.push(row);
        }
        Case::Path => {
            let variable = source.symbolize_register(&mut cpu, &reg, String::new())?;
            let predicate = AstContext::comparison(
                &context,
                ComparisonOp::Equal,
                &source.register_ast(&mut cpu, &reg)?,
                &AstContext::bitvector(
                    &context,
                    BigUint::from(0x1122_3344u32),
                    reg.get_bit_size(),
                )?,
            )?;
            source
                .path_manager_mut()
                .push_node(&predicate, "source path".into())?;
            let mut copy = source.clone();
            comment(&mut copy, "copy path")?;
            copy.set_concrete_register_variable(&mut cpu, &variable, BigUint::from(7u8))?;
            rows.push(Row::new(
                "path_identity",
                [(
                    "same_predicate",
                    json!(
                        source.path_manager().paths()[0]
                            .taken_predicate()?
                            .ptr_eq(&copy.path_manager().paths()[0].taken_predicate()?)
                    ),
                )],
            ));
            state(&mut rows, "source_mutated", &mut source, &mut cpu, &reg)?;
            state(&mut rows, "copy_mutated", &mut copy, &mut cpu, &reg)?;
            copy.path_manager_mut().clear();
            state(&mut rows, "source_retained", &mut source, &mut cpu, &reg)?;
            state(&mut rows, "copy_cleared", &mut copy, &mut cpu, &reg)?;
        }
        Case::SelfAssign => {
            modes.borrow_mut().set_mode(Mode::MemoryArray, true);
            source.symbolize_register(&mut cpu, &reg, String::new())?;
            source.symbolize_memory(&mut cpu, &memory()?, String::new())?;
            let old_array = source.observe_copy().array;
            state(&mut rows, "before", &mut source, &mut cpu, &reg)?;
            source.assign_from(&source.clone());
            state(&mut rows, "after", &mut source, &mut cpu, &reg)?;
            rows.push(Row::new(
                "identity",
                [(
                    "same_array",
                    json!(same(&old_array, &source.observe_copy().array)),
                )],
            ));
        }
        _ => {
            let old_modes = AstContext::default_modes();
            let old_context = AstContext::shared(old_modes.clone());
            let mut target = SymbolicRegistry::new(old_modes.clone(), old_context.clone());
            old_cpu
                .write_concrete_register_value(old_reg.get_id(), &BigUint::from(0xaabb_ccddu32))?;
            old_cpu.write_concrete_memory_value(BASE, 2, &BigUint::from(0x8877u32))?;
            let array = matches!(
                case,
                Case::AssignEmptyDestination | Case::AssignPopulated | Case::AssignEmptySource
            );
            for settings in [&modes, &old_modes] {
                settings.borrow_mut().set_mode(Mode::MemoryArray, array);
                settings
                    .borrow_mut()
                    .set_mode(Mode::AlignedMemory, case == Case::AssignByte);
            }
            let variable = source.symbolize_register(&mut cpu, &reg, "source register".into())?;
            if case != Case::AssignEmptySource {
                source.symbolize_memory(&mut cpu, &memory()?, "source memory".into())?;
            }
            target.symbolize_register(&mut old_cpu, &old_reg, "old destination register".into())?;
            let old_expr = target
                .symbolic_register(&old_cpu, &old_reg)?
                .ok_or("Missing register")?;
            let old_register = expression_weak(&target, &old_expr)?;
            drop(old_expr);
            if case != Case::AssignEmptyDestination {
                target.symbolize_memory(
                    &mut old_cpu,
                    &memory()?,
                    "old destination memory".into(),
                )?;
            }
            let old_array = target.observe_copy().array;
            // Native holds this array strongly across assignment, independently of tables.
            let _retained_old_array = old_array.as_ref().and_then(Weak::upgrade);
            modes.borrow_mut().set_mode(Mode::PcTrackingSymbolic, false);
            source
                .path_manager_mut()
                .push_node(&predicate(&context, true)?, "source path".into())?;
            old_modes
                .borrow_mut()
                .set_mode(Mode::PcTrackingSymbolic, false);
            target.path_manager_mut().push_node(
                &predicate(&old_context, false)?,
                "old destination path".into(),
            )?;
            if case != Case::AssignEmptySource {
                state(&mut rows, "source_before", &mut source, &mut cpu, &reg)?;
            }
            rows.push(Row::new(
                "before_assignment",
                [
                    (
                        "source_array",
                        json!(array_id(&source.observe_copy().array)),
                    ),
                    (
                        "destination_array",
                        json!(array_id(&target.observe_copy().array)),
                    ),
                ],
            ));
            target.assign_from(&source);
            rows.push(Row::new(
                "assignment_identity",
                [
                    (
                        "kept_destination_array",
                        json!(same(&old_array, &target.observe_copy().array)),
                    ),
                    (
                        "copied_source_array",
                        json!(same(
                            &source.observe_copy().array,
                            &target.observe_copy().array
                        )),
                    ),
                    (
                        "old_register_expired",
                        json!(old_register.strong_count() == 0),
                    ),
                    (
                        "source_context",
                        json!(Rc::ptr_eq(
                            &target.path_manager().path_predicate()?.context(),
                            &context
                        )),
                    ),
                ],
            ));
            state(&mut rows, "destination_after", &mut target, &mut cpu, &reg)?;
            state(&mut rows, "source_after", &mut source, &mut cpu, &reg)?;
            relation(&mut rows, "identity", &source, &target, &reg)?;
            target.set_concrete_register_variable(
                &mut cpu,
                &variable,
                BigUint::from(0x1234_5678u32),
            )?;
            physical(
                &mut rows,
                "physical_after_write",
                &mut cpu,
                &mut old_cpu,
                &reg,
                &old_reg,
            )?;
            if array {
                if case != Case::AssignEmptySource {
                    target.set_concrete_memory_variable(
                        &mut cpu,
                        &source.variable(1)?,
                        BigUint::from(0x4433u32),
                    )?;
                    state(
                        &mut rows,
                        "destination_after_variable",
                        &mut target,
                        &mut cpu,
                        &reg,
                    )?;
                    state(
                        &mut rows,
                        "source_after_variable",
                        &mut source,
                        &mut cpu,
                        &reg,
                    )?;
                }
                let root = AstContext::bitvector(&context, BigUint::from(0xaau8), 8)?;
                let replacement = target.new_expression(Some(&root), 2, String::new())?;
                target.assign_memory_expression(
                    &mut cpu,
                    &replacement,
                    &MemoryAccess::new(BASE, 1)?,
                )?;
                state(
                    &mut rows,
                    "destination_written",
                    &mut target,
                    &mut cpu,
                    &reg,
                )?;
                state(&mut rows, "source_after_write", &mut source, &mut cpu, &reg)?;
                physical(
                    &mut rows,
                    "physical_after_memory_write",
                    &mut cpu,
                    &mut old_cpu,
                    &reg,
                    &old_reg,
                )?;
            }
            if case == Case::Modes {
                modes.borrow_mut().set_mode(Mode::PcTrackingSymbolic, true);
                modes.borrow_mut().set_mode(Mode::MemoryArray, true);
                old_modes
                    .borrow_mut()
                    .set_mode(Mode::PcTrackingSymbolic, false);
                target
                    .path_manager_mut()
                    .push_node(&predicate(&context, false)?, "must be skipped".into())?;
                state(
                    &mut rows,
                    "source_modes_enabled",
                    &mut target,
                    &mut cpu,
                    &reg,
                )?;
                modes.borrow_mut().set_mode(Mode::PcTrackingSymbolic, false);
                target
                    .path_manager_mut()
                    .push_node(&predicate(&context, false)?, "source modes used".into())?;
                comment(&mut target, "destination path")?;
                state(
                    &mut rows,
                    "destination_modes_disabled",
                    &mut target,
                    &mut cpu,
                    &reg,
                )?;
                state(
                    &mut rows,
                    "source_paths_retained",
                    &mut source,
                    &mut cpu,
                    &reg,
                )?;
            }
        }
    }
    serde_json::to_string(&rows).map_err(|error| error.to_string())
}

fn register(cpu: &impl RegisterSource, id: u32) -> Result<Register, String> {
    Register::from_cpu(cpu, RegisterId(id))
}

pub fn scenario(request: String) -> Result<String, String> {
    let Ok(Value::Object(fields)) = serde_json::from_str::<Value>(&request) else {
        return Ok("\"invalid request\"".into());
    };
    let parameters = || -> Option<(&str, Case)> {
        if fields.len() != 2 {
            return None;
        }
        Some((
            fields.get("arch")?.as_str()?,
            Case::parse(fields.get("fixture")?.as_str()?)?,
        ))
    };
    let Some((arch, case)) = parameters() else {
        return Ok("\"invalid request\"".into());
    };
    if arch == "arm32" && case != Case::Subregister {
        let cpu = Arm32Cpu::new();
        let reg = register(&cpu, cpu.register("r0")?.id())?;
        if case == Case::Cross {
            let target = Aarch64Cpu::new();
            let target_reg = register(&target, target.register("x0")?.id())?;
            return observe(cpu, target, reg.clone(), reg, target_reg, case);
        }
        return observe(cpu, Arm32Cpu::new(), reg.clone(), reg.clone(), reg, case);
    }
    if arch == "aarch64" {
        let cpu = Aarch64Cpu::new();
        let reg = register(&cpu, cpu.register("x0")?.id())?;
        let view = if case == Case::Subregister {
            register(&cpu, cpu.register("w0")?.id())?
        } else {
            reg.clone()
        };
        if case == Case::Cross {
            let target = Arm32Cpu::new();
            let target_reg = register(&target, target.register("r0")?.id())?;
            return observe(cpu, target, reg, view, target_reg, case);
        }
        return observe(cpu, Aarch64Cpu::new(), reg.clone(), view, reg, case);
    }
    Ok("\"invalid request\"".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_requests_are_values_at_the_native_adapter_boundary() {
        for request in [
            "",
            "null",
            "[]",
            "{}",
            "NaN",
            r#"{"arch":[],"fixture":"copy-register"}"#,
            r#"{"arch":"arm32","fixture":"copy-subregister"}"#,
            r#"{"arch":"aarch64","fixture":"assign-self","extra":0}"#,
        ] {
            assert_eq!(scenario(request.into()).unwrap(), "\"invalid request\"");
        }
    }

    #[test]
    fn assigned_arrays_follow_the_retained_destination_in_both_architectures() {
        for arch in ["arm32", "aarch64"] {
            for (fixture, value) in [
                ("assign-array-empty-destination", 0),
                ("assign-array-populated-destination", 0x8877),
                ("assign-array-empty-source", 0x8877),
            ] {
                let result = scenario(json!({"arch":arch,"fixture":fixture}).to_string()).unwrap();
                let rows: Vec<Value> = serde_json::from_str(&result).unwrap();
                let at = |step: &str| rows.iter().find(|row| row["step"] == step).unwrap();
                assert_eq!(at("assignment_identity")["kept_destination_array"], true);
                assert_eq!(at("assignment_identity")["copied_source_array"], false);
                assert_eq!(at("destination_after")["memory"][2], value);
                assert_eq!(
                    at("destination_written")["memory"][2],
                    (value & 0xff00) | 0xaa
                );
                assert_eq!(at("physical_after_memory_write")["target_memory"], 0x8877);
            }
        }
    }
}
