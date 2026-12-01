//! Ordered comparisons and min/max with Arm alternative floating-point handling.

use super::*;

impl Builder<'_> {
    fn comparison_value(&self, operand: &Parts) -> Result<NodeHandle, String> {
        self.ite(
            &operand.zero,
            &self.sign_value(&operand.sign, &self.c(0, self.format.bits())?)?,
            &operand.raw,
        )
    }

    fn relation(
        &self,
        a: &Parts,
        b: &Parts,
    ) -> Result<(NodeHandle, NodeHandle, NodeHandle), String> {
        let av = self.comparison_value(a)?;
        let bv = self.comparison_value(b)?;
        let unordered = self.any(&[a.nan.clone(), b.nan.clone()])?;
        let ordered = self.not(&unordered)?;
        let both_zero = self.all(&[a.zero.clone(), b.zero.clone()])?;
        let equal = self.all(&[
            ordered.clone(),
            self.any(&[both_zero.clone(), self.eq(&av, &bv)?])?,
        ])?;
        let negative = self.nonzero(&a.sign)?;
        let magnitude_less = self.ite(
            &negative,
            &AstContext::bvugt(self.ast, &av, &bv)?,
            &AstContext::bvult(self.ast, &av, &bv)?,
        )?;
        let less = self.ite(&self.eq(&a.sign, &b.sign)?, &magnitude_less, &negative)?;
        let less = self.all(&[ordered, self.not(&both_zero)?, less])?;
        Ok((equal, less, unordered))
    }
}

fn format(bits: u32) -> Result<FpFormat, String> {
    match bits {
        16 => Ok(FpFormat::Half),
        32 => Ok(FpFormat::Single),
        64 => Ok(FpFormat::Double),
        _ => Err(OPERANDS.into()),
    }
}

impl ArmContext {
    /// Return equality, ordering, unordered status and FPSR events for two FP values.
    pub(in crate::execution) fn fp_relation(
        &self,
        a: &NodeHandle,
        b: &NodeHandle,
        fpcr: &NodeHandle,
        signal_all: bool,
    ) -> Result<(NodeHandle, NodeHandle, NodeHandle, NodeHandle), String> {
        let x = Builder::new(&self.ast, format(a.bitvector_size())?, fpcr)?;
        let a = x.unpack(a)?;
        let b = x.unpack(b)?;
        let (equal, less, unordered) = x.relation(&a, &b)?;
        let invalid = if signal_all {
            unordered.clone()
        } else {
            x.any(&[a.signaling.clone(), b.signaling.clone()])?
        };
        let flags = x.or(
            &x.input_flags(&[&a, &b])?,
            &x.ite(
                &unordered,
                &x.flag(&invalid, 1)?,
                &x.processed_denormal_flags(&[&a, &b])?,
            )?,
        )?;
        Ok((equal, less, unordered, flags))
    }

    /// Select an FP minimum/maximum, including numeric and AH propagation rules.
    pub(in crate::execution) fn fp_minmax(
        &self,
        a: &NodeHandle,
        b: &NodeHandle,
        fpcr: &NodeHandle,
        maximum: bool,
        numeric: bool,
    ) -> Result<FpResult, String> {
        let x = Builder::new(&self.ast, format(a.bitvector_size())?, fpcr)?;
        let mut a = x.unpack(a)?;
        let mut b = x.unpack(b)?;
        let input_flags = x.input_flags(&[&a, &b])?;
        if numeric {
            // The number variants replace a lone QNaN by the non-selected infinity.
            // Their FMAX/FMIN call disables the alternate second-operand rule.
            let aq = x.all(&[a.nan.clone(), x.not(&a.signaling)?])?;
            let bq = x.all(&[b.nan.clone(), x.not(&b.signaling)?])?;
            let replace = x.not(&x.all(&[x.control_bit(1)?, a.nan.clone(), b.nan.clone()])?)?;
            let infinity = x.infinity(&x.c(u64::from(maximum), 1)?)?;
            let av = x.ite(
                &x.all(&[replace.clone(), aq.clone(), x.not(&bq)?])?,
                &infinity,
                &a.raw,
            )?;
            let bv = x.ite(&x.all(&[replace, bq, x.not(&aq)?])?, &infinity, &b.raw)?;
            a = x.unpack(&av)?;
            b = x.unpack(&bv)?;
        }
        let (_, less, _) = x.relation(&a, &b)?;
        let select_a = if maximum { x.not(&less)? } else { less };
        let selected_raw = x.ite(&select_a, &a.raw, &b.raw)?;
        let selected = x.unpack(&selected_raw)?;
        let ah = x.control_bit(1)?;
        let control = if numeric {
            x.control.clone()
        } else {
            x.ite(
                &ah,
                &x.and(&x.control, &x.c(!((1u32 << 24) | (1u32 << 19)) as u64, 32)?)?,
                &x.control,
            )?
        };
        let rounding = Builder::new(&self.ast, x.format, &control)?;
        let finite = rounding.round(&x.scaled(&selected)?, &selected.exponent, &selected.sign)?;
        let zero_sign = if maximum {
            x.and(&a.sign, &b.sign)?
        } else {
            x.or(&a.sign, &b.sign)?
        };
        let zero_sign = if numeric {
            zero_sign
        } else {
            x.ite(
                &x.all(&[ah.clone(), a.zero.clone(), b.zero.clone()])?,
                &b.sign,
                &zero_sign,
            )?
        };
        let value = x.ite(
            &selected.zero,
            &x.sign_value(&zero_sign, &x.c(0, x.format.bits())?)?,
            &x.ite(&selected.infinity, &selected.raw, &finite.value)?,
        )?;
        let special = x.any(&[selected.zero, selected.infinity])?;
        let (nan, nan_value, nan_flags) = x.nan_result(&[&a, &b])?;
        let regular_flags = x.or(
            &x.ite(&special, &x.c(0, 32)?, &finite.exceptions)?,
            &x.processed_denormal_flags(&[&a, &b])?,
        )?;
        let alternate_nan = if numeric {
            x.eq(&x.c(0, 1)?, &x.c(1, 1)?)?
        } else {
            ah
        };
        // Plain AH min/max returns operand two unchanged for any NaN, including SNaN.
        let nan_value = x.ite(&alternate_nan, &x.comparison_value(&b)?, &nan_value)?;
        let nan_flags = x.ite(&alternate_nan, &x.c(1, 32)?, &nan_flags)?;
        Ok(FpResult {
            value: x.ite(&nan, &nan_value, &value)?,
            exceptions: x.or(&input_flags, &x.ite(&nan, &nan_flags, &regular_flags)?)?,
        })
    }
}
