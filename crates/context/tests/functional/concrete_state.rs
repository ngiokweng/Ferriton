//! Public state transplant, independent ARM arithmetic and callback-owner lifetime contracts.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, ExecutionFault};
use ferriton_ast_foundation_core::{AstContext, BasicBlock, Instruction, MemoryAccess};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

fn context(arch: Architecture) -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(arch);
    ctx
}

#[test]
fn architecture_errors_precede_guards_and_copy_nothing() {
    let mut destination = ArmContext::new();
    let source = Rc::new(RefCell::new(ArmContext::new()));
    assert_eq!(
        destination.set_concrete_state(&source).unwrap_err(),
        "Context::setConcreteState(): Invalid architecture."
    );
    source.borrow_mut().set_architecture(Architecture::Aarch64);
    assert_eq!(
        destination.set_concrete_state(&source).unwrap_err(),
        "Context::setConcreteState(): Not the same architecture."
    );
    destination.set_architecture(Architecture::Arm32);
    assert_eq!(
        destination.set_concrete_state(&source).unwrap_err(),
        "Context::setConcreteState(): Not the same architecture."
    );
    assert!(destination.concrete_memory().unwrap().is_empty());
    let _borrow = source.borrow_mut();
    assert_eq!(
        destination.set_concrete_state(&source).unwrap_err(),
        "Concrete state source is already borrowed."
    );
}

#[test]
fn all_three_arm_modes_run_imported_state_against_integer_models() -> Result<(), String> {
    for mode in 0..3 {
        for value in [0u64, 1, 37, 100, u32::MAX as u64, u64::MAX] {
            let arch = if mode == 0 {
                Architecture::Aarch64
            } else {
                Architecture::Arm32
            };
            let mut source = context(arch);
            let mut destination = context(arch);
            destination.set_thumb(mode == 2);
            source.set_thumb(mode != 2);
            destination.set_mode(Mode::PcTrackingSymbolic, false);
            let r0 = source.register(if mode == 0 { "x0" } else { "r0" })?;
            let r2 = source.register(if mode == 0 { "x2" } else { "r2" })?;
            let r3 = source.register(if mode == 0 { "x3" } else { "r3" })?;
            let size = if mode == 0 { 8 } else { 4 };
            let mask = if mode == 0 { u64::MAX } else { u32::MAX as u64 };
            source.write_register(&r0, &BigUint::from(value & mask), false)?;
            source.write_register(&r3, &0x1000u32.into(), false)?;
            source.write_memory(&MemoryAccess::new(0x1000, size)?, &5u32.into(), false)?;
            let source = Rc::new(RefCell::new(source));
            destination.set_concrete_state(&source)?;
            let codes: [u32; 3] = match mode {
                0 => [0xf9400061, 0x8b010002, 0xf9000462],
                1 => [0xe5931000, 0xe0802001, 0xe5832004],
                _ => [0x6819, 0x1842, 0x605a],
            };
            for (index, code) in codes.iter().enumerate() {
                let bytes = code.to_le_bytes();
                let width = if mode == 2 { 2 } else { 4 };
                let inst = Rc::new(RefCell::new(Instruction::at(
                    0x4000 + (index * width) as u64,
                    &bytes[..width],
                )?));
                assert_eq!(destination.processing(&inst)?, ExecutionFault::NoFault);
            }
            let expected = BigUint::from(value.wrapping_add(5) & mask);
            assert_eq!(destination.read_register(&r2, false)?, expected);
            assert_eq!(
                destination
                    .read_memory(&MemoryAccess::new(0x1000 + u64::from(size), size)?, false)?,
                expected
            );
            assert_eq!(
                source.borrow_mut().read_register(&r2, false)?,
                BigUint::from(0u32)
            );
        }
    }
    Ok(())
}

#[test]
fn sparse_zeros_wrapping_ranges_and_exclusive_tags_copy_independently() -> Result<(), String> {
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        let mut source = context(arch);
        let mut destination = context(arch);
        let range = MemoryAccess::new(u64::MAX, 4)?;
        source.write_memory_area(u64::MAX, &[0, 1, 0, 2], false)?;
        source.set_memory_exclusive_tag(&range, true)?;
        destination.write_memory_area(0x1000, b"old", false)?;
        let source = Rc::new(RefCell::new(source));
        destination.set_concrete_state(&source)?;
        assert_eq!(
            destination.concrete_memory()?,
            &[(0, 1), (1, 0), (2, 2), (u64::MAX, 0)].into()
        );
        assert!(destination.is_memory_exclusive(&range)?);
        source.borrow_mut().clear_memory(&range)?;
        source
            .borrow_mut()
            .set_memory_exclusive_tag(&range, false)?;
        assert!(destination.is_memory_defined(&range)?);
        assert!(destination.is_memory_exclusive(&range)?);
    }
    Ok(())
}

