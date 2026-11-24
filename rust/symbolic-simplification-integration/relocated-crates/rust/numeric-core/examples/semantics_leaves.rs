use ferriton_architecture_values_core::{BitsVector, Register};
use ferriton_concrete_cpu_core::ConcreteCpu;
use ferriton_modes_core::{Mode, Modes};
use ferriton_numeric_core::{BinaryOp, BitVector};
use ferriton_symbolic_variable_core::{SymbolicVariable, VariableKind};
use std::io::{self, BufRead};

#[path = "../tests/support/mod.rs"]
mod support;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().nth(1).as_deref() == Some("--replay") {
        for line in io::stdin().lock().lines() {
            let request: serde_json::Value = serde_json::from_str(&line?)?;
            println!("{}", support::replay(&request));
        }
        return Ok(());
    }
    let mut cpu = ConcreteCpu::new(64)?;
    let id = cpu.register_id("x0")?;
    let value = BitVector::new(255u32.into(), 8)?
        .binary(BinaryOp::Add, &BitVector::new(1u32.into(), 8)?)?;
    cpu.write_register(id, value.value())?;
    let metadata: Register = cpu.register(id)?;
    let mut arm32 = ConcreteCpu::new(32)?;
    let range = BitsVector::new(511, 0)?;
    let mut modes = Modes::new();
    modes.clear_modes();
    let variable = SymbolicVariable::new(
        VariableKind::Register,
        u64::from(id.0),
        7,
        64,
        "input".into(),
    )?;
    println!(
        "AArch64 {}={}; ARM32 r0={}; {}; PC tracking={}; {}",
        metadata.get_name(),
        cpu.read_register(id)?,
        arm32.read_register(arm32.register_id("r0")?)?,
        range,
        modes.is_mode_enabled(Mode::PcTrackingSymbolic),
        variable
    );
    Ok(())
}
