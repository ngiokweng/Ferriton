//! AArch64 stores preserve native combined access widths and exclusive status ordering.

use super::*;

impl ArmContext {
    /// Publish native store effects for `kind`, retaining completed stages on error.
    pub(super) fn memory_store_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let name = mnemonic(kind);
        let pair = matches!(kind, 358 | 359 | 369);
        let exclusive = matches!(kind, 355..=357 | 369..=372);
        let first_source = usize::from(exclusive);
        let memory_index = first_source + if pair { 2 } else { 1 };

        // STXP resizes before consulting the monitor; STP/STNP resize after both reads.
        if kind == 369 {
            let width =
                Self::operand_live(live, 1)?.bit_size() + Self::operand_live(live, 2)?.bit_size();
            Self::store_pair_width_live(live, memory_index, width)?;
        }
        let successful = if exclusive {
            let memory = Self::operand_live(live, memory_index)?;
            self.state()?.cpu.is_memory_exclusive(memory.memory())
        } else {
            true
        };
        let status_node = |context: &Self, destination: &OperandWrapper| {
            AstContext::bitvector(
                &context.ast,
                u32::from(!successful).into(),
                destination.bit_size(),
            )
        };
        let status = if matches!(kind, 357 | 372) {
            let destination = Self::operand_live(live, 0)?;
            Some(status_node(self, &destination)?)
        } else {
            None
        };
        let source = self.input_at(live, first_source)?;
        let second = if pair {
            Some(self.input_at(live, first_source + 1)?)
        } else {
            None
        };
        let status = if exclusive && status.is_none() {
            Some(status_node(self, &Self::operand_live(live, 0)?)?)
        } else {
            status
        };
        let node = if pair {
            AstContext::concat_many(&self.ast, &[second.ok_or(OPERANDS)?, source])?
        } else {
            match kind {
                348 | 351 | 355 | 360 | 363 | 366 | 370 => {
                    AstContext::extract(&self.ast, 7, 0, &source)?
                }
                349 | 352 | 356 | 362 | 364 | 368 | 371 => {
                    AstContext::extract(&self.ast, 15, 0, &source)?
                }
                _ => source,
            }
        };
        if pair && !exclusive {
            Self::store_pair_width_live(live, memory_index, node.bitvector_size())?;
        }
        if let Some(status) = status {
            let destination = Self::operand_live(live, 0)?;
            let expression = self.expression_live(
                live,
                &status,
                &destination,
                &format!("{name} operation - write status"),
            )?;
            expression.set_tainted(self.state_mut()?.taint.set_taint(&destination, false));
        }
        if successful {
            let destination = Self::operand_live(live, memory_index)?;
            let comment = if matches!(kind, 351..=353 | 363..=368) {
                format!("{name} operation")
            } else {
                format!("{name} operation - STORE access")
            };
            let expression = self.expression_live(live, &node, &destination, &comment)?;
            if pair {
                // Native queries aliases after status/store callbacks have completed.
                let first = Self::operand_live(live, first_source)?;
                let second = Self::operand_live(live, first_source + 1)?;
                let tainted = self.state()?.taint.is_tainted(&first)
                    | self.state()?.taint.is_tainted(&second);
                expression.set_tainted(self.state_mut()?.taint.set_taint(&destination, tainted));
            } else {
                let source = Self::operand_live(live, first_source)?;
                expression.set_tainted(self.transfer_taint(&destination, &source, false)?);
            }
        }
        if exclusive {
            let memory = Self::operand_live(live, memory_index)?;
            self.state_mut()?
                .cpu
                .set_memory_exclusive_tag(memory.memory(), false);
        } else if matches!(kind, 359..=362) {
            self.memory_writeback_live(live, memory_index, memory_index + 1, name)?;
        }
        Ok(())
    }

    /// Resize the live pair operand before publication so callbacks observe its native width.
    fn store_pair_width_live(
        live: &mut LiveInstruction<'_>,
        index: usize,
        width: u32,
    ) -> Result<(), String> {
        live.edit(|instruction| {
            instruction
                .operands_mut()
                .get_mut(index)
                .ok_or(OPERANDS)?
                .memory_mut()
                .range_mut()
                .set_bits(width.wrapping_sub(1), 0)
        })?
    }
}
