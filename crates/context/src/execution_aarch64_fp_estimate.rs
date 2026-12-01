//! Arm reciprocal estimates and fused reciprocal-square-root refinement.

use super::*;

impl Builder<'_> {
    fn reciprocal_estimate(
        &self,
        significand: &NodeHandle,
        square_root: bool,
        even: &NodeHandle,
        increased: bool,
    ) -> Result<NodeHandle, String> {
        let index_bits = if increased { 11 } else { 8 };
        // The increased-precision root inequality uses 2^39. Its intermediate
        // products require a wider bitvector even though the final estimate fits 13 bits.
        let width = if increased { 64 } else { 32 };
        let scaled = self.resize(
            &self.fixed_shift(significand, self.format.fraction() - index_bits, false)?,
            width,
        )?;
        let estimate = if square_root {
            let scaled = self.ite(even, &scaled, &self.fixed_shift(&scaled, 1, false)?)?;
            let small = AstContext::bvult(self.ast, &scaled, &self.c(1 << index_bits, width)?)?;
            let denominator = self.ite(
                &small,
                &self.add(&self.fixed_shift(&scaled, 1, true)?, &self.c(1, width)?)?,
                &self.fixed_shift(
                    &self.add(
                        &self.and(
                            &scaled,
                            &self.c(if increased { !1u64 } else { !1u32 as u64 }, width)?,
                        )?,
                        &self.c(1, width)?,
                    )?,
                    1,
                    true,
                )?,
            )?;
            // Find Arm's largest b satisfying a*b*b < 2^28 (or 2^39).
            // A binary search retains the strict boundary with symbolic input.
            let mut root = self.c(0, width)?;
            for bit in (0..if increased { 14 } else { 10 }).rev() {
                let candidate = self.or(&root, &self.c(1 << bit, width)?)?;
                let square = self.binary(BinaryOp::Mul, &candidate, &candidate)?;
                let product = self.binary(BinaryOp::Mul, &denominator, &square)?;
                let keep = AstContext::bvult(
                    self.ast,
                    &product,
                    &self.c(1 << if increased { 39 } else { 28 }, width)?,
                )?;
                root = self.ite(&keep, &candidate, &root)?;
            }
            self.fixed_shift(&self.add(&root, &self.c(1, width)?)?, 1, false)?
        } else {
            let denominator = self.add(&self.fixed_shift(&scaled, 1, true)?, &self.c(1, width)?)?;
            let quotient = self.binary(
                BinaryOp::Udiv,
                &self.c(1 << if increased { 26 } else { 19 }, width)?,
                &denominator,
            )?;
            self.fixed_shift(&self.add(&quotient, &self.c(1, width)?)?, 1, false)?
        };
        self.fixed_shift(
            &self.resize(&estimate, self.width)?,
            self.point - if increased { 12 } else { 8 },
            true,
        )
    }
}

impl ArmContext {
    /// Estimate a 32-bit unsigned fixed-point reciprocal or reciprocal square root.
    pub(in crate::execution) fn unsigned_reciprocal_estimate(
        &self,
        operand: &NodeHandle,
        square_root: bool,
    ) -> Result<NodeHandle, String> {
        if operand.bitvector_size() != 32 {
            return Err(OPERANDS.into());
        }
        let control = AstContext::bitvector(&self.ast, 0u32.into(), 32)?;
        let x = Builder::new(&self.ast, FpFormat::Single, &control)?;
        let scaled = x.fixed_shift(operand, 23, false)?;
        let estimate = if square_root {
            let small = AstContext::bvult(&self.ast, &scaled, &x.c(256, 32)?)?;
            let denominator = x.ite(
                &small,
                &x.add(&x.fixed_shift(&scaled, 1, true)?, &x.c(1, 32)?)?,
                &x.fixed_shift(
                    &x.add(&x.and(&scaled, &x.c(!1u32 as u64, 32)?)?, &x.c(1, 32)?)?,
                    1,
                    true,
                )?,
            )?;
            // Binary search preserves the same strict inequality as RecipSqrtEstimate's loop.
            let mut root = x.c(0, 32)?;
            for bit in (0..10).rev() {
                let candidate = x.or(&root, &x.c(1 << bit, 32)?)?;
                let square = x.binary(BinaryOp::Mul, &candidate, &candidate)?;
                let product = x.binary(BinaryOp::Mul, &denominator, &square)?;
                let keep = AstContext::bvult(&self.ast, &product, &x.c(1 << 28, 32)?)?;
                root = x.ite(&keep, &candidate, &root)?;
            }
            x.fixed_shift(&x.add(&root, &x.c(1, 32)?)?, 1, false)?
        } else {
            let denominator = x.add(&x.fixed_shift(&scaled, 1, true)?, &x.c(1, 32)?)?;
            let quotient = x.binary(BinaryOp::Udiv, &x.c(1 << 19, 32)?, &denominator)?;
            x.fixed_shift(&x.add(&quotient, &x.c(1, 32)?)?, 1, false)?
        };
        let too_small = AstContext::bvult(
            &self.ast,
            operand,
            &x.c(if square_root { 0x40000000 } else { 0x80000000 }, 32)?,
        )?;
        x.ite(
            &too_small,
            &x.c(u32::MAX as u64, 32)?,
            &x.fixed_shift(&estimate, 23, true)?,
        )
    }

