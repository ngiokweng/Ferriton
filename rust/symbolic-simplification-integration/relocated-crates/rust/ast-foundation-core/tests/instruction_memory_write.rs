//! Instruction stores use real ARM CPUs, shared owners and native publication stages.

use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::{
    Immediate, MemoryState, Register, RegisterId, RegisterSource, RegisterState,
};
use ferriton_arm32_core::Arm32Cpu;
use ferriton_ast_foundation_core::{
    AstContext, Instruction, MemoryAccess, NodeType, OperandWrapper, SymbolicRegistry,
};
use ferriton_modes_core::Mode;
use ferriton_symbolic_variable_core::VariableKind;
use num_bigint::BigUint;

fn descending(cpu: &mut (impl MemoryState + RegisterState), base: Register) -> Result<(), String> {
    for aligned in [false, true] {
        let modes = AstContext::default_modes();
        modes.borrow_mut().set_mode(Mode::AlignedMemory, aligned);
        let ast = AstContext::shared(modes.clone());
        let mut registry = SymbolicRegistry::new(modes, ast.clone());
        let mut memory = MemoryAccess::new(u64::MAX - 1, 4)?;
        *memory.base_mut() = base.clone();
        let input = AstContext::bitvector(&ast, 0x12345678u32.into(), 32)?;
        let mut instruction = Instruction::default();
        instruction.set_address(0x500);
        instruction.set_disassembly("store".into());
        let result = registry.create_expression(
            cpu,
            &mut instruction,
            &input,
            &OperandWrapper::from_memory(&memory),
            "comment".into(),
        )?;
        let first = u64::from(aligned);
        assert_eq!(
            instruction
                .expressions()
                .iter()
                .map(|e| e.id())
                .collect::<Vec<_>>(),
            (first..first + 5).collect::<Vec<_>>()
        );
        assert!(result.root()?.ptr_eq(&input));
        assert!(result.ptr_eq(instruction.expressions().last().ok_or("missing tail")?));
        assert_eq!(result.address(), 0x500);
        assert_eq!(result.disassembly(), "0x500: store");
        assert_eq!(instruction.reads().len(), 1);
        let store = instruction
            .stores()
            .groups()
            .flat_map(|g| g.members())
            .next()
            .ok_or("missing store")?;
        assert!(store.node().ok_or("missing node")?.ptr_eq(&input));
        for (offset, value) in [0x78u32, 0x56, 0x34, 0x12].into_iter().enumerate() {
            let address = memory.address().wrapping_add(offset as u64);
            let owner = registry
                .symbolic_memory_byte(address)
                .ok_or("missing byte owner")?;
            assert_eq!(owner.id(), first + 3 - offset as u64);
            assert_eq!(owner.root()?.evaluate(), BigUint::from(value));
            assert_eq!(owner.origin_memory().address(), address);
            assert_eq!(owner.comment(), "Byte reference - comment");
            assert!(instruction.expressions().iter().any(|e| e.ptr_eq(&owner)));
        }
        assert_eq!(
            cpu.read_concrete_memory_area(memory.address(), 4),
            [0x78, 0x56, 0x34, 0x12]
        );
        if aligned {
            assert_eq!(
                registry.expression(0)?.comment(),
                "Aligned optimization - comment"
            );
            assert!(registry.memory_ast(cpu, &memory)?.ptr_eq(&input));
        }
    }
    Ok(())
}

#[test]
fn descending_ids_exact_aliases_aligned_exclusions_and_wrapped_addresses() -> Result<(), String> {
    let mut arm = Arm32Cpu::new();
    let base = arm.get_register(RegisterId(arm.register("r1")?.id()))?;
    descending(&mut arm, base)?;
    let mut a64 = Aarch64Cpu::new();
    let base = a64.get_register(RegisterId(a64.register("x1")?.id()))?;
    descending(&mut a64, base)
}

fn array(cpu: &mut (impl MemoryState + RegisterState)) -> Result<(), String> {
    for symbolic in [false, true] {
        let modes = AstContext::default_modes();
        modes.borrow_mut().set_mode(Mode::MemoryArray, true);
        modes.borrow_mut().set_mode(Mode::SymbolizeStore, symbolic);
        let ast = AstContext::shared(modes.clone());
        let mut registry = SymbolicRegistry::new(modes, ast.clone());
        let variable = registry.new_variable(
            VariableKind::Undefined,
            0,
            cpu.gpr_bit_size(),
            "address".into(),
        )?;
        let lea = AstContext::variable(&ast, variable.clone())?;
        registry.set_concrete_variable_value(&variable, 0x1000u32.into())?;
        let mut memory = MemoryAccess::new(0x20, 2)?;
        memory.set_lea(Some(&lea));
        let input = AstContext::bitvector(&ast, 0x1234u32.into(), 16)?;
        let mut instruction = Instruction::default();
        registry.create_memory_expression(
            cpu,
            &mut instruction,
            &input,
            &memory,
            "array".into(),
        )?;
        assert_eq!(
            instruction
                .expressions()
                .iter()
                .map(|e| e.id())
                .collect::<Vec<_>>(),
            [0, 1, 2, 3]
        );
        assert_eq!(
            instruction.expressions()[0].root()?.node_type(),
            NodeType::Array
        );
        registry.set_concrete_variable_value(&variable, 0x2000u32.into())?;
        for offset in 0..2 {
            let owner = registry
                .symbolic_memory_byte(0x20 + offset)
                .ok_or("missing owner")?;
            let root = owner.root()?;
            assert_eq!(root.node_type(), NodeType::Store);
            let children = root.children();
            let index = children[1].as_ref().ok_or("missing index")?;
            assert_eq!(
                index.evaluate(),
                BigUint::from(if symbolic {
                    0x2000 + offset
                } else {
                    0x1000 + offset
                })
            );
            assert_eq!(index.is_symbolized(), symbolic);
        }
        assert_eq!(cpu.read_concrete_memory_area(0x20, 2), [0x34, 0x12]);
    }
    Ok(())
}

