use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_arm32_core::Arm32Cpu;
use num_bigint::BigUint;

fn main() -> Result<(), String> {
    let mut aarch64 = Aarch64Cpu::new();
    let mut arm32 = Arm32Cpu::new();
    aarch64.set_concrete_register_value(aarch64.register("x0")?, &BigUint::from(64u32))?;
    arm32.set_concrete_register_value(arm32.register("r0")?, &BigUint::from(32u32))?;

    let a64 = aarch64.disassemble(&[0x1f, 0x20, 0x03, 0xd5], Some(0x1000))?;
    let arm = arm32.disassemble(&[0x00, 0xf0, 0x20, 0xe3], Some(0x1000))?;
    arm32.set_thumb(true);
    let thumb = arm32.disassemble(&[0x00, 0xbf], Some(0x1004))?;

    println!(
        "AArch64 x0={}: {}; ARM32 r0={}: {}; Thumb: {}",
        aarch64.get_concrete_register_value(aarch64.register("x0")?),
        a64["disassembly"].as_str().ok_or("missing AArch64 text")?,
        arm32.get_concrete_register_value(arm32.register("r0")?),
        arm["disassembly"].as_str().ok_or("missing ARM text")?,
        thumb["disassembly"].as_str().ok_or("missing Thumb text")?,
    );
    Ok(())
}
