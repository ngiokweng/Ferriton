//! Modified-immediate Advanced SIMD operations and their vector replication rules.

use super::*;

/// Select immediate MOVI/MVNI and the destructive immediate ORR/BIC forms.
pub(super) fn handles(live: &mut LiveInstruction<'_>, kind: u32) -> Result<bool, String> {
    if matches!(kind, 205 | 213) {
        return Ok(true);
    }
    if !matches!(kind, 18 | 217) {
        return Ok(false);
    }
    live.edit(|i| i.operands().len() == 2 && i.operands()[1].kind() == OperandType::Immediate)
}

fn shape(dst: &OperandWrapper) -> Option<(u32, u32)> {
    if dst.kind() != OperandType::Register {
        return None;
    }
    match dst.register().properties().get_vas_type() {
        0 if dst.register().get_name().starts_with('d') => Some((1, 64)),
        1 => Some((16, 8)),
        2 => Some((8, 8)),
        5 => Some((8, 16)),
        6 => Some((4, 16)),
        9 => Some((4, 32)),
        10 => Some((2, 32)),
        12 => Some((2, 64)),
        13 => Some((1, 64)),
        _ => None,
    }
}

impl ArmContext {
    /// Validate the destination arrangement and modified immediate before execution.
    pub(super) fn validate_simd_immediate_operands(
        &self,
        live: &mut LiveInstruction<'_>,
    ) -> Result<(), String> {
        if live.edit(|i| {
            i.operands().len() == 2
                && shape(&i.operands()[0]).is_some()
                && i.operands()[0].register().properties().get_vector_index() == -1
                && i.operands()[1].kind() == OperandType::Immediate
        })? {
            Ok(())
        } else {
            Err(OPERANDS.into())
        }
    }

    /// Replicate the decoded lane value and publish the complete, zero-padded vector.
    pub(super) fn simd_immediate_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let dst = Self::operand_live(live, 0)?;
        let (lanes, bits) = shape(&dst).ok_or(OPERANDS)?;
        let immediate = self.input_at(live, 1)?;
        let mut element = AstContext::extract(&self.ast, bits - 1, 0, &immediate)?;
        if matches!(kind, 18 | 213) {
            element = AstContext::unary(&self.ast, UnaryOp::Not, &element)?;
        }
        let mut node = AstContext::concat_many(&self.ast, &vec![element; lanes as usize])?;
        let destructive = matches!(kind, 18 | 217);
        let tainted = destructive && self.state()?.taint.is_tainted(&dst);
        if destructive {
            let previous = self.input_at(live, 0)?;
            let previous = AstContext::extract(&self.ast, lanes * bits - 1, 0, &previous)?;
            node = AstContext::binary(
                &self.ast,
                if kind == 18 {
                    BinaryOp::And
                } else {
                    BinaryOp::Or
                },
                &previous,
                &node,
            )?;
        }
        let parent = self.parent_register(dst.register())?;
        node = AstContext::zx(&self.ast, parent.get_bit_size() - lanes * bits, &node)?;
        let expression = self.create_register_expression_live(
            live,
            &node,
            &parent,
            "Advanced SIMD modified immediate".into(),
        )?;
        expression.set_tainted(self.set_register_taint(&parent, tainted)?);
        Ok(())
    }
}
