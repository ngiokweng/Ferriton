use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::{
    Immediate, MemoryState, Register, RegisterId, RegisterSource, RegisterState,
};
use ferriton_arm32_core::Arm32Cpu;
use ferriton_ast_foundation_core::{
    AstContext, MemoryAccess, OperandWrapper, SymbolicRegistry, TaintEngine,
};
use ferriton_modes_core::Mode;
use std::{cell::Cell, rc::Rc};

fn registry() -> SymbolicRegistry {
    let modes = AstContext::default_modes();
    SymbolicRegistry::new(modes.clone(), AstContext::shared(modes))
}

fn aarch64(cpu: &Aarch64Cpu, name: &str) -> Register {
    Register::from_cpu(cpu, RegisterId(cpu.register(name).unwrap().id())).unwrap()
}

fn arm32(cpu: &Arm32Cpu, name: &str) -> Register {
    Register::from_cpu(cpu, RegisterId(cpu.register(name).unwrap().id())).unwrap()
}

struct TrackedCpu<'a, C> {
    cpu: &'a C,
    reads: Cell<usize>,
}

impl<C: RegisterSource> RegisterSource for TrackedCpu<'_, C> {
    fn get_register(&self, id: RegisterId) -> Result<Register, String> {
        self.reads.set(self.reads.get() + 1);
        self.cpu.get_register(id)
    }
}

fn independent_sets<C: RegisterState + MemoryState>(cpu: C, alias: Register, other: Register) {
    let modes = AstContext::default_modes();
    let source_registry = SymbolicRegistry::new(modes.clone(), AstContext::shared(modes.clone()));
    let mut source = TaintEngine::new(&source_registry);
    source.set_register_taint(&alias, true);
    source.set_memory_taint(&MemoryAccess::new(u64::MAX - 1, 4).unwrap(), true);
    let mut copied = source.clone();
    copied.set_register_taint(&alias, false);
    copied.set_address_taint(u64::MAX, false);
    assert!(source.is_register_tainted(&alias));
    assert!(source.is_memory_range_tainted(u64::MAX, 1));
    assert!(!copied.is_memory_range_tainted(u64::MAX, 1));
    source.set_address_taint(0, false);
    assert!(copied.is_memory_range_tainted(0, 1));

    let old_modes = AstContext::default_modes();
    old_modes
        .borrow_mut()
        .set_mode(Mode::TaintThroughPointers, true);
    let old_registry =
        SymbolicRegistry::new(old_modes.clone(), AstContext::shared(old_modes.clone()));
    let mut assigned = TaintEngine::new(&old_registry);
    assigned.set_register_taint(&other, true);
    assigned.set_address_taint(0x1000, true);
    assigned.assign_from(&source);
    assert!(!assigned.is_register_tainted(&other));
    assert!(assigned.is_register_tainted(&alias));
    assert!(!assigned.is_memory_range_tainted(0x1000, 1));
    assert_eq!(assigned.tainted_memory(), source.tainted_memory());
    let mut pointer = MemoryAccess::new(0x9000, 1).unwrap();
    *pointer.base_mut() = alias.clone();
    assert!(!assigned.is_memory_tainted(&pointer));
    modes
        .borrow_mut()
        .set_mode(Mode::TaintThroughPointers, true);
    assert!(assigned.is_memory_tainted(&pointer));
    modes
        .borrow_mut()
        .set_mode(Mode::TaintThroughPointers, false);
    old_modes
        .borrow_mut()
        .set_mode(Mode::TaintThroughPointers, true);
    assert!(!assigned.is_memory_tainted(&pointer));
    source.set_register_taint(&other, true);
    source.set_address_taint(0x6000, true);
    assert!(!assigned.is_register_tainted(&other));
    assert!(!assigned.is_memory_range_tainted(0x6000, 1));
    let snapshot = assigned.clone();
    assigned.assign_from(&snapshot);
    assert_eq!(assigned.tainted_memory(), snapshot.tainted_memory());

    // The supplied CPU performs enumeration; neither copying operation stores
    // a hidden borrow or manufactures architecture metadata.
    let cpu = TrackedCpu {
        cpu: &cpu,
        reads: Cell::new(0),
    };
    let parents = assigned.tainted_registers(&cpu).unwrap();
    assert_eq!(cpu.reads.get(), 1);
    assert_eq!(parents[0].get_id(), alias.get_parent());
    drop(source);
    assert!(assigned.is_register_tainted(&alias));
    assert!(assigned.is_memory_range_tainted(u64::MAX, 1));
}

#[test]
fn arm32_copies_independent_sets_and_assigns_source_modes() {
    let cpu = Arm32Cpu::new();
    let alias = arm32(&cpu, "r0");
    let other = arm32(&cpu, "r1");
    independent_sets(cpu, alias, other);
}

#[test]
fn aarch64_copies_parent_aliases_and_assigns_source_modes() {
    let cpu = Aarch64Cpu::new();
    let alias = aarch64(&cpu, "w0");
    let other = aarch64(&cpu, "x1");
    independent_sets(cpu, alias, other);
}

