//! Execute ARM producers, synthesize their symbolic value and continue with ordinary instructions.

use ferriton_arm_context_core::{Architecture, ArmContext, ExecutionFault};
use ferriton_ast_foundation_core::{AstContext, Instruction, print_node};
use std::{cell::RefCell, rc::Rc};

fn main() -> Result<(), String> {
    for (architecture, thumb, codes) in [
        (
            Architecture::Aarch64,
            false,
            [0x2a2003e1u32, 0x11000421, 0x11000443],
        ),
        (
            Architecture::Arm32,
            false,
            [0xe1e01000, 0xe2811001, 0xe2823001],
        ),
        (Architecture::Arm32, true, [0x43c1, 0x1c49, 0x1c53]),
    ] {
        let mut ctx = ArmContext::new();
        ctx.set_architecture(architecture);
        ctx.set_thumb(thumb);
        let a64 = architecture == Architecture::Aarch64;
        let source = ctx.register(if a64 { "w0" } else { "r0" })?;
        let output = ctx.register(if a64 { "w1" } else { "r1" })?;
        ctx.write_register(&source, &37u8.into(), false)?;
        let variable = ctx.symbolize_register(&source, "input".into())?;
        for (index, code) in codes[..2].iter().enumerate() {
            let bytes = code.to_le_bytes();
            let instruction = Rc::new(RefCell::new(Instruction::at(
                0x4000 + index as u64 * if thumb { 2 } else { 4 },
                &bytes[..if thumb { 2 } else { 4 }],
            )?));
            if ctx.processing(&instruction)? != ExecutionFault::NoFault {
                return Err("Synthesis producer fault".into());
            }
        }
        let input = ctx.register_ast(&output)?;
        let result = ctx.synthesize(&input, false, true, false)?;
        let synthesized = result.output().ok_or("Synthesis found no candidate")?;
        let assigned = if a64 {
            AstContext::zx(&ctx.ast_context(), 32, &synthesized)?
        } else {
            synthesized.clone()
        };
        let expression = ctx.new_expression(Some(&assigned), "synthesized value".into())?;
        let destination = ctx.register(if a64 { "x2" } else { "r2" })?;
        ctx.assign_register_expression(&expression, &destination)?;
        let bytes = codes[2].to_le_bytes();
        let instruction = Rc::new(RefCell::new(Instruction::at(
            0x5000,
            &bytes[..if thumb { 2 } else { 4 }],
        )?));
        if ctx.processing(&instruction)? != ExecutionFault::NoFault {
            return Err("Synthesis consumer fault".into());
        }
        let consumer = ctx.register(if a64 { "w3" } else { "r3" })?;
        if ctx.read_register(&consumer, false)? != 37u32.wrapping_neg().wrapping_add(1).into() {
            return Err("Unexpected consumer value".into());
        }
        println!(
            "{architecture:?} thumb={thumb}: {} -> {} -> {}",
            print_node(&input)?,
            print_node(&synthesized)?,
            ctx.read_register(&consumer, false)?
        );
        drop(variable);
    }
    Ok(())
}
