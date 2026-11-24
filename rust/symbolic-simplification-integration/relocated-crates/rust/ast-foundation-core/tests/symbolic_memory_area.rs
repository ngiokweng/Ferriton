//! Binding-free callers of the native memory-area contract on both real ARM CPUs.
use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::MemoryState;
use ferriton_arm32_core::Arm32Cpu;
use ferriton_ast_foundation_core::{AstContext, MemoryAccess, SymbolicRegistry};
use ferriton_modes_core::Mode;
use ferriton_symbolic_variable_core::VariableKind;
use num_bigint::BigUint;
use std::cell::RefCell;
use std::rc::Rc;

fn areas(mut cpu: impl MemoryState) {
    for (array, aligned) in [(false, false), (false, true), (true, true)] {
        for size in [0, 3, 65, 257] {
            let modes = AstContext::default_modes();
            modes.borrow_mut().set_mode(Mode::MemoryArray, array);
            modes.borrow_mut().set_mode(Mode::AlignedMemory, aligned);
            let context = AstContext::shared(modes.clone());
            let mut engine = SymbolicRegistry::new(modes, context);
            let base = u64::MAX - 1;
            let bytes: Vec<_> = (0..size).map(|i| (i * 37 + 17) as u8).collect();
            cpu.write_concrete_memory_area(base, &bytes);
            assert!(!engine.is_memory_range_symbolized(base, size as u32));
            assert!(
                engine
                    .symbolic_memory_area_value(&cpu, base, 0)
                    .unwrap()
                    .is_empty()
            );
            engine.symbolize_memory_area(&mut cpu, base, size).unwrap();
            assert_eq!(
                engine.symbolic_memory_area_value(&cpu, base, size).unwrap(),
                bytes
            );
            assert_eq!(engine.symbolic_memory().len(), size);
            assert!(!engine.is_memory_range_symbolized(base, 0));
            assert_eq!(
                engine.is_memory_range_symbolized(base, size as u32),
                size != 0
            );
            for i in 0..size {
                let address = base.wrapping_add(i as u64);
                let variable = engine.variable(i).unwrap();
                let metadata = variable.borrow();
                assert_eq!(metadata.get_type(), VariableKind::Memory);
                assert_eq!(metadata.get_origin(), address);
                assert_eq!(metadata.get_size(), 8);
                assert_eq!(metadata.get_alias(), "");
                let expression = engine.symbolic_memory_byte(address).unwrap();
                let id = if array {
                    i + 1
                } else if aligned {
                    2 * i + 1
                } else {
                    i
                };
                assert_eq!(expression.id(), id as u64);
                assert_eq!(expression.origin_memory().address(), address);
                assert_eq!(
                    expression.root().unwrap().bitvector_size(),
                    if array { 0 } else { 8 }
                );
            }
            if size == 0 {
                let first = engine
                    .new_variable(VariableKind::Undefined, 0, 8, String::new())
                    .unwrap();
                assert_eq!(first.borrow().get_id(), 0);
            }
        }
    }
}

#[test]
fn arm32_arbitrary_lengths_allocate_separate_byte_variables_and_wrap() {
    areas(Arm32Cpu::new());
}

#[test]
fn aarch64_arbitrary_lengths_allocate_separate_byte_variables_and_wrap() {
    areas(Aarch64Cpu::new());
}

fn retained(mut cpu: impl MemoryState) {
    for array in [false, true] {
        let modes = AstContext::default_modes();
        modes.borrow_mut().set_mode(Mode::MemoryArray, array);
        let context = AstContext::shared(modes.clone());
        let mut engine = SymbolicRegistry::new(modes, context);
        cpu.write_concrete_memory_area(0x1000, &[17, 54, 91]);
        engine.symbolize_memory_area(&mut cpu, 0x1000, 3).unwrap();
        let old = engine.variable(0).unwrap();
        let saved = engine
            .memory_ast(&cpu, &MemoryAccess::new(0x1000, 1).unwrap())
            .unwrap();
        engine.symbolize_memory_area(&mut cpu, 0x1000, 3).unwrap();
        engine
            .set_concrete_memory_variable(&mut cpu, &old, BigUint::from(0xe0u8))
            .unwrap();
        assert_eq!(saved.evaluate(), BigUint::from(0xe0u8));
        assert_eq!(cpu.read_concrete_memory_area(0x1000, 3), [0xe0, 54, 91]);
        assert_eq!(
            engine.symbolic_memory_area_value(&cpu, 0x1000, 3).unwrap(),
            [17, 54, 91]
        );
        let new = engine.variable(3).unwrap();
        engine
            .set_concrete_memory_variable(&mut cpu, &new, BigUint::from(0x80u8))
            .unwrap();
        assert_eq!(
            engine.symbolic_memory_area_value(&cpu, 0x1000, 3).unwrap(),
            [0x80, 54, 91]
        );
        assert_eq!(saved.evaluate(), BigUint::from(0xe0u8));
    }
}

