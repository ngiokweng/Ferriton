//! Binding-free consumers of the native copy-construction/assignment contract.
use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::{
    MemoryState, Register, RegisterId, RegisterSource, RegisterState,
};
use ferriton_arm32_core::Arm32Cpu;
use ferriton_ast_foundation_core::{
    AstContext, ComparisonOp, ContextHandle, MemoryAccess, PathConstraint, SymbolicRegistry,
};
use ferriton_modes_core::Mode;
use ferriton_symbolic_variable_core::VariableKind;
use num_bigint::BigUint;
use std::rc::Rc;

fn register(cpu: &impl RegisterSource, id: u32) -> Register {
    Register::from_cpu(cpu, RegisterId(id)).unwrap()
}

fn registry() -> (ContextHandle, SymbolicRegistry) {
    let modes = AstContext::default_modes();
    let context = AstContext::shared(modes.clone());
    (context.clone(), SymbolicRegistry::new(modes, context))
}

fn copy_containers(mut cpu: impl RegisterState, parent: Register, view: Register) {
    let (context, mut source) = registry();
    cpu.write_concrete_register_value(parent.get_id(), &BigUint::from(0x1122_3344u32))
        .unwrap();
    let variable = source
        .symbolize_register(&mut cpu, &view, "shared".into())
        .unwrap();
    let expression = source.symbolic_register(&cpu, &parent).unwrap().unwrap();
    let read = source.register_ast(&mut cpu, &view).unwrap();
    let predicate = AstContext::comparison(
        &context,
        ComparisonOp::Equal,
        &read,
        &AstContext::bitvector(&context, read.evaluate(), view.get_bit_size()).unwrap(),
    )
    .unwrap();
    source
        .path_manager_mut()
        .push_node(&predicate, "source path".into())
        .unwrap();
    let mut copy = source.clone();
    let copied_expression = copy.symbolic_register(&cpu, &parent).unwrap().unwrap();
    copied_expression.set_comment("shared mutation".into());
    assert_eq!(expression.comment(), "shared mutation");
    assert!(
        expression
            .root()
            .unwrap()
            .ptr_eq(&copied_expression.root().unwrap())
    );
    copy.set_concrete_register_variable(&mut cpu, &variable, BigUint::from(7u8))
        .unwrap();
    assert_eq!(
        source.register_ast(&mut cpu, &view).unwrap().evaluate(),
        BigUint::from(7u8)
    );
    assert_eq!(predicate.evaluate(), BigUint::from(0u8));
    let mut path = copy.path_manager().paths()[0].clone();
    path.set_comment("copy path".into());
    copy.path_manager_mut().clear();
    copy.path_manager_mut().push_path(&path);
    assert_eq!(source.path_manager().paths()[0].comment(), "source path");
    assert_eq!(copy.path_manager().paths()[0].comment(), "copy path");
    assert!(
        source.path_manager().paths()[0]
            .taken_predicate()
            .unwrap()
            .ptr_eq(&copy.path_manager().paths()[0].taken_predicate().unwrap())
    );
    copy.concretize_register(&cpu, &view);
    assert!(copy.symbolic_register(&cpu, &parent).unwrap().is_none());
    assert!(source.symbolic_register(&cpu, &parent).unwrap().is_some());

    // Independent counters may allocate different objects with equal IDs. The shared
    // context interns variable nodes by name, retaining the first variable owner.
    let left = source
        .new_variable(VariableKind::Undefined, 0, 8, "left".into())
        .unwrap();
    let right = copy
        .new_variable(VariableKind::Undefined, 0, 8, "right".into())
        .unwrap();
    assert_eq!(left.borrow().get_id(), right.borrow().get_id());
    assert!(!Rc::ptr_eq(&left, &right));
    let ln = AstContext::variable(&context, left.clone()).unwrap();
    let rn = AstContext::variable(&context, right.clone()).unwrap();
    assert!(ln.ptr_eq(&rn));
    source
        .set_concrete_variable_value(&left, BigUint::from(0x5au8))
        .unwrap();
    assert_eq!(
        copy.concrete_variable_value(&right).unwrap(),
        BigUint::from(0x5au8)
    );
    let le = source.new_expression(Some(&ln), 2, String::new()).unwrap();
    let re = copy.new_expression(Some(&rn), 2, String::new()).unwrap();
    assert_eq!(le.id(), re.id());
    re.set_comment("right only".into());
    assert_eq!(le.comment(), "");
    copy.remove_volatile(&le).unwrap();
    assert!(!copy.expression_exists(re.id()));
    assert!(source.expression_exists(le.id()));
    let mut self_copy = source.clone();
    self_copy.assign_from(&self_copy.clone());
    assert!(
        self_copy
            .symbolic_register(&cpu, &parent)
            .unwrap()
            .unwrap()
            .root()
            .unwrap()
            .ptr_eq(&expression.root().unwrap())
    );
    assert_eq!(
        self_copy.path_manager().size(),
        source.path_manager().size()
    );
    copy.path_manager_mut().clear();
    assert_eq!(source.path_manager().size(), 1);
}

