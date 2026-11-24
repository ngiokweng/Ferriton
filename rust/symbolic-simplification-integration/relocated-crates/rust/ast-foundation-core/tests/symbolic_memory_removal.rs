use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::MemoryState;
use ferriton_arm32_core::Arm32Cpu;
use ferriton_ast_foundation_core::{AstContext, MemoryAccess, SymbolicRegistry, print_node};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;

fn check_removal(mut cpu: impl MemoryState) {
    let modes = AstContext::default_modes();
    modes.borrow_mut().set_mode(Mode::AlignedMemory, true);
    let mut registry = SymbolicRegistry::new(modes.clone(), AstContext::shared(modes.clone()));
    let memory = MemoryAccess::new(u64::MAX, 2).unwrap();
    cpu.write_concrete_memory_value(u64::MAX, 2, &BigUint::from(0x2211u16))
        .unwrap();
    let _variable = registry
        .symbolize_memory(&mut cpu, &memory, "word".into())
        .unwrap();
    let retained = registry.memory_ast(&cpu, &memory).unwrap();
    let old_high_byte = registry.symbolic_memory_byte(0).unwrap();
    let aligned = registry
        .expressions()
        .into_values()
        .find(|expr| expr.root().unwrap().ptr_eq(&retained))
        .unwrap();
    cpu.write_concrete_memory_value(u64::MAX, 2, &BigUint::from(0x4433u16))
        .unwrap();
    registry.remove_memory_expression(&aligned);
    assert!(registry.symbolic_memory().is_empty());
    assert!(!registry.expression_exists(aligned.id()));
    assert!(registry.expression_exists(old_high_byte.id()));
    assert_eq!(retained.evaluate(), BigUint::from(0x2211u16));
    assert_eq!(
        registry.memory_ast(&cpu, &memory).unwrap().evaluate(),
        BigUint::from(0x4433u16),
    );

    modes.borrow_mut().set_mode(Mode::MemoryArray, true);
    let address = 0x1000;
    let byte = MemoryAccess::new(address, 1).unwrap();
    cpu.write_concrete_memory_value(address, 1, &BigUint::from(0x11u8))
        .unwrap();
    let _variable = registry
        .symbolize_memory(&mut cpu, &byte, "cell".into())
        .unwrap();
    let target = registry.symbolic_memory_byte(address).unwrap();
    let before = registry.memory_ast(&cpu, &byte).unwrap();
    cpu.write_concrete_memory_value(address, 1, &BigUint::from(0x33u8))
        .unwrap();
    registry.remove_memory_expression(&target);
    assert!(!registry.expression_exists(target.id()));
    assert!(!registry.is_memory_symbolized(&byte));
    let after = registry.memory_ast(&cpu, &byte).unwrap();
    assert_eq!(after.evaluate(), BigUint::from(0x11u8));
    assert_eq!(print_node(&after).unwrap(), print_node(&before).unwrap());
    registry.concretize_memory(&cpu, &byte).unwrap();
    assert_eq!(
        registry.memory_ast(&cpu, &byte).unwrap().evaluate(),
        BigUint::from(0x33u8),
    );
}

#[test]
fn arm32_removal_preserves_retained_aligned_and_array_reads() {
    check_removal(Arm32Cpu::new());
}

#[test]
fn aarch64_removal_preserves_retained_aligned_and_array_reads() {
    check_removal(Aarch64Cpu::new());
}
