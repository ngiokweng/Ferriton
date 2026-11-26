//! Reevaluate a retained symbolic ARM result through the public Rust Context.

use ferriton_arm_context_core::{Architecture, ArmContext};
use ferriton_ast_foundation_core::{Instruction, MemoryAccess};
use std::{cell::RefCell, rc::Rc};

fn main() -> Result<(), String> {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    let source = ctx.register("x0")?;
    ctx.write_register(&source, &37u32.into(), false)?;
    let input = ctx.symbolize_register(&source, "input".into())?;
    let mut instruction = Instruction::default();
    instruction.set_opcode(&0x91001402u32.to_le_bytes())?; // ADD x2,x0,#5
    let instruction = Rc::new(RefCell::new(instruction));
    ctx.processing(&instruction)?;
    let result = ctx.register("x2")?;
    for value in [37u32, 1, 100] {
        ctx.set_concrete_variable_value(&input, value.into())?;
        println!(
            "input={value}, symbolic result={}, physical result={}",
            ctx.symbolic_register_value(&result)?,
            ctx.read_register(&result, false)?
        );
    }
    let expression = ctx
        .symbolic_register(&result)?
        .ok_or("missing symbolic result")?;
    println!(
        "SSA dependencies={}",
        ctx.slice_expressions(Some(&expression))?.len()
    );
    // Replaying inputs reevaluates retained graphs; physical output commits stay explicit.
    let value = ctx.symbolic_register_value(&result)?;
    ctx.write_memory(&MemoryAccess::new(0x1000, 8)?, &value, false)?;
    Ok(())
}
