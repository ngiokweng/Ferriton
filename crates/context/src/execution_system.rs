//! Native AArch64 address, system, fault and pointer-authenticated control semantics.

use super::*;

#[path = "execution_aarch64_pauth.rs"]
mod pauth;

fn sequential_hint(kind: u32) -> bool {
    ferriton_aarch64_core::aarch64_instructions()
        .iter()
        .find(|i| i.id == kind)
        .is_some_and(|i| {
            matches!(
                i.mnemonic,
                "bti"
                    | "dgh"
                    | "esb"
                    | "psb"
                    | "sb"
                    | "tsb"
                    | "csdb"
                    | "ssbb"
                    | "pssbb"
                    | "clrbhb"
                    | "wfe"
                    | "wfi"
                    | "wfet"
                    | "wfit"
                    | "cfp"
                    | "cpp"
                    | "dvp"
            )
        })
}

/// Return whether native `kind` publishes its own authenticated branch target.
pub(super) fn branches(kind: u32) -> bool {
    matches!(kind, 23..=26 | 28..=31 | 0x1_02de | 0x1_02df)
}

/// Return whether native `kind` belongs to the system/control capability.
pub(super) fn supports(kind: u32) -> bool {
    branches(kind)
        || pauth::supports(kind)
        || sequential_hint(kind)
        || matches!(
            kind,
            8 | 9 | 32 | 38 | 66 | 68 | 146 | 150 | 209 | 210 | 236 | 237 | 377 | 459
                ..=463 | 486 | 489
        )
}

impl ArmContext {
    /// Validate supported prepared shapes before clearing their previous effects.
    pub(super) fn validate_system_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        if pauth::supports(kind) {
            return self.validate_aarch64_pauth_operands(live, kind);
        }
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
                kind if sequential_hint(kind) => ops.iter().all(|o| {
                    o.kind() == OperandType::Immediate
                        || o.kind() == OperandType::Register && o.bit_size() == 64
                }),
                8 | 9 => ops.len() == 2 && reg(0) && immediate(1) && ops[1].bit_size() == 64,
                210 if ops.len() == 2 && reg(0) && immediate(1) => {
                    let name = ops[0].register().get_name();
                    let limit = if name == "daif" { 16 } else { 2 };
                    matches!(name.as_str(), "spsel" | "daif" | "pan" | "uao" | "dit")
                        && ops[1].immediate().get_value() < limit
                }
                210 => {
                    ops.len() == 2
                        && reg(0)
                        && reg(1)
                        && !matches!(
                            ops[0].register().get_name().as_str(),
                            "gmid_el1" | "dczid_el0"
                        )
                }
                209 | 23 | 25 | 28 | 30 => ops.len() == 2 && reg(0) && reg(1),
                24 | 26 | 29 | 31 => ops.len() == 1 && reg(0),
                32 | 377 => ops.len() == 1 && immediate(0),
                38 | 146 => ops.is_empty() || (ops.len() == 1 && immediate(0)),
                459..=463 => ops.is_empty(),
                486 | 489 => {
                    matches!(ops.len(), 1 | 2)
                        && immediate(0)
                        && if kind == 486 {
                            matches!(ops[0].immediate().get_value(), 207 | 208) && ops.len() == 1
                                || ops[0].immediate().get_value() == 209 && ops.len() == 2 && reg(1)
                        } else {
                            (1..=164).contains(&ops[0].immediate().get_value())
                                && (ops.len() == 1 || reg(1))
                        }
                }
                0x1_02de | 0x1_02df => ops.is_empty(),
                236 | 237 => {
                    ops.len() == 2
                        && immediate(0)
                        && matches!(ops[1].kind(), OperandType::Memory | OperandType::Immediate)
                }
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
            kind if pauth::supports(kind) => self.aarch64_pauth_live(live, kind),
            486 | 489 => {
                // There are no caches or translation caches in this sequential
                // image. Retain address dependencies without inventing a load.
                if live.edit(|i| i.operands().len())? == 2 {
                    self.input_at(live, 1)?;
                }
                Ok(())
            }
            kind if sequential_hint(kind) => {
                // Ordering, speculation, trace buffers and wake-up timing have no
                // data effects in this image. In particular, waits cannot block
                // the host during replay of an already observed execution.
                for index in 0..live.edit(|i| i.operands().len())? {
                    if Self::operand_live(live, index)?.kind() == OperandType::Register {
                        self.input_at(live, index)?;
                    }
                }
                Ok(())
            }
            210 if Self::operand_live(live, 1)?.kind() == OperandType::Immediate => {
                self.pstate_immediate_live(live)
            }
            38 => {
                if let cpu::Cpu::Aarch64(cpu) = &mut self.state_mut()?.cpu {
                    cpu.clear_exclusive_tags();
                }
                Ok(())
            }
            kind if branches(kind) => self.branch_register_live(live, kind),
            8 | 9 | 209 | 210 => {
                let dst = Self::operand_live(live, 0)?;
                let mut node = self.input_at(live, 1)?;
                let src = Self::operand_live(live, 1)?;
                let set_clear = if kind == 210 {
                    match dst.register().get_name().as_str() {
                        "pmcntenset_el0" | "pmintenset_el1" | "pmovsset_el0"
                        | "amcntenset0_el0" | "amcntenset1_el0" => Some(true),
                        "pmcntenclr_el0" | "pmintenclr_el1" | "pmovsclr_el0"
                        | "amcntenclr0_el0" | "amcntenclr1_el0" => Some(false),
                        _ => None,
                    }
                } else {
                    None
                };
                if let Some(set) = set_clear {
                    // Both views read the same owner. Zero bits preserve its AST and
                    // taint rather than replacing the bank with the MSR operand.
                    let current = self.input_live(live, &mut dst.clone())?;
                    node = AstContext::binary(
                        &self.ast,
                        if set { BinaryOp::Or } else { BinaryOp::And },
                        &current,
                        &if set {
                            node
                        } else {
                            AstContext::unary(&self.ast, UnaryOp::Not, &node)?
                        },
                    )?;
                }
                let system_mask = match if kind == 209 {
                    src.register().get_name()
                } else if kind == 210 {
                    dst.register().get_name()
                } else {
                    String::new()
                }
                .as_str()
                {
                    "gcr_el1" => Some(0x1ffffu64),
                    "rgsr_el1" => Some(0xffff0fu64),
                    "gmid_el1" => Some(0xfu64),
                    "accdata_el1" => Some(0xffff_ffffu64),
                    "dczid_el0" => Some(0x1fu64),
                    _ => None,
                };
                let node = if let Some(mask) = system_mask {
                    AstContext::binary(
                        &self.ast,
                        BinaryOp::And,
                        &node,
                        &AstContext::bitvector(&self.ast, mask.into(), 64)?,
                    )?
                } else {
                    node
                };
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
                    self.transfer_taint(&dst, &src, set_clear.is_some())?
                };
                expression.set_tainted(tainted);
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

