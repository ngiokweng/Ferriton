//! IEEE754 arithmetic expressed as integer bitvector operations with explicit rounding.

use super::*;

#[path = "execution_aarch64_fp_compare.rs"]
mod compare;
#[path = "execution_aarch64_fp_dot.rs"]
mod dot;
#[path = "execution_aarch64_fp_estimate.rs"]
mod estimate;
#[path = "execution_aarch64_fp_js.rs"]
mod javascript;
#[path = "execution_aarch64_fp_tables.rs"]
mod tables;
#[path = "execution_aarch64_fp_transcendental.rs"]
mod transcendental;

/// Binary IEEE754 interchange format used by scalar and Advanced SIMD instructions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FpFormat {
    Half,
    BFloat,
    Single,
    Double,
}

impl FpFormat {
    /// Return the interchange width in bits.
    pub(super) fn bits(self) -> u32 {
        match self {
            Self::Half | Self::BFloat => 16,
            Self::Single => 32,
            Self::Double => 64,
        }
    }
    /// Return the number of explicitly encoded fraction bits.
    pub(super) fn fraction(self) -> u32 {
        match self {
            Self::Half => 10,
            Self::BFloat => 7,
            Self::Single => 23,
            Self::Double => 52,
        }
    }
    /// Return the number of exponent bits.
    pub(super) fn exponent(self) -> u32 {
        self.bits() - self.fraction() - 1
    }
    fn bias(self) -> i32 {
        (1i32 << (self.exponent() - 1)) - 1
    }
}

/// Arithmetic operation; subtraction preserves the original NaN payload signs.
#[derive(Clone, Copy, Debug)]
pub(super) enum FpBinaryOp {
    Add,
    Sub,
    Mul,
    Div,
}

/// Rounded interchange value and a 32-bit mask of cumulative FPSR exception bits.
pub(super) struct FpResult {
    /// Interchange encoding whose width is determined by the selected format.
    pub value: NodeHandle,
    /// IOC, DZC, OFC, UFC, IXC and IDC increments, before merging into FPSR.
    pub exceptions: NodeHandle,
}

struct Parts {
    raw: NodeHandle,
    sign: NodeHandle,
    exponent: NodeHandle,
    significand: NodeHandle,
    zero: NodeHandle,
    infinity: NodeHandle,
    nan: NodeHandle,
    signaling: NodeHandle,
    input_denormal: NodeHandle,
}

struct Builder<'a> {
    ast: &'a ContextHandle,
    format: FpFormat,
    control: NodeHandle,
    width: u32,
    point: u32,
    alternative_half: bool,
    round_odd: bool,
    odd_overflow_to_inf: bool,
}

impl<'a> Builder<'a> {
    fn new(ast: &'a ContextHandle, format: FpFormat, control: &NodeHandle) -> Result<Self, String> {
        let control = if control.bitvector_size() == 32 {
            control.clone()
        } else {
            AstContext::extract(ast, 31, 0, control)?
        };
        let precision = format.fraction() + 1;
        Ok(Self {
            ast,
            format,
            control,
            width: 4 * precision + 16,
            point: 3 * precision + 6,
            alternative_half: false,
            round_odd: false,
            odd_overflow_to_inf: false,
        })
    }
    fn c(&self, value: u64, width: u32) -> Result<NodeHandle, String> {
        AstContext::bitvector(self.ast, value.into(), width)
    }
    fn signed(&self, value: i32) -> Result<NodeHandle, String> {
        self.c(value as u32 as u64, 32)
    }
    fn power(&self, bit: u32, width: u32) -> Result<NodeHandle, String> {
        AstContext::bitvector(self.ast, BigUint::from(1u32) << bit as usize, width)
    }
    fn binary(&self, op: BinaryOp, a: &NodeHandle, b: &NodeHandle) -> Result<NodeHandle, String> {
        AstContext::binary(self.ast, op, a, b)
    }
    fn add(&self, a: &NodeHandle, b: &NodeHandle) -> Result<NodeHandle, String> {
        self.binary(BinaryOp::Add, a, b)
    }
    fn sub(&self, a: &NodeHandle, b: &NodeHandle) -> Result<NodeHandle, String> {
        self.binary(BinaryOp::Sub, a, b)
    }
    fn and(&self, a: &NodeHandle, b: &NodeHandle) -> Result<NodeHandle, String> {
        self.binary(BinaryOp::And, a, b)
    }
    fn or(&self, a: &NodeHandle, b: &NodeHandle) -> Result<NodeHandle, String> {
        self.binary(BinaryOp::Or, a, b)
    }
    fn xor(&self, a: &NodeHandle, b: &NodeHandle) -> Result<NodeHandle, String> {
        self.binary(BinaryOp::Xor, a, b)
    }
    fn eq(&self, a: &NodeHandle, b: &NodeHandle) -> Result<NodeHandle, String> {
        AstContext::equal(self.ast, a, b)
    }
    fn nonzero(&self, a: &NodeHandle) -> Result<NodeHandle, String> {
        AstContext::distinct(self.ast, a, &self.c(0, a.bitvector_size())?)
    }
    fn all(&self, a: &[NodeHandle]) -> Result<NodeHandle, String> {
        match a {
            [one] => Ok(one.clone()),
            [] => self.eq(&self.c(0, 1)?, &self.c(0, 1)?),
            _ => AstContext::land_many(self.ast, a),
        }
    }
    fn any(&self, a: &[NodeHandle]) -> Result<NodeHandle, String> {
        match a {
            [one] => Ok(one.clone()),
            [] => self.eq(&self.c(0, 1)?, &self.c(1, 1)?),
            _ => AstContext::lor_many(self.ast, a),
        }
    }
    fn not(&self, a: &NodeHandle) -> Result<NodeHandle, String> {
        AstContext::lnot(self.ast, a)
    }
    fn ite(
        &self,
        condition: &NodeHandle,
        yes: &NodeHandle,
        no: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        AstContext::ite(self.ast, condition, yes, no)
    }
    fn resize(&self, a: &NodeHandle, width: u32) -> Result<NodeHandle, String> {
        if width < a.bitvector_size() {
            AstContext::extract(self.ast, width - 1, 0, a)
        } else {
            AstContext::zx(self.ast, width - a.bitvector_size(), a)
        }
    }
    fn bit(&self, a: &NodeHandle, bit: u32) -> Result<NodeHandle, String> {
        AstContext::extract(self.ast, bit, bit, a)
    }
    fn control_bit(&self, bit: u32) -> Result<NodeHandle, String> {
        self.nonzero(&self.bit(&self.control, bit)?)
    }
    fn shift(&self, a: &NodeHandle, shift: &NodeHandle, left: bool) -> Result<NodeHandle, String> {
        self.binary(
            if left { BinaryOp::Shl } else { BinaryOp::Lshr },
            a,
            &self.resize(shift, a.bitvector_size())?,
        )
    }
    fn fixed_shift(&self, a: &NodeHandle, shift: u32, left: bool) -> Result<NodeHandle, String> {
        self.shift(a, &self.c(shift as u64, 32)?, left)
    }
    fn flag(&self, condition: &NodeHandle, flag: u64) -> Result<NodeHandle, String> {
        self.ite(condition, &self.c(flag, 32)?, &self.c(0, 32)?)
    }
    fn flush(&self) -> Result<NodeHandle, String> {
        self.control_bit(if self.format == FpFormat::Half {
            19
        } else {
            24
        })
    }
    fn alternative(&self) -> Result<NodeHandle, String> {
        if self.alternative_half && self.format == FpFormat::Half {
            self.control_bit(26)
        } else {
            self.eq(&self.c(0, 1)?, &self.c(1, 1)?)
        }
    }
    fn mode(&self, mode: u64) -> Result<NodeHandle, String> {
        self.eq(
            &AstContext::extract(self.ast, 23, 22, &self.control)?,
            &self.c(mode, 2)?,
        )
    }
    fn negative_round(&self) -> Result<NodeHandle, String> {
        self.mode(2)
    }
    fn sign_value(&self, sign: &NodeHandle, magnitude: &NodeHandle) -> Result<NodeHandle, String> {
        self.or(
            &self.fixed_shift(
                &self.resize(sign, self.format.bits())?,
                self.format.bits() - 1,
                true,
            )?,
            magnitude,
        )
    }
    fn infinity(&self, sign: &NodeHandle) -> Result<NodeHandle, String> {
        self.sign_value(
            sign,
            &self.c(
                ((1u64 << self.format.exponent()) - 1) << self.format.fraction(),
                self.format.bits(),
            )?,
        )
    }
    fn default_nan(&self) -> Result<NodeHandle, String> {
        self.sign_value(
            &self.bit(&self.control, 1)?,
            &self.c(
                (((1u64 << self.format.exponent()) - 1) << self.format.fraction())
                    | (1u64 << (self.format.fraction() - 1)),
                self.format.bits(),
            )?,
        )
    }

