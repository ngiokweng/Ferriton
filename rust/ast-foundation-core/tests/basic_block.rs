//! Binding-free checks for native block slot assignment and approved safe copy boundaries.

use ferriton_architecture_values_core::Immediate;
use ferriton_ast_foundation_core::{
    AstContext, BasicBlock, Instruction, MemoryAccess, OperandWrapper, SymbolicExpression,
};

fn instruction(address: u64, size: u32, thumb: bool) -> Instruction {
    let mut value = Instruction::default();
    value.set_address(address);
    value.set_size(size);
    value.set_disassembly(format!("at-{address}"));
    value.set_thumb(thumb);
    value
}

fn live_block(thumbs: &[bool]) -> BasicBlock {
    let mut block = BasicBlock::new();
    for (i, thumb) in thumbs.iter().enumerate() {
        block
            .instructions_mut()
            .push(instruction(0x100 + 16 * i as u64, 4, *thumb));
    }
    block
}

fn thumbs(block: &BasicBlock) -> Vec<bool> {
    block
        .instructions()
        .iter()
        .map(Instruction::is_thumb)
        .collect()
}

#[test]
fn empty_endpoints_and_display_have_exact_native_results() {
    let block = BasicBlock::default();
    assert_eq!(block.size(), 0);
    assert_eq!(block.to_string(), "");
    assert_eq!(
        block.first_address(),
        Err("BasicBlock::getFirstAddress(): No instruction in the block.".into())
    );
    assert_eq!(
        block.last_address(),
        Err("BasicBlock::getLastAddress(): No instruction in the block.".into())
    );
}

#[test]
fn vector_construction_preserves_addresses_while_add_uses_previous_next() -> Result<(), String> {
    let sources = [
        instruction(0x100, 0, true),
        instruction(0x900, 17, true),
        instruction(0x500, u32::MAX, true),
    ];
    let copied = BasicBlock::from_instructions(&sources);
    let mut appended = BasicBlock::new();
    for value in &sources {
        appended.add(value);
    }
    assert_eq!(
        copied
            .instructions()
            .iter()
            .map(Instruction::address)
            .collect::<Vec<_>>(),
        [0x100, 0x900, 0x500]
    );
    assert_eq!(
        appended
            .instructions()
            .iter()
            .map(Instruction::address)
            .collect::<Vec<_>>(),
        [0x100, 0x100, 0x111]
    );
    assert_eq!(copied.last_address()?, 0x500);
    assert_eq!(appended.last_address()?, 0x111);
    assert_eq!(appended.size(), 3);
    assert_eq!(thumbs(&copied), [false, false, false]);
    assert_eq!(thumbs(&appended), [false, false, false]);
    assert!(sources.iter().all(Instruction::is_thumb));
    Ok(())
}

#[test]
fn full_u32_sizes_wrap_u64_without_touching_the_physical_buffer() -> Result<(), String> {
    let mut source = Instruction::new(&[0xa5; 16])?;
    source.set_address(u64::MAX);
    source.set_size(u32::MAX);
    let mut block = BasicBlock::new();
    block.add(&source);
    block.add(&source);
    assert_eq!(block.instructions()[0].size(), u32::MAX);
    assert_eq!(block.instructions()[1].address(), u64::from(u32::MAX) - 1);
    assert_eq!(block.instructions()[1].opcode_buffer(), &[0xa5; 16]);
    block.instructions_mut()[1].set_address(0x100000000);
    block.add(&source);
    assert_eq!(block.instructions()[2].address(), 0x1ffffffff);
    Ok(())
}

#[test]
fn remove_assigns_successors_into_destination_slots_without_rebasing() {
    let mut block = live_block(&[true, false, true, true]);
    assert!(block.remove(1));
    assert_eq!(thumbs(&block), [true, false, true]);
    assert_eq!(
        block
            .instructions()
            .iter()
            .map(Instruction::address)
            .collect::<Vec<_>>(),
        [0x100, 0x120, 0x130]
    );
    assert!(block.remove(0));
    assert_eq!(thumbs(&block), [true, false]);
    assert_eq!(block.instructions()[0].address(), 0x120);
    assert!(block.remove(1));
    assert_eq!(thumbs(&block), [true]);
    assert!(block.remove(0));
    assert_eq!(block.size(), 0);
}

#[test]
fn invalid_remove_retains_values_and_initialized_thumb() {
    let mut block = live_block(&[true, false]);
    let before = block.to_string();
    assert!(!block.remove(2));
    assert!(!block.remove(u32::MAX));
    assert_eq!(block.to_string(), before);
    assert_eq!(thumbs(&block), [true, false]);
    assert!(!BasicBlock::new().remove(0));
}