#[test]
fn all_physical_register_storage_copies_including_flags_vectors_and_system() -> Result<(), String> {
    for (arch, names) in [
        (Architecture::Arm32, vec!["r0", "r12", "sp", "pc", "apsr"]),
        (
            Architecture::Aarch64,
            vec!["x0", "x30", "sp", "pc", "q0", "q31", "spsr", "tpidr_el0"],
        ),
    ] {
        let mut source = context(arch);
        let mut destination = context(arch);
        let mut expected = Vec::new();
        for (index, name) in names.into_iter().enumerate() {
            let reg = source.register(name)?;
            let value = (BigUint::from(1u32) << (reg.get_bit_size() - 1)) + BigUint::from(index);
            source.write_register(&reg, &value, false)?;
            expected.push((reg.clone(), source.read_register(&reg, false)?));
        }
        destination.set_concrete_state(&Rc::new(RefCell::new(source)))?;
        for (reg, value) in expected {
            assert_eq!(destination.read_register(&reg, false)?, value);
        }
    }
    Ok(())
}

#[test]
fn target_thumb_and_active_it_decoder_state_survive_transplant() -> Result<(), String> {
    let source = Rc::new(RefCell::new(context(Architecture::Arm32)));
    let mut destination = context(Architecture::Arm32);
    destination.set_thumb(true);
    let mut it = Instruction::at(0x4000, &[8, 0xbf])?;
    destination.disassemble(&mut it)?;
    destination.set_concrete_state(&source)?;
    assert!(destination.is_thumb());
    let mut nested = Instruction::at(0x4002, &[8, 0xbf])?;
    assert_eq!(
        destination.disassemble(&mut nested).unwrap_err(),
        "Arm32Cpu::disassembly(): Nested IT instructions are not allowed."
    );
    let mut instruction = Instruction::at(0x4004, &[1, 0x20])?;
    destination.disassemble(&mut instruction)?;
    assert_eq!(instruction.condition(), 2);
    Ok(())
}

#[test]
fn symbolic_bindings_clear_but_target_analysis_and_retained_handles_survive() -> Result<(), String>
{
    for mode in [Mode::AlignedMemory, Mode::MemoryArray] {
        let mut destination = context(Architecture::Aarch64);
        destination.set_mode(mode, true);
        let reg = destination.register("x0")?;
        let mut mem = MemoryAccess::new(0x1000, 8)?;
        destination.write_register(&reg, &99u32.into(), false)?;
        destination.write_memory(&mem, &17u32.into(), false)?;
        let variable = destination.symbolize_register(&reg, "input".into())?;
        let _memory_variable = destination.symbolize_memory(&mut mem, "memory".into())?;
        let retained = destination.symbolic_register(&reg)?.unwrap();
        destination.set_register_taint(&reg, true)?;
        let ast = destination.ast_context();
        let node = AstContext::variable(&ast, variable.clone())?;
        destination.push_path_constraint(&AstContext::equal(&ast, &node, &node)?, "keep".into())?;
        destination.set_concrete_state(&Rc::new(RefCell::new(context(Architecture::Aarch64))))?;
        assert!(destination.symbolic_registers()?.is_empty());
        assert!(destination.symbolic_memory()?.is_empty());
        assert!(
            destination
                .symbolic_registry()?
                .current_memory_array()
                .is_none()
        );
        assert!(destination.is_mode_enabled(mode));
        assert!(destination.is_register_tainted(&reg)?);
        assert_eq!(destination.path_constraint_count()?, 1);
        assert_eq!(
            destination.concrete_variable_value(&variable)?,
            99u32.into()
        );
        assert_eq!(retained.root()?.evaluate(), 99u32.into());
        assert!(Rc::ptr_eq(&ast, &destination.ast_context()));
    }
    Ok(())
}

#[test]
fn callbacks_capture_the_object_once_and_later_registration_remains_live() -> Result<(), String> {
    let source = Rc::new(RefCell::new(context(Architecture::Aarch64)));
    let mut destination = context(Architecture::Aarch64);
    let reg = destination.register("x0")?;
    let events = Rc::new(RefCell::new(Vec::new()));
    destination.set_concrete_state(&source)?;
    let seen = events.clone();
    source
        .borrow_mut()
        .on_register_read(CallbackId(1), move |_, _| {
            seen.borrow_mut().push("source");
            Ok(())
        });
    let mut third = context(Architecture::Aarch64);
    let seen = events.clone();
    third.on_register_read(CallbackId(1), move |_, _| {
        seen.borrow_mut().push("third");
        Ok(())
    });
    let third = Rc::new(RefCell::new(third));
    source.borrow_mut().set_concrete_state(&third)?;
    destination.read_register(&reg, true)?;
    source.borrow_mut().read_register(&reg, true)?;
    let mut chained = context(Architecture::Aarch64);
    chained.set_concrete_state(&source)?;
    chained.read_register(&reg, true)?;
    assert_eq!(*events.borrow(), ["source", "third", "third"]);
    Ok(())
}

