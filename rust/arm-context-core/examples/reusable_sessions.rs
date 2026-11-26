//! Reuse an ARM CPU across independent symbolic analysis sessions.

use ferriton_arm_context_core::{Architecture, ArmContext};
use ferriton_ast_foundation_core::Instruction;
use std::{cell::RefCell, rc::Rc};

fn main() -> Result<(), String> {
    for (arch, thumb, code) in [
        (
            Architecture::Aarch64,
            false,
            0x91001401u32.to_le_bytes().to_vec(),
        ),
        (
            Architecture::Arm32,
            false,
            0xe2801005u32.to_le_bytes().to_vec(),
        ),
        (Architecture::Arm32, true, 0x1d41u16.to_le_bytes().to_vec()),
    ] {
        let mut owner = ArmContext::new();
        owner.set_architecture(arch);
        owner.set_thumb(thumb);
        let source = owner.register(if arch == Architecture::Aarch64 {
            "x0"
        } else {
            "r0"
        })?;
        let result = owner.register(if arch == Architecture::Aarch64 {
            "x1"
        } else {
            "r1"
        })?;
        owner.write_register(&source, &37u32.into(), false)?;
        for session in 0..2 {
            owner.remove_engines();
            owner.init_engines()?;
            let variable = owner.symbolize_register(&source, format!("session_{session}"))?;
            let instruction = Rc::new(RefCell::new(Instruction::at(0x4000, &code)?));
            owner.processing(&instruction)?;
            println!(
                "{arch:?} thumb={thumb} session={session} variable={} result={}",
                variable.borrow().get_id(),
                owner.read_register(&result, false)?
            );
        }
    }
    Ok(())
}