#[test]
fn arm32_copies_share_handles_and_keep_containers_and_counters_independent() {
    let cpu = Arm32Cpu::new();
    let reg = register(&cpu, cpu.register("r0").unwrap().id());
    copy_containers(cpu, reg.clone(), reg);
}

#[test]
fn aarch64_copies_keep_parent_and_w0_alias_semantics() {
    let cpu = Aarch64Cpu::new();
    let parent = register(&cpu, cpu.register("x0").unwrap().id());
    let view = register(&cpu, cpu.register("w0").unwrap().id());
    copy_containers(cpu, parent, view);
}

fn byte_cache(mut cpu: impl MemoryState, aligned: bool) {
    let modes = AstContext::default_modes();
    modes.borrow_mut().set_mode(Mode::AlignedMemory, aligned);
    let context = AstContext::shared(modes.clone());
    let mut source = SymbolicRegistry::new(modes, context.clone());
    let word = MemoryAccess::new(0x1000, 2).unwrap();
    cpu.write_concrete_memory_value(word.address(), 2, &BigUint::from(0x2211u32))
        .unwrap();
    let variable = source
        .symbolize_memory(&mut cpu, &word, String::new())
        .unwrap();
    let original = source.symbolic_memory_byte(word.address()).unwrap();
    let mut copy = source.clone();
    copy.symbolic_memory_byte(word.address())
        .unwrap()
        .set_comment("shared".into());
    assert_eq!(original.comment(), "shared");
    copy.set_concrete_memory_variable(&mut cpu, &variable, BigUint::from(0x4433u32))
        .unwrap();
    let retained = copy.memory_ast(&cpu, &word).unwrap();
    assert_eq!(
        source.symbolic_memory_value(&cpu, &word).unwrap(),
        BigUint::from(0x4433u32)
    );
    let root = AstContext::bitvector(&context, BigUint::from(0x6655u32), 16).unwrap();
    let expr = copy.new_expression(Some(&root), 2, String::new()).unwrap();
    copy.assign_memory_expression(&mut cpu, &expr, &word)
        .unwrap();
    assert_eq!(
        copy.symbolic_memory_value(&cpu, &word).unwrap(),
        BigUint::from(0x6655u32)
    );
    assert_eq!(
        source.symbolic_memory_value(&cpu, &word).unwrap(),
        BigUint::from(0x4433u32)
    );
    if aligned {
        assert!(copy.memory_ast(&cpu, &word).unwrap().ptr_eq(&root));
    }
    copy.concretize_all_memory();
    assert!(copy.symbolic_memory().is_empty());
    assert_eq!(source.symbolic_memory().len(), 2);
    assert_eq!(retained.evaluate(), BigUint::from(0x4433u32));
    let mut target = source.clone();
    target.assign_from(&copy);
    assert!(target.symbolic_memory().is_empty());
    assert_eq!(
        target.symbolic_memory_value(&cpu, &word).unwrap(),
        BigUint::from(0x6655u32)
    );
    assert_eq!(
        source.symbolic_memory_value(&cpu, &word).unwrap(),
        BigUint::from(0x4433u32)
    );
}

#[test]
fn arm32_and_aarch64_byte_and_aligned_owners_are_shared_but_tables_are_independent() {
    for aligned in [false, true] {
        byte_cache(Arm32Cpu::new(), aligned);
        byte_cache(Aarch64Cpu::new(), aligned);
    }
}

