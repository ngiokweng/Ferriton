//! Remove overwritten writes from an AArch64 block using the binding-free library.

use ferriton_arm_context_core::{Architecture, ArmContext};
use ferriton_ast_foundation_core::{BasicBlock, Instruction};

fn main() -> Result<(), String> {
    let mut context = ArmContext::new();
    context.set_architecture(Architecture::Aarch64);
    let instructions = [0xd2800020u32, 0xd2800040, 0xd2800060]
        .into_iter()
        .map(|word| Instruction::at(0x4000, &word.to_le_bytes()))
        .collect::<Result<Vec<_>, _>>()?;
    let original = BasicBlock::from_instructions(&instructions);
    let simplified = context.simplify_block(&original, false)?;
    println!("{} instructions -> {}", original.size(), simplified.size());
    println!("{simplified}");
    Ok(())
}
