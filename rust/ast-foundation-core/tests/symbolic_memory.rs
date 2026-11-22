use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::MemoryState;
use ferriton_arm32_core::Arm32Cpu;
use ferriton_ast_foundation_core::{AstContext, MemoryAccess, SymbolicRegistry};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;

fn exercise_wrapped_memory(mut cpu: impl MemoryState) {
    let modes = AstContext::default_modes();
    let context = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes.clone(), context);
    let word = MemoryAccess::new(u64::MAX, 2).unwrap();
    cpu.write_concrete_memory_area(word.address(), &[0x34, 0x12]);
    let variable = registry
        .symbolize_memory(&mut cpu, &word, "word".into())
        .unwrap();
    let old_read = registry.memory_ast(&cpu, &word).unwrap();
    let snapshot = registry.symbolic_memory();
    assert_eq!(snapshot[&0].id(), 0);
    assert_eq!(snapshot[&u64::MAX].id(), 1);
    assert_eq!(old_read.evaluate(), BigUint::from(0x1234u32));

    cpu.clear_concrete_memory(u64::MAX, 2);
    assert!(!cpu.is_concrete_memory_defined(u64::MAX, 2));
    assert!(registry.is_memory_symbolized(&word));
    assert!(
        registry
            .write_concrete_memory(&mut cpu, &word, &BigUint::from(0x10000u32))
            .is_err()
    );
    assert!(registry.is_memory_symbolized(&word));
    assert!(!cpu.is_concrete_memory_defined(u64::MAX, 2));

    registry
        .write_concrete_memory_area(&mut cpu, 0, &[0xab])
        .unwrap();
    assert!(registry.symbolic_memory_byte(0).is_none());
    assert_eq!(registry.symbolic_memory_byte_value(&cpu, 0).unwrap(), 0xab);
    assert_eq!(old_read.evaluate(), BigUint::from(0x1234u32));
    registry.concretize_all_memory();
    registry
        .set_concrete_memory_variable(&mut cpu, &variable, BigUint::from(0x5678u32))
        .unwrap();
    assert_eq!(cpu.read_concrete_memory_area(u64::MAX, 2), [0x78, 0x56]);
    assert_eq!(old_read.evaluate(), BigUint::from(0x5678u32));
    assert_eq!(
        snapshot[&0].root().unwrap().evaluate(),
        BigUint::from(0x56u32)
    );
    assert!(registry.symbolic_memory().is_empty());
}

#[test]
fn both_cpus_share_wrapped_storage_with_binding_free_memory() {
    exercise_wrapped_memory(Arm32Cpu::new());
    exercise_wrapped_memory(Aarch64Cpu::new());
}

#[test]
fn aligned_read_uses_live_root_and_wrapped_concretization_invalidates_it() {
    let modes = AstContext::default_modes();
    modes.borrow_mut().set_mode(Mode::AlignedMemory, true);
    let context = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes.clone(), context.clone());
    let mut cpu = Aarch64Cpu::new();
    let word = MemoryAccess::new(u64::MAX, 2).unwrap();
    let initial = AstContext::bitvector(&context, BigUint::from(0x1234u32), 16).unwrap();
    let expr = registry
        .new_expression(Some(&initial), 2, String::new())
        .unwrap();
    registry
        .assign_memory_expression(&mut cpu, &expr, &word)
        .unwrap();
    assert_eq!(expr.kind(), 2);
    assert!(registry.memory_ast(&cpu, &word).unwrap().ptr_eq(&initial));

    let replacement = AstContext::bitvector(&context, BigUint::from(0x4567u32), 16).unwrap();
    expr.set_root(&replacement).unwrap();
    assert!(
        registry
            .memory_ast(&cpu, &word)
            .unwrap()
            .ptr_eq(&replacement)
    );
    assert_eq!(
        cpu.get_concrete_memory_value(u64::MAX, 2).unwrap(),
        BigUint::from(0x1234u32)
    );
    modes.borrow_mut().set_mode(Mode::AlignedMemory, false);
    assert_eq!(
        registry.symbolic_memory_value(&cpu, &word).unwrap(),
        BigUint::from(0x1234u32)
    );
    registry.concretize_memory_byte(&cpu, 0).unwrap();
    modes.borrow_mut().set_mode(Mode::AlignedMemory, true);
    assert_eq!(
        registry.symbolic_memory_value(&cpu, &word).unwrap(),
        BigUint::from(0x1234u32)
    );
}
