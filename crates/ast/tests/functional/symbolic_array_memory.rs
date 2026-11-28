use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::MemoryState;
use ferriton_arm32_core::Arm32Cpu;
use ferriton_ast_foundation_core::{
    AstContext, MemoryAccess, NodeType, SymbolicRegistry, print_node,
};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;

fn lazy_and_aliasing(mut cpu: impl MemoryState) {
    let modes = AstContext::default_modes();
    let context = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes.clone(), context);
    let word = MemoryAccess::new(0x1003, 2).unwrap();
    cpu.write_concrete_memory_area(word.address(), &[0x11, 0x22]);
    modes.borrow_mut().set_mode(Mode::MemoryArray, true);
    assert!(registry.expressions().is_empty());
    let empty = registry.memory_ast(&cpu, &word).unwrap();
    assert_eq!(empty.evaluate(), BigUint::from(0u8));
    assert_eq!(registry.expressions().len(), 1);
    assert_eq!(
        registry
            .expression(0)
            .unwrap()
            .root()
            .unwrap()
            .index_size()
            .unwrap(),
        cpu.gpr_bit_size()
    );
    assert_eq!(
        cpu.read_concrete_memory_value(word.address(), 2).unwrap(),
        BigUint::from(0x2211u32)
    );
    registry.concretize_memory(&cpu, &word).unwrap();
    assert_eq!(
        registry.expression(1).unwrap().origin_memory().address(),
        0x1003
    );
    assert_eq!(
        registry.expression(2).unwrap().origin_memory().address(),
        0x1004
    );
    assert_eq!(
        registry.symbolic_memory_value(&cpu, &word).unwrap(),
        BigUint::from(0x2211u32)
    );
    assert_eq!(empty.evaluate(), BigUint::from(0u8));
    assert!(registry.symbolic_memory().is_empty());

    let high = MemoryAccess::new(1u64 << 32, 1).unwrap();
    registry
        .write_concrete_memory(&mut cpu, &high, &BigUint::from(0xaau8))
        .unwrap();
    assert_eq!(
        registry.expression(3).unwrap().origin_memory().address(),
        high.address()
    );
    assert_eq!(
        cpu.read_concrete_memory_value(0, 1).unwrap(),
        BigUint::from(0u8)
    );
    assert_eq!(
        cpu.read_concrete_memory_value(high.address(), 1).unwrap(),
        BigUint::from(0xaau8)
    );
    assert_eq!(
        registry.symbolic_memory_byte_value(&cpu, 0).unwrap(),
        if cpu.gpr_bit_size() == 32 { 0xaa } else { 0 }
    );
    registry
        .symbolize_memory(&mut cpu, &high, String::new())
        .unwrap();
    assert!(registry.is_memory_symbolized(&high));
    assert!(!registry.is_memory_symbolized(&MemoryAccess::new(0, 1).unwrap()));
    assert_eq!(
        registry
            .symbolic_memory_byte(high.address())
            .unwrap()
            .origin_memory()
            .address(),
        high.address()
    );
    registry.concretize_all_memory();
    assert_eq!(
        registry
            .symbolic_memory_byte_value(&cpu, high.address())
            .unwrap(),
        0
    );
    assert!(registry.expression(5).unwrap().root().unwrap().is_array());
    assert_eq!(empty.evaluate(), BigUint::from(0u8));
}

