//! Inject an arithmetic expression into ARM state and execute a binding-free load/add/store.

use ferriton_arm_context_core::{Architecture, ArmContext, ExecutionFault};
use ferriton_ast_foundation_core::{AstContext, BasicBlock, Instruction, MemoryAccess};
use ferriton_numeric_core::BinaryOp;

fn main() -> Result<(), String> {
    let mut owner = ArmContext::new();
    owner.set_architecture(Architecture::Aarch64);
    let input = owner.new_symbolic_variable(64, "input".into())?;
    let ast = owner.ast_context();
    let variable = AstContext::variable(&ast, input.clone())?;
    owner.set_concrete_variable_value(&input, 37u32.into())?;
    let five = AstContext::bitvector(&ast, 5u32.into(), 64)?;
    let sum = AstContext::binary(&ast, BinaryOp::Add, &variable, &five)?;
    let expression = owner.new_expression(Some(&sum), "input + 5".into())?;
    let register = owner.register("x0")?;
    owner.assign_register_expression(&expression, &register)?;
    owner.assign_memory_expression(&expression, &MemoryAccess::new(0x1000, 8)?)?;
    let base = owner.register("x10")?;
    owner.write_register(&base, &0x1000u32.into(), false)?;
    let instructions = [0xf9400141u32, 0x8b010002, 0xf9000542]
        .into_iter()
        .map(|word| {
            let mut instruction = Instruction::default();
            instruction.set_opcode(&word.to_le_bytes())?;
            Ok(instruction)
        })
        .collect::<Result<Vec<_>, String>>()?;
    let mut block = BasicBlock::from_instructions(&instructions);
    if owner.processing_block(&mut block, 0x4000)? != ExecutionFault::NoFault {
        return Err("program execution fault".into());
    }
    println!(
        "{}",
        owner.read_memory(&MemoryAccess::new(0x1008, 8)?, false)?
    );
    Ok(())
}
