//! ARM32 scalar multiplication and division with native conditional publication order.

use super::*;

impl ArmContext {
    /// Execute validated scalar multiply/divide `kind`, retaining completed partial effects.
    pub(super) fn arm32_multiply(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        match kind {
            124 | 233 => self.arm32_divide(live, kind == 124),
            148 | 173 | 240 | 241 | 242 => self.arm32_long_multiply(live, kind),
            _ => self.arm32_short_multiply(live, kind),
        }
    }

    fn arm32_divide(&mut self, live: &mut LiveInstruction<'_>, signed: bool) -> Result<(), String> {
        let dst = Self::operand_live(live, 0)?;
        // Native division deliberately uses stored PC values rather than pipeline sources.
        let a = self.input_at(live, 1)?;
        let b = self.input_at(live, 2)?;
        let zero = AstContext::bitvector(&self.ast, 0u32.into(), dst.bit_size())?;
        let value = AstContext::ite(
            &self.ast,
            &AstContext::equal(&self.ast, &b, &zero)?,
            &zero,
            &AstContext::binary(
                &self.ast,
                if signed {
                    BinaryOp::Sdiv
                } else {
                    BinaryOp::Udiv
                },
                &a,
                &b,
            )?,
        )?;
        let node = self.arm32_conditional(live, &dst, &value)?;
        let expression = self.expression_live(
            live,
            &node,
            &dst,
            if signed {
                "SDIV operation"
            } else {
                "UDIV operation"
            },
        )?;
        let condition = self.arm32_condition(live)?;
        let tainted = self.arm32_multiply_sources_taint(live, 1)?;
        self.arm32_spread(live, &condition, &expression, &dst, tainted)?;
        self.execution_pc(live)
    }

    fn arm32_short_multiply(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let dst = Self::operand_live(live, 0)?;
        let a = self.arm32_source_at(live, 1)?;
        let b = self.arm32_source_at(live, 2)?;
        let accumulator = if matches!(kind, 80 | 81) {
            Some(self.arm32_source_at(live, 3)?)
        } else {
            None
        };
        // The native AST adds twice the destination width, yielding 96-bit intermediates.
        let extend = |value: &NodeHandle| AstContext::sx(&self.ast, 2 * dst.bit_size(), value);
        let product = AstContext::binary(&self.ast, BinaryOp::Mul, &extend(&a)?, &extend(&b)?)?;
        let wide = if let Some(accumulator) = accumulator {
            let accumulator = extend(&accumulator)?;
            if kind == 81 {
                AstContext::binary(&self.ast, BinaryOp::Sub, &accumulator, &product)?
            } else {
                AstContext::binary(&self.ast, BinaryOp::Add, &product, &accumulator)?
            }
        } else {
            product
        };
        let value = AstContext::extract(&self.ast, dst.bit_size() - 1, 0, &wide)?;
        let node = self.arm32_conditional(live, &dst, &value)?;
        let expression = self.expression_live(
            live,
            &node,
            &dst,
            match kind {
                80 => "MLA(S) operation",
                81 => "MLS operation",
                _ => "MUL(S) operation",
            },
        )?;
        let condition = if kind == 91 {
            self.arm32_condition(live)?
        } else {
            node.children()
                .first()
                .and_then(Clone::clone)
                .ok_or(OPERANDS)?
        };
        // MLA/MLS intentionally omit accumulator taint, matching their native handlers.
        let tainted = self.arm32_multiply_sources_taint(live, 1)?;
        self.arm32_spread(live, &condition, &expression, &dst, tainted)?;
        if kind != 81 && live.edit(|i| i.is_update_flag())? {
            self.arm32_nz(live, &condition, &expression, &dst, true)?;
            self.arm32_nz(live, &condition, &expression, &dst, false)?;
        }
        if condition.evaluate() != BigUint::default() {
            live.edit(|i| i.set_condition_taken(true))?;
        }
        self.arm32_finish(live, &condition, &dst)
    }

    fn arm32_multiply_sources_taint(
        &self,
        live: &mut LiveInstruction<'_>,
        first: usize,
    ) -> Result<bool, String> {
        Ok(self
            .state()?
            .taint
            .is_tainted(&Self::operand_live(live, first)?)
            | self
                .state()?
                .taint
                .is_tainted(&Self::operand_live(live, first + 1)?))
    }

