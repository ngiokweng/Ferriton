//! Run the same concrete computation through all three ARM execution modes.
use ferriton::{Architecture, ArmContext, ExecutionFault, Instruction};
use std::{cell::RefCell, rc::Rc};

fn main() -> Result<(), String> {
    for (architecture, thumb, opcode, input, output) in [
        (
            Architecture::Aarch64,
            false,
            &0x91000401u32.to_le_bytes()[..],
            "x0",
            "x1",
        ),
        (
            Architecture::Arm32,
            false,
            &0xe2801001u32.to_le_bytes()[..],
            "r0",
            "r1",
        ),
        (
            Architecture::Arm32,
            true,
            &0x1c41u16.to_le_bytes()[..],
            "r0",
            "r1",
        ),
    ] {
        let mut context = ArmContext::new();
        context.set_architecture(architecture);
        context.set_thumb(thumb);
        let source = context.register(input)?;
        let destination = context.register(output)?;
        context.write_register(&source, &41u32.into(), false)?;
        let instruction = Rc::new(RefCell::new(Instruction::at(0x1000, opcode)?));
        if context.processing(&instruction)? != ExecutionFault::NoFault {
            return Err("ARM computation faulted".into());
        }
        let actual = context.read_register(&destination, false)?;
        if actual != 42u32.into() {
            return Err(format!("ARM computation returned {actual}, expected 42"));
        }
        println!("{architecture:?} thumb={thumb}: 41 + 1 = {actual}");
    }
    Ok(())
}