    fn log2(&self, value: &NodeHandle) -> Result<NodeHandle, String> {
        let mut shifted = value.clone();
        let mut result = self.c(0, 32)?;
        let mut step = 1;
        while step * 2 < value.bitvector_size() {
            step *= 2;
        }
        while step != 0 {
            let high = AstContext::bvuge(
                self.ast,
                &shifted,
                &self.power(step, value.bitvector_size())?,
            )?;
            shifted = self.ite(&high, &self.fixed_shift(&shifted, step, false)?, &shifted)?;
            result = self.add(
                &result,
                &self.ite(&high, &self.c(step as u64, 32)?, &self.c(0, 32)?)?,
            )?;
            step /= 2;
        }
        Ok(result)
    }

    fn unpack(&self, raw: &NodeHandle) -> Result<Parts, String> {
        let f = self.format.fraction();
        let sign = self.bit(raw, self.format.bits() - 1)?;
        let exponent = AstContext::extract(self.ast, self.format.bits() - 2, f, raw)?;
        let fraction = AstContext::extract(self.ast, f - 1, 0, raw)?;
        let exp_zero = self.eq(&exponent, &self.c(0, self.format.exponent())?)?;
        let fraction_zero = self.eq(&fraction, &self.c(0, f)?)?;
        let exp_ones = self.eq(
            &exponent,
            &self.c((1u64 << self.format.exponent()) - 1, self.format.exponent())?,
        )?;
        let exp_ones = self.all(&[exp_ones, self.not(&self.alternative()?)?])?;
        let subnormal = self.all(&[exp_zero.clone(), self.not(&fraction_zero)?])?;
        let legacy_flush = self.all(&[self.control_bit(24)?, self.not(&self.control_bit(1)?)?])?;
        let flush_input = if self.format == FpFormat::Half {
            self.flush()?
        } else {
            self.any(&[legacy_flush.clone(), self.control_bit(0)?])?
        };
        // FIZ flushes inputs without IDC; AH disables the input side of FZ.
        let flushed = self.all(&[subnormal.clone(), flush_input])?;
        let infinity = self.all(&[exp_ones.clone(), fraction_zero.clone()])?;
        let nan = self.all(&[exp_ones, self.not(&fraction_zero)?])?;
        let signaling = self.all(&[
            nan.clone(),
            self.eq(&self.bit(&fraction, f - 1)?, &self.c(0, 1)?)?,
        ])?;
        let zero = self.any(&[
            self.all(&[exp_zero.clone(), fraction_zero])?,
            flushed.clone(),
        ])?;
        let hidden = self.ite(
            &exp_zero,
            &self.c(0, self.width)?,
            &self.power(f, self.width)?,
        )?;
        let significand = self.or(&self.resize(&fraction, self.width)?, &hidden)?;
        let significand = self.ite(&zero, &self.c(0, self.width)?, &significand)?;
        let leading = self.log2(&significand)?;
        let normalization = self.sub(&self.c(f as u64, 32)?, &leading)?;
        let significand = self.shift(&significand, &normalization, true)?;
        let exponent = self.sub(
            &self.ite(&exp_zero, &self.c(1, 32)?, &self.resize(&exponent, 32)?)?,
            &self.c(self.format.bias() as u64, 32)?,
        )?;
        let exponent = self.sub(&exponent, &normalization)?;
        let input_denormal = if self.format == FpFormat::Half {
            self.eq(&self.c(0, 1)?, &self.c(1, 1)?)?
        } else {
            self.all(&[subnormal, legacy_flush])?
        };
        Ok(Parts {
            raw: raw.clone(),
            sign,
            exponent,
            significand,
            zero,
            infinity,
            nan,
            signaling,
            input_denormal,
        })
    }

    fn jam(&self, value: &NodeHandle, amount: &NodeHandle) -> Result<NodeHandle, String> {
        let shifted = self.shift(value, amount, false)?;
        let restored = self.shift(&shifted, amount, true)?;
        let lost = self.nonzero(&self.xor(value, &restored)?)?;
        self.or(
            &shifted,
            &self.ite(
                &lost,
                &self.c(1, value.bitvector_size())?,
                &self.c(0, value.bitvector_size())?,
            )?,
        )
    }

    fn add_finite(
        &self,
        a: &NodeHandle,
        ea: &NodeHandle,
        sa: &NodeHandle,
        b: &NodeHandle,
        eb: &NodeHandle,
        sb: &NodeHandle,
    ) -> Result<(NodeHandle, NodeHandle, NodeHandle), String> {
        let a_exp_larger = AstContext::bvsge(self.ast, ea, eb)?;
        let exponent = self.ite(&a_exp_larger, ea, eb)?;
        let a = self.jam(a, &self.sub(&exponent, ea)?)?;
        let b = self.jam(b, &self.sub(&exponent, eb)?)?;
        let same_sign = self.eq(sa, sb)?;
        let a_larger = AstContext::bvuge(self.ast, &a, &b)?;
        let magnitude = self.ite(
            &same_sign,
            &self.add(&a, &b)?,
            &self.ite(&a_larger, &self.sub(&a, &b)?, &self.sub(&b, &a)?)?,
        )?;
        let zero_sign = self.ite(&self.negative_round()?, &self.c(1, 1)?, &self.c(0, 1)?)?;
        let sign = self.ite(
            &same_sign,
            sa,
            &self.ite(
                &self.nonzero(&magnitude)?,
                &self.ite(&a_larger, sa, sb)?,
                &zero_sign,
            )?,
        )?;
        Ok((magnitude, exponent, sign))
    }

    fn round_increment(
        &self,
        sign: &NodeHandle,
        truncated: &NodeHandle,
        remainder: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        if self.round_odd {
            return self.eq(&self.c(0, 1)?, &self.c(1, 1)?);
        }
        let half = self.power(remainder.bitvector_size() - 1, remainder.bitvector_size())?;
        let nearest = self.any(&[
            AstContext::bvugt(self.ast, remainder, &half)?,
            self.all(&[
                self.eq(remainder, &half)?,
                self.nonzero(&self.bit(truncated, 0)?)?,
            ])?,
        ])?;
        let positive = self.eq(sign, &self.c(0, 1)?)?;
        let inexact = self.nonzero(remainder)?;
        self.any(&[
            self.all(&[self.mode(0)?, nearest])?,
            self.all(&[self.mode(1)?, positive.clone(), inexact.clone()])?,
            self.all(&[self.mode(2)?, self.not(&positive)?, inexact])?,
        ])
    }