    fn pstate_immediate_live(&mut self, live: &mut LiveInstruction<'_>) -> Result<(), String> {
        let dst = Self::operand_live(live, 0)?;
        let immediate = self.input_at(live, 1)?;
        let value = if dst.register().get_name() == "daif" {
            let current = self.input_live(live, &mut dst.clone())?;
            let shift = AstContext::bitvector(&self.ast, 6u32.into(), 64)?;
            let mask = AstContext::binary(&self.ast, BinaryOp::Shl, &immediate, &shift)?;
            let clear = live.edit(|i| i.disassembly().to_ascii_lowercase().contains("daifclr"))?;
            AstContext::binary(
                &self.ast,
                if clear { BinaryOp::And } else { BinaryOp::Or },
                &current,
                &if clear {
                    AstContext::unary(&self.ast, UnaryOp::Not, &mask)?
                } else {
                    mask
                },
            )?
        } else if matches!(dst.register().get_name().as_str(), "pan" | "uao" | "dit") {
            let bit = match dst.register().get_name().as_str() {
                "pan" => 22u32,
                "uao" => 23,
                _ => 24,
            };
            AstContext::binary(
                &self.ast,
                BinaryOp::Shl,
                &immediate,
                &AstContext::bitvector(&self.ast, bit.into(), 64)?,
            )?
        } else {
            immediate
        };
        let tainted = dst.register().get_name() == "daif" && self.state()?.taint.is_tainted(&dst);
        let expression = self.expression_live(live, &value, &dst, "Write PSTATE field")?;
        expression.set_tainted(self.set_register_taint(dst.register(), tainted)?);
        Ok(())
    }
}
