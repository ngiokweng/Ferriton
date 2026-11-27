//! Native-defined slot editing and local pointer order through public typed APIs.

use ferriton_architecture_values_core::Immediate;
use ferriton_ast_foundation_core::{AstContext, BasicBlock, EffectSet, Instruction};
use std::cell::RefCell;
use std::rc::Rc;

fn block() -> BasicBlock {
    let mut block = BasicBlock::new();
    for (index, thumb) in [true, false, true].into_iter().enumerate() {
        let mut instruction = Instruction::default();
        instruction.set_address(index as u64);
        instruction.set_thumb(thumb);
        block.instructions_mut().push(instruction);
    }
    block
}

#[test]
fn insertion_replace_erase_and_default_resize_preserve_defined_slot_flags() {
    let mut block = block();
    let mut source = Instruction::default();
    source.set_address(100);
    assert!(block.insert_instruction(1, &source));
    assert_eq!(
        block
            .instructions()
            .iter()
            .map(Instruction::address)
            .collect::<Vec<_>>(),
        [0, 100, 1, 2]
    );
    assert_eq!(
        block
            .instructions()
            .iter()
            .map(Instruction::is_thumb)
            .collect::<Vec<_>>(),
        [true, false, true, false]
    );
    source.set_address(200);
    assert!(block.replace_instruction(2, &source));
    assert!(block.instructions()[2].is_thumb());
    assert!(block.erase_instructions(0..2));
    assert_eq!(
        block
            .instructions()
            .iter()
            .map(Instruction::address)
            .collect::<Vec<_>>(),
        [200, 2]
    );
    assert_eq!(
        block
            .instructions()
            .iter()
            .map(Instruction::is_thumb)
            .collect::<Vec<_>>(),
        [true, false]
    );
    block.resize_instructions(4);
    assert_eq!(
        block
            .instructions()
            .iter()
            .map(Instruction::is_thumb)
            .collect::<Vec<_>>(),
        [true, false, false, false]
    );
    assert!(!block.insert_instruction(9, &source));
    assert!(!block.replace_instruction(9, &source));
    assert!(!block.erase_instructions(2..9));
    assert!(!block.erase_instructions(std::ops::Range { start: 3, end: 1 }));
    assert!(block.erase_instructions(2..2));
    assert_eq!(block.size(), 4);
}

#[test]
fn empty_append_full_erase_and_zero_resize_handle_endpoint_boundaries() {
    let mut block = BasicBlock::new();
    let mut source = Instruction::default();
    source.set_address(u64::MAX);
    source.set_thumb(true);
    assert!(block.erase_instructions(0..0));
    assert!(!block.erase_instructions(0..1));
    assert!(!block.replace_instruction(0, &source));
    assert!(!block.insert_instruction(1, &source));
    assert!(block.insert_instruction(0, &source));
    assert_eq!(block.instructions()[0].address(), u64::MAX);
    assert!(!block.instructions()[0].is_thumb());
    assert!(block.insert_instruction(block.size(), &source));
    assert_eq!(block.size(), 2);
    assert!(block.erase_instructions(0..block.size()));
    assert!(block.instructions().is_empty());
    block.resize_instructions(2);
    assert!(
        block
            .instructions()
            .iter()
            .all(|value| value.address() == 0 && !value.is_thumb())
    );
    block.resize_instructions(0);
    assert_eq!(block.size(), 0);
}

#[test]
fn effects_offer_native_comparator_order_by_their_actual_live_identity() -> Result<(), String> {
    let context = Rc::new(RefCell::new(AstContext::new(AstContext::default_modes())));
    let first = AstContext::bitvector(&context, 1u32.into(), 8)?;
    let second = AstContext::bitvector(&context, 1u32.into(), 8)?;
    let immediate = Immediate::new(7, 8)?;
    let mut effects = EffectSet::default();
    effects.insert(&immediate, Some(&second));
    effects.insert(&immediate, Some(&first));
    effects.insert(&immediate, None);
    effects.insert(&immediate, Some(&first));
    let entries = effects.entries_by_address();
    let identities = entries
        .iter()
        .map(|entry| entry.node().map(|node| node.identity()))
        .collect::<Vec<_>>();
    assert_eq!(identities.len(), 3);
    assert_eq!(identities[0], None);
    assert!(identities.windows(2).all(|pair| pair[0] < pair[1]));
    Ok(())
}
