//! Symbolic exponent scaling and the architectural SVE approximation primitives.

use super::*;

impl Builder<'_> {
    fn coefficient(&self, index: &NodeHandle, values: &[u64]) -> Result<NodeHandle, String> {
        if values.len() == 1 {
            return self.c(values[0], self.format.bits());
        }
        let bit = values.len().ilog2() - 1;
        let high = self.nonzero(&self.bit(index, bit)?)?;
        let midpoint = values.len() / 2;
        self.ite(
            &high,
            &self.coefficient(index, &values[midpoint..])?,
            &self.coefficient(index, &values[..midpoint])?,
        )
    }

    fn fp_abs(&self, operand: &NodeHandle) -> Result<NodeHandle, String> {
        let nan = self.unpack(operand)?.nan;
        self.ite(
            &self.all(&[nan, self.control_bit(1)?])?,
            operand,
            &self.and(
                operand,
                &self.c((1u64 << (self.format.bits() - 1)) - 1, self.format.bits())?,
            )?,
        )
    }
}

impl ArmContext {
    /// Scale a floating encoding by a signed power of two, returning value and FPSR increments.
    pub(in crate::execution) fn fp_scale(
        &self,
        operand: &NodeHandle,
        scale: &NodeHandle,
        format: FpFormat,
        fpcr: &NodeHandle,
    ) -> Result<FpResult, String> {
        let x = Builder::new(&self.ast, format, fpcr)?;
        let a = x.unpack(operand)?;
        let raw_exp =
            AstContext::extract(&self.ast, format.bits() - 2, format.fraction(), operand)?;
        let raw_exp = x.resize(&raw_exp, 32)?;
        let lower = x.sub(&x.signed(-(format.fraction() as i32 + 1))?, &raw_exp)?;
        let upper = x.sub(
            &x.c((1 << format.exponent()) + format.fraction() as u64, 32)?,
            &raw_exp,
        )?;
        let signed_resize = |value: &NodeHandle, bits| {
            if bits > value.bitvector_size() {
                AstContext::sx(&self.ast, bits - value.bitvector_size(), value)
            } else {
                x.resize(value, bits)
            }
        };
        // Clamp before narrowing: the full signed 64-bit scale can exceed i32.
        let lower = signed_resize(&lower, scale.bitvector_size())?;
        let upper = signed_resize(&upper, scale.bitvector_size())?;
        let clamped = x.ite(
            &AstContext::bvslt(&self.ast, scale, &lower)?,
            &lower,
            &x.ite(&AstContext::bvsgt(&self.ast, scale, &upper)?, &upper, scale)?,
        )?;
        let finite = x.round(
            &x.scaled(&a)?,
            &x.add(&a.exponent, &signed_resize(&clamped, 32)?)?,
            &a.sign,
        )?;
        let (nan, nan_value, nan_flags) = x.nan_result(&[&a])?;
        let special = x.any(&[a.zero.clone(), a.infinity.clone(), nan.clone()])?;
        let value = x.ite(
            &nan,
            &nan_value,
            &x.ite(
                &a.zero,
                &x.sign_value(&a.sign, &x.c(0, format.bits())?)?,
                &x.ite(&a.infinity, &a.raw, &finite.value)?,
            )?,
        )?;
        let exceptions = x.or(
            &x.input_flags(&[&a])?,
            &x.ite(
                &special,
                &nan_flags,
                &x.or(&finite.exceptions, &x.processed_denormal_flag(&a)?)?,
            )?,
        )?;
        Ok(FpResult { value, exceptions })
    }

    /// Return the unbiased base-two exponent as an integer, including FPLogB special cases.
    pub(in crate::execution) fn fp_logb(
        &self,
        operand: &NodeHandle,
        format: FpFormat,
        fpcr: &NodeHandle,
    ) -> Result<FpResult, String> {
        let x = Builder::new(&self.ast, format, fpcr)?;
        let a = x.unpack(operand)?;
        let minimum = x.power(format.bits() - 1, format.bits())?;
        let maximum = x.c((1u64 << (format.bits() - 1)) - 1, format.bits())?;
        let exponent = if format.bits() > 32 {
            AstContext::sx(&self.ast, format.bits() - 32, &a.exponent)?
        } else {
            x.resize(&a.exponent, format.bits())?
        };
        let invalid = x.any(&[a.nan.clone(), a.zero.clone()])?;
        let value = x.ite(
            &invalid,
            &minimum,
            &x.ite(&a.infinity, &maximum, &exponent)?,
        )?;
        let exceptions = x.or(
            &x.input_flags(&[&a])?,
            &x.or(&x.flag(&invalid, 1)?, &x.processed_denormal_flag(&a)?)?,
        )?;
        Ok(FpResult { value, exceptions })
    }

