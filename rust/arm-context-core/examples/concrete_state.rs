//! Import physical input into an independent Context and run a complete ARM consumer.

use ferriton_arm_context_core::{Architecture, ArmContext};
use ferriton_ast_foundation_core::{Instruction, MemoryAccess};
use std::{cell::RefCell, rc::Rc};

fn main() -> Result<(), String> {
    let mut source = ArmContext::new();
    source.set_architecture(Architecture::Aarch64);
    let input = source.register("x0")?;
    let pointer = source.register("x3")?;
    source.write_register(&input, &37u32.into(), false)?;
    source.write_register(&pointer, &0x1000u32.into(), false)?;
    source.write_memory(&MemoryAccess::new(0x1000, 8)?, &5u32.into(), false)?;
    let mut destination = ArmContext::new();
    destination.set_architecture(Architecture::Aarch64);
    destination.set_concrete_state(&Rc::new(RefCell::new(source)))?;
    for (index, code) in [0xf9400061u32, 0x8b010002, 0xf9000462].iter().enumerate() {
        destination.processing(&Rc::new(RefCell::new(Instruction::at(
            0x4000 + index as u64 * 4,
            &code.to_le_bytes(),
        )?)))?;
    }
    println!(
        "Imported input 37 + memory 5 = {}",
        destination.read_memory(&MemoryAccess::new(0x1008, 8)?, false)?
    );
    Ok(())
}