    /// Compute an Arm reciprocal estimate, reciprocal-root estimate or reciprocal exponent.
    pub(in crate::execution) fn fp_estimate(
        &self,
        kind: u32,
        a: &NodeHandle,
        format: FpFormat,
        fpcr: &NodeHandle,
    ) -> Result<FpResult, String> {
        let x = Builder::new(&self.ast, format, fpcr)?;
        let ah = x.control_bit(1)?;
        let mut alternative = x.or(&x.control, &x.c((1u64 << 24) | 1, 32)?)?;
        if kind == 132 {
            alternative = x.and(&alternative, &x.c(!(3u32 << 22) as u64, 32)?)?;
        }
        let control = x.ite(&ah, &alternative, &x.control)?;
        let x = Builder::new(&self.ast, format, &control)?;
        let a = x.unpack(a)?;
        let (nan, nan_value, nan_flags) = x.nan_result(&[&a])?;
        let sign_zero = x.sign_value(&a.sign, &x.c(0, format.bits())?)?;
        if kind == 134 {
            let raw_exp =
                AstContext::extract(&self.ast, format.bits() - 2, format.fraction(), &a.raw)?;
            let zero = x.eq(&raw_exp, &x.c(0, format.exponent())?)?;
            let exponent = x.ite(
                &zero,
                &x.c((1u64 << format.exponent()) - 2, format.exponent())?,
                &AstContext::unary(&self.ast, UnaryOp::Not, &raw_exp)?,
            )?;
            let magnitude = x.fixed_shift(
                &x.resize(&exponent, format.bits())?,
                format.fraction(),
                true,
            )?;
            let value = x.ite(&nan, &nan_value, &x.sign_value(&a.sign, &magnitude)?)?;
            let exceptions = x.ite(
                &ah,
                &x.c(0, 32)?,
                &x.or(&x.input_flags(&[&a])?, &nan_flags)?,
            )?;
            return Ok(FpResult { value, exceptions });
        }
        let exponent = if kind == 132 {
            x.sub(&x.signed(-1)?, &a.exponent)?
        } else if kind == 142 {
            x.binary(
                BinaryOp::Ashr,
                &x.sub(&x.signed(-1)?, &a.exponent)?,
                &x.c(1, 32)?,
            )?
        } else {
            return Err("Unsupported floating-point estimate operation.".into());
        };
        let raw_exponent = x.add(&a.exponent, &x.c(format.bias() as u64, 32)?)?;
        let even = x.eq(&x.bit(&raw_exponent, 0)?, &x.c(0, 1)?)?;
        let estimate =
            |increased| x.reciprocal_estimate(&a.significand, kind == 142, &even, increased);
        let magnitude = if format == FpFormat::Single {
            if ah.is_symbolized() {
                x.ite(&ah, &estimate(true)?, &estimate(false)?)?
            } else {
                estimate(ah.evaluate() != BigUint::default())?
            }
        } else {
            estimate(false)?
        };
        let finite = x.round(&magnitude, &exponent, &a.sign)?;
        let negative = x.all(&[x.nonzero(&a.sign)?, x.not(&a.zero)?])?;
        let invalid = if kind == 142 {
            negative
        } else {
            x.eq(&x.c(0, 1)?, &x.c(1, 1)?)?
        };
        let value = x.ite(
            &nan,
            &nan_value,
            &x.ite(
                &a.zero,
                &x.infinity(&a.sign)?,
                &x.ite(
                    &invalid,
                    &x.default_nan()?,
                    &x.ite(&a.infinity, &sign_zero, &finite.value)?,
                )?,
            )?,
        )?;
        let exceptions = x.or(
            &x.input_flags(&[&a])?,
            &x.ite(
                &nan,
                &nan_flags,
                &x.ite(
                    &a.zero,
                    &x.c(2, 32)?,
                    &x.ite(
                        &invalid,
                        &x.c(1, 32)?,
                        &x.ite(&a.infinity, &x.c(0, 32)?, &finite.exceptions)?,
                    )?,
                )?,
            )?,
        )?;
        Ok(FpResult {
            value,
            exceptions: x.ite(&ah, &x.c(0, 32)?, &exceptions)?,
        })
    }

    /// Compute the fully fused Arm refinement `(3-a*b)/2`, including zero-times-infinity.
    pub(in crate::execution) fn fp_reciprocal_sqrt_step(
        &self,
        a: &NodeHandle,
        b: &NodeHandle,
        format: FpFormat,
        fpcr: &NodeHandle,
    ) -> Result<FpResult, String> {
        self.fp_reciprocal_step(a, b, format, fpcr, true)
    }