fn arrays(
    mut cpu: impl MemoryState,
    mut old_cpu: impl MemoryState,
    populate_source: bool,
    populate_target: bool,
) {
    let word = MemoryAccess::new(0x1000, 2).unwrap();
    let modes = AstContext::default_modes();
    modes.borrow_mut().set_mode(Mode::MemoryArray, true);
    let context = AstContext::shared(modes.clone());
    let mut source = SymbolicRegistry::new(modes, context.clone());
    let old_modes = AstContext::default_modes();
    old_modes.borrow_mut().set_mode(Mode::MemoryArray, true);
    let old_context = AstContext::shared(old_modes.clone());
    let weak_old_context = Rc::downgrade(&old_context);
    let mut target = SymbolicRegistry::new(old_modes.clone(), old_context.clone());
    cpu.write_concrete_memory_value(word.address(), 2, &BigUint::from(0x2211u32))
        .unwrap();
    old_cpu
        .write_concrete_memory_value(word.address(), 2, &BigUint::from(0x8877u32))
        .unwrap();
    let source_variable = populate_source.then(|| {
        source
            .symbolize_memory(&mut cpu, &word, "source".into())
            .unwrap()
    });
    let old_variable = populate_target.then(|| {
        target
            .symbolize_memory(&mut old_cpu, &word, "old".into())
            .unwrap()
    });
    let weak_old_variable = old_variable.as_ref().map(Rc::downgrade);
    drop(old_variable);
    drop(old_modes);
    drop(old_context);
    let mut constructed = source.clone();
    if populate_source {
        // Copy construction does copy the array root and all its STORE ancestry.
        let source_byte = source.symbolic_memory_byte(word.address()).unwrap();
        let constructed_byte = constructed.symbolic_memory_byte(word.address()).unwrap();
        assert!(
            source_byte
                .root()
                .unwrap()
                .ptr_eq(&constructed_byte.root().unwrap())
        );
        assert_eq!(
            constructed.symbolic_memory_value(&cpu, &word).unwrap(),
            BigUint::from(0x2211u32)
        );
    }
    target.assign_from(&source);
    assert!(
        target
            .path_manager()
            .path_predicate()
            .unwrap()
            .context()
            .as_ptr()
            == context.as_ptr()
    );
    if populate_target {
        assert!(weak_old_context.upgrade().is_some());
        assert!(weak_old_variable.as_ref().unwrap().upgrade().is_some());
        // A retained destination root can have the ID of a different source object.
        if populate_source {
            let copied_slot = target.symbolic_memory_byte(word.address()).unwrap();
            assert!(
                copied_slot.root().unwrap().ptr_eq(
                    &source
                        .symbolic_memory_byte(word.address())
                        .unwrap()
                        .root()
                        .unwrap()
                )
            );
            assert_eq!(
                target
                    .expression(copied_slot.id())
                    .unwrap()
                    .root()
                    .unwrap()
                    .context()
                    .as_ptr(),
                context.as_ptr()
            );
        }
    } else {
        assert!(weak_old_context.upgrade().is_none());
    }
    let expected = if populate_target { 0x8877u32 } else { 0 };
    assert_eq!(
        target.symbolic_memory_value(&cpu, &word).unwrap(),
        BigUint::from(expected)
    );
    if let Some(variable) = &source_variable {
        target
            .set_concrete_memory_variable(&mut cpu, variable, BigUint::from(0x4433u32))
            .unwrap();
        assert_eq!(
            source.symbolic_memory_value(&cpu, &word).unwrap(),
            BigUint::from(0x4433u32)
        );
        assert_eq!(
            constructed.symbolic_memory_value(&cpu, &word).unwrap(),
            BigUint::from(0x4433u32)
        );
        assert_eq!(
            target.symbolic_memory_value(&cpu, &word).unwrap(),
            BigUint::from(expected)
        );
    } else {
        assert!(target.symbolic_memory().is_empty());
    }
    target.assign_from(&target.clone());
    assert_eq!(
        target.symbolic_memory_value(&cpu, &word).unwrap(),
        BigUint::from(expected)
    );
    let retained = target.memory_ast(&cpu, &word).unwrap();
    let root = AstContext::bitvector(&context, BigUint::from(0xaau8), 8).unwrap();
    let expression = target
        .new_expression(Some(&root), 2, String::new())
        .unwrap();
    target
        .assign_memory_expression(
            &mut cpu,
            &expression,
            &MemoryAccess::new(word.address(), 1).unwrap(),
        )
        .unwrap();
    assert_eq!(
        target.symbolic_memory_value(&cpu, &word).unwrap(),
        BigUint::from((expected & 0xff00) | 0xaa)
    );
    assert_eq!(retained.evaluate(), BigUint::from(expected));
    assert_eq!(
        old_cpu
            .read_concrete_memory_value(word.address(), 2)
            .unwrap(),
        BigUint::from(0x8877u32)
    );
    drop(retained);
    target.concretize_all_memory();
    assert!(weak_old_context.upgrade().is_none());
    if let Some(weak) = weak_old_variable {
        assert!(weak.upgrade().is_none());
    }
    // Dropping the source cannot release owners still held by the constructed copy.
    drop(source);
    if populate_source {
        assert_eq!(
            constructed.symbolic_memory_value(&cpu, &word).unwrap(),
            BigUint::from(0x4433u32)
        );
    }
}

