//! Single-rounding pair products for default-NaN BF16 and SME FP16 accumulation.

use super::*;

impl Builder<'_> {
    /// Fuse two products for callers that require default NaNs and suppress FP events.
    pub(super) fn dot_pair_default_nan(
        &self,
        a: [&Parts; 2],
        b: [&Parts; 2],
        source_fraction: u32,
    ) -> Result<NodeHandle, String> {
        let product = |a: &Parts, b: &Parts| -> Result<_, String> {
            Ok((
                self.fixed_shift(
                    &self.binary(
                        BinaryOp::Mul,
                        &self.resize(&a.significand, self.width)?,
                        &self.resize(&b.significand, self.width)?,
                    )?,
                    self.point - 2 * source_fraction,
                    true,
                )?,
                self.add(&a.exponent, &b.exponent)?,
                self.xor(&a.sign, &b.sign)?,
            ))
        };
        let (p0, e0, s0) = product(a[0], b[0])?;
        let (p1, e1, s1) = product(a[1], b[1])?;
        let (magnitude, exponent, sign) = self.add_finite(&p0, &e0, &s0, &p1, &e1, &s1)?;
        let finite = self.round(&magnitude, &exponent, &sign)?;
        let inf0 = self.any(&[a[0].infinity.clone(), b[0].infinity.clone()])?;
        let inf1 = self.any(&[a[1].infinity.clone(), b[1].infinity.clone()])?;
        let invalid = self.any(&[
            self.all(&[a[0].zero.clone(), b[0].infinity.clone()])?,
            self.all(&[a[0].infinity.clone(), b[0].zero.clone()])?,
            self.all(&[a[1].zero.clone(), b[1].infinity.clone()])?,
            self.all(&[a[1].infinity.clone(), b[1].zero.clone()])?,
            self.all(&[inf0.clone(), inf1.clone(), self.not(&self.eq(&s0, &s1)?)?])?,
        ])?;
        let nan = self.any(&[
            a[0].nan.clone(),
            a[1].nan.clone(),
            b[0].nan.clone(),
            b[1].nan.clone(),
            invalid,
        ])?;
        self.ite(
            &nan,
            &self.default_nan()?,
            &self.ite(
                &self.any(&[inf0.clone(), inf1])?,
                &self.infinity(&self.ite(&inf0, &s0, &s1)?)?,
                &finite.value,
            )?,
        )
    }
}

impl ArmContext {
    /// Add a fused FP16 pair product to FP32 with ZA default-NaN and rounding rules.
    pub(in crate::execution) fn fp_half_dot_add(
        &self,
        acc: &NodeHandle,
        a: &NodeHandle,
        b: &NodeHandle,
        fpcr: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        let x = Builder::new(&self.ast, FpFormat::Single, fpcr)?;
        let control = x.or(&x.control, &x.c(1u64 << 25, 32)?)?;
        let x = Builder::new(&self.ast, FpFormat::Single, &control)?;
        let half = Builder::new(&self.ast, FpFormat::Half, &control)?;
        let element = |pair: &NodeHandle, lane: u32| {
            half.unpack(&AstContext::extract(
                &self.ast,
                lane * 16 + 15,
                lane * 16,
                pair,
            )?)
        };
        let a0 = element(a, 0)?;
        let a1 = element(a, 1)?;
        let b0 = element(b, 0)?;
        let b1 = element(b, 1)?;
        let product = x.dot_pair_default_nan([&a0, &a1], [&b0, &b1], 10)?;
        Ok(self
            .fp_binary(FpBinaryOp::Add, acc, &product, FpFormat::Single, &control)?
            .value)
    }
}