    fn round(
        &self,
        magnitude: &NodeHandle,
        exponent: &NodeHandle,
        sign: &NodeHandle,
    ) -> Result<FpResult, String> {
        let f = self.format.fraction();
        let nonzero = self.nonzero(magnitude)?;
        let leading = self.log2(magnitude)?;
        let right = AstContext::bvuge(self.ast, &leading, &self.c(self.point as u64, 32)?)?;
        let difference = self.sub(&leading, &self.c(self.point as u64, 32)?)?;
        let magnitude = self.ite(
            &right,
            &self.jam(magnitude, &difference)?,
            &self.shift(
                magnitude,
                &self.sub(&self.c(self.point as u64, 32)?, &leading)?,
                true,
            )?,
        )?;
        let exponent = self.add(exponent, &difference)?;
        let emin = 1 - self.format.bias();
        let tiny = self.all(&[
            nonzero.clone(),
            AstContext::bvslt(self.ast, &exponent, &self.signed(emin)?)?,
        ])?;
        let discard = self.point - f;
        // AH tests tininess after precision rounding with an unbounded exponent.
        // Rounding the constrained subnormal to the minimum normal is a different test.
        let unconstrained_remainder = AstContext::extract(self.ast, discard - 1, 0, &magnitude)?;
        let unconstrained_truncated = self.fixed_shift(&magnitude, discard, false)?;
        let unconstrained_increment =
            self.round_increment(sign, &unconstrained_truncated, &unconstrained_remainder)?;
        let unconstrained_carry = self.all(&[
            unconstrained_increment,
            self.eq(
                &unconstrained_truncated,
                &self.c((1u64 << (f + 1)) - 1, self.width)?,
            )?,
        ])?;
        let rounded_exponent = self.add(
            &exponent,
            &self.ite(&unconstrained_carry, &self.c(1, 32)?, &self.c(0, 32)?)?,
        )?;
        let tiny_after = self.all(&[
            nonzero.clone(),
            AstContext::bvslt(self.ast, &rounded_exponent, &self.signed(emin)?)?,
        ])?;
        let underflow_tiny = self.ite(&self.control_bit(1)?, &tiny_after, &tiny)?;
        let magnitude = self.ite(
            &tiny,
            &self.jam(&magnitude, &self.sub(&self.signed(emin)?, &exponent)?)?,
            &magnitude,
        )?;
        let exponent = self.ite(&tiny, &self.signed(emin)?, &exponent)?;
        let remainder = AstContext::extract(self.ast, discard - 1, 0, &magnitude)?;
        let inexact = self.nonzero(&remainder)?;
        let truncated = self.fixed_shift(&magnitude, discard, false)?;
        let positive = self.eq(sign, &self.c(0, 1)?)?;
        let increment = self.round_increment(sign, &truncated, &remainder)?;
        let rounded = self.add(
            &truncated,
            &self.ite(&increment, &self.c(1, self.width)?, &self.c(0, self.width)?)?,
        )?;
        let rounded = if self.round_odd {
            self.ite(
                &inexact,
                &self.or(&truncated, &self.c(1, self.width)?)?,
                &truncated,
            )?
        } else {
            rounded
        };
        let carry = AstContext::bvuge(self.ast, &rounded, &self.power(f + 1, self.width)?)?;
        let significand = self.ite(&carry, &self.fixed_shift(&rounded, 1, false)?, &rounded)?;
        let exponent = self.add(
            &exponent,
            &self.ite(&carry, &self.c(1, 32)?, &self.c(0, 32)?)?,
        )?;
        let normal = AstContext::bvuge(self.ast, &significand, &self.power(f, self.width)?)?;
        let biased = self.ite(
            &normal,
            &self.add(&exponent, &self.c(self.format.bias() as u64, 32)?)?,
            &self.c(0, 32)?,
        )?;
        let overflow = self.all(&[
            nonzero.clone(),
            AstContext::bvsgt(
                self.ast,
                &exponent,
                &self.ite(
                    &self.alternative()?,
                    &self.signed(self.format.bias() + 1)?,
                    &self.signed(self.format.bias())?,
                )?,
            )?,
        ])?;
        let fraction = AstContext::extract(self.ast, f - 1, 0, &significand)?;
        let magnitude_encoding = self.or(
            &self.fixed_shift(&self.resize(&biased, self.format.bits())?, f, true)?,
            &self.resize(&fraction, self.format.bits())?,
        )?;
        let rounded_value = self.sign_value(sign, &magnitude_encoding)?;
        let overflow_to_inf = if self.round_odd {
            self.eq(
                &self.c(u64::from(self.odd_overflow_to_inf), 1)?,
                &self.c(1, 1)?,
            )?
        } else {
            self.any(&[
                self.mode(0)?,
                self.all(&[self.mode(1)?, positive.clone()])?,
                self.all(&[self.mode(2)?, self.not(&positive)?])?,
            ])?
        };
        let max_finite = self.sign_value(
            sign,
            &self.c(
                (((1u64 << self.format.exponent()) - 2) << f) | ((1u64 << f) - 1),
                self.format.bits(),
            )?,
        )?;
        let overflow_value = self.ite(
            &self.alternative()?,
            &self.sign_value(sign, &self.c(0x7fff, self.format.bits())?)?,
            &self.ite(&overflow_to_inf, &self.infinity(sign)?, &max_finite)?,
        )?;
        let flushed = self.all(&[underflow_tiny.clone(), self.flush()?])?;
        let signed_zero = self.sign_value(sign, &self.c(0, self.format.bits())?)?;
        let value = self.ite(
            &nonzero,
            &self.ite(
                &flushed,
                &signed_zero,
                &self.ite(&overflow, &overflow_value, &rounded_value)?,
            )?,
            &signed_zero,
        )?;
        let underflow = self.any(&[
            flushed.clone(),
            self.all(&[
                underflow_tiny,
                self.any(&[inexact.clone(), self.control_bit(11)?])?,
            ])?,
        ])?;
        let inexact = self.all(&[
            nonzero,
            self.ite(
                &flushed,
                &self.control_bit(1)?,
                &self.any(&[inexact, overflow.clone()])?,
            )?,
        ])?;
        let exceptions = self.or(
            &self.ite(
                &self.all(&[overflow.clone(), self.alternative()?])?,
                &self.c(1, 32)?,
                &self.flag(&overflow, 4)?,
            )?,
            &self.or(&self.flag(&underflow, 8)?, &self.flag(&inexact, 16)?)?,
        )?;
        let exceptions = self.ite(
            &self.all(&[overflow, self.alternative()?])?,
            &self.c(1, 32)?,
            &exceptions,
        )?;
        Ok(FpResult { value, exceptions })
    }

    fn nan_result(
        &self,
        operands: &[&Parts],
    ) -> Result<(NodeHandle, NodeHandle, NodeHandle), String> {
        let mut selected = self.default_nan()?;
        for operand in operands.iter().rev() {
            selected = self.ite(&operand.nan, &operand.raw, &selected)?;
        }
        for operand in operands.iter().rev() {
            selected = self.ite(&operand.signaling, &operand.raw, &selected)?;
        }
        // FPMulAdd passes addend, first multiplicand, second multiplicand.
        // AH chooses by register order even when a later operand signals.
        let alternative = match operands {
            [a, b] => self.ite(&a.nan, &a.raw, &b.raw)?,
            [c, a, b] => self.ite(&a.nan, &a.raw, &self.ite(&b.nan, &b.raw, &c.raw)?)?,
            _ => selected.clone(),
        };
        selected = self.ite(&self.control_bit(1)?, &alternative, &selected)?;
        selected = self.or(
            &selected,
            &self.power(self.format.fraction() - 1, self.format.bits())?,
        )?;
        selected = self.ite(&self.control_bit(25)?, &self.default_nan()?, &selected)?;
        let any_nan = self.any(
            &operands
                .iter()
                .map(|operand| operand.nan.clone())
                .collect::<Vec<_>>(),
        )?;
        let any_signaling = self.any(
            &operands
                .iter()
                .map(|operand| operand.signaling.clone())
                .collect::<Vec<_>>(),
        )?;
        Ok((any_nan, selected, self.flag(&any_signaling, 1)?))
    }
    fn input_flags(&self, operands: &[&Parts]) -> Result<NodeHandle, String> {
        self.flag(
            &self.any(
                &operands
                    .iter()
                    .map(|operand| operand.input_denormal.clone())
                    .collect::<Vec<_>>(),
            )?,
            128,
        )
    }
    fn processed_denormal_flag(&self, operand: &Parts) -> Result<NodeHandle, String> {
        if self.format == FpFormat::Half {
            return self.c(0, 32);
        }
        let exponent = AstContext::extract(
            self.ast,
            self.format.bits() - 2,
            self.format.fraction(),
            &operand.raw,
        )?;
        self.flag(
            &self.all(&[
                self.eq(&exponent, &self.c(0, self.format.exponent())?)?,
                self.not(&operand.zero)?,
                self.control_bit(1)?,
            ])?,
            128,
        )
    }
    fn processed_denormal_flags(&self, operands: &[&Parts]) -> Result<NodeHandle, String> {
        let mut flags = self.c(0, 32)?;
        for operand in operands {
            flags = self.or(&flags, &self.processed_denormal_flag(operand)?)?;
        }
        Ok(flags)
    }
    fn scaled(&self, operand: &Parts) -> Result<NodeHandle, String> {
        self.fixed_shift(
            &operand.significand,
            self.point - self.format.fraction(),
            true,
        )
    }
}

impl ArmContext {
    /// Widen FP16 operands without rounding or quieting NaNs, then perform one FP32 FMA.
    pub(super) fn fp_half_fma(
        &self,
        a: &NodeHandle,
        b: &NodeHandle,
        c: &NodeHandle,
        fpcr: &NodeHandle,
    ) -> Result<FpResult, String> {
        let half = Builder::new(&self.ast, FpFormat::Half, fpcr)?;
        let single = Builder::new(&self.ast, FpFormat::Single, fpcr)?;
        let promote = |raw: &NodeHandle| -> Result<NodeHandle, String> {
            let p = half.unpack(raw)?;
            let magnitude = single.fixed_shift(
                &single.resize(&p.significand, single.width)?,
                single.point - 10,
                true,
            )?;
            let finite = single.round(&magnitude, &p.exponent, &p.sign)?.value;
            // Preserve SNaN encodings so FPMulAdd selects NaNs and exceptions in addend-first order.
            let fraction = AstContext::extract(&self.ast, 9, 0, raw)?;
            let payload = single.fixed_shift(&single.resize(&fraction, 32)?, 13, true)?;
            let special = single.or(&single.infinity(&p.sign)?, &payload)?;
            single.ite(&single.any(&[p.nan, p.infinity])?, &special, &finite)
        };
        self.fp_fma(&promote(a)?, &promote(b)?, c, FpFormat::Single, fpcr)
    }

