//! Resolve, load and call the original AArch64 strlen stub from Rust.

use ferriton_arm_context_core::{Architecture, ArmContext, ExecutionFault, stubs::aarch64::libc};
use ferriton_ast_foundation_core::Instruction;
use std::{cell::RefCell, rc::Rc};

fn main() -> Result<(), String> {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    ctx.write_memory_area(0x4000, libc::CODE, false)?;
    ctx.write_memory_area(0x20000, b"Ferriton\0", false)?;
    for (name, value) in [("x0", 0x20000u64), ("sp", 0x30000), ("x30", 0x1000)] {
        let register = ctx.register(name)?;
        ctx.write_register(&register, &value.into(), false)?;
    }
    let pc_register = ctx.register("pc")?;
    let result = ctx.register("x0")?;
    let mut pc = libc::symbol_address(0x4000, "strlen").ok_or("Missing strlen stub")?;
    for _ in 0..4096 {
        if pc == 0x1000 {
            let value = ctx.read_register(&result, false)?;
            if value != 8u32.into() {
                return Err("Incorrect strlen result".into());
            }
            println!(
                "AArch64 libc: bytes={} symbols={} strlen(Ferriton)={value}",
                libc::CODE.len(),
                libc::SYMBOLS.len()
            );
            return Ok(());
        }
        let bytes = ctx.read_memory_area(pc, 4, false)?;
        let instruction = Rc::new(RefCell::new(Instruction::at(pc, &bytes)?));
        if ctx.processing(&instruction)? != ExecutionFault::NoFault {
            return Err("Guest libc fault".into());
        }
        pc = ctx
            .read_register(&pc_register, false)?
            .iter_u64_digits()
            .next()
            .unwrap_or(0);
    }
    Err("Guest libc instruction budget exhausted".into())
}