    /// Compute a fused reciprocal refinement with AH rounding, flushing and exception rules.
    pub(in crate::execution) fn fp_reciprocal_step(
        &self,
        a: &NodeHandle,
        b: &NodeHandle,
        format: FpFormat,
        fpcr: &NodeHandle,
        square_root: bool,
    ) -> Result<FpResult, String> {
        let x = Builder::new(&self.ast, format, fpcr)?;
        let negative = self.fp_sign_controlled(a, false, fpcr)?;
        let ah = x.control_bit(1)?;
        let alternative = x.or(
            &x.and(&x.control, &x.c(!(3u32 << 22) as u64, 32)?)?,
            &x.c((1u64 << 24) | 1, 32)?,
        )?;
        let control = x.ite(&ah, &alternative, &x.control)?;
        let x = Builder::new(&self.ast, format, &control)?;
        let constant = x.c(
            match (square_root, format) {
                (false, FpFormat::Half) => 0x4000,
                (false, FpFormat::BFloat) => 0x4000,
                (false, FpFormat::Single) => 0x40000000,
                (false, FpFormat::Double) => 0x4000000000000000,
                (true, format) => match format {
                    FpFormat::Half => 0x4200,
                    FpFormat::BFloat => 0x4040,
                    FpFormat::Single => 0x40400000,
                    FpFormat::Double => 0x4008000000000000,
                },
            },
            format.bits(),
        )?;
        let mut result = self.fp_fma_scaled(
            &negative,
            b,
            &constant,
            format,
            &control,
            if square_root { -1 } else { 0 },
        )?;
        let a = x.unpack(a)?;
        let b = x.unpack(b)?;
        let special = x.any(&[
            x.all(&[a.zero.clone(), b.infinity.clone()])?,
            x.all(&[a.infinity.clone(), b.zero.clone()])?,
        ])?;
        let special_value = x.c(
            match (square_root, format) {
                (false, FpFormat::Half) => 0x4000,
                (false, FpFormat::BFloat) => 0x4000,
                (false, FpFormat::Single) => 0x40000000,
                (false, FpFormat::Double) => 0x4000000000000000,
                (true, format) => match format {
                    FpFormat::Half => 0x3e00,
                    FpFormat::BFloat => 0x3fc0,
                    FpFormat::Single => 0x3fc00000,
                    FpFormat::Double => 0x3ff8000000000000,
                },
            },
            format.bits(),
        )?;
        result.value = x.ite(&special, &special_value, &result.value)?;
        result.exceptions = x.ite(
            &ah,
            &x.c(0, 32)?,
            &x.ite(&special, &x.input_flags(&[&a, &b])?, &result.exceptions)?,
        )?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ctx() -> ArmContext {
        let mut ctx = ArmContext::new();
        ctx.set_architecture(Architecture::Aarch64);
        ctx
    }
    fn node(ctx: &ArmContext, value: u64, bits: u32) -> NodeHandle {
        AstContext::bitvector(&ctx.ast, value.into(), bits).unwrap()
    }
    #[test]
    fn floating_point_estimate_tables_and_special_cases_follow_arm_integer_algorithms() {
        let ctx = ctx();
        for scaled in 256..512u32 {
            let raw = 0x3f000000u32 + ((scaled - 256) << 15);
            let result = ctx
                .fp_estimate(
                    132,
                    &node(&ctx, raw as u64, 32),
                    FpFormat::Single,
                    &node(&ctx, 0, 64),
                )
                .unwrap();
            let estimate = ((1u32 << 19) / (2 * scaled + 1)).div_ceil(2);
            assert_eq!(
                result.value.evaluate(),
                (0x3f800000u32 | ((estimate - 256) << 15)).into()
            );
            assert_eq!(result.exceptions.evaluate(), 0u32.into());
        }
        for (kind, raw, value, flags) in [
            (132, 0u64, 0x7f800000u64, 2u32),
            (132, 0x7f800000, 0, 0),
            (142, 0, 0x7f800000, 2),
            (142, 0xbf800000, 0x7fc00000, 1),
            (142, 0x3f800000, 0x3f7f8000, 0),
            (134, 0x3f800000, 0x40000000, 0),
            (134, 0, 0x7f000000, 0),
            (134, 0x7f800000, 0, 0),
        ] {
            let result = ctx
                .fp_estimate(
                    kind,
                    &node(&ctx, raw, 32),
                    FpFormat::Single,
                    &node(&ctx, 0, 64),
                )
                .unwrap();
            assert_eq!(result.value.evaluate(), value.into());
            assert_eq!(result.exceptions.evaluate(), flags.into());
        }
        let result = ctx
            .fp_reciprocal_sqrt_step(
                &node(&ctx, 0, 32),
                &node(&ctx, 0x7f800000, 32),
                FpFormat::Single,
                &node(&ctx, 0, 64),
            )
            .unwrap();
        assert_eq!(result.value.evaluate(), 0x3fc00000u32.into());
        assert_eq!(result.exceptions.evaluate(), 0u32.into());
    }
}