    /// Widened BF16 FMA with alternative FP exception and flushing rules.
    pub(super) fn fp_bfloat_fma(
        &self,
        a: &NodeHandle,
        b: &NodeHandle,
        c: &NodeHandle,
        fpcr: &NodeHandle,
    ) -> Result<FpResult, String> {
        let x = Builder::new(&self.ast, FpFormat::Single, fpcr)?;
        let ah = x.control_bit(1)?;
        let alternative = x.or(
            &x.and(&x.control, &x.c(!(3u32 << 22) as u64, 32)?)?,
            &x.c((1u64 << 24) | 1, 32)?,
        )?;
        let control = x.ite(&ah, &alternative, &x.control)?;
        let mut result = self.fp_fma(a, b, c, FpFormat::Single, &control)?;
        result.exceptions = x.ite(&ah, &x.c(0, 32)?, &result.exceptions)?;
        Ok(result)
    }

    /// Add a BF16 pair dot product, selecting standard or extended BF16 behavior.
    pub(super) fn fp_bfloat_dot(
        &self,
        acc: &NodeHandle,
        a: &NodeHandle,
        b: &NodeHandle,
        fpcr: &NodeHandle,
    ) -> Result<FpResult, String> {
        let x = Builder::new(&self.ast, FpFormat::Single, fpcr)?;
        let promote = |value: &NodeHandle, lane: u32| {
            AstContext::concat(
                &self.ast,
                &AstContext::extract(&self.ast, lane * 16 + 15, lane * 16, value)?,
                &x.c(0, 16)?,
            )
        };
        let a0 = promote(a, 0)?;
        let a1 = promote(a, 1)?;
        let b0 = promote(b, 0)?;
        let b1 = promote(b, 1)?;
        let standard_control = x.c((3u64 << 22) | (1u64 << 24) | (1u64 << 25), 32)?;
        let m0 = self.fp_binary_rounding(
            FpBinaryOp::Mul,
            &a0,
            &b0,
            FpFormat::Single,
            &standard_control,
            true,
        )?;
        let m1 = self.fp_binary_rounding(
            FpBinaryOp::Mul,
            &a1,
            &b1,
            FpFormat::Single,
            &standard_control,
            true,
        )?;
        let product = self.fp_binary_rounding(
            FpBinaryOp::Add,
            &m0.value,
            &m1.value,
            FpFormat::Single,
            &standard_control,
            true,
        )?;
        let standard = self.fp_binary_rounding(
            FpBinaryOp::Add,
            acc,
            &product.value,
            FpFormat::Single,
            &standard_control,
            true,
        )?;
        let standard_value = x.ite(
            &x.unpack(&standard.value)?.nan,
            &x.default_nan()?,
            &standard.value,
        )?;

        let extended_control = x.or(&x.control, &x.c(1u64 << 25, 32)?)?;
        let extended = Builder::new(&self.ast, FpFormat::Single, &extended_control)?;
        let a0 = extended.unpack(&a0)?;
        let a1 = extended.unpack(&a1)?;
        let b0 = extended.unpack(&b0)?;
        let b1 = extended.unpack(&b1)?;
        let product = extended.dot_pair_default_nan([&a0, &a1], [&b0, &b1], 23)?;
        let result = self.fp_binary(
            FpBinaryOp::Add,
            acc,
            &product,
            FpFormat::Single,
            &extended_control,
        )?;
        Ok(FpResult {
            value: x.ite(&x.control_bit(13)?, &result.value, &standard_value)?,
            exceptions: x.c(0, 32)?,
        })
    }

    /// Convert single precision to BF16, including alternative FP flushing controls.
    pub(super) fn fp_bfloat_convert(
        &self,
        a: &NodeHandle,
        fpcr: &NodeHandle,
    ) -> Result<FpResult, String> {
        let x = Builder::new(&self.ast, FpFormat::Single, fpcr)?;
        let ah = x.control_bit(1)?;
        let cleared = x.and(&x.control, &x.c(!(3u32 << 22) as u64, 32)?)?;
        let alternative = x.or(&cleared, &x.c((1u64 << 24) | 1, 32)?)?;
        let control = x.ite(&ah, &alternative, &x.control)?;
        let mut result = self.fp_convert(a, FpFormat::Single, FpFormat::BFloat, &control)?;
        result.exceptions = x.ite(&ah, &x.c(0, 32)?, &result.exceptions)?;
        Ok(result)
    }

    /// Round to an integral FP value within a signed 32- or 64-bit range.
    pub(super) fn fp_round_to_integral_n(
        &self,
        a: &NodeHandle,
        format: FpFormat,
        intbits: u32,
        rounding: u32,
        fpcr: &NodeHandle,
    ) -> Result<FpResult, String> {
        let x = Builder::new(&self.ast, format, fpcr)?;
        let integer = self.fp_to_integer(a, format, true, intbits, 0, rounding, fpcr)?;
        let converted = self.fp_from_integer(&integer.value, true, format, 0, fpcr)?;
        let invalid = x.nonzero(&x.and(&integer.exceptions, &x.c(1, 32)?)?)?;
        let minimum_encoding = (1u64 << (format.bits() - 1))
            | (((format.bias() as u64) + (intbits - 1) as u64) << format.fraction());
        let parts = x.unpack(a)?;
        let zero = x.eq(
            &x.and(
                &converted.value,
                &x.c((1u64 << (format.bits() - 1)) - 1, format.bits())?,
            )?,
            &x.c(0, format.bits())?,
        )?;
        let rounded = x.ite(
            &zero,
            &x.sign_value(&parts.sign, &x.c(0, format.bits())?)?,
            &converted.value,
        )?;
        Ok(FpResult {
            value: x.ite(&invalid, &x.c(minimum_encoding, format.bits())?, &rounded)?,
            exceptions: integer.exceptions,
        })
    }

    /// Compute one IEEE754 binary operation from symbolic encodings and FPCR controls.
    pub(super) fn fp_binary(
        &self,
        operation: FpBinaryOp,
        a: &NodeHandle,
        b: &NodeHandle,
        format: FpFormat,
        fpcr: &NodeHandle,
    ) -> Result<FpResult, String> {
        self.fp_binary_rounding(operation, a, b, format, fpcr, false)
    }

    /// Multiply with the FMULX zero-times-infinity result after architectural input flushing.
    pub(super) fn fp_multiply_extended(
        &self,
        a: &NodeHandle,
        b: &NodeHandle,
        format: FpFormat,
        fpcr: &NodeHandle,
    ) -> Result<FpResult, String> {
        let mut result = self.fp_binary(FpBinaryOp::Mul, a, b, format, fpcr)?;
        let x = Builder::new(&self.ast, format, fpcr)?;
        let a = x.unpack(a)?;
        let b = x.unpack(b)?;
        let special = x.any(&[
            x.all(&[a.zero.clone(), b.infinity.clone()])?,
            x.all(&[a.infinity.clone(), b.zero.clone()])?,
        ])?;
        let two = x.c(
            (format.bias() as u64 + 1) << format.fraction(),
            format.bits(),
        )?;
        let signed_two = x.sign_value(&x.xor(&a.sign, &b.sign)?, &two)?;
        result.value = x.ite(&special, &signed_two, &result.value)?;
        result.exceptions = x.ite(&special, &x.input_flags(&[&a, &b])?, &result.exceptions)?;
        Ok(result)
    }

