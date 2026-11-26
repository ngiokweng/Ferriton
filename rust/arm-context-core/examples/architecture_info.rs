//! Discover ARM metadata at runtime and execute its raw NOP patch without bindings.
use ferriton_arm_context_core::{Architecture, ArmContext, ExecutionFault};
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
        let input = owner.register(if owner.gpr_size() == 8 { "x0" } else { "r0" })?;
        owner.write_register(&input, &37u32.into(), false)?;
        let mut patch = owner.nop_instruction()?;
        patch.set_address(0x1000);
        let width = patch.size();
        assert_eq!(
            owner.processing(&Rc::new(RefCell::new(patch)))?,
            ExecutionFault::NoFault
        );
        let pc = owner.register("pc")?;
        println!(
            "{architecture:?} thumb={thumb}: {} registers, {} parents; input={}, PC={} (+{width})",
            owner.all_registers()?.len(),
            owner.parent_registers()?.len(),
            owner.read_register(&input, false)?,
            owner.read_register(&pc, false)?
        );
    }
    Ok(())
}