fn retained_live_and_concrete_views(mut cpu: impl MemoryState) {
    let modes = AstContext::default_modes();
    modes.borrow_mut().set_mode(Mode::MemoryArray, true);
    let context = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes, context);
    let word = MemoryAccess::new(u64::MAX, 2).unwrap();
    cpu.write_concrete_memory_area(word.address(), &[0x34, 0x12]);
    let variable = registry
        .symbolize_memory(&mut cpu, &word, "word".into())
        .unwrap();
    let read = registry.memory_ast(&cpu, &word).unwrap();
    let snapshot = registry.symbolic_memory();
    assert_eq!(snapshot[&0].id(), 1);
    assert_eq!(snapshot[&u64::MAX].id(), 2);
    assert_eq!(snapshot[&0].origin_memory().address(), 0);
    assert!(
        snapshot
            .values()
            .all(|expression| expression.root().unwrap().is_array())
    );
    assert!(
        snapshot
            .values()
            .all(|expression| expression.root().unwrap().bitvector_size() == 0)
    );
    assert_eq!(read.evaluate(), BigUint::from(0x1234u32));
    registry
        .set_concrete_memory_variable(&mut cpu, &variable, BigUint::from(0x5678u32))
        .unwrap();
    assert_eq!(read.evaluate(), BigUint::from(0x5678u32));
    registry.concretize_memory_byte(&cpu, u64::MAX).unwrap();
    registry
        .set_concrete_memory_variable(&mut cpu, &variable, BigUint::from(0xabcdu32))
        .unwrap();
    assert_eq!(read.evaluate(), BigUint::from(0xabcdu32));
    assert_eq!(
        registry.symbolic_memory_value(&cpu, &word).unwrap(),
        BigUint::from(0xab78u32)
    );
    assert_eq!(
        cpu.read_concrete_memory_value(word.address(), 2).unwrap(),
        BigUint::from(0xabcdu32)
    );
    assert!(registry.symbolic_memory_byte(u64::MAX).is_none());
    assert_eq!(registry.symbolic_memory_byte(0).unwrap().id(), 1);
    let current = registry.memory_ast(&cpu, &word).unwrap();
    assert!(current.is_symbolized());
    let ids = registry
        .expressions()
        .keys()
        .copied()
        .collect::<std::collections::BTreeSet<_>>();
    assert!(
        registry
            .write_concrete_memory(&mut cpu, &word, &BigUint::from(0x10000u32))
            .is_err()
    );
    assert!(
        registry
            .set_concrete_memory_variable(&mut cpu, &variable, BigUint::from(0x10000u32))
            .is_err()
    );
    assert_eq!(
        registry
            .expressions()
            .keys()
            .copied()
            .collect::<std::collections::BTreeSet<_>>(),
        ids
    );
    assert_eq!(current.evaluate(), BigUint::from(0xab78u32));
    assert_eq!(
        registry.symbolic_memory_value(&cpu, &word).unwrap(),
        current.evaluate()
    );
    assert_eq!(
        cpu.read_concrete_memory_value(word.address(), 2).unwrap(),
        BigUint::from(0xabcdu32)
    );
    registry.concretize_all_memory();
    assert!(registry.symbolic_memory().is_empty());
    assert_eq!(read.evaluate(), BigUint::from(0xabcdu32));
    assert_eq!(snapshot[&u64::MAX].id(), 2);
}

