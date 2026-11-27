//! Native ARM32 narrow, paired and exclusive memory effects with conditional publication.

use super::*;

/// Return whether `kind` belongs to the characterized packet-memory capability.
pub(super) fn supports(kind: u32) -> bool {
    matches!(kind, 62..=64 | 68 | 70 | 72 | 205..=207 | 211)
}

fn mnemonic(kind: u32) -> &'static str {
    match kind {
        62 => "LDRB",
        63 => "LDRD",
        64 => "LDREX",
        68 => "LDRH",
        70 => "LDRSB",
        72 => "LDRSH",
        205 => "STRB",
        206 => "STRD",
        207 => "STREX",
        211 => "STRH",
        _ => "",
    }
}

impl ArmContext {
    /// Validate `kind`'s decoded operand widths and positions before changing live effects.
    pub(super) fn validate_arm32_memory_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let valid = live.edit(|i| {
            let ops = i.operands();
            let reg = |n: usize| {
                ops.get(n).is_some_and(|o| {
                    o.kind() == OperandType::Register
                        && o.bit_size() == 32
                        && self
                            .state()
                            .and_then(|s| s.cpu.get_register(o.register().get_id()))
                            .is_ok()
                })
            };
            let memory_index = usize::from(matches!(kind, 63 | 206 | 207)) + 1;
            let width = match kind {
                62 | 70 | 205 => 8,
                68 | 72 | 211 => 16,
                _ => 32,
            };
            let memory = ops
                .get(memory_index)
                .is_some_and(|o| o.kind() == OperandType::Memory && o.bit_size() == width);
            let offset = ops.get(memory_index + 1).is_none_or(|o| {
                (o.kind() == OperandType::Immediate && o.bit_size() <= 32 && o.bit_size() > 0)
                    || (o.kind() == OperandType::Register
                        && reg(memory_index + 1)
                        && !matches!(kind, 63 | 64 | 205 | 207))
            });
            memory
                && reg(0)
                && (memory_index == 1 || reg(1))
                && offset
                && if matches!(kind, 64 | 207) {
                    ops.len() == memory_index + 1
                } else {
                    matches!(ops.len(), n if n == memory_index + 1 || n == memory_index + 2)
                }
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    /// Execute `kind`, keeping native staging and completed effects when a callback fails.
    pub(super) fn arm32_packet_memory(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        match kind {
            63 | 206 => self.arm32_pair_memory(live, kind),
            207 => self.arm32_exclusive_store(live),
            _ => self.arm32_narrow_memory(live, kind),
        }
    }

    fn arm32_narrow_memory(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let load = kind < 200;
        let source_index = usize::from(load);
        let dst_index = usize::from(!load);
        let source = if kind == 64 || !load {
            self.arm32_source_at(live, source_index)?
        } else {
            self.input_at(live, source_index)?
        };
        let dst = Self::operand_live(live, dst_index)?;
        let value = if kind == 64 {
            source
        } else if load {
            let extra = dst
                .bit_size()
                .checked_sub(source.bitvector_size())
                .ok_or(OPERANDS)?;
            if matches!(kind, 70 | 72) {
                AstContext::sx(&self.ast, extra, &source)?
            } else {
                AstContext::zx(&self.ast, extra, &source)?
            }
        } else {
            AstContext::extract(&self.ast, dst.bit_size() - 1, 0, &source)?
        };
        let node = self.arm32_conditional(live, &dst, &value)?;
        let dst = Self::operand_live(live, dst_index)?;
        let comment = if kind == 64 {
            "LDREX operation".into()
        } else {
            format!(
                "{} operation - {} access",
                mnemonic(kind),
                if load { "LOAD" } else { "STORE" }
            )
        };
        let expression = self.expression_live(live, &node, &dst, &comment)?;
        let condition = self.arm32_condition(live)?;
        let tainted = self
            .state()?
            .taint
            .is_tainted(&Self::operand_live(live, source_index)?);
        self.arm32_spread(live, &condition, &expression, &dst, tainted)?;
        if kind == 64 {
            // The native tag update is unconditional, including a false ARM predicate.
            self.state_mut()?
                .cpu
                .set_memory_exclusive_tag(Self::operand_live(live, 1)?.memory(), true);
        } else {
            self.arm32_memory_writeback(live, kind, 1, &condition)?;
        }
        if condition.evaluate() != BigUint::default() {
            live.edit(|i| i.set_condition_taken(true))?;
            if load {
                self.arm32_update_state(&dst, &value)?;
            }
        }
        if load {
            self.arm32_finish(live, &condition, &dst)
        } else {
            self.execution_pc(live)
        }
    }

    fn arm32_memory_writeback(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
        index: usize,
        condition: &NodeHandle,
    ) -> Result<(), String> {
        let count = live.edit(|i| i.operands().len())?;
        let post = count == index + 2;
        if !post && !live.edit(|i| i.is_write_back())? {
            return Ok(());
        }
        // Read the base after the transfer; destination publication and callbacks may change it.
        let memory = Self::operand_live(live, index)?;
        let base = OperandWrapper::from_register(memory.memory().base());
        let old = self.input_live(live, &mut base.clone())?;
        let value = if post {
            let offset = Self::operand_live(live, index + 1)?;
            let value = self.input_at(live, index + 1)?;
            let (value, subtract) = if offset.kind() == OperandType::Immediate {
                (
                    AstContext::sx(&self.ast, 32 - offset.bit_size(), &value)?,
                    offset.immediate().properties().is_subtracted(),
                )
            } else {
                (value, offset.register().properties().is_subtracted())
            };
            AstContext::binary(
                &self.ast,
                if subtract {
                    BinaryOp::Sub
                } else {
                    BinaryOp::Add
                },
                &old,
                &value,
            )?
        } else {
            memory.memory().lea().ok_or(OPERANDS)?
        };
        let node = AstContext::ite(&self.ast, condition, &value, &old)?;
        // Both signed-load handlers carry this native copy/paste comment on pre-index writes.
        let name = if !post && matches!(kind, 70 | 72) {
            "LDRB"
        } else {
            mnemonic(kind)
        };
        let phase = if kind >= 200 {
            "Base"
        } else if post {
            "Post-indexed base"
        } else {
            "Pre-indexed base"
        };
        let expression = self.expression_live(
            live,
            &node,
            &base,
            &format!("{name} operation - {phase} register computation"),
        )?;
        // Taint is observed after publication, which can reenter and update the base.
        let mut tainted = self.state()?.taint.is_tainted(&base);
        if matches!(kind, 206 | 211) && post {
            let offset = Self::operand_live(live, index + 1)?;
            if offset.kind() == OperandType::Register {
                tainted |= self.state()?.taint.is_tainted(&offset);
            }
        }
        self.arm32_spread(live, condition, &expression, &base, tainted)
    }

    fn arm32_pair_memory(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let load = kind == 63;
        let base = Self::operand_live(live, 2)?;
        let address = base.memory().address();
        let first = OperandWrapper::from_memory(&MemoryAccess::new(address, 4)?);
        let second = OperandWrapper::from_memory(&MemoryAccess::new(address.wrapping_add(4), 4)?);
        if load {
            // Native captures both old destinations before publishing either new register.
            let a = self.input_live(live, &mut first.clone())?;
            let old_a = self.arm32_source_at(live, 0)?;
            let b = self.input_live(live, &mut second.clone())?;
            let old_b = self.arm32_source_at(live, 1)?;
            let condition = self.arm32_condition(live)?;
            let dst_a = Self::operand_live(live, 0)?;
            let dst_b = Self::operand_live(live, 1)?;
            let node_a = AstContext::ite(&self.ast, &condition, &a, &old_a)?;
            let node_b = AstContext::ite(&self.ast, &condition, &b, &old_b)?;
            let expr_a =
                self.expression_live(live, &node_a, &dst_a, "LDRD operation - LOAD access")?;
            let expr_b =
                self.expression_live(live, &node_b, &dst_b, "LDRD operation - LOAD access")?;
            let taint =
                self.state()?.taint.is_tainted(&base) | self.state()?.taint.is_tainted(&first);
            self.arm32_spread(live, &condition, &expr_a, &dst_a, taint)?;
            let taint =
                self.state()?.taint.is_tainted(&base) | self.state()?.taint.is_tainted(&second);
            self.arm32_spread(live, &condition, &expr_b, &dst_b, taint)?;
            self.arm32_memory_writeback(live, kind, 2, &condition)?;
            if condition.evaluate() != BigUint::default() {
                live.edit(|i| i.set_condition_taken(true))?;
                self.arm32_update_state(&dst_a, &a)?;
                // Preserve the native second-destination call's use of old_a.
                self.arm32_update_state(&dst_b, &old_a)?;
            }
            self.arm32_pair_finish(live, &condition, &dst_a, &dst_b)
        } else {
            let condition = self.arm32_condition(live)?;
            for (index, dst) in [first, second].into_iter().enumerate() {
                let src = Self::operand_live(live, index)?;
                let value = self.input_at(live, index)?;
                let old = self.input_live(live, &mut dst.clone())?;
                let node = AstContext::ite(&self.ast, &condition, &value, &old)?;
                let expression =
                    self.expression_live(live, &node, &dst, "STRD operation - STORE access")?;
                let taint =
                    self.state()?.taint.is_tainted(&base) | self.state()?.taint.is_tainted(&src);
                self.arm32_spread(live, &condition, &expression, &dst, taint)?;
            }
            self.arm32_memory_writeback(live, kind, 2, &condition)?;
            if condition.evaluate() != BigUint::default() {
                live.edit(|i| i.set_condition_taken(true))?;
            }
            self.execution_pc(live)
        }
    }

    fn arm32_pair_finish(
        &mut self,
        live: &mut LiveInstruction<'_>,
        condition: &NodeHandle,
        first: &OperandWrapper,
        second: &OperandWrapper,
    ) -> Result<(), String> {
        if first.register().get_name() == "pc" {
            self.arm32_finish(live, condition, first)
        } else {
            self.arm32_finish(live, condition, second)
        }
    }

    fn arm32_exclusive_store(&mut self, live: &mut LiveInstruction<'_>) -> Result<(), String> {
        let source = self.arm32_source_at(live, 1)?;
        let old_memory = self.input_at(live, 2)?;
        let status_dst = Self::operand_live(live, 0)?;
        let memory = Self::operand_live(live, 2)?;
        let success = self.state()?.cpu.is_memory_exclusive(memory.memory());
        let status = AstContext::bitvector(&self.ast, u32::from(!success).into(), 32)?;
        let condition = self.arm32_condition(live)?;
        let old_status = self.input_at(live, 0)?;
        let status_node = AstContext::ite(&self.ast, &condition, &status, &old_status)?;
        // The second native tag observation follows the old status read callback.
        let value = if self.state()?.cpu.is_memory_exclusive(memory.memory()) {
            &source
        } else {
            &old_memory
        };
        let memory_node = AstContext::ite(&self.ast, &condition, value, &old_memory)?;
        self.expression_live(
            live,
            &status_node,
            &status_dst,
            "STREX operation - write status",
        )?;
        let expression = self.expression_live(
            live,
            &memory_node,
            &memory,
            "STREX operation - STORE access",
        )?;
        let tainted = self
            .state()?
            .taint
            .is_tainted(&Self::operand_live(live, 1)?);
        self.arm32_spread(live, &condition, &expression, &memory, tainted)?;
        self.state_mut()?
            .cpu
            .set_memory_exclusive_tag(memory.memory(), false);
        if condition.evaluate() != BigUint::default() {
            live.edit(|i| i.set_condition_taken(true))?;
        }
        self.execution_pc(live)
    }
}
