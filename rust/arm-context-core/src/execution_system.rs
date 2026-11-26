//! Native AArch64 address, system, fault and pointer-authenticated control semantics.

use super::*;

/// Return whether native `kind` publishes its own authenticated branch target.
pub(super) fn branches(kind: u32) -> bool {
    matches!(kind, 23..=26 | 28..=31)
}

/// Return whether native `kind` belongs to the system/control capability.
pub(super) fn supports(kind: u32) -> bool {
    branches(kind)
        || matches!(
            kind,
            8 | 9 | 32 | 66 | 68 | 150 | 209 | 210 | 223 | 227 | 231 | 232 | 377
        )
}

impl ArmContext {
    /// Validate supported prepared shapes before clearing their previous effects.
    pub(super) fn validate_system_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let valid = live.edit(|instruction| {
            let ops = instruction.operands();
            let reg = |index: usize| {
                ops.get(index).is_some_and(|operand| {
                    operand.kind() == OperandType::Register
                        && operand.bit_size() == 64
                        && self.state().is_ok_and(|state| {
                            state.cpu.get_register(operand.register().get_id()).is_ok()
                        })
                })
            };
            let immediate = |index: usize| {
                ops.get(index)
                    .is_some_and(|operand| operand.kind() == OperandType::Immediate)
            };
            match kind {
                8 | 9 => ops.len() == 2 && reg(0) && immediate(1) && ops[1].bit_size() == 64,
                209 | 210 | 223 | 227 | 23 | 25 | 28 | 30 => ops.len() == 2 && reg(0) && reg(1),
                24 | 26 | 29 | 31 | 231 | 232 => ops.len() == 1 && reg(0),
                32 | 377 => ops.len() == 1 && immediate(0),
                // Barrier operands are decoder metadata; the native handler never reads them.
                66 | 68 | 150 => true,
                _ => false,
            }
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    /// Execute native `kind` on `live`, retaining completed stages on callback errors.
    pub(super) fn system_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        match kind {
            kind if branches(kind) => self.branch_register_live(live, kind),
            8 | 9 | 209 | 210 => {
                let dst = Self::operand_live(live, 0)?;
                let node = self.input_at(live, 1)?;
                let src = Self::operand_live(live, 1)?;
                let mnemonic = match kind {
                    8 => "ADR",
                    9 => "ADRP",
                    209 => "MRS",
                    _ => "MSR",
                };
                let expression =
                    self.expression_live(live, &node, &dst, &format!("{mnemonic} operation"))?;
                let tainted = if matches!(kind, 8 | 9) {
                    // Decode has resolved the address. Native keeps PC taint, not its AST.
                    let pc = OperandWrapper::from_register(&self.register("pc")?);
                    let state = self.state_mut()?;
                    let tainted = state.taint.is_tainted(&src) | state.taint.is_tainted(&pc);
                    state.taint.set_taint(&dst, tainted)
                } else {
                    self.transfer_taint(&dst, &src, false)?
                };
                expression.set_tainted(tainted);
                Ok(())
            }
            223 | 227 => {
                // Native links only the diversifier; it deliberately leaves the pointer alone.
                self.input_at(live, 1)?;
                Ok(())
            }
            377 => {
                self.input_at(live, 0)?;
                Ok(())
            }
            32 => {
                self.state_mut()?.aarch64_fault = ExecutionFault::Breakpoint;
                Ok(())
            }
            _ => Ok(()),
        }
    }
}
