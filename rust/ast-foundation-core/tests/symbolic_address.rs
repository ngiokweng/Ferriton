use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::{
    Immediate, MemoryState, Register as ArchitectureRegister, RegisterId, RegisterState,
};
use ferriton_arm32_core::Arm32Cpu;
use ferriton_ast_foundation_core::{AstContext, MemoryAccess, SymbolicRegistry};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;

fn arm32_register(cpu: &Arm32Cpu, name: &str) -> ArchitectureRegister {
    let id = cpu.register(name).unwrap().id();
    ArchitectureRegister::from_cpu(cpu, RegisterId(id)).unwrap()
}

fn aarch64_register(cpu: &Aarch64Cpu, name: &str) -> ArchitectureRegister {
    let id = cpu.register(name).unwrap().id();
    ArchitectureRegister::from_cpu(cpu, RegisterId(id)).unwrap()
}

fn check_lea<C: MemoryState + RegisterState>(
    mut cpu: C,
    base: ArchitectureRegister,
    index: ArchitectureRegister,
    base_value: u64,
    index_value: u64,
    width: u32,
) {
    cpu.write_concrete_register_value(base.get_id(), &BigUint::from(base_value))
        .unwrap();
    cpu.write_concrete_register_value(index.get_id(), &BigUint::from(index_value))
        .unwrap();
    let modes = AstContext::default_modes();
    let context = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes.clone(), context);
    let mut memory = MemoryAccess::new(0, if width == 32 { 4 } else { 8 }).unwrap();
    *memory.base_mut() = base.clone();
    *memory.index_mut() = index.clone();
    *memory.displacement_mut() = Immediate::new(0x10, 4).unwrap();
    *memory.scale_mut() = Immediate::new(3, 4).unwrap();

    registry.init_lea_ast(&mut cpu, &mut memory).unwrap();
    assert_eq!(memory.address(), 0x1070);
    assert_eq!(memory.lea().unwrap().evaluate(), BigUint::from(0x1070u32));

    let base_var = registry
        .symbolize_register(&mut cpu, &base, "base".into())
        .unwrap();
    let index_var = registry
        .symbolize_register(&mut cpu, &index, "index".into())
        .unwrap();
    let mut memory = MemoryAccess::new(0, if width == 32 { 4 } else { 8 }).unwrap();
    *memory.base_mut() = base;
    *memory.index_mut() = index;
    *memory.displacement_mut() = Immediate::new(0x10, 4).unwrap();
    *memory.scale_mut() = Immediate::new(3, 4).unwrap();
    registry.init_lea_ast(&mut cpu, &mut memory).unwrap();
    assert_eq!(memory.lea().unwrap().evaluate(), BigUint::from(0x1070u32));
    registry
        .set_concrete_register_variable(&mut cpu, &index_var, BigUint::from(0x21u32))
        .unwrap();
    assert_eq!(memory.lea().unwrap().evaluate(), BigUint::from(0x1073u32));
    registry
        .set_concrete_register_variable(&mut cpu, &base_var, BigUint::from(0x2000u32))
        .unwrap();
    assert_eq!(memory.lea().unwrap().evaluate(), BigUint::from(0x2073u32));

    modes.borrow_mut().set_mode(Mode::MemoryArray, true);
    modes.borrow_mut().set_mode(Mode::SymbolizeLoad, true);
    cpu.write_concrete_memory_area(0x2073, &[0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88]);
    let symbolic = registry.memory_ast(&cpu, &memory).unwrap();
    assert_eq!(symbolic.evaluate(), BigUint::from(0u8));
    assert!(symbolic.is_symbolized());
    modes.borrow_mut().set_mode(Mode::SymbolizeLoad, false);
    let collapsed = registry.memory_ast(&cpu, &memory).unwrap();
    assert_eq!(collapsed.evaluate(), BigUint::from(0u8));
    assert!(!collapsed.is_symbolized());
}

#[test]
fn arm32_direct_lea_and_array_read() {
    let cpu = Arm32Cpu::new();
    let base = arm32_register(&cpu, "r1");
    let index = arm32_register(&cpu, "r2");
    check_lea(cpu, base, index, 0x1000, 0x20, 32);
}

#[test]
fn aarch64_direct_lea_and_array_read() {
    let cpu = Aarch64Cpu::new();
    let base = aarch64_register(&cpu, "x1");
    let index = aarch64_register(&cpu, "x2");
    check_lea(cpu, base, index, 0x1000, 0x20, 64);
}
