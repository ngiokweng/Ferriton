//! Track a symbolized input through a binding-free ARM load, addition and store.

use ferriton_arm_context_core::{Architecture, ArmContext, ExecutionFault};
use ferriton_ast_foundation_core::{BasicBlock, Instruction, MemoryAccess};

fn main() -> Result<(), String> {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    for (name, value) in [("x10", 0x1000u32), ("x11", 0x1020), ("x1", 5)] {
        let register = ctx.register(name)?;
        ctx.write_register(&register, &value.into(), false)?;
    }
    let mut input = MemoryAccess::new(0x1000, 8)?;
    ctx.write_memory(&input, &37u32.into(), false)?;
    ctx.symbolize_memory(&mut input, "packet input".into())?;
    ctx.set_memory_taint(&input, true)?;
    let instructions = [0xf9400140u32, 0x8b010002, 0xf9000162]
        .into_iter()
        .map(|word| {
            let mut instruction = Instruction::default();
            instruction.set_opcode(&word.to_le_bytes())?;
            Ok(instruction)
        })
        .collect::<Result<Vec<_>, String>>()?;
    let mut block = BasicBlock::from_instructions(&instructions);
    if ctx.processing_block(&mut block, 0x4000)? != ExecutionFault::NoFault {
        return Err("program execution fault".into());
    }
    let output = MemoryAccess::new(0x1020, 8)?;
    println!(
        "result={}, output tainted={}, tainted expressions={}",
        ctx.read_memory(&output, false)?,
        ctx.is_memory_tainted(&output)?,
        ctx.tainted_symbolic_expressions()?.len()
    );
    Ok(())
}