    #[allow(clippy::too_many_arguments)]
    fn fp_binary_rounding(
        &self,
        operation: FpBinaryOp,
        a: &NodeHandle,
        b: &NodeHandle,
        format: FpFormat,
        fpcr: &NodeHandle,
        odd: bool,
    ) -> Result<FpResult, String> {
        let mut x = Builder::new(&self.ast, format, fpcr)?;
        x.round_odd = odd;
        // BFRound's overflow differs from FPRound with FPRounding_ODD.
        x.odd_overflow_to_inf = odd;
        let a = x.unpack(a)?;
        let b = x.unpack(b)?;
        let (any_nan, nan_value, nan_flags) = x.nan_result(&[&a, &b])?;
        let product_sign = x.xor(&a.sign, &b.sign)?;
        let (finite, invalid, special, special_value, divide_zero) = match operation {
            FpBinaryOp::Add | FpBinaryOp::Sub => {
                let sb = if matches!(operation, FpBinaryOp::Sub) {
                    x.xor(&b.sign, &x.c(1, 1)?)?
                } else {
                    b.sign.clone()
                };
                let (magnitude, exponent, result_sign) = x.add_finite(
                    &x.scaled(&a)?,
                    &a.exponent,
                    &a.sign,
                    &x.scaled(&b)?,
                    &b.exponent,
                    &sb,
                )?;
                let invalid = x.all(&[
                    a.infinity.clone(),
                    b.infinity.clone(),
                    x.not(&x.eq(&a.sign, &sb)?)?,
                ])?;
                let special = x.any(&[a.infinity.clone(), b.infinity.clone()])?;
                let sign = x.ite(&a.infinity, &a.sign, &sb)?;
                (
                    x.round(&magnitude, &exponent, &result_sign)?,
                    invalid,
                    special,
                    x.infinity(&sign)?,
                    x.eq(&x.c(0, 1)?, &x.c(1, 1)?)?,
                )
            }
            FpBinaryOp::Mul => {
                let product = x.binary(BinaryOp::Mul, &a.significand, &b.significand)?;
                let magnitude = x.fixed_shift(&product, x.point - 2 * format.fraction(), true)?;
                let invalid = x.any(&[
                    x.all(&[a.zero.clone(), b.infinity.clone()])?,
                    x.all(&[a.infinity.clone(), b.zero.clone()])?,
                ])?;
                let special = x.any(&[a.infinity.clone(), b.infinity.clone()])?;
                (
                    x.round(&magnitude, &x.add(&a.exponent, &b.exponent)?, &product_sign)?,
                    invalid,
                    special,
                    x.infinity(&product_sign)?,
                    x.eq(&x.c(0, 1)?, &x.c(1, 1)?)?,
                )
            }
            FpBinaryOp::Div => {
                let numerator = x.fixed_shift(&a.significand, x.point, true)?;
                let quotient = x.binary(BinaryOp::Udiv, &numerator, &b.significand)?;
                let remainder = x.binary(BinaryOp::Urem, &numerator, &b.significand)?;
                let magnitude = x.or(
                    &quotient,
                    &x.ite(
                        &x.nonzero(&remainder)?,
                        &x.c(1, x.width)?,
                        &x.c(0, x.width)?,
                    )?,
                )?;
                let invalid = x.any(&[
                    x.all(&[a.zero.clone(), b.zero.clone()])?,
                    x.all(&[a.infinity.clone(), b.infinity.clone()])?,
                ])?;
                let divide_zero = x.all(&[b.zero.clone(), x.not(&a.zero)?, x.not(&a.infinity)?])?;
                let special = x.any(&[
                    a.infinity.clone(),
                    b.infinity.clone(),
                    a.zero.clone(),
                    b.zero.clone(),
                ])?;
                let special_value = x.ite(
                    &x.any(&[a.infinity.clone(), b.zero.clone()])?,
                    &x.infinity(&product_sign)?,
                    &x.sign_value(&product_sign, &x.c(0, format.bits())?)?,
                )?;
                (
                    x.round(&magnitude, &x.sub(&a.exponent, &b.exponent)?, &product_sign)?,
                    invalid,
                    special,
                    special_value,
                    divide_zero,
                )
            }
        };
        let arithmetic_flags = x.ite(&special, &x.c(0, 32)?, &finite.exceptions)?;
        let flags = x.ite(
            &invalid,
            &x.c(1, 32)?,
            &x.or(&arithmetic_flags, &x.flag(&divide_zero, 2)?)?,
        )?;
        let process_denorms = if matches!(operation, FpBinaryOp::Div) {
            x.not(&b.zero)?
        } else {
            x.eq(&x.c(0, 1)?, &x.c(0, 1)?)?
        };
        let flags = x.or(
            &flags,
            &x.ite(
                &process_denorms,
                &x.processed_denormal_flags(&[&a, &b])?,
                &x.c(0, 32)?,
            )?,
        )?;
        let exceptions = x.or(
            &x.input_flags(&[&a, &b])?,
            &x.ite(&any_nan, &nan_flags, &flags)?,
        )?;
        let value = x.ite(
            &any_nan,
            &nan_value,
            &x.ite(
                &invalid,
                &x.default_nan()?,
                &x.ite(&special, &special_value, &finite.value)?,
            )?,
        )?;
        Ok(FpResult { value, exceptions })
    }

    /// Compute `a*b+c` with one final rounding and FPCR-dependent Arm NaN selection.
    pub(super) fn fp_fma(
        &self,
        a: &NodeHandle,
        b: &NodeHandle,
        c: &NodeHandle,
        format: FpFormat,
        fpcr: &NodeHandle,
    ) -> Result<FpResult, String> {
        self.fp_fma_scaled(a, b, c, format, fpcr, 0)
    }

    /// Compute `(a*b+c)*2^scale` with one final rounding, including the reciprocal-root step.
    fn fp_fma_scaled(
        &self,
        a: &NodeHandle,
        b: &NodeHandle,
        c: &NodeHandle,
        format: FpFormat,
        fpcr: &NodeHandle,
        scale: i32,
    ) -> Result<FpResult, String> {
        let x = Builder::new(&self.ast, format, fpcr)?;
        let a = x.unpack(a)?;
        let b = x.unpack(b)?;
        let c = x.unpack(c)?;
        let (any_nan, nan_value, nan_flags) = x.nan_result(&[&c, &a, &b])?;
        let sign = x.xor(&a.sign, &b.sign)?;
        let product = x.fixed_shift(
            &x.binary(BinaryOp::Mul, &a.significand, &b.significand)?,
            x.point - 2 * format.fraction(),
            true,
        )?;
        let (magnitude, exponent, result_sign) = x.add_finite(
            &product,
            &x.add(&a.exponent, &b.exponent)?,
            &sign,
            &x.scaled(&c)?,
            &c.exponent,
            &c.sign,
        )?;
        let finite = x.round(
            &magnitude,
            &x.add(&exponent, &x.signed(scale)?)?,
            &result_sign,
        )?;
        let inf_product = x.any(&[a.infinity.clone(), b.infinity.clone()])?;
        let invalid_product = x.any(&[
            x.all(&[a.zero.clone(), b.infinity.clone()])?,
            x.all(&[a.infinity.clone(), b.zero.clone()])?,
        ])?;
        let invalid = x.any(&[
            invalid_product.clone(),
            x.all(&[
                c.infinity.clone(),
                inf_product.clone(),
                x.not(&x.eq(&c.sign, &sign)?)?,
            ])?,
        ])?;
        let special = x.any(&[c.infinity.clone(), inf_product])?;
        let special_value = x.infinity(&x.ite(&c.infinity, &c.sign, &sign)?)?;
        let nan_invalid = x.all(&[
            c.nan.clone(),
            x.not(&c.signaling)?,
            invalid_product,
            x.not(&x.control_bit(1)?)?,
        ])?;
        let value = x.ite(
            &nan_invalid,
            &x.default_nan()?,
            &x.ite(
                &any_nan,
                &nan_value,
                &x.ite(
                    &invalid,
                    &x.default_nan()?,
                    &x.ite(&special, &special_value, &finite.value)?,
                )?,
            )?,
        )?;
        let flags = x.ite(
            &nan_invalid,
            &x.or(&nan_flags, &x.c(1, 32)?)?,
            &x.ite(
                &any_nan,
                &nan_flags,
                &x.ite(
                    &invalid,
                    &x.c(1, 32)?,
                    &x.or(
                        &x.ite(&special, &x.c(0, 32)?, &finite.exceptions)?,
                        &x.processed_denormal_flags(&[&a, &b, &c])?,
                    )?,
                )?,
            )?,
        )?;
        Ok(FpResult {
            value,
            exceptions: x.or(&x.input_flags(&[&a, &b, &c])?, &flags)?,
        })
    }

