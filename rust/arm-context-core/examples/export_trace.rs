//! Execute a symbolic AArch64 caller and print its Python or SMT-LIB dependency slice.

use ferriton_arm_context_core::{Architecture, ArmContext};
use ferriton_ast_foundation_core::{BasicBlock, Instruction};

fn main() -> Result<(), String> {
    let mut context = ArmContext::new();
    context.set_architecture(Architecture::Aarch64);
    let input = context.register("x1")?;
    context.write_register(&input, &37u32.into(), false)?;
    context.symbolize_register(&input, "input_value".into())?;
    let mut instructions = Vec::new();
    for word in [0x91000420u32, 0xca010000] {
        let mut instruction = Instruction::default();
        instruction.set_opcode(&word.to_le_bytes())?;
        instructions.push(instruction);
    }
    let mut block = BasicBlock::from_instructions(&instructions);
    context.processing_block(&mut block, 0x4000)?;
    let output = context.register("x0")?;
    let expression = context
        .symbolic_register(&output)?
        .ok_or("missing symbolic result")?;
    let source = if std::env::args().nth(1).as_deref() == Some("smt") {
        context.lift_to_smt(Some(&expression), false, true)?
    } else {
        context.lift_to_python(Some(&expression), true)?
    };
    print!("{source}");
    Ok(())
}
