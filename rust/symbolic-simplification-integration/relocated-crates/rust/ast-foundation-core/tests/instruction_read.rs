//! Direct registry instruction inputs reuse the real CPU and graph ownership contracts.

use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::{
    Immediate, MemoryState, Register, RegisterId, RegisterSource, RegisterState,
};
use ferriton_arm32_core::Arm32Cpu;
use ferriton_ast_foundation_core::{
    AstContext, Instruction, MemoryAccess, OperandWrapper, SymbolicRegistry,
};
use num_bigint::BigUint;

fn exercise(
    cpu: &mut (impl RegisterState + MemoryState),
    mut base: Register,
    index: Register,
    foreign: Register,
) -> Result<(), String> {
    let modes = AstContext::default_modes();
    let ast = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes, ast);
    cpu.write_concrete_register_value(base.get_id(), &3u32.into())?;
    cpu.write_concrete_register_value(index.get_id(), &2u32.into())?;
    cpu.write_concrete_memory_value(0x100, 4, &0x44332211u32.into())?;
    cpu.write_concrete_memory_value(0x200, 4, &0xaabbccddu32.into())?;
    let old = registry.symbolize_memory(cpu, &MemoryAccess::new(0x101, 1)?, "old".into())?;
    let mut memory = MemoryAccess::new(0x200, 4)?;
    let projected = registry.memory_ast_from_value(cpu, 0x100, 4, &memory, 0xaabbccddu32.into())?;
    assert_eq!(projected.evaluate(), BigUint::from(0xaabb22ddu32));
    assert_eq!(
        registry.memory_ast(cpu, &memory)?.evaluate(),
        BigUint::from(0xaabbccddu32)
    );
    registry.set_concrete_memory_variable(cpu, &old, 0x99u32.into())?;
    assert_eq!(projected.evaluate(), BigUint::from(0xaabb99ddu32));

    let mut inst = Instruction::default();
    *memory.base_mut() = base.clone();
    *memory.index_mut() = index.clone();
    *memory.segment_mut() = foreign;
    let operand = OperandWrapper::from_memory(&memory);
    let load = registry.operand_ast_for_instruction(cpu, &mut inst, &operand)?;
    assert_eq!(inst.loads().len(), 1);
    assert_eq!(inst.reads().len(), 2);
    assert!(
        inst.loads()
            .groups()
            .flat_map(|g| g.members())
            .any(|e| e.node().is_some_and(|n| n.ptr_eq(&load)))
    );
    assert!(memory.lea().is_none());

    base.properties_mut().set_shift_type(7)?;
    base.properties_mut().set_shift_register(index.get_id().0);
    let decorated = registry.register_ast_for_instruction(cpu, &mut inst, &base)?;
    assert_eq!(decorated.evaluate(), BigUint::from(12u32));
    assert_eq!(inst.reads().len(), 3);
    assert!(
        inst.reads()
            .groups()
            .flat_map(|g| g.members())
            .any(|e| e.node().is_some_and(|n| n.ptr_eq(&decorated))
                && e.value().properties().get_shift_type() == 7)
    );
    let immediate = Immediate::new(7, 1)?;
    registry.immediate_ast_for_instruction(cpu, &mut inst, &immediate)?;
    let wrapped = OperandWrapper::from_immediate(&immediate);
    assert_eq!(
        registry.operand_ast(cpu, &wrapped)?.evaluate(),
        BigUint::from(7u32)
    );
    registry.operand_ast_for_instruction(cpu, &mut inst, &wrapped)?;
    assert_eq!(inst.immediates().len(), 2);
    base.properties_mut().set_shift_type(10)?;
    assert!(
        registry
            .register_ast_for_instruction(cpu, &mut inst, &base)
            .is_err()
    );
    assert_eq!(inst.reads().len(), 3);
    assert_eq!(inst.loads().len(), 1);
    Ok(())
}

#[test]
fn both_actual_cpus_share_registry_projection_and_instruction_effects() -> Result<(), String> {
    let mut arm = Arm32Cpu::new();
    let mut a64 = Aarch64Cpu::new();
    let r0 = arm.get_register(RegisterId(arm.register("r0")?.id()))?;
    let r1 = arm.get_register(RegisterId(arm.register("r1")?.id()))?;
    let x0 = a64.get_register(RegisterId(a64.register("x0")?.id()))?;
    let x1 = a64.get_register(RegisterId(a64.register("x1")?.id()))?;
    exercise(&mut arm, r0.clone(), r1, x0.clone())?;
    exercise(&mut a64, x0, x1, r0)
}
