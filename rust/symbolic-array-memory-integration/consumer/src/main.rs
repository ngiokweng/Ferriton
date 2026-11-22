use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::MemoryState;
use ferriton_arm32_core::Arm32Cpu;
use ferriton_ast_foundation_core::{
    AstContext, MemoryAccess, NodeType, SymbolicRegistry, duplicate, print_node, search,
};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;
use std::rc::Rc;

fn typed_contract(mut cpu: impl MemoryState) {
    let modes = AstContext::default_modes();
    modes.borrow_mut().set_mode(Mode::MemoryArray, true);
    let context = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes, context);
    let word = MemoryAccess::new(u64::MAX, 2).unwrap();
    cpu.write_concrete_memory_area(word.address(), &[0x34, 0x12]);
    assert_eq!(
        registry.symbolic_memory_value(&cpu, &word).unwrap(),
        BigUint::from(0u8)
    );
    let variable = registry
        .symbolize_memory(&mut cpu, &word, "word".into())
        .unwrap();
    let snapshot = registry.symbolic_memory();
    let read = registry.memory_ast(&cpu, &word).unwrap();
    assert_eq!(snapshot[&0].id(), 1);
    assert_eq!(snapshot[&u64::MAX].id(), 2);
    registry.concretize_memory_byte(&cpu, u64::MAX).unwrap();
    registry
        .set_concrete_memory_variable(&mut cpu, &variable, BigUint::from(0x5678u32))
        .unwrap();
    assert_eq!(read.evaluate(), BigUint::from(0x5678u32));
    assert_eq!(
        registry.symbolic_memory_value(&cpu, &word).unwrap(),
        BigUint::from(0x5634u32)
    );
    assert_eq!(
        cpu.read_concrete_memory_value(word.address(), 2).unwrap(),
        BigUint::from(0x5678u32)
    );
    assert!(
        registry
            .write_concrete_memory(&mut cpu, &word, &BigUint::from(0x10000u32))
            .is_err()
    );
    assert_eq!(
        registry.symbolic_memory_value(&cpu, &word).unwrap(),
        BigUint::from(0x5634u32)
    );
    registry.concretize_all_memory();
    assert_eq!(read.evaluate(), BigUint::from(0x5678u32));
    assert_eq!(snapshot[&u64::MAX].origin_memory().address(), u64::MAX);
    let high = MemoryAccess::new(1u64 << 32, 1).unwrap();
    registry
        .write_concrete_memory(&mut cpu, &high, &BigUint::from(0xabu8))
        .unwrap();
    assert_eq!(
        registry.symbolic_memory_byte_value(&cpu, 0).unwrap(),
        if cpu.gpr_bit_size() == 32 { 0xab } else { 0 }
    );
    assert_eq!(
        cpu.read_concrete_memory_value(0, 1).unwrap(),
        BigUint::from(0x56u8)
    );
}

fn deep_history(mut cpu: impl MemoryState) {
    let modes = AstContext::default_modes();
    modes.borrow_mut().set_mode(Mode::MemoryArray, true);
    let context = AstContext::shared(modes.clone());
    let weak = Rc::downgrade(&context);
    let mut registry = SymbolicRegistry::new(modes, context.clone());
    let word = MemoryAccess::new(0x1000, 4).unwrap();
    let original = registry.memory_ast(&cpu, &word).unwrap();
    let mut retained = Vec::new();
    // Two graph levels (STORE and REFERENCE) per write; bounded address diversity
    // avoids quadratic snapshot-map copying while retaining every history edge.
    for step in 0..10_000u32 {
        let memory = MemoryAccess::new(0x1000 + u64::from(step % 4), 1).unwrap();
        registry
            .write_concrete_memory(&mut cpu, &memory, &BigUint::from(step % 256))
            .unwrap();
        if step % 2_000 == 1_999 {
            retained.push((
                registry.memory_ast(&cpu, &word).unwrap(),
                cpu.read_concrete_memory_value(word.address(), 4).unwrap(),
            ));
        }
    }
    let read = registry.memory_ast(&cpu, &word).unwrap();
    assert!(read.level() >= 20_000);
    assert_eq!(search(&read, Some(NodeType::Store)).unwrap().len(), 10_000);
    assert_eq!(
        search(&read, Some(NodeType::Reference)).unwrap().len(),
        10_004
    );
    assert_eq!(
        read.evaluate(),
        cpu.read_concrete_memory_value(word.address(), 4).unwrap()
    );
    assert_eq!(original.evaluate(), BigUint::from(0u8));
    for (node, expected) in &retained {
        assert_eq!(node.evaluate(), *expected);
    }
    let unrolled = duplicate(&read, true).unwrap();
    assert_eq!(unrolled.evaluate(), read.evaluate());
    assert!(print_node(&unrolled).unwrap().len() > 500_000);
    for representation in 0..=2 {
        context
            .borrow_mut()
            .set_representation(representation)
            .unwrap();
        assert!(!print_node(&read).unwrap().is_empty());
    }
    drop(unrolled);
    drop(read);
    drop(original);
    drop(retained);
    drop(registry);
    drop(context);
    for _ in 0..4 {
        if let Some(context) = weak.upgrade() {
            context.borrow_mut().garbage();
        }
    }
    assert!(weak.upgrade().is_none());
}

fn small_stack() {
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            deep_history(Arm32Cpu::new());
            deep_history(Aarch64Cpu::new());
        })
        .unwrap()
        .join()
        .unwrap();
}

fn main() {
    typed_contract(Arm32Cpu::new());
    typed_contract(Aarch64Cpu::new());
    if std::env::args().any(|arg| arg == "--small-stack") {
        small_stack();
    }
    println!("binding-free MEMORY_ARRAY consumer passed for ARM32 and AArch64");
}

#[cfg(test)]
mod tests {
    #[test]
    fn real_cpu_typed_memory_array_contract() {
        super::typed_contract(super::Arm32Cpu::new());
        super::typed_contract(super::Aarch64Cpu::new());
    }

    #[test]
    fn retained_twenty_thousand_level_history_on_small_stack() {
        super::small_stack();
    }
}