#[test]
fn arm32_assignment_retains_empty_populated_and_orphaned_destination_arrays() {
    for (source, target) in [(true, false), (true, true), (false, true)] {
        arrays(Arm32Cpu::new(), Arm32Cpu::new(), source, target);
    }
}

#[test]
fn aarch64_assignment_retains_empty_populated_and_orphaned_destination_arrays() {
    for (source, target) in [(true, false), (true, true), (false, true)] {
        arrays(Aarch64Cpu::new(), Aarch64Cpu::new(), source, target);
    }
}

fn adoption<C: RegisterState + MemoryState, D: RegisterState + MemoryState>(
    mut cpu: C,
    mut old_cpu: D,
    reg: Register,
    old_reg: Register,
) {
    let modes = AstContext::default_modes();
    modes.borrow_mut().set_mode(Mode::PcTrackingSymbolic, false);
    let context = AstContext::shared(modes.clone());
    let mut source = SymbolicRegistry::new(modes.clone(), context.clone());
    let (old_context, mut target) = registry();
    old_cpu
        .write_concrete_register_value(old_reg.get_id(), &BigUint::from(0x99u8))
        .unwrap();
    let old_variable = target
        .symbolize_register(&mut old_cpu, &old_reg, String::new())
        .unwrap();
    let old_weak = Rc::downgrade(&old_variable);
    drop(old_variable);
    drop(old_context);
    let variable = source
        .symbolize_register(&mut cpu, &reg, String::new())
        .unwrap();
    let node = AstContext::comparison(
        &context,
        ComparisonOp::Equal,
        &AstContext::bitvector(&context, BigUint::from(0u8), 1).unwrap(),
        &AstContext::bitvector(&context, BigUint::from(1u8), 1).unwrap(),
    )
    .unwrap();
    source
        .path_manager_mut()
        .push_node(&node, "source path".into())
        .unwrap();
    target.assign_from(&source);
    assert!(old_weak.upgrade().is_none());
    assert!(Rc::ptr_eq(
        &target.path_manager().path_predicate().unwrap().context(),
        &context
    ));
    target
        .set_concrete_register_variable(&mut cpu, &variable, BigUint::from(0x1234u32))
        .unwrap();
    assert_eq!(
        cpu.read_concrete_register_value(reg.get_id()).unwrap(),
        BigUint::from(0x1234u32)
    );
    assert_eq!(
        old_cpu
            .read_concrete_register_value(old_reg.get_id())
            .unwrap(),
        BigUint::from(0x99u8)
    );
    assert!(
        target
            .symbolic_register(&cpu, &reg)
            .unwrap()
            .unwrap()
            .root()
            .unwrap()
            .ptr_eq(
                &source
                    .symbolic_register(&cpu, &reg)
                    .unwrap()
                    .unwrap()
                    .root()
                    .unwrap()
            )
    );
    modes.borrow_mut().set_mode(Mode::PcTrackingSymbolic, true);
    target
        .path_manager_mut()
        .push_node(&node, "skipped".into())
        .unwrap();
    assert_eq!(target.path_manager().size(), 1);
    modes.borrow_mut().set_mode(Mode::PcTrackingSymbolic, false);
    target
        .path_manager_mut()
        .push_node(&node, "accepted".into())
        .unwrap();
    assert_eq!(target.path_manager().size(), 2);
    assert_eq!(source.path_manager().size(), 1);
    modes.borrow_mut().set_mode(Mode::MemoryArray, true);
    let read = target
        .memory_ast(&cpu, &MemoryAccess::new(0x1000, 1).unwrap())
        .unwrap();
    assert_eq!(
        read.children()[1].as_ref().unwrap().bitvector_size(),
        cpu.gpr_bit_size()
    );
    let weak = Rc::downgrade(&variable);
    drop(variable);
    drop(source);
    assert!(weak.upgrade().is_some());
    target.concretize_all_registers(&cpu);
    assert!(weak.upgrade().is_none());
}

#[test]
fn assignment_adopts_context_modes_and_explicit_source_cpu_in_both_arm_directions() {
    let arm = Arm32Cpu::new();
    let aarch = Aarch64Cpu::new();
    let r0 = register(&arm, arm.register("r0").unwrap().id());
    let x0 = register(&aarch, aarch.register("x0").unwrap().id());
    adoption(arm, aarch, r0.clone(), x0.clone());
    adoption(Aarch64Cpu::new(), Arm32Cpu::new(), x0, r0);
}

