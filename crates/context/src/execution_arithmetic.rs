//! Scalar AArch64 carry, multiply and divide with native AST and publication order.

use super::*;

/// Return whether native `kind` belongs to the scalar arithmetic capability.
pub(super) fn supports(kind: u32) -> bool {
    matches!(
        kind,
        2 | 202
            | 211
            | 212
            | 264
            | 267
            | 286
            | 299
            | 300
            | 302
            | 401
            | 404
            | 416
            | 417
            | 419
            | 455
            | 456
            | 457
            | 464
            | 491
    )
}

impl ArmContext {
    /// Validate scalar prepared widths and shapes before changing common IR state.
    pub(super) fn validate_arithmetic_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let valid = live.edit(|i| {
            let ops = i.operands();
            let Some(dst) = ops.first() else { return false };
            let width = dst.bit_size();
            if !matches!(width, 32 | 64)
                || ops.iter().any(|op| {
                    let register = op.register();
                    op.kind() != OperandType::Register
                        || !(register.get_name().starts_with('x')
                            || register.get_name().starts_with('w'))
                        || register.properties().get_vas_type() != 0
                        || register.properties().get_vector_index() != -1
                })
            {
                return false;
            }
            let long = matches!(kind, 286 | 299 | 302 | 404 | 416 | 419 | 456 | 457);
            let high = matches!(kind, 300 | 417);
            let count = if matches!(kind, 464 | 491) {
                2
            } else if matches!(kind, 202 | 211 | 286 | 299 | 404 | 416) {
                4
            } else {
                3
            };
            ops.len() == count
                && (!(long || high) || width == 64)
                && ops.iter().enumerate().all(|(index, op)| {
                    op.bit_size()
                        == if long && matches!(index, 1 | 2) {
                            32
                        } else {
                            width
                        }
                })
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    /// Execute a validated arithmetic handler; shared dispatch advances PC afterwards.
    pub(super) fn extended_arithmetic_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        if matches!(kind, 2 | 264 | 464 | 491) {
            return self.carry_arithmetic_live(live, kind);
        }
        let dst = Self::operand_live(live, 0)?;
        let mut a = self.input_at(live, 1)?;
        let mut b = self.input_at(live, 2)?;
        let accumulator = if matches!(kind, 202 | 211 | 286 | 299 | 404 | 416) {
            Some(self.input_at(live, 3)?)
        } else {
            None
        };
        let (node, comment) = if matches!(kind, 267 | 401) {
            let zero = AstContext::bitvector(&self.ast, 0u32.into(), dst.bit_size())?;
            let divided = AstContext::binary(
                &self.ast,
                if kind == 267 {
                    BinaryOp::Sdiv
                } else {
                    BinaryOp::Udiv
                },
                &a,
                &b,
            )?;
            (
                AstContext::ite(
                    &self.ast,
                    &AstContext::equal(&self.ast, &b, &zero)?,
                    &zero,
                    &divided,
                )?,
                if kind == 267 {
                    "SDIV operation"
                } else {
                    "UDIV operation"
                },
            )
        } else {
            let signed = matches!(kind, 286 | 299 | 300 | 302 | 457);
            let extra = match kind {
                300 | 417 => 64,
                286 | 299 | 302 | 404 | 416 | 419 | 456 | 457 => 32,
                _ => 0,
            };
            if extra != 0 {
                let extend = if signed {
                    AstContext::sx
                } else {
                    AstContext::zx
                };
                a = extend(&self.ast, extra, &a)?;
                b = extend(&self.ast, extra, &b)?;
            }
            let product = AstContext::binary(&self.ast, BinaryOp::Mul, &a, &b)?;
            let node = match kind {
                202 | 211 | 286 | 299 | 404 | 416 => {
                    // The accumulator stays on the left, including for commutative addition.
                    AstContext::binary(
                        &self.ast,
                        if matches!(kind, 211 | 299 | 416) {
                            BinaryOp::Sub
                        } else {
                            BinaryOp::Add
                        },
                        accumulator.as_ref().ok_or(OPERANDS)?,
                        &product,
                    )?
                }
                455..=457 => AstContext::unary(&self.ast, UnaryOp::Neg, &product)?,
                300 | 417 => AstContext::extract(&self.ast, 127, 64, &product)?,
                _ => product,
            };
            let comment = match kind {
                202 => "MADD operation",
                211 => "MSUB operation",
                212 => "MUL operation",
                286 => "SMADDL operation",
                299 => "SMSUBL operation",
                300 => "SMULH operation",
                302 => "SMULL operation",
                404 => "UMADDL operation",
                416 => "UMSUBL operation",
                417 => "UMULH operation",
                419 => "UMULL operation",
                455 => "MNEG operation",
                456 => "UMNEGL operation",
                _ => "SMNEGL operation",
            };
            (node, comment)
        };
        let expression = self.expression_live(live, &node, &dst, comment)?;
        let count = if matches!(kind, 202 | 211 | 286 | 299 | 404 | 416) {
            4
        } else {
            3
        };
        let mut tainted = false;
        for index in 1..count {
            // Publication callbacks can alter aliased source taint before native queries it.
            tainted |= self
                .state()?
                .taint
                .is_tainted(&Self::operand_live(live, index)?);
        }
        expression.set_tainted(self.state_mut()?.taint.set_taint(&dst, tainted));
        Ok(())
    }

    fn carry_arithmetic_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let dst = Self::operand_live(live, 0)?;
        let negate = matches!(kind, 464 | 491);
        let subtract = kind != 2;
        let a = if negate {
            AstContext::bitvector(&self.ast, 0u32.into(), dst.bit_size())?
        } else {
            self.input_at(live, 1)?
        };
        let b = self.input_at(live, if negate { 1 } else { 2 })?;
        let carry_register = self.register("c")?;
        let mut carry_operand = OperandWrapper::from_register(&carry_register);
        let carry = self.input_live(live, &mut carry_operand)?;
        let right = if subtract {
            AstContext::unary(&self.ast, UnaryOp::Not, &b)?
        } else {
            b.clone()
        };
        let sum = if negate {
            right
        } else {
            AstContext::binary(&self.ast, BinaryOp::Add, &a, &right)?
        };
        let node = AstContext::binary(
            &self.ast,
            BinaryOp::Add,
            &sum,
            &AstContext::zx(&self.ast, dst.bit_size() - 1, &carry)?,
        )?;
        let comment = if negate {
            "NGC(S) operation"
        } else if subtract {
            "SBC(S) operation"
        } else {
            "ADC(S) operation"
        };
        let expression = self.expression_live(live, &node, &dst, comment)?;
        let mut tainted = self.state()?.taint.is_tainted(&carry_operand);
        for index in 1..if negate { 2 } else { 3 } {
            tainted |= self
                .state()?
                .taint
                .is_tainted(&Self::operand_live(live, index)?);
        }
        expression.set_tainted(self.state_mut()?.taint.set_taint(&dst, tainted));
        if live.edit(|i| i.is_update_flag())? {
            // Native SBC uses source 1's width/range; ADC and NGC use the destination.
            let flag_operand = if kind == 264 {
                Self::operand_live(live, 1)?
            } else {
                dst
            };
            self.arithmetic_flags(live, &expression, &flag_operand, &a, &b, subtract)?;
        }
        Ok(())
    }
}