    /// Compute a square root by restoring integer division followed by IEEE754 rounding.
    pub(super) fn fp_sqrt(
        &self,
        a: &NodeHandle,
        format: FpFormat,
        fpcr: &NodeHandle,
    ) -> Result<FpResult, String> {
        let x = Builder::new(&self.ast, format, fpcr)?;
        let a = x.unpack(a)?;
        let point = format.fraction() + 4;
        let width = 2 * (point + 2);
        let odd = x.nonzero(&x.bit(&a.exponent, 0)?)?;
        let radicand = x.fixed_shift(
            &x.resize(&a.significand, width)?,
            2 * point - format.fraction(),
            true,
        )?;
        let radicand = x.ite(&odd, &x.fixed_shift(&radicand, 1, true)?, &radicand)?;
        let mut root = x.c(0, width)?;
        let mut remainder = x.c(0, width)?;
        for pair in (0..width / 2).rev() {
            let bits = AstContext::extract(&self.ast, pair * 2 + 1, pair * 2, &radicand)?;
            remainder = x.or(
                &x.fixed_shift(&remainder, 2, true)?,
                &x.resize(&bits, width)?,
            )?;
            let trial = x.or(&x.fixed_shift(&root, 2, true)?, &x.c(1, width)?)?;
            let subtract = AstContext::bvuge(&self.ast, &remainder, &trial)?;
            remainder = x.ite(&subtract, &x.sub(&remainder, &trial)?, &remainder)?;
            root = x.or(
                &x.fixed_shift(&root, 1, true)?,
                &x.ite(&subtract, &x.c(1, width)?, &x.c(0, width)?)?,
            )?;
        }
        root = x.or(
            &root,
            &x.ite(&x.nonzero(&remainder)?, &x.c(1, width)?, &x.c(0, width)?)?,
        )?;
        let magnitude = x.fixed_shift(&x.resize(&root, x.width)?, x.point - point, true)?;
        let exponent = x.binary(BinaryOp::Ashr, &a.exponent, &x.c(1, 32)?)?;
        let finite = x.round(&magnitude, &exponent, &x.c(0, 1)?)?;
        let (any_nan, nan_value, nan_flags) = x.nan_result(&[&a])?;
        let invalid = x.all(&[x.nonzero(&a.sign)?, x.not(&a.zero)?])?;
        let special = x.any(&[a.infinity.clone(), a.zero.clone()])?;
        let special_value = x.ite(
            &a.zero,
            &x.sign_value(&a.sign, &x.c(0, format.bits())?)?,
            &x.infinity(&a.sign)?,
        )?;
        let value = x.ite(
            &any_nan,
            &nan_value,
            &x.ite(
                &invalid,
                &x.default_nan()?,
                &x.ite(&special, &special_value, &finite.value)?,
            )?,
        )?;
        let exceptions = x.or(
            &x.input_flags(&[&a])?,
            &x.ite(
                &any_nan,
                &nan_flags,
                &x.ite(
                    &invalid,
                    &x.c(1, 32)?,
                    &x.ite(
                        &special,
                        &x.c(0, 32)?,
                        &x.or(&finite.exceptions, &x.processed_denormal_flag(&a)?)?,
                    )?,
                )?,
            )?,
        )?;
        Ok(FpResult { value, exceptions })
    }

    /// Convert between IEEE interchange formats, rounding once and preserving NaN payloads.
    pub(super) fn fp_convert(
        &self,
        a: &NodeHandle,
        from: FpFormat,
        to: FpFormat,
        fpcr: &NodeHandle,
    ) -> Result<FpResult, String> {
        self.fp_convert_rounding(a, from, to, fpcr, false)
    }

    /// Convert interchange formats, optionally using architectural round-to-odd.
    pub(super) fn fp_convert_rounding(
        &self,
        a: &NodeHandle,
        from: FpFormat,
        to: FpFormat,
        fpcr: &NodeHandle,
        odd: bool,
    ) -> Result<FpResult, String> {
        let mut source = Builder::new(&self.ast, from, fpcr)?;
        source.control = source.and(&source.control, &source.c(!(1u32 << 19) as u64, 32)?)?;
        source.alternative_half = true;
        let mut target = Builder::new(&self.ast, to, &source.control)?;
        target.alternative_half = true;
        target.round_odd = odd;
        let a = source.unpack(a)?;
        let significand = target.resize(&a.significand, target.width)?;
        let magnitude = if target.point >= from.fraction() {
            target.fixed_shift(&significand, target.point - from.fraction(), true)?
        } else {
            target.jam(
                &significand,
                &target.c((from.fraction() - target.point) as u64, 32)?,
            )?
        };
        let finite = target.round(&magnitude, &a.exponent, &a.sign)?;
        let source_fraction = AstContext::extract(&self.ast, from.fraction() - 1, 0, &a.raw)?;
        let payload = if to.fraction() >= from.fraction() {
            target.fixed_shift(
                &target.resize(&source_fraction, to.bits())?,
                to.fraction() - from.fraction(),
                true,
            )?
        } else {
            target.resize(
                &source.fixed_shift(&source_fraction, from.fraction() - to.fraction(), false)?,
                to.bits(),
            )?
        };
        let nan = target.or(
            &target.infinity(&a.sign)?,
            &target.or(&payload, &target.power(to.fraction() - 1, to.bits())?)?,
        )?;
        let nan = target.ite(&target.control_bit(25)?, &target.default_nan()?, &nan)?;
        let nan = target.ite(
            &target.alternative()?,
            &target.sign_value(&a.sign, &target.c(0, to.bits())?)?,
            &nan,
        )?;
        let infinity = target.ite(
            &target.alternative()?,
            &target.sign_value(&a.sign, &target.c(0x7fff, to.bits())?)?,
            &target.infinity(&a.sign)?,
        )?;
        let value = target.ite(
            &a.nan,
            &nan,
            &target.ite(&a.infinity, &infinity, &finite.value)?,
        )?;
        let exceptions = target.or(
            &source.input_flags(&[&a])?,
            &target.ite(
                &a.nan,
                &target.flag(
                    &target.any(&[a.signaling.clone(), target.alternative()?])?,
                    1,
                )?,
                &target.ite(
                    &a.infinity,
                    &target.flag(&target.alternative()?, 1)?,
                    &target.or(&finite.exceptions, &source.processed_denormal_flag(&a)?)?,
                )?,
            )?,
        )?;
        Ok(FpResult { value, exceptions })
    }

    /// Convert a signed or unsigned fixed-point integer to a rounded floating-point encoding.
    pub(super) fn fp_from_integer(
        &self,
        a: &NodeHandle,
        signed: bool,
        format: FpFormat,
        fbits: u32,
        fpcr: &NodeHandle,
    ) -> Result<FpResult, String> {
        let mut x = Builder::new(&self.ast, format, fpcr)?;
        x.width = x.width.max(128);
        let sign = if signed {
            x.bit(a, a.bitvector_size() - 1)?
        } else {
            x.c(0, 1)?
        };
        let magnitude = x.ite(
            &x.nonzero(&sign)?,
            &AstContext::unary(&self.ast, UnaryOp::Neg, a)?,
            a,
        )?;
        let magnitude = x.resize(&magnitude, x.width)?;
        let leading = x.log2(&magnitude)?;
        let shift_right = AstContext::bvugt(&self.ast, &leading, &x.c(x.point as u64, 32)?)?;
        let shift = x.sub(&leading, &x.c(x.point as u64, 32)?)?;
        let value = x.ite(
            &shift_right,
            &x.jam(&magnitude, &shift)?,
            &x.shift(
                &magnitude,
                &x.sub(&x.c(x.point as u64, 32)?, &leading)?,
                true,
            )?,
        )?;
        x.round(&value, &x.sub(&leading, &x.c(fbits as u64, 32)?)?, &sign)
    }