fn assignments_and_mode_transitions(mut cpu: impl MemoryState) {
    let modes = AstContext::default_modes();
    modes.borrow_mut().set_mode(Mode::AlignedMemory, true);
    let context = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes.clone(), context.clone());
    let word = MemoryAccess::new(0x1003, 2).unwrap();
    let source = AstContext::bitvector(&context, BigUint::from(0x1234u32), 16).unwrap();
    let expression = registry
        .new_expression(Some(&source), 2, "caller".into())
        .unwrap();
    registry
        .assign_memory_expression(&mut cpu, &expression, &word)
        .unwrap();
    assert!(registry.memory_ast(&cpu, &word).unwrap().ptr_eq(&source));
    modes.borrow_mut().set_mode(Mode::MemoryArray, true);
    assert_eq!(
        registry.symbolic_memory_value(&cpu, &word).unwrap(),
        BigUint::from(0u8)
    );
    registry
        .write_concrete_memory(&mut cpu, &word, &BigUint::from(0x5678u32))
        .unwrap();
    assert_eq!(
        registry.symbolic_memory_value(&cpu, &word).unwrap(),
        BigUint::from(0x5678u32)
    );
    modes.borrow_mut().set_mode(Mode::MemoryArray, false);
    assert!(registry.memory_ast(&cpu, &word).unwrap().ptr_eq(&source));
    assert_eq!(
        registry.symbolic_memory_value(&cpu, &word).unwrap(),
        BigUint::from(0x1234u32)
    );
    modes.borrow_mut().set_mode(Mode::MemoryArray, true);
    registry
        .assign_memory_expression(&mut cpu, &expression, &word)
        .unwrap();
    assert_eq!(expression.kind(), 2);
    assert_eq!(expression.origin_memory().address(), 0);
    let retained = registry.memory_ast(&cpu, &word).unwrap();
    let replacement = AstContext::bitvector(&context, BigUint::from(0xabcdu32), 16).unwrap();
    expression.set_root(&replacement).unwrap();
    assert_eq!(retained.evaluate(), BigUint::from(0x1234u32));
    assert_eq!(
        cpu.read_concrete_memory_value(word.address(), 2).unwrap(),
        BigUint::from(0x1234u32)
    );
    let ids = registry.expressions().len();
    assert!(
        registry
            .assign_memory_expression(&mut cpu, &expression, &MemoryAccess::new(1, 1).unwrap())
            .is_err()
    );
    assert_eq!(registry.expressions().len(), ids);
    modes.borrow_mut().set_mode(Mode::MemoryArray, false);
    modes.borrow_mut().set_mode(Mode::AlignedMemory, false);
    assert!(
        registry
            .memory_ast(&cpu, &MemoryAccess::new(word.address(), 1).unwrap())
            .unwrap()
            .is_array()
    );
    assert_eq!(
        registry.memory_ast(&cpu, &word).err().unwrap(),
        "ConcatNode::init(): Cannot take an array as argument."
    );
    assert_eq!(registry.expressions().len(), ids);
    modes.borrow_mut().set_mode(Mode::MemoryArray, true);
    assert_eq!(
        registry.symbolic_memory_value(&cpu, &word).unwrap(),
        BigUint::from(0x1234u32)
    );
}

#[test]
fn lazy_reads_keep_architecture_index_width_and_u64_concrete_addresses() {
    lazy_and_aliasing(Arm32Cpu::new());
    lazy_and_aliasing(Aarch64Cpu::new());
}

#[test]
fn retained_array_ancestry_live_variables_and_concrete_bytes_diverge() {
    retained_live_and_concrete_views(Arm32Cpu::new());
    retained_live_and_concrete_views(Aarch64Cpu::new());
}

#[test]
fn assignments_keep_source_roots_and_modes_preserve_stale_aligned_entries() {
    assignments_and_mode_transitions(Arm32Cpu::new());
    assignments_and_mode_transitions(Aarch64Cpu::new());
}

#[test]
fn fixed_symbolize_load_retains_numeric_addition_and_all_printers() {
    for width in [32, 64] {
        let modes = AstContext::default_modes();
        modes.borrow_mut().set_mode(Mode::MemoryArray, true);
        modes.borrow_mut().set_mode(Mode::SymbolizeLoad, true);
        let context = AstContext::shared(modes.clone());
        let mut registry = SymbolicRegistry::new(modes, context.clone());
        let memory = MemoryAccess::new(0x1003, 1).unwrap();
        let read = if width == 32 {
            registry.memory_ast(&Arm32Cpu::new(), &memory).unwrap()
        } else {
            registry.memory_ast(&Aarch64Cpu::new(), &memory).unwrap()
        };
        assert_eq!(read.node_type(), NodeType::Select);
        let index = read.children()[1].clone().unwrap();
        assert_eq!(index.node_type(), NodeType::Add);
        assert_eq!(index.bitvector_size(), width);
        assert_eq!(
            print_node(&read).unwrap(),
            format!("(select ref!0 (bvadd (_ bv4099 {width}) (_ bv0 {width})))")
        );
        context.borrow_mut().set_representation(1).unwrap();
        assert!(print_node(&read).unwrap().contains("ref_0"));
        context.borrow_mut().set_representation(2).unwrap();
        assert!(print_node(&read).unwrap().starts_with("select(Memory,"));
    }
}
