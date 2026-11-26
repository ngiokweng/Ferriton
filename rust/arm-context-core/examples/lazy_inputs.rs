//! Hydrate external read events, then execute a load/add/store on every ARM target.

use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackId, CallbackKind, ExecutionFault,
};
use ferriton_ast_foundation_core::{Instruction, MemoryAccess};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

fn main() -> Result<(), String> {
    for (architecture, thumb) in [
        (Architecture::Aarch64, false),
        (Architecture::Arm32, false),
        (Architecture::Arm32, true),
    ] {
        let mut owner = ArmContext::new();
        owner.set_architecture(architecture);
        owner.set_thumb(thumb);
        let aarch64 = architecture == Architecture::Aarch64;
        let input = owner.register(if aarch64 { "x0" } else { "r0" })?;
        let base = owner.register(if aarch64 { "x3" } else { "r3" })?;
        let size = if aarch64 { 8 } else { 4 };
        owner.write_register(&base, &0x1000u32.into(), false)?;

        // A trace reader can request the same hydration hooks before CPU execution.
        let input_id = input.get_id();
        let register_loaded = Cell::new(false);
        owner.on_register_read(CallbackId(1), move |scope, register| {
            if register.get_id() == input_id && !register_loaded.replace(true) {
                scope.write_register(register, &37u32.into(), false)?;
            }
            Ok(())
        });
        let memory_loaded = Cell::new(false);
        owner.on_memory_read(CallbackId(2), move |scope, memory| {
            if memory.address() == 0x1000 && !memory_loaded.replace(true) {
                scope.write_memory(memory, &5u32.into(), false)?;
            }
            Ok(())
        });
        let mut input_memory = MemoryAccess::new(0x1000, size)?;
        owner.process_register_callbacks(CallbackKind::RegisterRead, &input)?;
        owner.process_memory_callbacks(CallbackKind::MemoryRead, &mut input_memory)?;

        let instructions: [u32; 3] = if aarch64 {
            [0xf9400061, 0x8b010002, 0xf9000462]
        } else if thumb {
            [0x6819, 0x1842, 0x605a]
        } else {
            [0xe5931000, 0xe0802001, 0xe5832004]
        };
        let width = if thumb { 2 } else { 4 };
        for (index, code) in instructions.into_iter().enumerate() {
            let bytes = code.to_le_bytes();
            let instruction = Rc::new(RefCell::new(Instruction::at(
                0x4000 + (index * width) as u64,
                &bytes[..width],
            )?));
            if owner.processing(&instruction)? != ExecutionFault::NoFault {
                return Err("Program fault".into());
            }
        }
        let result =
            owner.read_memory(&MemoryAccess::new(0x1000 + u64::from(size), size)?, false)?;
        if result != 42u32.into() {
            return Err("Incorrect program result".into());
        }
        println!("{architecture:?} thumb={thumb} external-input=37 memory=5 result={result}");
    }
    Ok(())
}