    fn arm32_long_multiply(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let dst_lo = Self::operand_live(live, 0)?;
        let dst_hi = Self::operand_live(live, 1)?;
        let a = self.arm32_source_at(live, 2)?;
        let b = self.arm32_source_at(live, 3)?;
        let accumulate = matches!(kind, 148 | 240 | 241);
        let accumulator = if accumulate {
            let lo = self.arm32_source_at(live, 0)?;
            let hi = self.arm32_source_at(live, 1)?;
            Some((lo, hi))
        } else {
            None
        };
        let condition = self.arm32_condition(live)?;
        let extend = if matches!(kind, 148 | 173) {
            AstContext::sx
        } else {
            AstContext::zx
        };
        let extra = if accumulate { 32 } else { 64 };
        let product = AstContext::binary(
            &self.ast,
            BinaryOp::Mul,
            &extend(&self.ast, extra, &a)?,
            &extend(&self.ast, extra, &b)?,
        )?;
        let value = if let Some((lo, hi)) = accumulator {
            if kind == 240 {
                // UMAAL adds each destination as an unsigned word, unlike UMLAL's concatenation.
                let upper = AstContext::zx(&self.ast, 32, &hi)?;
                let lower = AstContext::zx(&self.ast, 32, &lo)?;
                let sum = AstContext::binary(&self.ast, BinaryOp::Add, &product, &upper)?;
                AstContext::binary(&self.ast, BinaryOp::Add, &sum, &lower)?
            } else {
                AstContext::binary(
                    &self.ast,
                    BinaryOp::Add,
                    &product,
                    &AstContext::concat_many(&self.ast, &[hi, lo])?,
                )?
            }
        } else {
            product
        };
        let lo = AstContext::extract(&self.ast, 31, 0, &value)?;
        let hi = AstContext::extract(&self.ast, 63, 32, &value)?;
        // Both old destinations are captured before either write; paired ITEs keep PC bit zero.
        let old_lo = self.input_at(live, 0)?;
        let node_lo = AstContext::ite(&self.ast, &condition, &lo, &old_lo)?;
        let old_hi = self.input_at(live, 1)?;
        let node_hi = AstContext::ite(&self.ast, &condition, &hi, &old_hi)?;
        let name = match kind {
            148 => "SMLAL",
            173 => "SMULL",
            240 => "UMAAL",
            241 => "UMLAL",
            _ => "UMULL",
        };
        let expr_lo = self.expression_live(
            live,
            &node_lo,
            &dst_lo,
            &format!(
                "{name}{} operation - Lower 32 bits of the result.",
                if kind == 240 { "" } else { "(S)" }
            ),
        )?;
        let expr_hi = self.expression_live(
            live,
            &node_hi,
            &dst_hi,
            &format!(
                "{name}{} operation - Upper 32 bits of the result.",
                if kind == 240 { "" } else { "(S)" }
            ),
        )?;
        let mut tainted = self.arm32_multiply_sources_taint(live, 2)?;
        if accumulate {
            tainted |= self.arm32_multiply_sources_taint(live, 0)?;
        }
        self.arm32_spread(live, &condition, &expr_lo, &dst_lo, tainted)?;
        if !accumulate {
            tainted = self.arm32_multiply_sources_taint(live, 2)?;
        }
        self.arm32_spread(live, &condition, &expr_hi, &dst_hi, tainted)?;
        if kind != 240 && live.edit(|i| i.is_update_flag())? {
            self.arm32_long_flags(live, &condition, (&expr_lo, &expr_hi), (&dst_lo, &dst_hi))?;
        }
        if condition.evaluate() != BigUint::default() {
            live.edit(|i| i.set_condition_taken(true))?;
            self.arm32_update_state(&dst_hi, &hi)?;
            self.arm32_update_state(&dst_lo, &lo)?;
        }
        self.arm32_finish(
            live,
            &condition,
            if dst_hi.register().get_name() == "pc" {
                &dst_hi
            } else {
                &dst_lo
            },
        )
    }

    fn arm32_long_flags(
        &mut self,
        live: &mut LiveInstruction<'_>,
        condition: &NodeHandle,
        parents: (&ExpressionHandle, &ExpressionHandle),
        destinations: (&OperandWrapper, &OperandWrapper),
    ) -> Result<(), String> {
        let (lo, hi) = parents;
        let (dst_lo, dst_hi) = destinations;
        for negative in [true, false] {
            let (name, comment, value) = if negative {
                (
                    "n",
                    "Negative flag",
                    AstContext::extract(
                        &self.ast,
                        dst_hi.high(),
                        dst_hi.high(),
                        &AstContext::reference(&self.ast, hi.clone())?,
                    )?,
                )
            } else {
                let zero = AstContext::bitvector(&self.ast, 0u32.into(), dst_lo.bit_size())?;
                let low = AstContext::extract(
                    &self.ast,
                    dst_lo.high(),
                    dst_lo.low(),
                    &AstContext::reference(&self.ast, lo.clone())?,
                )?;
                let high = AstContext::extract(
                    &self.ast,
                    dst_lo.high(),
                    dst_lo.low(),
                    &AstContext::reference(&self.ast, hi.clone())?,
                )?;
                let both = AstContext::land(
                    &self.ast,
                    &AstContext::equal(&self.ast, &low, &zero)?,
                    &AstContext::equal(&self.ast, &high, &zero)?,
                )?;
                (
                    "z",
                    "Zero flag",
                    AstContext::ite(
                        &self.ast,
                        &both,
                        &AstContext::bitvector(&self.ast, 1u32.into(), 1)?,
                        &AstContext::bitvector(&self.ast, 0u32.into(), 1)?,
                    )?,
                )
            };
            let register = self.register(name)?;
            let old = self.register_ast(&register)?;
            let node = AstContext::ite(&self.ast, condition, &value, &old)?;
            let dst = OperandWrapper::from_register(&register);
            let expression = self.expression_live(live, &node, &dst, comment)?;
            self.arm32_spread(
                live,
                condition,
                &expression,
                &dst,
                lo.is_tainted() | hi.is_tainted(),
            )?;
        }
        Ok(())
    }
}
