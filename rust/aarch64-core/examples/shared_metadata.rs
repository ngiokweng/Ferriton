use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::{BitsVector, Immediate, Register, RegisterId};
use ferriton_arm32_core::Arm32Cpu;

fn main() -> Result<(), String> {
    let a64 = Aarch64Cpu::new();
    let arm = Arm32Cpu::new();
    for register in a64.all_registers() {
        Register::from_cpu(&a64, RegisterId(register.id()))?;
    }
    for register in arm.all_registers() {
        Register::from_cpu(&arm, RegisterId(register.id()))?;
    }
    let x0 = Register::from_cpu(&a64, RegisterId(a64.register("x0")?.id()))?;
    let r0 = Register::from_cpu(&arm, RegisterId(arm.register("r0")?.id()))?;
    println!(
        "AArch64: {} registers, {}; ARM32: {} registers, {}; {}; {}",
        a64.all_registers().len(),
        x0,
        arm.all_registers().len(),
        r0,
        BitsVector::new(511, 0)?,
        Immediate::new(256, 0)?
    );
    Ok(())
}