#[test]
fn old_variables_update_retained_reads_and_physical_bytes_after_resymbolization() {
    retained(Arm32Cpu::new());
    retained(Aarch64Cpu::new());
}

fn concretization(mut cpu: impl MemoryState) {
    let modes = AstContext::default_modes();
    modes.borrow_mut().set_mode(Mode::MemoryArray, true);
    let context = AstContext::shared(modes.clone());
    let mut engine = SymbolicRegistry::new(modes, context);
    let access = MemoryAccess::new(0x1000, 2).unwrap();
    cpu.write_concrete_memory_area(0x1000, &[17, 54]);
    engine.symbolize_memory_area(&mut cpu, 0x1000, 2).unwrap();
    let saved = engine.memory_ast(&cpu, &access).unwrap();
    cpu.write_concrete_memory_area(0x1000, &[0xc0, 0xc1]);
    engine
        .concretize_memory_with_array(&cpu, &access, false)
        .unwrap();
    assert!(engine.symbolic_memory().is_empty());
    assert!(!engine.is_memory_range_symbolized(0x1000, 2));
    assert_eq!(
        engine.symbolic_memory_area_value(&cpu, 0x1000, 2).unwrap(),
        [17, 54]
    );
    engine
        .concretize_memory_byte_with_array(&cpu, 0x1000, true)
        .unwrap();
    assert_eq!(
        engine.symbolic_memory_area_value(&cpu, 0x1000, 2).unwrap(),
        [0xc0, 54]
    );
    engine
        .concretize_memory_with_array(&cpu, &access, true)
        .unwrap();
    assert_eq!(
        engine.symbolic_memory_area_value(&cpu, 0x1000, 2).unwrap(),
        [0xc0, 0xc1]
    );
    assert_eq!(saved.evaluate(), BigUint::from(0x3611u32));
    let mut empty = MemoryAccess::default();
    empty.set_address(0x1000);
    engine
        .concretize_memory_with_array(&cpu, &empty, true)
        .unwrap();
    assert!(!engine.is_memory_symbolized(&empty));
    assert_eq!(
        engine.symbolic_memory_area_value(&cpu, 0x1000, 2).unwrap(),
        [0xc0, 0xc1]
    );
}

#[test]
fn explicit_flags_preserve_or_import_array_bytes_without_changing_old_reads() {
    concretization(Arm32Cpu::new());
    concretization(Aarch64Cpu::new());
}

fn transition(mut cpu: impl MemoryState) {
    let modes = AstContext::default_modes();
    modes.borrow_mut().set_mode(Mode::AlignedMemory, true);
    let context = AstContext::shared(modes.clone());
    let mut engine = SymbolicRegistry::new(modes.clone(), context.clone());
    cpu.write_concrete_memory_area(0x1000, &[17, 54, 91, 0x5a]);
    let word = engine
        .symbolize_memory(
            &mut cpu,
            &MemoryAccess::new(0x1000, 4).unwrap(),
            "old".into(),
        )
        .unwrap();
    modes.borrow_mut().set_mode(Mode::MemoryArray, true);
    engine.symbolize_memory_area(&mut cpu, 0x1000, 3).unwrap();
    modes.borrow_mut().set_mode(Mode::MemoryArray, false);
    // Single-byte area reads preserve native low-u8 array evaluations after the switch.
    assert_eq!(
        engine.symbolic_memory_area_value(&cpu, 0x1000, 3).unwrap(),
        [17, 54, 91]
    );
    // The old aligned owner still wins for a scalar word read until repaired.
    engine
        .set_concrete_memory_variable(&mut cpu, &word, BigUint::from(0x4433_2211u32))
        .unwrap();
    assert_eq!(
        engine
            .symbolic_memory_value(&cpu, &MemoryAccess::new(0x1000, 4).unwrap())
            .unwrap(),
        BigUint::from(0x4433_2211u32)
    );
    engine.symbolize_memory_area(&mut cpu, 0x1000, 3).unwrap();
    assert_eq!(
        engine.symbolic_memory_area_value(&cpu, 0x1000, 4).unwrap(),
        [17, 34, 51, 68]
    );

    modes.borrow_mut().set_mode(Mode::MemoryArray, true);
    engine.symbolize_memory_area(&mut cpu, 0x2001, 1).unwrap();
    engine.symbolize_memory_area(&mut cpu, 0x2003, 1).unwrap();
    let constant = AstContext::bitvector(&context, BigUint::from(66u8), 8).unwrap();
    let expression = engine
        .new_expression(Some(&constant), 2, String::new())
        .unwrap();
    engine
        .assign_memory_expression(
            &mut cpu,
            &expression,
            &MemoryAccess::new(0x2001, 1).unwrap(),
        )
        .unwrap();
    engine.concretize_memory_byte(&cpu, 0x2003).unwrap();
    assert!(engine.is_memory_range_symbolized(0x2000, 5));
    assert_eq!(engine.symbolic_memory_byte_value(&cpu, 0x2001).unwrap(), 66);
}

