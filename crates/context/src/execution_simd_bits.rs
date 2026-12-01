//! Advanced SIMD lane counts and bit/byte reversals.

use super::*;

/// Route vector operands here while preserving the general-register scalar handlers.
pub(super) fn handles(live: &mut LiveInstruction<'_>, kind: u32) -> Result<bool, String> {
    if !matches!(kind, 39 | 40 | 240 | 242 | 243 | 244) {
        return Ok(false);
    }
    live.edit(|i| {
        i.operands().first().is_some_and(|op| {
            op.kind() == OperandType::Register
                && matches!(
                    op.register().get_name().as_bytes(),
                    [b'q' | b'v', b'0'..=b'9', ..]
                )
        })
    })
}

fn shape(op: &OperandWrapper) -> Option<(u32, u32)> {
    if op.kind() != OperandType::Register
        || op.register().properties().get_vector_index() != -1
        || op.bit_size() != 128
        || !matches!(
            op.register().get_name().as_bytes(),
            [b'q' | b'v', b'0'..=b'9', ..]
        )
    {
        return None;
    }
    match op.register().properties().get_vas_type() {
        1 => Some((16, 8)),
        2 => Some((8, 8)),
        5 => Some((8, 16)),
        6 => Some((4, 16)),
        9 => Some((4, 32)),
        10 => Some((2, 32)),
        _ => None,
    }
}

impl ArmContext {
    /// Reject invalid vector element arrangements before clearing instruction effects.
    pub(super) fn validate_simd_bits_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let valid = live.edit(|i| {
            let ops = i.operands();
            if ops.len() != 2 {
                return false;
            }
            let Some((lanes, bits)) = shape(&ops[0]) else {
                return false;
            };
            shape(&ops[1]) == Some((lanes, bits))
                && match kind {
                    39 | 40 | 244 => true,
                    240 | 242 => bits == 8,
                    243 => bits <= 16,
                    _ => false,
                }
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    /// Count per element, reverse bits per byte, or reverse elements within byte groups.
    pub(super) fn simd_bits_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        self.validate_simd_bits_operands(live, kind)?;
        let dst = Self::operand_live(live, 0)?;
        let mut src = Self::operand_live(live, 1)?;
        let (lanes, bits) = shape(&dst).ok_or(OPERANDS)?;
        let source = self.input_live(live, &mut src)?;
        let mut parts = Vec::new();
        if matches!(kind, 39 | 40) {
            for lane in (0..lanes).rev() {
                let low = lane * bits;
                let sign = if kind == 39 {
                    AstContext::extract(&self.ast, low + bits - 1, low + bits - 1, &source)?
                } else {
                    AstContext::bitvector(&self.ast, 0u32.into(), 1)?
                };
                let count = bits - u32::from(kind == 39);
                let mut result = AstContext::bitvector(&self.ast, count.into(), bits)?;
                for index in 0..count {
                    let bit = AstContext::extract(&self.ast, low + index, low + index, &source)?;
                    let differs = AstContext::distinct(&self.ast, &bit, &sign)?;
                    result = AstContext::ite(
                        &self.ast,
                        &differs,
                        &AstContext::bitvector(&self.ast, (count - 1 - index).into(), bits)?,
                        &result,
                    )?;
                }
                parts.push(result);
            }
        } else if kind == 240 {
            for byte in (0..lanes).rev() {
                let mut reversed = Vec::new();
                for index in 0..8 {
                    reversed.push(AstContext::extract(
                        &self.ast,
                        byte * 8 + index,
                        byte * 8 + index,
                        &source,
                    )?);
                }
                parts.push(AstContext::concat_many(&self.ast, &reversed)?);
            }
        } else {
            let group_bits = match kind {
                242 => 16,
                243 => 32,
                _ => 64,
            };
            let elements_per_group = group_bits / bits;
            for lane in (0..lanes).rev() {
                let index = lane / elements_per_group * elements_per_group + elements_per_group
                    - 1
                    - lane % elements_per_group;
                parts.push(AstContext::extract(
                    &self.ast,
                    (index + 1) * bits - 1,
                    index * bits,
                    &source,
                )?);
            }
        }
        let result = AstContext::concat_many(&self.ast, &parts)?;
        let parent = self.parent_register(dst.register())?;
        let result = AstContext::zx(
            &self.ast,
            parent
                .get_bit_size()
                .checked_sub(result.bitvector_size())
                .ok_or(OPERANDS)?,
            &result,
        )?;
        let tainted = self.state()?.taint.is_tainted(&src);
        let expression = self.create_register_expression_live(
            live,
            &result,
            &parent,
            "SIMD bit operation".into(),
        )?;
        expression.set_tainted(self.set_register_taint(&parent, tainted)?);
        Ok(())
    }
}