#[test]
fn copied_expired_weak_entries_are_cleaned_locally_at_native_lookup_boundaries() {
    let (context, mut source) = registry();
    let root = AstContext::bitvector(&context, BigUint::from(3u8), 8).unwrap();
    let expr = source
        .new_expression(Some(&root), 2, String::new())
        .unwrap();
    let variable = source
        .new_variable(VariableKind::Undefined, 0, 8, String::new())
        .unwrap();
    let id = expr.id();
    let vid = variable.borrow().get_id();
    drop(expr);
    drop(variable);
    let mut copy = source.clone();
    assert_eq!(
        copy.expression(id).err().unwrap(),
        "SymbolicEngine::getSymbolicExpression(): symbolic expression is not available anymore"
    );
    assert_eq!(
        copy.expression(id).err().unwrap(),
        "SymbolicEngine::getSymbolicExpression(): symbolic expression id not found"
    );
    assert_eq!(
        source.expression(id).err().unwrap(),
        "SymbolicEngine::getSymbolicExpression(): symbolic expression is not available anymore"
    );
    for _ in 0..2 {
        assert_eq!(
            copy.variable(vid).err().unwrap(),
            "SymbolicEngine::getSymbolicVariable(): This symbolic variable is dead."
        );
    }
    assert!(copy.variables().is_empty());
    assert_eq!(
        source.variable(vid).err().unwrap(),
        "SymbolicEngine::getSymbolicVariable(): This symbolic variable is dead."
    );
}

fn deep(mut cpu: impl MemoryState) {
    let modes = AstContext::default_modes();
    modes.borrow_mut().set_mode(Mode::MemoryArray, true);
    let context = AstContext::shared(modes.clone());
    let weak_context = Rc::downgrade(&context);
    let mut source = SymbolicRegistry::new(modes, context.clone());
    let byte = MemoryAccess::new(0x1000, 1).unwrap();
    for value in 0..10_005u32 {
        source
            .write_concrete_memory(&mut cpu, &byte, &BigUint::from(value & 255))
            .unwrap();
    }
    let read = source.memory_ast(&cpu, &byte).unwrap();
    assert!(read.level() > 20_000);
    let mut copy = source.clone();
    let (other_context, mut assigned) = registry();
    // Release an independently owned REFERENCE history during assignment.
    let mut chain = AstContext::bitvector(&other_context, BigUint::from(1u8), 8).unwrap();
    for _ in 0..20_001 {
        let expr = assigned
            .new_expression(Some(&chain), 2, String::new())
            .unwrap();
        chain = AstContext::reference(&other_context, expr).unwrap();
    }
    let weak_other_context = Rc::downgrade(&other_context);
    let mut path = PathConstraint::new();
    path.add_branch_constraint(
        true,
        0,
        0,
        Some(&AstContext::comparison(&other_context, ComparisonOp::Equal, &chain, &chain).unwrap()),
    )
    .unwrap();
    assigned.path_manager_mut().push_path(&path);
    drop(path);
    drop(chain);
    drop(other_context);
    assigned.assign_from(&source);
    for _ in 0..4 {
        if let Some(context) = weak_other_context.upgrade() {
            context.borrow_mut().garbage();
        }
    }
    assert!(weak_other_context.upgrade().is_none());
    drop(source);
    assert_eq!(
        copy.symbolic_memory_value(&cpu, &byte).unwrap(),
        BigUint::from(10_004u32 & 255)
    );
    // Assignment retained the empty destination array, despite copied byte owners.
    assert_eq!(
        assigned.symbolic_memory_value(&cpu, &byte).unwrap(),
        BigUint::from(0u8)
    );
    copy.assign_from(&copy.clone());
    assert_eq!(
        copy.symbolic_memory_value(&cpu, &byte).unwrap(),
        read.evaluate()
    );
    drop(context);
    drop(read);
    copy.concretize_all_memory();
    assigned.concretize_all_memory();
    drop(copy);
    drop(assigned);
    for _ in 0..4 {
        if let Some(context) = weak_context.upgrade() {
            context.borrow_mut().garbage();
        }
    }
    assert!(weak_context.upgrade().is_none());
}

#[test]
fn deep_copy_assignment_and_release_stay_on_a_256_kib_stack_for_both_cpus() {
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            deep(Arm32Cpu::new());
            deep(Aarch64Cpu::new());
        })
        .unwrap()
        .join()
        .unwrap();
}
