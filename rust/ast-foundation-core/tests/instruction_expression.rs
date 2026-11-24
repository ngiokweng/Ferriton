//! Instruction creation uses the actual CPUs and exact shared expression owners.

use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::{Register, RegisterId, RegisterSource, RegisterState};
use ferriton_arm32_core::Arm32Cpu;
use ferriton_ast_foundation_core::{AstContext, Instruction, SymbolicRegistry};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;

fn exercise(cpu: &mut impl RegisterState, base: Register, flag: Register) -> Result<(), String> {
    let modes = AstContext::default_modes();
    let ast = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes, ast.clone());
    let seed = BigUint::from(0x1122334455667788u64) & base.get_max_value();
    cpu.write_concrete_register_value(base.get_id(), &seed)?;
    // Native byte/word insertion uses fixed positions even for unusual public offsets.
    for (high, low, expected) in [(11, 4, 0x5a88u32), (23, 8, 0x005au32)] {
        cpu.write_concrete_register_value(base.get_id(), &seed)?;
        registry.concretize_register(cpu, &base);
        let custom = Register::new(
            base.get_id(),
            "custom".into(),
            base.get_id(),
            high,
            low,
            false,
        )?;
        let node = AstContext::bitvector(&ast, 0x5au32.into(), custom.get_bit_size())?;
        let mut instruction = Instruction::default();
        let expression = registry.create_register_expression(
            cpu,
            &mut instruction,
            &node,
            &custom,
            "write".into(),
        )?;
        assert_eq!(
            expression.root()?.evaluate() & BigUint::from(0xffffu32),
            BigUint::from(expected)
        );
        assert!(
            registry
                .symbolic_register(cpu, &base)?
                .ok_or("missing parent owner")?
                .ptr_eq(&expression)
        );
        assert_eq!(expression.origin_register().get_id(), base.get_id());
        let entry = instruction
            .writes()
            .groups()
            .flat_map(|g| g.members())
            .next()
            .ok_or("missing write")?;
        assert!(entry.node().ok_or("missing input")?.ptr_eq(&node));
        assert!(!entry.value().is_mutable());
    }
    // Own-ID flag classification wins over the operand's custom width and mutability.
    let custom_flag = Register::new(
        flag.get_id(),
        "wide-flag".into(),
        flag.get_parent(),
        31,
        0,
        false,
    )?;
    let one = AstContext::bitvector(&ast, 1u32.into(), 1)?;
    let expression = registry.create_register_expression(
        cpu,
        &mut Instruction::default(),
        &one,
        &custom_flag,
        String::new(),
    )?;
    assert!(expression.root()?.ptr_eq(&one));
    assert_eq!(
        cpu.read_concrete_register_value(flag.get_id())?,
        BigUint::from(1u32)
    );
    let narrow_gpr = Register::new(
        base.get_id(),
        "one-bit-gpr".into(),
        base.get_id(),
        0,
        0,
        true,
    )?;
    assert!(
        registry
            .create_register_expression(
                cpu,
                &mut Instruction::default(),
                &one,
                &narrow_gpr,
                String::new()
            )
            .is_err()
    );
    // An invalid own ID is accepted when its canonical parent is usable.
    let custom = Register::new(
        RegisterId::INVALID,
        "custom-id".into(),
        base.get_id(),
        base.get_high(),
        0,
        false,
    )?;
    let node = AstContext::bitvector(&ast, 7u32.into(), base.get_bit_size())?;
    registry.create_register_expression(
        cpu,
        &mut Instruction::default(),
        &node,
        &custom,
        String::new(),
    )?;
    assert_eq!(
        cpu.read_concrete_register_value(base.get_id())?,
        BigUint::from(7u32)
    );
    Ok(())
}

#[test]
fn fixed_insertion_and_canonical_metadata_on_both_cpus() -> Result<(), String> {
    let mut arm = Arm32Cpu::new();
    let r0 = arm.get_register(RegisterId(arm.register("r0")?.id()))?;
    let c = arm.get_register(RegisterId(arm.register("c")?.id()))?;
    exercise(&mut arm, r0, c)?;
    let mut a64 = Aarch64Cpu::new();
    let x0 = a64.get_register(RegisterId(a64.register("x0")?.id()))?;
    let c = a64.get_register(RegisterId(a64.register("c")?.id()))?;
    exercise(&mut a64, x0, c)
}

#[test]
fn live_id_attachment_skips_expired_removed_and_retains_aliases() -> Result<(), String> {
    let modes = AstContext::default_modes();
    let ast = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes, ast.clone());
    let node = AstContext::bitvector(&ast, 7u32.into(), 8)?;
    let first = registry.next_expression_id();
    let expired = registry.new_expression(Some(&node), 2, "expired".into())?;
    let removed = registry.new_expression(Some(&node), 2, "removed".into())?;
    let live = registry.new_expression(Some(&node), 2, "live".into())?;
    drop(expired);
    registry.remove_volatile(&removed)?;
    let mut instruction = Instruction::default();
    instruction.set_address(0x700);
    instruction.set_disassembly("late metadata".into());
    let returned = registry.attach_instruction_expressions(&mut instruction, first)?;
    assert!(returned.ptr_eq(&live));
    assert_eq!(instruction.expressions().len(), 1);
    registry.attach_instruction_expressions(&mut instruction, first)?;
    assert_eq!(instruction.expressions().len(), 2);
    returned.set_comment("shared\0中文".into());
    assert!(
        instruction
            .expressions()
            .iter()
            .all(|e| e.comment() == "shared\0中文" && e.ptr_eq(&live))
    );
    assert_eq!(live.address(), 0x700);
    assert_eq!(live.disassembly(), "0x700: late metadata");
    registry.remove_volatile(&live)?;
    assert!(
        registry
            .attach_instruction_expressions(&mut instruction, first)?
            .ptr_eq(&live)
    );
    assert!(
        registry
            .attach_instruction_expressions(&mut Instruction::default(), first)
            .is_err()
    );
    Ok(())
}

#[test]
fn optimized_volatile_attaches_auxiliary_ids_and_keeps_zero_width_roots() -> Result<(), String> {
    let modes = AstContext::default_modes();
    modes.borrow_mut().set_mode(Mode::AstOptimizations, true);
    let ast = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes, ast.clone());
    let byte = AstContext::bitvector(&ast, 7u32.into(), 8)?;
    let extension = AstContext::zx(&ast, 8, &byte)?;
    let mut instruction = Instruction::default();
    let expression =
        registry.create_volatile_expression(&mut instruction, Some(&extension), "outer".into())?;
    assert_eq!(
        instruction
            .expressions()
            .iter()
            .map(|e| e.id())
            .collect::<Vec<_>>(),
        [0, 1]
    );
    assert!(expression.ptr_eq(&instruction.expressions()[1]));
    assert_eq!(
        instruction.expressions()[0].comment(),
        "Extended part - outer"
    );
    assert_eq!(
        extension.children()[1]
            .as_ref()
            .ok_or("missing extension child")?
            .node_type(),
        ferriton_ast_foundation_core::NodeType::Reference
    );
    let integer = AstContext::integer(&ast, 42u32.into());
    assert_eq!(integer.bitvector_size(), 0);
    assert!(
        registry
            .create_volatile_expression(&mut instruction, Some(&integer), String::new())?
            .root()?
            .ptr_eq(&integer)
    );
    ast.borrow().set_mode(Mode::AstOptimizations, false);
    assert!(
        registry
            .create_volatile_expression(&mut instruction, None, String::new())
            .is_err()
    );
    Ok(())
}
