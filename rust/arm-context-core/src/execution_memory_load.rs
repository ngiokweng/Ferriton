//! AArch64 scalar and pair loads with native publication, taint and reservation order.

use super::*;

impl ArmContext {
    /// Execute a validated non-structure load; shared dispatch publishes the final PC.
    /// Preserve live operand rewrites and completed effects when a later stage fails.
    pub(super) fn memory_load_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let name = mnemonic(kind);
        let pair = matches!(kind, 175..=177 | 196);
        let memory_index = if pair { 2 } else { 1 };

        if matches!(kind, 175 | 176 | 196) {
            let first = Self::operand_live(live, 0)?.bit_size();
            let second = Self::operand_live(live, 1)?.bit_size();
            // Pair decoders supply an element width; the handler exposes the aggregate read.
            live.edit(|instruction| {
                instruction.operands_mut()[memory_index]
                    .memory_mut()
                    .range_mut()
                    .set_bits(first + second - 1, 0)
            })??;
        } else if matches!(kind, 179 | 183)
            && live.edit(|instruction| instruction.operands().len() == 2)?
        {
            let source = Self::operand_live(live, memory_index)?;
            if source.kind() == OperandType::Immediate {
                let destination = Self::operand_live(live, 0)?;
                // Native LDRSW literals read the destination width, including discarded bytes.
                let memory = MemoryAccess::new(source.immediate().get_value(), destination.size())?;
                live.edit(|instruction| {
                    instruction.operands_mut()[memory_index] = OperandWrapper::from_memory(&memory);
                })?;
            }
        }

        let source_node = self.input_at(live, memory_index)?;
        let destination = Self::operand_live(live, 0)?;
        let comment = if matches!(kind, 159..=183 | 196) {
            format!("{name} operation - LOAD access")
        } else {
            format!("{name} operation")
        };

        if pair {
            let second = Self::operand_live(live, 1)?;
            let (first_node, second_node) = if kind == 177 {
                (
                    AstContext::sx(
                        &self.ast,
                        32,
                        &AstContext::extract(&self.ast, 31, 0, &source_node)?,
                    )?,
                    AstContext::sx(
                        &self.ast,
                        32,
                        &AstContext::extract(&self.ast, 63, 32, &source_node)?,
                    )?,
                )
            } else {
                (
                    AstContext::extract(&self.ast, destination.bit_size() - 1, 0, &source_node)?,
                    AstContext::extract(
                        &self.ast,
                        destination.bit_size() + second.bit_size() - 1,
                        destination.bit_size(),
                        &source_node,
                    )?,
                )
            };
            let first_expression =
                self.expression_live(live, &first_node, &destination, &comment)?;
            let second_expression = self.expression_live(live, &second_node, &second, &comment)?;
            // Both publications precede either taint query, and both consume the whole access.
            let source = Self::operand_live(live, memory_index)?;
            first_expression.set_tainted(self.transfer_taint(&destination, &source, false)?);
            second_expression.set_tainted(self.transfer_taint(&second, &source, false)?);
        } else {
            let width = destination.bit_size();
            let node = match kind {
                181..=183 => {
                    let bits = match kind {
                        181 => 8,
                        182 => 16,
                        _ => 32,
                    };
                    let low = AstContext::extract(&self.ast, bits - 1, 0, &source_node)?;
                    AstContext::sx(&self.ast, width.checked_sub(bits).ok_or(OPERANDS)?, &low)?
                }
                168..=170 | 186..=188 | 193..=195 => {
                    let bits = match kind {
                        168 | 186 | 193 => 8,
                        169 | 187 | 194 => 16,
                        _ => 32,
                    };
                    AstContext::sx(
                        &self.ast,
                        width.checked_sub(bits).ok_or(OPERANDS)?,
                        &source_node,
                    )?
                }
                166 | 167 | 184 | 185 | 190 | 192 | 197 | 198 => {
                    let bits = if matches!(kind, 166 | 184 | 190 | 197) {
                        8
                    } else {
                        16
                    };
                    AstContext::zx(
                        &self.ast,
                        width.checked_sub(bits).ok_or(OPERANDS)?,
                        &source_node,
                    )?
                }
                _ => source_node,
            };
            let expression = self.expression_live(live, &node, &destination, &comment)?;
            let source = Self::operand_live(live, memory_index)?;
            expression.set_tainted(self.transfer_taint(&destination, &source, false)?);
        }

        if matches!(kind, 172..=174 | 196..=199) {
            let source = Self::operand_live(live, memory_index)?;
            self.state_mut()?
                .cpu
                .set_memory_exclusive_tag(source.memory(), true);
        }
        if matches!(kind, 176..=183) {
            self.memory_writeback_live(live, memory_index, memory_index + 1, name)?;
        }
        Ok(())
    }
}
