use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::{Register, RegisterId, RegisterSource, RegisterState};
use ferriton_arm32_core::Arm32Cpu;
use ferriton_ast_foundation_core::{AstContext, SymbolicRegistry};
use num_bigint::BigUint;

fn register(cpu: &impl RegisterSource, id: RegisterId) -> Register {
    Register::from_cpu(cpu, id).unwrap()
}

fn check_common<C: RegisterState>(
    mut cpu: C,
    parent: Register,
    other: Register,
    view: Register,
    initial: u64,
) {
    let modes = AstContext::default_modes();
    let context = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes, context.clone());
    cpu.write_concrete_register_value(parent.get_id(), &BigUint::from(initial))
        .unwrap();
    cpu.write_concrete_register_value(other.get_id(), &BigUint::from(0x99u8))
        .unwrap();
    registry
        .symbolize_register(&mut cpu, &view, "original".into())
        .unwrap();
    let original = registry.symbolic_register(&cpu, &parent).unwrap().unwrap();
    let retained = registry.register_ast(&mut cpu, &view).unwrap();

    let replacement_root = AstContext::bitvector(
        &context,
        BigUint::from(0xaabb_ccddu32),
        parent.get_bit_size(),
    )
    .unwrap();
    let replacement = registry
        .new_expression(Some(&replacement_root), 2, "replacement".into())
        .unwrap();
    let assigned = registry
        .assign_register_expression(&mut cpu, &replacement, &parent)
        .unwrap()
        .unwrap();
    cpu.write_concrete_register_value(parent.get_id(), &assigned)
        .unwrap();
    let concrete_before = cpu.read_concrete_register_value(parent.get_id()).unwrap();

    registry.remove_register_expression(&cpu, &original);
    assert!(registry.symbolic_register(&cpu, &parent).unwrap().is_none());
    assert!(!registry.expression_exists(original.id()));
    assert!(registry.expression_exists(replacement.id()));
    assert_eq!(
        cpu.read_concrete_register_value(parent.get_id()).unwrap(),
        concrete_before
    );
    let retained_mask = (BigUint::from(1u8) << view.get_bit_size()) - BigUint::from(1u8);
    assert_eq!(retained.evaluate(), BigUint::from(initial) & retained_mask);
    registry.remove_register_expression(&cpu, &original);
    assert!(registry.symbolic_register(&cpu, &parent).unwrap().is_none());

    let modes = AstContext::default_modes();
    let mut changed = SymbolicRegistry::new(modes.clone(), AstContext::shared(modes.clone()));
    changed
        .symbolize_register(&mut cpu, &parent, "changed-origin".into())
        .unwrap();
    let changed_target = changed.symbolic_register(&cpu, &parent).unwrap().unwrap();
    changed_target.set_origin_register(&other);
    changed.remove_register_expression(&cpu, &changed_target);
    assert_eq!(
        changed
            .symbolic_register(&cpu, &parent)
            .unwrap()
            .unwrap()
            .id(),
        changed_target.id()
    );
    assert!(changed.symbolic_register(&cpu, &other).unwrap().is_none());
    assert!(!changed.expression_exists(changed_target.id()));

    let modes = AstContext::default_modes();
    let mut local = SymbolicRegistry::new(modes.clone(), AstContext::shared(modes.clone()));
    local
        .symbolize_register(&mut cpu, &parent, "local".into())
        .unwrap();
    let local_target = local.symbolic_register(&cpu, &parent).unwrap().unwrap();
    let foreign_modes = AstContext::default_modes();
    let mut foreign =
        SymbolicRegistry::new(foreign_modes.clone(), AstContext::shared(foreign_modes));
    foreign
        .symbolize_register(&mut cpu, &other, "foreign".into())
        .unwrap();
    let foreign_target = foreign.symbolic_register(&cpu, &other).unwrap().unwrap();
    assert_eq!(local_target.id(), foreign_target.id());
    local.remove_register_expression(&cpu, &foreign_target);
    assert!(!local.expression_exists(local_target.id()));
    assert_eq!(
        local
            .symbolic_register(&cpu, &parent)
            .unwrap()
            .unwrap()
            .id(),
        local_target.id()
    );
    assert!(local.symbolic_register(&cpu, &other).unwrap().is_none());

    let modes = AstContext::default_modes();
    let context = AstContext::shared(modes.clone());
    let mut volatile_registry = SymbolicRegistry::new(modes, context.clone());
    let node = ferriton_ast_foundation_core::AstContext::bitvector(
        &context,
        BigUint::from(7u8),
        parent.get_bit_size(),
    )
    .unwrap();
    let volatile = volatile_registry
        .new_expression(Some(&node), 2, "volatile".into())
        .unwrap();
    volatile_registry.remove_register_expression(&cpu, &volatile);
    assert!(volatile_registry.expression_exists(volatile.id()));
    volatile_registry.remove_volatile(&volatile).unwrap();
    assert!(!volatile_registry.expression_exists(volatile.id()));
}

#[test]
fn arm32_register_expression_removal_preserves_native_id_and_origin_behavior() {
    let cpu = Arm32Cpu::new();
    let parent = register(&cpu, RegisterId(cpu.register("r0").unwrap().id()));
    let other = register(&cpu, RegisterId(cpu.register("r1").unwrap().id()));
    check_common(cpu, parent.clone(), other, parent.clone(), 0x1122_3344);
}

#[test]
fn aarch64_register_expression_removal_preserves_alias_and_native_id_behavior() {
    let cpu = Aarch64Cpu::new();
    let parent = register(&cpu, RegisterId(cpu.register("x0").unwrap().id()));
    let other = register(&cpu, RegisterId(cpu.register("x1").unwrap().id()));
    let view = register(&cpu, RegisterId(cpu.register("w0").unwrap().id()));
    check_common(
        cpu,
        parent.clone(),
        other,
        view.clone(),
        0x1122_3344_5566_7788,
    );

    let modes = AstContext::default_modes();
    let context = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes, context.clone());
    let mut cpu = Aarch64Cpu::new();
    let x0 = register(&cpu, RegisterId(cpu.register("x0").unwrap().id()));
    let w0 = register(&cpu, RegisterId(cpu.register("w0").unwrap().id()));
    cpu.write_concrete_register_value(x0.get_id(), &BigUint::from(0x1122_3344_5566_7788u64))
        .unwrap();
    registry
        .symbolize_register(&mut cpu, &w0, "low-half".into())
        .unwrap();
    let target = registry.symbolic_register(&cpu, &x0).unwrap().unwrap();
    let retained = registry.register_ast(&mut cpu, &w0).unwrap();
    registry.remove_register_expression(&cpu, &target);
    assert!(registry.symbolic_register(&cpu, &x0).unwrap().is_none());
    assert_eq!(retained.evaluate(), BigUint::from(0x5566_7788u32));
    assert!(retained.is_symbolized());
    assert_eq!(
        cpu.read_concrete_register_value(x0.get_id()).unwrap(),
        BigUint::from(0x1122_3344_5566_7788u64)
    );
}
