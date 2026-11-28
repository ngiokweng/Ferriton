use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::{Immediate, MemoryState, Register, RegisterId};
use ferriton_arm32_core::Arm32Cpu;
use ferriton_ast_foundation_core::{
    AstContext, MemoryAccess, OperandWrapper, SymbolicRegistry, TaintEngine,
};
use ferriton_modes_core::Mode;

fn memory(address: u64, size: u32) -> OperandWrapper {
    OperandWrapper::from_memory(&MemoryAccess::new(address, size).unwrap())
}

#[test]
fn aarch64_parent_taint_and_pointer_queries_follow_shared_modes() {
    let cpu = Aarch64Cpu::new();
    let register =
        |name| Register::from_cpu(&cpu, RegisterId(cpu.register(name).unwrap().id())).unwrap();
    let modes = AstContext::default_modes();
    let symbolic = SymbolicRegistry::new(modes.clone(), AstContext::shared(modes.clone()));
    let mut taint = TaintEngine::new(&symbolic);
    assert!(taint.set_register_taint(&register("w0"), true));
    assert!(taint.is_register_tainted(&register("x0")));
    assert_eq!(taint.tainted_registers(&cpu).unwrap()[0].get_name(), "x0");
    let mut empty = MemoryAccess::default();
    *empty.segment_mut() = register("x0");
    assert!(!taint.is_memory_tainted(&empty));
    modes
        .borrow_mut()
        .set_mode(Mode::TaintThroughPointers, true);
    assert!(taint.is_memory_tainted(&empty));
    assert!(!taint.is_memory_tainted_with_pointers(&empty, false));
    assert!(!taint.set_register_taint(&register("x0"), false));
    assert!(!taint.is_register_tainted(&register("w0")));
    assert!(!taint.is_memory_tainted(&empty));
    assert!(taint.set_register_taint(&register("wzr"), true));
    assert!(taint.is_register_tainted(&register("xzr")));
}

#[test]
fn overlapping_assignment_and_union_visit_their_native_widths() {
    let modes = AstContext::default_modes();
    let symbolic = SymbolicRegistry::new(modes.clone(), AstContext::shared(modes));
    let mut taint = TaintEngine::new(&symbolic);
    let base = u64::MAX - 1;
    taint.set_address_taint(base, true);
    // Assignment traverses four source bytes, so the first byte reaches
    // the entire overlap, including bytes beyond the destination width.
    assert!(
        taint
            .taint_assignment(&symbolic, &memory(u64::MAX, 1), &memory(base, 4))
            .unwrap()
    );
    for byte in [base, u64::MAX, 0, 1, 2] {
        assert!(taint.is_memory_range_tainted(byte, 1));
    }
    assert_eq!(taint.tainted_memory().len(), 5);

    let mut taint = TaintEngine::new(&symbolic);
    taint.set_address_taint(base, true);
    assert!(
        taint
            .taint_union(&symbolic, &memory(u64::MAX, 1), &memory(base, 4))
            .unwrap()
    );
    assert_eq!(taint.tainted_memory().len(), 2);
    assert!(!taint.is_memory_range_tainted(0, 3));
}

#[test]
fn arm32_pointer_assignment_updates_only_current_byte_expression_flags() {
    let mut cpu = Arm32Cpu::new();
    let register = Register::from_cpu(&cpu, RegisterId(cpu.register("r2").unwrap().id())).unwrap();
    let modes = AstContext::default_modes();
    modes.borrow_mut().set_mode(Mode::MemoryArray, true);
    modes
        .borrow_mut()
        .set_mode(Mode::TaintThroughPointers, true);
    let mut symbolic = SymbolicRegistry::new(modes.clone(), AstContext::shared(modes));
    let mut taint = TaintEngine::new(&symbolic);
    let mut src = MemoryAccess::new(0x2000, 2).unwrap();
    *src.base_mut() = register.clone();
    let source = OperandWrapper::from_memory(&src);
    let destination = memory(0x1000, 2);
    cpu.write_concrete_memory_area(0x1000, &[0x17, 0x29]);
    symbolic.symbolize_memory_area(&mut cpu, 0x1000, 2).unwrap();
    let old = symbolic.symbolic_memory_byte(0x1000).unwrap();
    old.set_tainted(true);
    symbolic.symbolize_memory_area(&mut cpu, 0x1000, 1).unwrap();
    let live = symbolic.symbolic_memory_byte(0x1000).unwrap();
    live.set_tainted(true);

    taint.set_register_taint(&register, true);
    assert!(
        taint
            .taint_assignment(&symbolic, &destination, &source)
            .unwrap()
    );
    assert!(taint.is_memory_range_tainted(0x1000, 1));
    assert!(taint.is_memory_range_tainted(0x1001, 1));
    assert!(old.is_tainted());
    assert!(!live.is_tainted());
    assert_eq!(
        live.id(),
        symbolic.symbolic_memory_byte(0x1000).unwrap().id()
    );
    assert_eq!(
        symbolic
            .symbolic_memory_area_value(&cpu, 0x1000, 2)
            .unwrap(),
        [0x17, 0x29]
    );

    // Scalar union clears the expression flag and preserves the byte set.
    live.set_tainted(true);
    let imm = OperandWrapper::from_immediate(&Immediate::new(7, 1).unwrap());
    assert!(!taint.taint_union(&symbolic, &destination, &imm).unwrap());
    assert!(taint.is_memory_range_tainted(0x1000, 2));
    assert!(!live.is_tainted());
}