#[test]
fn assignment_and_clone_from_preserve_overlap_but_clone_new_slots_false() {
    let mut source = live_block(&[true, true, true]);
    source.instructions_mut()[0].set_address(0x900);
    let mut destination = live_block(&[false, true]);
    destination.assign_from(&source);
    assert_eq!(thumbs(&destination), [false, true, false]);
    assert_eq!(destination.instructions()[0].address(), 0x900);
    destination.instructions_mut()[2].set_thumb(true);
    destination.clone_from(&source);
    assert_eq!(thumbs(&destination), [false, true, true]);
    let shorter = live_block(&[true]);
    destination.clone_from(&shorter);
    assert_eq!(thumbs(&destination), [false]);
    destination.assign_from(&BasicBlock::new());
    assert_eq!(destination.size(), 0);
}

#[test]
fn clones_and_local_member_add_use_the_approved_copied_false_policy() {
    let mut block = live_block(&[true, true]);
    let copied = block.clone();
    assert_eq!(thumbs(&copied), [false, false]);
    let local = block.instructions()[0].clone();
    block.add(&local);
    assert_eq!(thumbs(&block), [true, true, false]);
    assert_eq!(block.instructions()[2].address(), 0x114);
}

#[test]
fn vector_growth_retains_initialized_rust_values_and_initializes_new_copies() {
    let mut block = live_block(&[true]);
    block.instructions_mut().shrink_to_fit();
    for i in 0..32 {
        block.add(&instruction(0x900, 1, true));
        assert!(block.instructions()[0].is_thumb());
        assert!(!block.instructions()[i + 1].is_thumb());
    }
}

#[test]
fn raw_mutable_vec_has_documented_move_semantics_and_live_metadata() -> Result<(), String> {
    let mut raw = live_block(&[false, true]);
    raw.instructions_mut().remove(0);
    assert_eq!(thumbs(&raw), [true]);
    raw.instructions_mut()[0].set_address(0x500);
    raw.instructions_mut()[0].set_size(2);
    assert_eq!(raw.first_address()?, 0x500);
    raw.add(&instruction(0x900, 4, true));
    assert_eq!(raw.last_address()?, 0x502);
    let mut typed = live_block(&[false, true]);
    typed.remove(0);
    assert_eq!(thumbs(&typed), [false]);
    Ok(())
}

#[test]
fn instruction_and_immediate_values_are_independent_after_block_copy() -> Result<(), String> {
    let mut source = instruction(0x100, 4, true);
    source
        .operands_mut()
        .push(OperandWrapper::from_immediate(&Immediate::new(7, 1)?));
    let original = BasicBlock::from_instructions(&[source]);
    let mut copied = original.clone();
    copied.instructions_mut()[0].set_address(0x900);
    copied.instructions_mut()[0].operands_mut()[0]
        .immediate_mut()
        .set_value(9, 1)?;
    assert_eq!(original.instructions()[0].address(), 0x100);
    assert_eq!(
        original.instructions()[0].operands()[0]
            .immediate()
            .get_value(),
        7
    );
    assert_eq!(
        copied.instructions()[0].operands()[0]
            .immediate()
            .get_value(),
        9
    );
    Ok(())
}

#[test]
fn copied_effects_and_expressions_retain_the_same_anchored_graph_handles() -> Result<(), String> {
    let ast = AstContext::shared(AstContext::default_modes());
    let root = AstContext::bitvector(&ast, 7u32.into(), 8)?;
    let expression = SymbolicExpression::new(Some(root.clone()), 7, 0, "shared".into());
    let mut source = instruction(0x100, 4, true);
    source
        .loads_mut()
        .insert(&MemoryAccess::new(0x9000, 1)?, Some(&root));
    source.add_symbolic_expression(Some(&expression))?;
    let original = BasicBlock::from_instructions(&[source]);
    let mut copied = original.clone();
    copied.instructions_mut()[0].set_address(0x900);
    let held = &copied.instructions()[0].expressions()[0];
    assert!(held.ptr_eq(&expression));
    assert!(held.root()?.ptr_eq(&root));
    let load = copied.instructions()[0]
        .loads()
        .groups()
        .flat_map(|g| g.members())
        .next()
        .ok_or("missing load")?;
    assert!(load.node().ok_or("missing anchor")?.ptr_eq(&root));
    held.set_comment("shared edit".into());
    assert_eq!(
        original.instructions()[0].expressions()[0].comment(),
        "shared edit"
    );
    assert_eq!(expression.address(), 0x100);
    assert_eq!(original.instructions()[0].address(), 0x100);
    Ok(())
}

#[test]
fn display_joins_unicode_and_empty_disassembly_without_a_trailing_newline() {
    let mut values = [instruction(0, 0, false), instruction(u64::MAX, 4, false)];
    values[0].set_disassembly("種子".into());
    values[1].set_disassembly(String::new());
    let block = BasicBlock::from_instructions(&values);
    assert_eq!(
        block.to_string(),
        "0x0: 種子\n0xffffffffffffffff: <not disassembled>"
    );
}
