use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::{
    Register as ArchitectureRegister, RegisterId, RegisterState,
};
use ferriton_arm32_core::Arm32Cpu;
use ferriton_ast_foundation_core::{AstContext, SymbolicRegistry};
use ferriton_symbolic_variable_core::VariableKind;
use num_bigint::BigUint;

fn aarch64_register(cpu: &Aarch64Cpu, name: &str) -> ArchitectureRegister {
    let id = cpu.register(name).unwrap().id();
    ArchitectureRegister::from_cpu(cpu, RegisterId(id)).unwrap()
}

fn arm32_register(cpu: &Arm32Cpu, name: &str) -> ArchitectureRegister {
    let id = cpu.register(name).unwrap().id();
    ArchitectureRegister::from_cpu(cpu, RegisterId(id)).unwrap()
}

#[test]
fn external_consumer_shares_aarch64_alias_state_and_sync_values() {
    let modes = AstContext::default_modes();
    let context = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes, context.clone());
    let mut cpu = Aarch64Cpu::new();
    let x0 = aarch64_register(&cpu, "x0");
    let w0 = aarch64_register(&cpu, "w0");
    let initial = BigUint::from(0x1122_3344_5566_7788u64);
    cpu.write_concrete_register_value(x0.get_id(), &initial)
        .unwrap();

    let variable = registry
        .symbolize_register(&mut cpu, &w0, "low-half".into())
        .unwrap();
    assert_eq!(variable.borrow().get_type(), VariableKind::Register);
    assert_eq!(variable.borrow().get_origin(), u64::from(w0.get_id().0));
    assert_eq!(variable.borrow().get_size(), 32);
    assert_eq!(
        cpu.read_concrete_register_value(x0.get_id()).unwrap(),
        initial
    );

    let x0_expression = registry.symbolic_register(&cpu, &x0).unwrap().unwrap();
    assert!(x0_expression.is_symbolized());
    assert_eq!(x0_expression.kind(), 1);
    assert_eq!(x0_expression.origin_register().get_id(), x0.get_id());
    assert_eq!(
        registry.symbolic_register(&cpu, &w0).unwrap().unwrap().id(),
        0
    );
    assert_eq!(
        registry.register_ast(&mut cpu, &w0).unwrap().evaluate(),
        BigUint::from(0x5566_7788u32)
    );
    assert!(registry.is_register_symbolized(&cpu, &w0).unwrap());
    assert_eq!(
        registry
            .symbolic_registers(&cpu)
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        [x0.get_id()]
    );

    let replacement = AstContext::bitvector(&context, BigUint::from(7u8), 64).unwrap();
    let replacement_expression = registry
        .new_expression(Some(&replacement), 2, "replacement".into())
        .unwrap();
    let concrete = registry
        .assign_register_expression(&mut cpu, &replacement_expression, &x0)
        .unwrap()
        .unwrap();
    assert_eq!(concrete, BigUint::from(7u8));
    assert_eq!(
        cpu.read_concrete_register_value(x0.get_id()).unwrap(),
        initial
    );
    cpu.write_concrete_register_value(x0.get_id(), &concrete)
        .unwrap();
    assert_eq!(
        cpu.read_concrete_register_value(x0.get_id()).unwrap(),
        BigUint::from(7u8)
    );
    registry.concretize_register(&cpu, &w0);
    assert!(registry.symbolic_registers(&cpu).is_empty());
    assert_eq!(
        registry.register_ast(&mut cpu, &x0).unwrap().evaluate(),
        BigUint::from(7u8)
    );
}

#[test]
fn vector_aliases_share_the_same_register_expression() {
    let modes = AstContext::default_modes();
    let context = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes, context);
    let mut cpu = Aarch64Cpu::new();
    let q0 = aarch64_register(&cpu, "q0");
    let v0 = aarch64_register(&cpu, "v0");
    let initial = BigUint::from(0x1122_3344_5566_7788u64)
        | (BigUint::from(0x99aa_bbcc_ddee_ff00u64) << 64usize);
    cpu.write_concrete_register_value(q0.get_id(), &initial)
        .unwrap();

    registry
        .symbolize_register(&mut cpu, &v0, "vector".into())
        .unwrap();
    assert_eq!(q0.get_parent(), v0.get_parent());
    assert!(registry.symbolic_register(&cpu, &q0).unwrap().is_some());
    assert!(registry.is_register_symbolized(&cpu, &v0).unwrap());
    assert_eq!(
        registry.register_ast(&mut cpu, &q0).unwrap().evaluate(),
        initial
    );

    registry.concretize_all_registers(&cpu);
    assert!(registry.symbolic_registers(&cpu).is_empty());
    assert_eq!(
        registry.register_ast(&mut cpu, &v0).unwrap().evaluate(),
        initial
    );
}

#[test]
fn arm32_registers_and_rejected_assignments_preserve_validation_order() {
    let modes = AstContext::default_modes();
    let context = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes, context.clone());
    let mut cpu = Arm32Cpu::new();
    assert_eq!(
        cpu.register_count(),
        ferriton_architecture_values_core::REGISTER_ID_COUNT
    );
    let r0 = arm32_register(&cpu, "r0");
    let value = BigUint::from(0x1234_5678u32);
    cpu.write_concrete_register_value(r0.get_id(), &value)
        .unwrap();
    let variable = registry
        .symbolize_register(&mut cpu, &r0, "input".into())
        .unwrap();
    assert_eq!(
        registry.register_ast(&mut cpu, &r0).unwrap().evaluate(),
        value
    );
    assert!(variable.borrow().get_type() == VariableKind::Register);

    let w0 = aarch64_register(&Aarch64Cpu::new(), "w0");
    let expression_root = AstContext::bitvector(&context, BigUint::from(1u8), 32).unwrap();
    let expression = registry
        .new_expression(Some(&expression_root), 2, "candidate".into())
        .unwrap();
    let error = registry
        .assign_register_expression(&mut cpu, &expression, &w0)
        .unwrap_err();
    assert_eq!(
        error,
        "SymbolicEngine::assignSymbolicExpressionToRegister(): We can assign an expression only on parent registers."
    );
    assert_eq!(expression.kind(), 2);

    let wrong_width = AstContext::bitvector(&context, BigUint::from(1u8), 64).unwrap();
    let wrong_width = registry
        .new_expression(Some(&wrong_width), 2, "wrong width".into())
        .unwrap();
    let error = registry
        .assign_register_expression(&mut cpu, &wrong_width, &r0)
        .unwrap_err();
    assert_eq!(
        error,
        "SymbolicEngine::assignSymbolicExpressionToRegister(): The size of the symbolic expression is not equal to the target register."
    );
    assert_eq!(wrong_width.kind(), 2);

    registry.concretize_all_registers(&cpu);
    assert!(registry.symbolic_registers(&cpu).is_empty());
    assert_eq!(
        registry.register_ast(&mut cpu, &r0).unwrap().evaluate(),
        value
    );
}
