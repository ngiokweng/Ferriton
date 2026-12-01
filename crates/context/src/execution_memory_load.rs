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
        let pair = matches!(kind, 171 | 175..=177 | 196);
        let memory_index = if pair { 2 } else { 1 };

        if matches!(kind, 171 | 175 | 176 | 196) {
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
                let bytes = if kind == 183 { 4 } else { destination.size() };
                let mut memory = MemoryAccess::new(source.immediate().get_value(), bytes)?;
                *memory.displacement_mut() = Immediate::new(memory.address(), 8)?;
                memory.set_lea(Some(&AstContext::bitvector(
                    &self.ast,
                    memory.address().into(),
                    64,
                )?));
                live.edit(|instruction| {
                    instruction.operands_mut()[memory_index] = OperandWrapper::from_memory(&memory);
                })?;
            }
        }

        let element_bytes = if pair {
            if kind == 177 {
                4
            } else {
                Self::operand_live(live, 0)?.size()
            }
        } else {
            Self::operand_live(live, memory_index)?.size()
        };
        let access = match kind {
            159..=170 => data_memory::Access::Ordered,
            171..=174 | 196..=199 => data_memory::Access::Exclusive,
            _ => data_memory::Access::Ordinary,
        };
        let controls = self.aarch64_vector_memory_controls(live)?;
        let memory = Self::operand_live(live, memory_index)?;
        self.aarch64_data_sp_alignment(live, &controls, memory.memory())?;
        let (source_node, logical, tag_tainted) = self.input_aarch64_data_memory_at(
            live,
            memory_index,
            &controls,
            element_bytes,
            access,
        )?;
        let source_node = self.aarch64_data_order(&controls, &source_node, element_bytes * 8)?;
        let control_taint = self.aarch64_data_control_taint(&controls, element_bytes) | tag_tainted;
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
            let first_taint = self.transfer_taint(&destination, &source, false)? | control_taint;
            first_expression
                .set_tainted(self.state_mut()?.taint.set_taint(&destination, first_taint));
            let second_taint = self.transfer_taint(&second, &source, false)? | control_taint;
            second_expression.set_tainted(self.state_mut()?.taint.set_taint(&second, second_taint));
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
                159 | 160 | 163 | 164 | 166 | 167 | 172 | 173 | 184 | 185 | 190 | 192 | 197
                | 198 => {
                    let bits = if matches!(kind, 159 | 163 | 166 | 172 | 184 | 190 | 197) {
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
            let tainted = self.transfer_taint(&destination, &source, false)? | control_taint;
            expression.set_tainted(self.state_mut()?.taint.set_taint(&destination, tainted));
        }

        if matches!(kind, 171..=174 | 196..=199) {
            let source = Self::operand_live(live, memory_index)?;
            self.state_mut()?
                .cpu
                .set_memory_exclusive_tag(source.memory(), true);
        }
        if matches!(kind, 176..=183) {
            self.memory_writeback_live(live, memory_index, memory_index + 1, name, Some(&logical))?;
        }
        Ok(())
    }
}