    /// Compute FPExpA from the encoded exponent and a symbolic architectural table index.
    pub(in crate::execution) fn fp_exp_approximation(
        &self,
        operand: &NodeHandle,
        format: FpFormat,
    ) -> Result<NodeHandle, String> {
        let control = AstContext::bitvector(&self.ast, 0u32.into(), 32)?;
        let x = Builder::new(&self.ast, format, &control)?;
        let (index_bits, values) = match format {
            FpFormat::Half => (5, tables::EXP_COEFFICIENTS_16),
            FpFormat::Single => (6, tables::EXP_COEFFICIENTS_32),
            FpFormat::Double => (6, tables::EXP_COEFFICIENTS_64),
            _ => return Err(OPERANDS.into()),
        };
        let index = AstContext::extract(&self.ast, index_bits - 1, 0, operand)?;
        let exponent = AstContext::extract(
            &self.ast,
            index_bits + format.exponent() - 1,
            index_bits,
            operand,
        )?;
        x.or(
            &x.fixed_shift(
                &x.resize(&exponent, format.bits())?,
                format.fraction(),
                true,
            )?,
            &x.coefficient(&index, values)?,
        )
    }

    /// Evaluate one FPTrig primitive with symbolic sign selection and IEEE754 exceptions.
    pub(in crate::execution) fn fp_trig(
        &self,
        name: &str,
        a: &NodeHandle,
        b: &NodeHandle,
        immediate: u32,
        fpcr: &NodeHandle,
    ) -> Result<FpResult, String> {
        let format = match a.bitvector_size() {
            16 => FpFormat::Half,
            32 => FpFormat::Single,
            64 => FpFormat::Double,
            _ => return Err(OPERANDS.into()),
        };
        let x = Builder::new(&self.ast, format, fpcr)?;
        let bits = format.bits();
        match name {
            "ftmad" => {
                if immediate >= 8 {
                    return Err(OPERANDS.into());
                }
                let index = x.or(
                    &x.c(immediate as u64, 4)?,
                    &x.fixed_shift(&x.resize(&x.bit(b, bits - 1)?, 4)?, 3, true)?,
                )?;
                let values = match format {
                    FpFormat::Half => tables::TRIG_COEFFICIENTS_16,
                    FpFormat::Single => tables::TRIG_COEFFICIENTS_32,
                    _ => tables::TRIG_COEFFICIENTS_64,
                };
                self.fp_fma(
                    a,
                    &x.fp_abs(b)?,
                    &x.coefficient(&index, values)?,
                    format,
                    fpcr,
                )
            }
            "ftsmul" => {
                let mut result = self.fp_binary(FpBinaryOp::Mul, a, a, format, fpcr)?;
                let magnitude = x.and(&result.value, &x.c((1u64 << (bits - 1)) - 1, bits)?)?;
                let signed = x.sign_value(&x.bit(b, 0)?, &magnitude)?;
                result.value = x.ite(&x.unpack(&result.value)?.nan, &result.value, &signed)?;
                Ok(result)
            }
            "ftssel" => {
                let one = x.sign_value(
                    &x.bit(b, 1)?,
                    &x.c((format.bias() as u64) << format.fraction(), bits)?,
                )?;
                let selected = x.ite(
                    &x.nonzero(&x.bit(b, 1)?)?,
                    &self.fp_negate_controlled(a, fpcr)?,
                    a,
                )?;
                Ok(FpResult {
                    value: x.ite(&x.nonzero(&x.bit(b, 0)?)?, &one, &selected)?,
                    exceptions: x.c(0, 32)?,
                })
            }
            _ => Err(OPERANDS.into()),
        }
    }
}