#[test]
fn lazy_array_attaches_and_existing_lea_is_live_only_in_symbolic_store_mode() -> Result<(), String>
{
    array(&mut Arm32Cpu::new())?;
    array(&mut Aarch64Cpu::new())
}

fn widths(cpu: &mut (impl MemoryState + RegisterState)) -> Result<(), String> {
    let modes = AstContext::default_modes();
    let ast = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes, ast.clone());
    let mut memory = MemoryAccess::new(0x100, 2)?;
    let wide = AstContext::bitvector(&ast, 0x1234u32.into(), 24)?;
    let mut instruction = Instruction::default();
    assert!(
        registry
            .create_memory_expression(cpu, &mut instruction, &wide, &memory, String::new())?
            .root()?
            .ptr_eq(&wide)
    );
    let overflow = AstContext::bitvector(&ast, 0x123456u32.into(), 24)?;
    let mut failed = Instruction::default();
    assert!(
        registry
            .create_memory_expression(cpu, &mut failed, &overflow, &memory, String::new())
            .is_err()
    );
    assert_eq!(failed.stores().len(), 1);
    assert!(failed.expressions().is_empty());
    assert_eq!(
        registry
            .symbolic_memory_byte(0x100)
            .ok_or("missing owner")?
            .root()?
            .evaluate(),
        BigUint::from(0x56u32)
    );
    assert_eq!(cpu.read_concrete_memory_area(0x100, 2), [0x34, 0x12]);
    memory.range_mut().set_bits(23, 0)?;
    registry.create_memory_expression(
        cpu,
        &mut Instruction::default(),
        &overflow,
        &memory,
        "three bytes".into(),
    )?;
    assert_eq!(cpu.read_concrete_memory_area(0x100, 3), [0x56, 0x34, 0x12]);
    memory.range_mut().set_bits(23, 3)?;
    let value = AstContext::bitvector(&ast, 0x1abcdeu32.into(), 24)?;
    registry.create_memory_expression(
        cpu,
        &mut Instruction::default(),
        &value,
        &memory,
        "21 bits".into(),
    )?;
    assert_eq!(cpu.read_concrete_memory_area(0x100, 3), [0xde, 0xbc, 0x12]);
    let first = registry.next_expression_id();
    let immediate = OperandWrapper::from_immediate(&Immediate::new(7, 1)?);
    assert_eq!(
        registry
            .create_expression(
                cpu,
                &mut Instruction::default(),
                &value,
                &immediate,
                String::new()
            )
            .err()
            .as_deref(),
        Some("SymbolicEngine::createSymbolicExpression(): Invalid operand.")
    );
    assert_eq!(registry.next_expression_id(), first);
    Ok(())
}

#[test]
fn late_overflow_retains_store_and_owners_custom_ranges_use_operand_width() -> Result<(), String> {
    widths(&mut Arm32Cpu::new())?;
    widths(&mut Aarch64Cpu::new())
}

#[test]
fn bad_lea_fails_before_lazy_array_and_aligned_only_symbolized_keeps_byte_owners()
-> Result<(), String> {
    let mut cpu = Arm32Cpu::new();
    for symbolize_store in [false, true] {
        let modes = AstContext::default_modes();
        modes.borrow_mut().set_mode(Mode::MemoryArray, true);
        modes
            .borrow_mut()
            .set_mode(Mode::SymbolizeStore, symbolize_store);
        let ast = AstContext::shared(modes.clone());
        let mut registry = SymbolicRegistry::new(modes, ast.clone());
        let node = AstContext::bitvector(&ast, 7u32.into(), 16)?;
        let mut memory = MemoryAccess::new(0x100, 2)?;
        memory.set_lea(Some(&AstContext::bitvector(&ast, 1u32.into(), 8)?));
        assert!(
            registry
                .create_memory_expression(
                    &mut cpu,
                    &mut Instruction::default(),
                    &node,
                    &memory,
                    String::new()
                )
                .is_err()
        );
        assert_eq!(registry.next_expression_id(), 0);
        assert!(registry.symbolic_memory().is_empty());
    }
    let modes = AstContext::default_modes();
    modes.borrow_mut().set_mode(Mode::AlignedMemory, true);
    modes.borrow_mut().set_mode(Mode::OnlyOnSymbolized, true);
    let ast = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes, ast.clone());
    let node = AstContext::bitvector(&ast, 7u32.into(), 8)?;
    let memory = MemoryAccess::new(0x100, 1)?;
    let mut instruction = Instruction::default();
    registry.create_memory_expression(
        &mut cpu,
        &mut instruction,
        &node,
        &memory,
        "concrete".into(),
    )?;
    assert!(!registry.expression_exists(0));
    assert_eq!(
        registry
            .symbolic_memory_byte(0x100)
            .ok_or("missing owner")?
            .id(),
        1
    );
    assert_eq!(
        instruction
            .expressions()
            .iter()
            .map(|e| e.id())
            .collect::<Vec<_>>(),
        [1, 2]
    );
    Ok(())
}
