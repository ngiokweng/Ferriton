//! Load, execute, invalidate and patch a 96-byte image on each supported ARM target.

use ferriton_arm_context_core::{Architecture, ArmContext, ExecutionFault};
use std::{cell::RefCell, rc::Rc};

fn main() -> Result<(), String> {
    for (arch, thumb, first, second) in [
        (
            Architecture::Aarch64,
            false,
            0x91001401u32.to_le_bytes().to_vec(),
            0x91001801u32.to_le_bytes().to_vec(),
        ),
        (
            Architecture::Arm32,
            false,
            0xe2801005u32.to_le_bytes().to_vec(),
            0xe2801006u32.to_le_bytes().to_vec(),
        ),
        (
            Architecture::Arm32,
            true,
            0x1d41u16.to_le_bytes().to_vec(),
            0x1d81u16.to_le_bytes().to_vec(),
        ),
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
        for (pass, code) in [first, second].into_iter().enumerate() {
            let mut image = vec![0; 96];
            image[..code.len()].copy_from_slice(&code);
            owner.write_memory_area(0x4000, &image, false)?;
            if !owner.is_memory_area_defined(0x4000, image.len())? {
                return Err("Image is incomplete".into());
            }
            let decoded = owner.disassemble_memory(0x4000, 1)?;
            let decoded_count = decoded.len();
            let instruction = Rc::new(RefCell::new(
                decoded
                    .into_iter()
                    .next()
                    .ok_or("Missing image instruction")?,
            ));
            if owner.processing(&instruction)? != ExecutionFault::NoFault {
                return Err("Program fault".into());
            }
            let value = owner.read_register(&result, false)?;
            if value != (42u32 + pass as u32).into() {
                return Err("Incorrect patched program output".into());
            }
            owner.clear_memory_area(0x4000, image.len())?;
            if owner.is_memory_area_defined(0x4000, image.len())?
                || !owner.disassemble_memory(0x4000, 1)?.is_empty()
            {
                return Err("Image was not invalidated".into());
            }
            println!(
                "{arch:?} thumb={thumb} pass={pass} result={value} decoded={} cleared=true",
                decoded_count
            );
        }
    }
    Ok(())
}
