use ferriton_concrete_cpu_core::ConcreteCpu;
use num_bigint::BigUint;

fn main() -> Result<(), String> {
    let mut aarch64 = ConcreteCpu::new(64)?;
    let x0 = aarch64.register_id("x0")?;
    aarch64.write_register(x0, &BigUint::from(0x1234u32))?;
    let instruction = aarch64.decode(&[0x1f, 0x20, 0x03, 0xd5], 0x1000)?;
    assert_eq!(instruction.disassembly, "nop");
    assert!(instruction.operands.is_empty());

    let mut arm32 = ConcreteCpu::new(32)?;
    let n = arm32.register_id("n")?;
    let apsr = arm32.register_id("apsr")?;
    arm32.write_register(n, &BigUint::from(1u32))?;
    arm32.set_thumb(true);
    let decoded = arm32.decode(&[0x00, 0xbf], 0x2000)?;
    assert_eq!(decoded.disassembly, "nop");
    println!(
        "AArch64 x0=0x{:x}; ARM32 APSR=0x{:x}; Thumb={}",
        aarch64.read_register(x0)?,
        arm32.read_register(apsr)?,
        arm32.is_thumb()
    );
    Ok(())
}
