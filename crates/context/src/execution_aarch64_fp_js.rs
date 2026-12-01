//! JavaScript conversion uses modulo arithmetic independently of its invalid-operation flag.

use super::*;

impl ArmContext {
    /// Convert binary64 to a modulo-32-bit integer, exception mask and architectural Z bit.
    pub(in crate::execution) fn fp_to_integer_js(
        &self,
        operand: &NodeHandle,
        fpcr: &NodeHandle,
    ) -> Result<(FpResult, NodeHandle), String> {
        let x = Builder::new(&self.ast, FpFormat::Double, fpcr)?;
        let a = x.unpack(operand)?;
        let significand = x.resize(&a.significand, 64)?;
        let shift = x.sub(&a.exponent, &x.c(52, 32)?)?;
        let left = AstContext::bvsge(&self.ast, &shift, &x.c(0, 32)?)?;
        let right_amount = x.sub(&x.c(0, 32)?, &shift)?;
        let truncated = x.ite(
            &left,
            &x.shift(&significand, &shift, true)?,
            &x.shift(&significand, &right_amount, false)?,
        )?;
        let remainder = x.xor(
            &significand,
            &x.shift(
                &x.shift(&significand, &right_amount, false)?,
                &right_amount,
                true,
            )?,
        )?;
        let inexact = x.all(&[x.not(&left)?, x.nonzero(&remainder)?])?;
        let positive = x.eq(&a.sign, &x.c(0, 1)?)?;
        let outside = x.any(&[
            AstContext::bvsgt(&self.ast, &a.exponent, &x.c(31, 32)?)?,
            x.ite(
                &positive,
                &AstContext::bvuge(&self.ast, &truncated, &x.c(1 << 31, 64)?)?,
                &AstContext::bvugt(&self.ast, &truncated, &x.c(1 << 31, 64)?)?,
            )?,
        ])?;
        let invalid = x.any(&[a.nan.clone(), a.infinity.clone(), outside])?;
        let integer = x.resize(&truncated, 32)?;
        let integer = x.ite(
            &positive,
            &integer,
            &AstContext::unary(&self.ast, UnaryOp::Neg, &integer)?,
        )?;
        let value = x.ite(
            &x.any(&[a.nan.clone(), a.infinity.clone()])?,
            &x.c(0, 32)?,
            &integer,
        )?;
        let fraction = AstContext::extract(&self.ast, 51, 0, operand)?;
        let zero_inexact = x.all(&[
            a.zero.clone(),
            x.any(&[x.nonzero(&a.sign)?, x.nonzero(&fraction)?])?,
        ])?;
        let exact = x.not(&x.any(&[invalid.clone(), inexact.clone(), zero_inexact])?)?;
        let z = x.ite(&exact, &x.c(1, 1)?, &x.c(0, 1)?)?;
        let exceptions = x.or(
            &x.input_flags(&[&a])?,
            &x.ite(&invalid, &x.c(1, 32)?, &x.flag(&inexact, 16)?)?,
        )?;
        Ok((FpResult { value, exceptions }, z))
    }
}
