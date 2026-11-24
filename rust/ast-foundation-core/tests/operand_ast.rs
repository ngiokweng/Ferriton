//! Direct registry use shares the Context's decorated operand factories.

use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::{
    Immediate, Register, RegisterId, RegisterSource, RegisterState,
};
use ferriton_arm32_core::Arm32Cpu;
use ferriton_ast_foundation_core::{AstContext, SymbolicRegistry};
use num_bigint::BigUint;

fn exercise(
    cpu: &mut impl RegisterState,
    mut base: Register,
    count: Register,
) -> Result<(), String> {
    let modes = AstContext::default_modes();
    let context = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes, context);
    cpu.write_concrete_register_value(base.get_id(), &0x81u32.into())?;
    cpu.write_concrete_register_value(count.get_id(), &257u32.into())?;
    let source = registry.symbolize_register(cpu, &base, "source".into())?;
    let counter = registry.symbolize_register(cpu, &count, "count".into())?;
    base.properties_mut().set_shift_type(7)?;
    base.properties_mut().set_shift_register(count.get_id().0);
    let node = registry.register_ast(cpu, &base)?;
    assert_eq!(node.evaluate(), BigUint::from(258u32));
    registry.set_concrete_register_variable(cpu, &counter, 258u32.into())?;
    registry.set_concrete_register_variable(cpu, &source, 3u32.into())?;
    assert_eq!(node.evaluate(), BigUint::from(12u32));
    let mut immediate = Immediate::new(5, base.get_size())?;
    *immediate.properties_mut() = *base.properties();
    assert_eq!(
        registry.immediate_ast(cpu, &immediate)?.evaluate(),
        BigUint::from(20u32)
    );
    assert!(
        registry
            .register_ast(cpu, &Register::default())
            .err()
            .is_some_and(|e| e.ends_with("Cpu::getConcreteRegisterValue(): Invalid register."))
    );
    Ok(())
}

#[test]
fn both_real_cpu_registries_apply_decorations_without_bindings() -> Result<(), String> {
    let mut arm = Arm32Cpu::new();
    let base = arm.get_register(RegisterId(arm.register("r0")?.id()))?;
    let count = arm.get_register(RegisterId(arm.register("r1")?.id()))?;
    exercise(&mut arm, base, count)?;
    let mut a64 = Aarch64Cpu::new();
    let base = a64.get_register(RegisterId(a64.register("x0")?.id()))?;
    let count = a64.get_register(RegisterId(a64.register("x1")?.id()))?;
    exercise(&mut a64, base, count)
}
