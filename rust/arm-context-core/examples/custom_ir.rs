//! Supply custom symbolic effects, then continue ordinary ARM execution.

use ferriton_arm_context_core::{Architecture, ArmContext, ExecutionFault};
use ferriton_ast_foundation_core::{AstContext, Instruction, MemoryAccess};
use ferriton_numeric_core::BinaryOp;
use std::{cell::RefCell, rc::Rc};

fn main() -> Result<(), String> {
    for (architecture, thumb) in [
        (Architecture::Aarch64, false),
        (Architecture::Arm32, false),
        (Architecture::Arm32, true),
    ] {
        let mut owner = ArmContext::new();
        owner.set_architecture(architecture);
        owner.set_thumb(thumb);
        let a64 = architecture == Architecture::Aarch64;
        let size = if a64 { 8 } else { 4 };
        let input = owner.register(if a64 { "x0" } else { "r0" })?;
        let output = owner.register(if a64 { "x1" } else { "r1" })?;
        let next = owner.register(if a64 { "x2" } else { "r2" })?;
        owner.write_register(&input, &37u32.into(), false)?;
        let variable = owner.symbolize_register(&input, "input".into())?;
        let pc = owner.register("pc")?;
        owner.write_register(&pc, &0x4000u32.into(), false)?;
        let instruction = Rc::new(RefCell::new(Instruction::default()));
        owner.ir_builder()?.pre_ir_init(&instruction)?;
        let ast = owner.ast_context();
        let source = owner.register_ast(&input)?;
        let five = AstContext::bitvector(&ast, 5u32.into(), size * 8)?;
        let sum = AstContext::binary(&ast, BinaryOp::Add, &source, &five)?;
        let register =
            owner.create_register_expression(&instruction, &sum, &output, "custom add".into())?;
        let memory = MemoryAccess::new(0x1000, size)?;
        let store =
            owner.create_memory_expression(&instruction, &sum, &memory, "custom store".into())?;
        owner.ir_builder()?.post_ir_init(&instruction)?;

        let code: u32 = if a64 {
            0x91000422
        } else if thumb {
            0x1c4a
        } else {
            0xe2812001
        };
        let bytes = code.to_le_bytes();
        let consumer = Rc::new(RefCell::new(Instruction::at(
            0x8000,
            &bytes[..if thumb { 2 } else { 4 }],
        )?));
        if owner.processing(&consumer)? != ExecutionFault::NoFault {
            return Err("Custom IR consumer fault".into());
        }
        let result = owner.read_register(&next, false)?;
        if result != 43u32.into() || owner.read_memory(&memory, false)? != 42u32.into() {
            return Err("Custom IR consumer produced the wrong result".into());
        }
        println!("{architecture:?} thumb={thumb} input=37 store=42 result={result}");
        drop((variable, register, store));
    }
    Ok(())
}