#[test]
fn mode_switches_keep_stale_aligned_owners_and_array_history_queries() {
    transition(Arm32Cpu::new());
    transition(Aarch64Cpu::new());
}

fn deep(mut cpu: impl MemoryState) {
    let modes = AstContext::default_modes();
    modes.borrow_mut().set_mode(Mode::MemoryArray, true);
    let context = AstContext::shared(modes.clone());
    let weak = Rc::downgrade(&context);
    let mut engine = SymbolicRegistry::new(modes, context.clone());
    // Area symbolization appends one STORE/REFERENCE pair per byte, over 20,000 levels.
    engine
        .symbolize_memory_area(&mut cpu, 0x1000, 10_005)
        .unwrap();
    let saved = engine
        .memory_ast(&cpu, &MemoryAccess::new(0x1000, 1).unwrap())
        .unwrap();
    assert!(saved.level() > 20_000);
    let variable = engine.variable(0).unwrap();
    engine
        .set_concrete_memory_variable(&mut cpu, &variable, BigUint::from(0x80u8))
        .unwrap();
    assert_eq!(saved.evaluate(), BigUint::from(0x80u8));
    engine.concretize_all_memory();
    assert_eq!(saved.evaluate(), BigUint::from(0x80u8));
    drop(engine);
    drop(variable);
    drop(saved);
    drop(context);
    for _ in 0..4 {
        if let Some(context) = weak.upgrade() {
            context.borrow_mut().garbage();
        }
    }
    assert!(weak.upgrade().is_none());
}

#[test]
fn deep_area_histories_update_and_release_on_a_256_kib_stack() {
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            deep(Arm32Cpu::new());
            deep(Aarch64Cpu::new());
        })
        .unwrap()
        .join()
        .unwrap();
}

// Instrument the public CPU boundary to test errors and the absence of reads,
// which the callback-free native CPUs do not produce for valid byte accesses.
struct ReadFailure {
    cpu: Aarch64Cpu,
    reads: RefCell<Vec<u64>>,
}

impl MemoryState for ReadFailure {
    fn gpr_bit_size(&self) -> u32 {
        self.cpu.gpr_bit_size()
    }
    fn read_concrete_memory_value(&self, address: u64, size: usize) -> Result<BigUint, String> {
        self.reads.borrow_mut().push(address);
        if address == 0x1001 {
            return Err("read failed".into());
        }
        self.cpu.read_concrete_memory_value(address, size)
    }
    fn write_concrete_memory_value(
        &mut self,
        address: u64,
        size: usize,
        value: &BigUint,
    ) -> Result<(), String> {
        self.cpu.write_concrete_memory_value(address, size, value)
    }
    fn read_concrete_memory_area(&self, address: u64, size: usize) -> Vec<u8> {
        self.cpu.read_concrete_memory_area(address, size)
    }
    fn write_concrete_memory_area(&mut self, address: u64, bytes: &[u8]) {
        self.cpu.write_concrete_memory_area(address, bytes);
    }
    fn is_concrete_memory_defined(&self, address: u64, size: usize) -> bool {
        self.cpu.is_concrete_memory_defined(address, size)
    }
    fn clear_concrete_memory(&mut self, address: u64, size: usize) {
        self.cpu.clear_concrete_memory(address, size);
    }
}

#[test]
fn errors_stop_at_the_failing_byte_and_array_false_performs_no_cpu_read() {
    let mut cpu = ReadFailure {
        cpu: Aarch64Cpu::new(),
        reads: RefCell::default(),
    };
    let modes = AstContext::default_modes();
    modes.borrow_mut().set_mode(Mode::MemoryArray, true);
    let context = AstContext::shared(modes.clone());
    let mut engine = SymbolicRegistry::new(modes, context);
    assert_eq!(
        engine.symbolize_memory_area(&mut cpu, 0x1000, 3),
        Err("read failed".into())
    );
    assert_eq!(*cpu.reads.borrow(), [0x1000, 0x1001]);
    assert_eq!(
        engine.symbolic_memory().keys().copied().collect::<Vec<_>>(),
        [0x1000]
    );
    assert!(engine.variable(0).is_ok() && engine.variable(1).is_err());
    cpu.reads.borrow_mut().clear();
    assert_eq!(
        engine.symbolic_memory_area_value(&cpu, 0x1000, 3),
        Err("read failed".into())
    );
    assert_eq!(*cpu.reads.borrow(), [0x1000, 0x1001]);
    cpu.reads.borrow_mut().clear();
    engine
        .concretize_memory_with_array(&cpu, &MemoryAccess::new(0x1000, 2).unwrap(), false)
        .unwrap();
    assert!(cpu.reads.borrow().is_empty());
    assert!(engine.symbolic_memory().is_empty());
    assert!(
        engine
            .symbolic_memory_area_value(&cpu, 0x1000, 0)
            .unwrap()
            .is_empty()
    );
    engine.symbolize_memory_area(&mut cpu, 0x1000, 0).unwrap();
    assert!(cpu.reads.borrow().is_empty());
}