    /// Convert to a fixed-point integer with explicit rounding and architectural saturation.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn fp_to_integer(
        &self,
        a: &NodeHandle,
        format: FpFormat,
        signed: bool,
        intbits: u32,
        fbits: u32,
        rounding: u32,
        fpcr: &NodeHandle,
    ) -> Result<FpResult, String> {
        let x = Builder::new(&self.ast, format, fpcr)?;
        let a = x.unpack(a)?;
        let working = if x.width < 128 { 128 } else { x.width };
        let significand = x.resize(&a.significand, working)?;
        let exponent = x.add(&a.exponent, &x.c(fbits as u64, 32)?)?;
        let shift = x.sub(&exponent, &x.c(format.fraction() as u64, 32)?)?;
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
        let remainder = x.ite(&left, &x.c(0, working)?, &remainder)?;
        let inexact = x.nonzero(&remainder)?;
        let guard_position = x.sub(&right_amount, &x.c(1, 32)?)?;
        let guard = x.shift(&x.c(1, working)?, &guard_position, true)?;
        let guard_present = x.all(&[
            x.not(&left)?,
            AstContext::bvult(&self.ast, &guard_position, &x.c(working as u64, 32)?)?,
        ])?;
        let greater = AstContext::bvugt(&self.ast, &remainder, &guard)?;
        let equal = x.eq(&remainder, &guard)?;
        let positive = x.eq(&a.sign, &x.c(0, 1)?)?;
        let increment = match rounding {
            0 => x.all(&[
                guard_present.clone(),
                x.any(&[
                    greater.clone(),
                    x.all(&[equal.clone(), x.nonzero(&x.bit(&truncated, 0)?)?])?,
                ])?,
            ])?,
            1 => x.all(&[positive.clone(), inexact.clone()])?,
            2 => x.all(&[x.not(&positive)?, inexact.clone()])?,
            4 => x.all(&[guard_present, x.any(&[greater, equal])?])?,
            5 => x.all(&[inexact.clone(), x.not(&x.nonzero(&x.bit(&truncated, 0)?)?)?])?,
            _ => x.eq(&x.c(0, 1)?, &x.c(1, 1)?)?,
        };
        let magnitude = x.add(
            &truncated,
            &x.ite(&increment, &x.c(1, working)?, &x.c(0, working)?)?,
        )?;
        let limit = x.power(if signed { intbits - 1 } else { intbits }, working)?;
        let outside = x.ite(
            &x.not(&positive)?,
            &AstContext::bvugt(&self.ast, &magnitude, &limit)?,
            &AstContext::bvuge(&self.ast, &magnitude, &limit)?,
        )?;
        let outside = if signed {
            outside
        } else {
            x.any(&[
                AstContext::bvuge(&self.ast, &magnitude, &limit)?,
                x.all(&[x.not(&positive)?, x.nonzero(&magnitude)?])?,
            ])?
        };
        let excessive = x.all(&[
            x.not(&a.zero)?,
            AstContext::bvsgt(&self.ast, &exponent, &x.c(intbits as u64, 32)?)?,
        ])?;
        let invalid = x.any(&[a.nan.clone(), a.infinity.clone(), outside, excessive])?;
        let minimum = if signed {
            x.power(intbits - 1, intbits)?
        } else {
            x.c(0, intbits)?
        };
        let maximum = AstContext::bitvector(
            &self.ast,
            (BigUint::from(1u32) << (if signed { intbits - 1 } else { intbits }) as usize) - 1u32,
            intbits,
        )?;
        let saturated = x.ite(
            &a.nan,
            &x.c(0, intbits)?,
            &x.ite(&positive, &maximum, &minimum)?,
        )?;
        let integer = x.resize(
            &x.ite(
                &positive,
                &magnitude,
                &AstContext::unary(&self.ast, UnaryOp::Neg, &magnitude)?,
            )?,
            intbits,
        )?;
        let value = x.ite(&invalid, &saturated, &integer)?;
        let exceptions = x.or(
            &x.input_flags(&[&a])?,
            &x.ite(&invalid, &x.c(1, 32)?, &x.flag(&inexact, 16)?)?,
        )?;
        Ok(FpResult { value, exceptions })
    }

    /// Round an interchange value to an integral floating-point value using a selected mode.
    pub(super) fn fp_round_to_integral(
        &self,
        a: &NodeHandle,
        format: FpFormat,
        rounding: u32,
        exact: bool,
        fpcr: &NodeHandle,
    ) -> Result<FpResult, String> {
        let x = Builder::new(&self.ast, format, fpcr)?;
        let parts = x.unpack(a)?;
        let integer = self.fp_to_integer(a, format, true, 64, 0, rounding, fpcr)?;
        let converted = self.fp_from_integer(&integer.value, true, format, 0, fpcr)?;
        let small = AstContext::bvslt(
            &self.ast,
            &parts.exponent,
            &x.c(format.fraction() as u64, 32)?,
        )?;
        let zero = x.eq(
            &x.and(
                &converted.value,
                &x.c((1u64 << (format.bits() - 1)) - 1, format.bits())?,
            )?,
            &x.c(0, format.bits())?,
        )?;
        let rounded = x.ite(
            &zero,
            &x.sign_value(&parts.sign, &x.c(0, format.bits())?)?,
            &converted.value,
        )?;
        let (nan, nan_value, nan_flags) = x.nan_result(&[&parts])?;
        let value = x.ite(&nan, &nan_value, &x.ite(&small, &rounded, a)?)?;
        let flags = if exact {
            x.and(&integer.exceptions, &x.c(16, 32)?)?
        } else {
            x.c(0, 32)?
        };
        let exceptions = x.or(
            &x.input_flags(&[&parts])?,
            &x.ite(&nan, &nan_flags, &x.ite(&small, &flags, &x.c(0, 32)?)?)?,
        )?;
        Ok(FpResult { value, exceptions })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn context() -> ArmContext {
        let mut value = ArmContext::new();
        value.set_architecture(Architecture::Aarch64);
        value
    }
    fn node(ctx: &ArmContext, value: u64, width: u32) -> NodeHandle {
        AstContext::bitvector(&ctx.ast, value.into(), width).unwrap()
    }
    fn concrete(
        ctx: &ArmContext,
        op: FpBinaryOp,
        a: u64,
        b: u64,
        format: FpFormat,
        control: u64,
    ) -> (u64, u64) {
        let result = ctx
            .fp_binary(
                op,
                &node(ctx, a, format.bits()),
                &node(ctx, b, format.bits()),
                format,
                &node(ctx, control, 64),
            )
            .unwrap();
        (
            result
                .value
                .evaluate()
                .iter_u64_digits()
                .next()
                .unwrap_or(0),
            result
                .exceptions
                .evaluate()
                .iter_u64_digits()
                .next()
                .unwrap_or(0),
        )
    }
    #[test]
    fn floating_point_rounding_nan_subnormal_and_overflow_edges() {
        let ctx = context();
        let f = FpFormat::Single;
        for (op, a, b, control, value, flags) in [
            (FpBinaryOp::Add, 0x3f800000, 0x33800000, 0, 0x3f800000, 16),
            (
                FpBinaryOp::Add,
                0x3f800000,
                0x33800000,
                1 << 22,
                0x3f800001,
                16,
            ),
            (
                FpBinaryOp::Add,
                0xbf800000,
                0xb3800000,
                2 << 22,
                0xbf800001,
                16,
            ),
            (
                FpBinaryOp::Sub,
                0x3f800000,
                0x3f800000,
                2 << 22,
                0x80000000,
                0,
            ),
            (FpBinaryOp::Add, 0x7f7fffff, 0x7f7fffff, 0, 0x7f800000, 20),
            (
                FpBinaryOp::Add,
                0x7f7fffff,
                0x7f7fffff,
                3 << 22,
                0x7f7fffff,
                20,
            ),
            (FpBinaryOp::Mul, 0x00800000, 0x3f000000, 0, 0x00400000, 0),
            (FpBinaryOp::Mul, 0x00800000, 0x3f000000, 1 << 24, 0, 8),
            (FpBinaryOp::Div, 1, 0x40000000, 0, 0, 24),
            (FpBinaryOp::Div, 1, 0x40000000, 1 << 22, 1, 24),
            (FpBinaryOp::Div, 0x3f800000, 0, 0, 0x7f800000, 2),
            (FpBinaryOp::Div, 0, 0, 0, 0x7fc00000, 1),
            (FpBinaryOp::Add, 0x7f800123, 0x7fc45678, 0, 0x7fc00123, 1),
            (
                FpBinaryOp::Add,
                0x7fc00123,
                0x3f800000,
                1 << 25,
                0x7fc00000,
                0,
            ),
            (FpBinaryOp::Add, 1, 0x3f800000, 1 << 24, 0x3f800000, 128),
        ] {
            assert_eq!(
                concrete(&ctx, op, a, b, f, control),
                (value, flags),
                "{op:?} {a:x} {b:x} {control:x}"
            );
        }
        assert_eq!(
            concrete(&ctx, FpBinaryOp::Add, 0x3c00, 0x1000, FpFormat::Half, 0),
            (0x3c00, 16)
        );
        let fused = ctx
            .fp_fma(
                &node(&ctx, 0x3f800001, 32),
                &node(&ctx, 0x3f7ffffe, 32),
                &node(&ctx, 0xbf800000, 32),
                f,
                &node(&ctx, 0, 64),
            )
            .unwrap();
        assert_eq!(fused.value.evaluate(), 0xa8800000u32.into());
        assert_eq!(fused.exceptions.evaluate(), 0u32.into());
        for (raw, to, control, expected, flags) in [
            (0x7c00u64, FpFormat::Single, 1 << 26, 0x47800000u64, 0),
            (0x7c00, FpFormat::Single, 0, 0x7f800000, 0),
            (1, FpFormat::Single, 1 << 19, 0x33800000, 0),
        ] {
            let result = ctx
                .fp_convert(
                    &node(&ctx, raw, 16),
                    FpFormat::Half,
                    to,
                    &node(&ctx, control, 64),
                )
                .unwrap();
            assert_eq!(result.value.evaluate(), expected.into());
            assert_eq!(result.exceptions.evaluate(), (flags as u32).into());
        }
        for (raw, control, expected, flags) in [
            (0x47ffe000u64, 1 << 26, 0x7fffu64, 0),
            (0x48000000, 1 << 26, 0x7fff, 1),
            (0x7f800000, 1 << 26, 0x7fff, 1),
            (0x7fc00000, 1 << 26, 0, 1),
            (0x33800000, 1 << 19, 1, 0),
        ] {
            let result = ctx
                .fp_convert(
                    &node(&ctx, raw, 32),
                    FpFormat::Single,
                    FpFormat::Half,
                    &node(&ctx, control, 64),
                )
                .unwrap();
            assert_eq!(result.value.evaluate(), expected.into());
            assert_eq!(result.exceptions.evaluate(), (flags as u32).into());
        }
    }
    #[test]
    fn floating_point_bitvectors_match_host_nearest_even_for_finite_inputs() {
        let ctx = context();
        let mut random = 0x12345678abcdef01u64;
        for _ in 0..40 {
            random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
            let a = random;
            random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
            let b = random;
            let af = f32::from_bits(a as u32);
            let bf = f32::from_bits(b as u32);
            if af.is_finite() && bf.is_finite() {
                for (op, expected) in [
                    (FpBinaryOp::Add, af + bf),
                    (FpBinaryOp::Sub, af - bf),
                    (FpBinaryOp::Mul, af * bf),
                    (FpBinaryOp::Div, af / bf),
                ] {
                    if !expected.is_nan() {
                        assert_eq!(
                            concrete(
                                &ctx,
                                op,
                                a as u32 as u64,
                                b as u32 as u64,
                                FpFormat::Single,
                                0
                            )
                            .0,
                            expected.to_bits() as u64,
                            "{op:?} {a:x} {b:x}"
                        );
                    }
                }
            }
            let af = f64::from_bits(a);
            let bf = f64::from_bits(b);
            if af.is_finite() && bf.is_finite() {
                for (op, expected) in [
                    (FpBinaryOp::Add, af + bf),
                    (FpBinaryOp::Sub, af - bf),
                    (FpBinaryOp::Mul, af * bf),
                    (FpBinaryOp::Div, af / bf),
                ] {
                    if !expected.is_nan() {
                        assert_eq!(
                            concrete(&ctx, op, a, b, FpFormat::Double, 0).0,
                            expected.to_bits(),
                            "{op:?} {a:x} {b:x}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn floating_point_fused_multiply_add_and_sqrt_match_host_known_ieee_results() {
        let ctx = context();
        let mut random = 0xfedcba9812345678u64;
        for _ in 0..32 {
            random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
            let a = random;
            random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
            let b = random;
            random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
            let c = random;
            let (af, bf, cf) = (
                f32::from_bits(a as u32),
                f32::from_bits(b as u32),
                f32::from_bits(c as u32),
            );
            if af.is_finite() && bf.is_finite() && cf.is_finite() {
                let result = ctx
                    .fp_fma(
                        &node(&ctx, a as u32 as u64, 32),
                        &node(&ctx, b as u32 as u64, 32),
                        &node(&ctx, c as u32 as u64, 32),
                        FpFormat::Single,
                        &node(&ctx, 0, 64),
                    )
                    .unwrap();
                assert_eq!(
                    result.value.evaluate(),
                    af.mul_add(bf, cf).to_bits().into(),
                    "fma32 {a:x} {b:x} {c:x}"
                );
                let positive = af.abs();
                let result = ctx
                    .fp_sqrt(
                        &node(&ctx, positive.to_bits() as u64, 32),
                        FpFormat::Single,
                        &node(&ctx, 0, 64),
                    )
                    .unwrap();
                assert_eq!(
                    result.value.evaluate(),
                    positive.sqrt().to_bits().into(),
                    "sqrt32 {a:x}"
                );
            }
            let (af, bf, cf) = (f64::from_bits(a), f64::from_bits(b), f64::from_bits(c));
            if af.is_finite() && bf.is_finite() && cf.is_finite() {
                let result = ctx
                    .fp_fma(
                        &node(&ctx, a, 64),
                        &node(&ctx, b, 64),
                        &node(&ctx, c, 64),
                        FpFormat::Double,
                        &node(&ctx, 0, 64),
                    )
                    .unwrap();
                assert_eq!(
                    result.value.evaluate(),
                    af.mul_add(bf, cf).to_bits().into(),
                    "fma64 {a:x} {b:x} {c:x}"
                );
                let positive = af.abs();
                let result = ctx
                    .fp_sqrt(
                        &node(&ctx, positive.to_bits(), 64),
                        FpFormat::Double,
                        &node(&ctx, 0, 64),
                    )
                    .unwrap();
                assert_eq!(
                    result.value.evaluate(),
                    positive.sqrt().to_bits().into(),
                    "sqrt64 {a:x}"
                );
            }
        }
    }

    #[test]
    fn floating_point_conversions_sqrt_and_symbolic_rounding_remain_live() {
        let mut ctx = context();
        for value in [
            0u64, 1, 0x00800000, 0x3f000000, 0x3f800000, 0x40000000, 0x7f7fffff,
        ] {
            let result = ctx
                .fp_sqrt(&node(&ctx, value, 32), FpFormat::Single, &node(&ctx, 0, 64))
                .unwrap();
            assert_eq!(
                result.value.evaluate(),
                f32::from_bits(value as u32).sqrt().to_bits().into(),
                "sqrt {value:x}"
            );
        }
        for value in [
            0u64,
            1,
            0x0010000000000000,
            0x3fe0000000000000,
            0x3ff0000000000000,
            0x4000000000000000,
            0x7fefffffffffffff,
        ] {
            let result = ctx
                .fp_sqrt(&node(&ctx, value, 64), FpFormat::Double, &node(&ctx, 0, 64))
                .unwrap();
            assert_eq!(
                result.value.evaluate(),
                f64::from_bits(value).sqrt().to_bits().into(),
                "sqrt {value:x}"
            );
        }
        for value in [-16777217i64, -1, 0, 1, 16777217, i64::MAX, i64::MIN] {
            let result = ctx
                .fp_from_integer(
                    &node(&ctx, value as u64, 64),
                    true,
                    FpFormat::Single,
                    0,
                    &node(&ctx, 0, 64),
                )
                .unwrap();
            assert_eq!(result.value.evaluate(), (value as f32).to_bits().into());
        }
        for value in [
            0.0f64,
            1.0,
            -1.0,
            0.1,
            1.0 + 2f64.powi(-24),
            f64::MIN_POSITIVE,
            f64::MAX,
        ] {
            let result = ctx
                .fp_convert(
                    &node(&ctx, value.to_bits(), 64),
                    FpFormat::Double,
                    FpFormat::Single,
                    &node(&ctx, 0, 64),
                )
                .unwrap();
            assert_eq!(
                result.value.evaluate(),
                (value as f32).to_bits().into(),
                "convert {value}"
            );
        }
        for (value, mode, expected) in [
            (1.5f32, 0, 2i32),
            (2.5, 0, 2),
            (-1.5, 0, -2),
            (1.1, 1, 2),
            (-1.1, 2, -2),
            (-1.9, 3, -1),
            (2.5, 4, 3),
        ] {
            let result = ctx
                .fp_to_integer(
                    &node(&ctx, value.to_bits() as u64, 32),
                    FpFormat::Single,
                    true,
                    32,
                    0,
                    mode,
                    &node(&ctx, 0, 64),
                )
                .unwrap();
            assert_eq!(result.value.evaluate(), (expected as u32).into());
            let rounded = ctx
                .fp_round_to_integral(
                    &node(&ctx, value.to_bits() as u64, 32),
                    FpFormat::Single,
                    mode,
                    true,
                    &node(&ctx, 0, 64),
                )
                .unwrap();
            assert_eq!(rounded.value.evaluate(), (expected as f32).to_bits().into());
        }
        let input = ctx.register("s0").unwrap();
        let control = ctx.register("fpcr").unwrap();
        ctx.write_register(&input, &0x3f800000u32.into(), false)
            .unwrap();
        let variable = ctx.symbolize_register(&input, "float".into()).unwrap();
        let control_variable = ctx.symbolize_register(&control, "rounding".into()).unwrap();
        let input_node = ctx.register_ast(&input).unwrap();
        let control_node = ctx.register_ast(&control).unwrap();
        let result = ctx
            .fp_binary(
                FpBinaryOp::Add,
                &input_node,
                &node(&ctx, 0x33800000, 32),
                FpFormat::Single,
                &control_node,
            )
            .unwrap();
        assert!(result.value.is_symbolized());
        assert!(result.exceptions.is_symbolized());
        assert_eq!(result.value.evaluate(), 0x3f800000u32.into());
        ctx.set_concrete_variable_value(&control_variable, (1u32 << 22).into())
            .unwrap();
        assert_eq!(result.value.evaluate(), 0x3f800001u32.into());
        ctx.set_concrete_variable_value(&variable, 0x40000000u32.into())
            .unwrap();
        assert_eq!(result.value.evaluate(), 0x40000001u32.into());
    }
}