#[test]
fn failure_suppression_is_on_the_captured_donor_and_physical_copy_emits_no_hooks()
-> Result<(), String> {
    let mut source = context(Architecture::Arm32);
    let reg = source.register("r0")?;
    source.write_register(&reg, &37u32.into(), false)?;
    let calls = Rc::new(Cell::new(0));
    let count = calls.clone();
    source.on_register_read(CallbackId(0), move |_, _| {
        count.set(count.get() + 1);
        Err("read stopped".into())
    });
    let source = Rc::new(RefCell::new(source));
    let mut destination = context(Architecture::Arm32);
    destination.set_concrete_state(&source)?;
    assert_eq!(calls.get(), 0);
    assert_eq!(
        destination.read_register(&reg, true).unwrap_err(),
        "read stopped"
    );
    assert_eq!(destination.read_register(&reg, true)?, 37u32.into());
    assert_eq!(source.borrow_mut().read_register(&reg, true)?, 37u32.into());
    assert_eq!(calls.get(), 1);
    Ok(())
}

#[test]
fn symbolic_callbacks_stay_local_and_architecture_replacement_resets_concrete_origin()
-> Result<(), String> {
    let source = Rc::new(RefCell::new(context(Architecture::Aarch64)));
    let mut destination = context(Architecture::Aarch64);
    let reg = destination.register("x0")?;
    let source_calls = Rc::new(Cell::new(0));
    let seen = source_calls.clone();
    source
        .borrow_mut()
        .on_register_read(CallbackId(0), move |_, _| {
            seen.set(seen.get() + 1);
            Ok(())
        });
    let local = Rc::new(Cell::new(0));
    let seen = local.clone();
    destination.on_symbolic_simplification(CallbackId(0), move |_, root| {
        seen.set(seen.get() + 1);
        Ok(root.cloned())
    });
    destination.set_concrete_state(&source)?;
    let root = AstContext::bitvector(&destination.ast_context(), 1u32.into(), 64)?;
    let _retained = destination.new_expression(Some(&root), String::new())?;
    assert_eq!(local.get(), 1);
    destination.clear_architecture()?;
    destination.read_register(&reg, true)?;
    assert_eq!(source_calls.get(), 1);
    destination.reset();
    destination.read_register(&reg, true)?;
    assert_eq!(source_calls.get(), 2);
    destination.set_architecture(Architecture::Aarch64);
    destination.read_register(&reg, true)?;
    assert_eq!(source_calls.get(), 2);
    Ok(())
}

#[test]
fn captured_owner_is_retained_and_returning_to_local_callbacks_does_not_cycle() -> Result<(), String>
{
    let source = Rc::new(RefCell::new(context(Architecture::Arm32)));
    let destination = Rc::new(RefCell::new(context(Architecture::Arm32)));
    destination.borrow_mut().set_concrete_state(&source)?;
    assert_eq!(Rc::strong_count(&source), 2);
    source.borrow_mut().set_concrete_state(&destination)?;
    assert_eq!(Rc::strong_count(&source), 2);
    drop(destination);
    assert_eq!(Rc::strong_count(&source), 1);
    Ok(())
}

#[test]
fn scoped_transplant_and_architecture_replacement_complete_the_suspended_read_safely()
-> Result<(), String> {
    let mut source = context(Architecture::Aarch64);
    let reg = source.register("x0")?;
    source.write_register(&reg, &37u32.into(), false)?;
    let source = Rc::new(RefCell::new(source));
    let mut destination = context(Architecture::Aarch64);
    destination.on_register_read(CallbackId(0), move |ctx, _| {
        ctx.set_concrete_state(&source)?;
        ctx.set_architecture(Architecture::Aarch64);
        Ok(())
    });
    assert_eq!(destination.read_register(&reg, true)?, 37u32.into());
    assert_eq!(destination.read_register(&reg, false)?, 0u32.into());
    Ok(())
}

#[test]
fn block_simplification_reuses_the_transplanted_callback_origin() -> Result<(), String> {
    let mut source = context(Architecture::Aarch64);
    let calls = Rc::new(Cell::new(0));
    let count = calls.clone();
    source.on_register_read(CallbackId(0), move |_, _| {
        count.set(count.get() + 1);
        Ok(())
    });
    let mut destination = context(Architecture::Aarch64);
    destination.set_concrete_state(&Rc::new(RefCell::new(source)))?;
    let mut block = BasicBlock::new();
    block.add(&Instruction::at(0x4000, &0x91000400u32.to_le_bytes())?);
    assert_eq!(destination.simplify_block(&block, false)?.size(), 1);
    assert!(calls.get() > 0);
    Ok(())
}