fn propagation<C: RegisterState + MemoryState>(mut source_cpu: C, mut target_cpu: C) {
    for mode in [None, Some(Mode::AlignedMemory), Some(Mode::MemoryArray)] {
        let modes = AstContext::default_modes();
        let target_modes = AstContext::default_modes();
        if let Some(mode) = mode {
            modes.borrow_mut().set_mode(mode, true);
            target_modes.borrow_mut().set_mode(mode, true);
        }
        let mut source = SymbolicRegistry::new(modes.clone(), AstContext::shared(modes));
        let mut target =
            SymbolicRegistry::new(target_modes.clone(), AstContext::shared(target_modes));
        source_cpu.write_concrete_memory_area(0x1000, &[0x11, 0x22, 0x33, 0x44]);
        target_cpu.write_concrete_memory_area(0x1000, &[0x55, 0x66, 0x77, 0x88]);
        let memory = MemoryAccess::new(0x1000, 4).unwrap();
        source
            .symbolize_memory(&mut source_cpu, &memory, String::new())
            .unwrap();
        target
            .symbolize_memory(&mut target_cpu, &memory, String::new())
            .unwrap();
        let old = source.symbolic_memory_byte(0x1000).unwrap();
        let destination_owner = target.symbolic_memory_byte(0x1000).unwrap();
        assert_eq!(old.id(), destination_owner.id());
        old.set_tainted(true);
        destination_owner.set_tainted(true);
        let mut original = TaintEngine::new(&source);
        original.set_memory_taint(&memory, true);
        let mut copied = original.clone();
        let mut assigned = TaintEngine::new(&target);
        assigned.assign_from(&original);
        drop(original); // CPU and both symbolic registries remain alive.
        let destination = OperandWrapper::from_memory(&memory);
        let immediate = OperandWrapper::from_immediate(&Immediate::new(7, 1).unwrap());
        assert!(
            !copied
                .taint_union(&source, &destination, &immediate)
                .unwrap()
        );
        assert!(!old.is_tainted());
        assert!(destination_owner.is_tainted());
        assert_eq!(copied.tainted_memory(), assigned.tainted_memory());

        source
            .symbolize_memory_area(&mut source_cpu, 0x1000, 1)
            .unwrap();
        let current = source.symbolic_memory_byte(0x1000).unwrap();
        old.set_tainted(true);
        current.set_tainted(true);
        assert!(
            !assigned
                .taint_union(&source, &destination, &immediate)
                .unwrap()
        );
        assert!(old.is_tainted());
        assert!(!current.is_tainted());
        assert!(destination_owner.is_tainted());
        assert!(assigned.is_memory_range_tainted(0x1000, 4));
        assert_eq!(
            source_cpu.read_concrete_memory_area(0x1000, 4),
            [0x11, 0x22, 0x33, 0x44]
        );
        assert_eq!(
            target_cpu.read_concrete_memory_area(0x1000, 4),
            [0x55, 0x66, 0x77, 0x88]
        );
        assert_eq!(
            source
                .symbolic_memory_area_value(&source_cpu, 0x1000, 4)
                .unwrap(),
            [0x11, 0x22, 0x33, 0x44]
        );
        assert_eq!(
            target
                .symbolic_memory_area_value(&target_cpu, 0x1000, 4)
                .unwrap(),
            [0x55, 0x66, 0x77, 0x88]
        );
    }
}

#[test]
fn arm32_copied_taint_uses_live_source_byte_and_array_owners() {
    propagation(Arm32Cpu::new(), Arm32Cpu::new());
}

#[test]
fn aarch64_assigned_taint_uses_live_source_byte_and_array_owners() {
    propagation(Aarch64Cpu::new(), Aarch64Cpu::new());
}

#[test]
fn cross_assignment_enumerates_the_retained_receiving_cpu() {
    let arm = Arm32Cpu::new();
    let aarch = Aarch64Cpu::new();
    let registry = registry();
    let mut from_arm = TaintEngine::new(&registry);
    from_arm.set_register_taint(&arm32(&arm, "r0"), true);
    let mut from_aarch = TaintEngine::new(&registry);
    from_aarch.set_register_taint(&aarch64(&aarch, "w0"), true);
    let mut arm_receiver = from_arm.clone();
    arm_receiver.assign_from(&from_aarch);
    assert_eq!(
        arm_receiver.tainted_registers(&arm).unwrap_err(),
        "Arm32Cpu::getRegister(): Invalid register for this architecture."
    );
    let mut aarch_receiver = from_aarch.clone();
    aarch_receiver.assign_from(&from_arm);
    assert_eq!(
        aarch_receiver.tainted_registers(&aarch).unwrap_err(),
        "AArch64Cpu::getRegister(): Invalid register for this architecture."
    );
    assert_eq!(
        from_arm.clone().tainted_registers(&arm).unwrap()[0].get_name(),
        "r0"
    );
    assert_eq!(
        from_aarch.clone().tainted_registers(&aarch).unwrap()[0].get_name(),
        "x0"
    );
}

#[test]
fn copies_retain_shared_mode_ownership_and_assignment_releases_old_modes() {
    let source_modes = AstContext::default_modes();
    let source_registry = SymbolicRegistry::new(
        source_modes.clone(),
        AstContext::shared(source_modes.clone()),
    );
    let source = TaintEngine::new(&source_registry);
    let count = Rc::strong_count(&source_modes);
    let copied = source.clone();
    assert_eq!(Rc::strong_count(&source_modes), count + 1);
    let target_modes = AstContext::default_modes();
    let target_registry = SymbolicRegistry::new(
        target_modes.clone(),
        AstContext::shared(target_modes.clone()),
    );
    let mut assigned = TaintEngine::new(&target_registry);
    let old_count = Rc::strong_count(&target_modes);
    assigned.assign_from(&source);
    assert_eq!(Rc::strong_count(&source_modes), count + 2);
    assert_eq!(Rc::strong_count(&target_modes), old_count - 1);
    drop(source);
    drop(copied);
    assert_eq!(Rc::strong_count(&source_modes), count);
    drop(assigned);
    assert_eq!(Rc::strong_count(&source_modes), count - 1);
}
