//! Scalable complex arithmetic and floating-point matrix multiply-add.

use super::*;
use crate::execution::{
    complex::ComplexSpec,
    fp_arithmetic::{FpBinaryOp, FpFormat},
};

/// Match complex and FP32/FP64 matrix operation families.
pub(super) fn supports(name: &str) -> bool {
    matches!(name, "fcadd" | "fcmla" | "fmmla")
}

/// Validate element widths, encoded indices and complex rotation operands.
pub(super) fn validate(spec: &Sve, vl: u32) -> Result<(), String> {
    if !matches!(spec.bits, 16 | 32 | 64) || !spec.reg(0)?.starts_with('z') {
        return Err(OPERANDS.into());
    }
    if spec.name == "fmmla" {
        return if spec.args.len() == 3
            && matches!(spec.bits, 32 | 64)
            && vl >= spec.bits * 4
            && (1..3).all(|i| {
                spec.reg(i).is_ok_and(|n| n.starts_with('z'))
                    && element_bits(&spec.args[i]) == Some(spec.bits)
                    && !spec.args[i].contains('[')
            }) {
            Ok(())
        } else {
            Err(OPERANDS.into())
        };
    }
    let first = if spec.predicated() { 2 } else { 1 };
    if spec.args.len() != first + 3 || spec.zeroing() {
        return Err(OPERANDS.into());
    }
    for i in first..first + 2 {
        if !spec.reg(i)?.starts_with('z') || element_bits(spec.arg(i)?) != Some(spec.bits) {
            return Err(OPERANDS.into());
        }
    }
    let rotation = immediate(spec.arg(first + 2)?).ok_or(OPERANDS)?;
    if !matches!(rotation, 0 | 90 | 180 | 270)
        || (spec.name == "fcadd" && !matches!(rotation, 90 | 270))
    {
        return Err(OPERANDS.into());
    }
    if spec.arg(first)?.contains('[') {
        return Err(OPERANDS.into());
    }
    if let Some((_, tail)) = spec.arg(first + 1)?.split_once('[') {
        let index: u32 = tail.trim_end_matches(']').parse().map_err(|_| OPERANDS)?;
        if spec.predicated()
            || spec.name != "fcmla"
            || spec.bits == 64
            || index >= 128 / (spec.bits * 2)
        {
            return Err(OPERANDS.into());
        }
    } else if !spec.predicated() {
        return Err(OPERANDS.into());
    }
    if spec.name == "fcadd" && spec.reg(first)? != spec.reg(0)? {
        return Err(OPERANDS.into());
    }
    Ok(())
}

impl ArmContext {
    pub(super) fn sve_complex_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        spec: &Sve,
        vl: u32,
        inputs: &mut Inputs,
    ) -> Result<(), String> {
        validate(spec, vl)?;
        let old = inputs.read(self, live, spec.reg(0)?)?;
        let first = if spec.predicated() { 2 } else { 1 };
        let a = inputs.read(self, live, spec.reg(first)?)?;
        let b = inputs.read(self, live, spec.reg(first + 1)?)?;
        let fpcr = inputs.read(self, live, "fpcr")?;
        if spec.name == "fmmla" {
            let bits = spec.bits;
            let format = if bits == 32 {
                FpFormat::Single
            } else {
                FpFormat::Double
            };
            let mut output = Vec::new();
            let mut flags = self.sve_constant(0, 32)?;
            // FP64 matrix blocks are 256 bits; an incomplete final block is zero.
            for block in 0..vl / (bits * 4) {
                for row in 0..2 {
                    for col in 0..2 {
                        let mut products = Vec::new();
                        for k in 0..2 {
                            let r = self.fp_binary(
                                FpBinaryOp::Mul,
                                &self.sve_lane(&a, block * 4 + row * 2 + k, bits)?,
                                &self.sve_lane(&b, block * 4 + col * 2 + k, bits)?,
                                format,
                                &fpcr,
                            )?;
                            flags =
                                AstContext::binary(&self.ast, BinaryOp::Or, &flags, &r.exceptions)?;
                            products.push(r.value);
                        }
                        let sum = self.fp_binary(
                            FpBinaryOp::Add,
                            &products[0],
                            &products[1],
                            format,
                            &fpcr,
                        )?;
                        flags =
                            AstContext::binary(&self.ast, BinaryOp::Or, &flags, &sum.exceptions)?;
                        let r = self.fp_binary(
                            FpBinaryOp::Add,
                            &self.sve_lane(&old, block * 4 + row * 2 + col, bits)?,
                            &sum.value,
                            format,
                            &fpcr,
                        )?;
                        flags = AstContext::binary(&self.ast, BinaryOp::Or, &flags, &r.exceptions)?;
                        output.push(r.value);
                    }
                }
            }
            for _ in 0..(vl % (bits * 4)) / bits {
                output.push(self.sve_constant(0, bits)?);
            }
            output.reverse();
            self.sve_publish(
                live,
                spec.reg(0)?,
                &AstContext::concat_many(&self.ast, &output)?,
                inputs.tainted,
            )?;
            return self.fp_exceptions_live(live, &flags, inputs.tainted);
        }
        let mask = if spec.predicated() {
            Some(inputs.read(self, live, spec.reg(1)?)?)
        } else {
            None
        };
        let index = spec
            .arg(first + 1)?
            .split_once('[')
            .map(|(_, t)| t.trim_end_matches(']').parse::<u32>().map_err(|_| OPERANDS))
            .transpose()?;
        let result = self.fp_complex_vector(
            &old,
            &a,
            &b,
            &fpcr,
            &ComplexSpec {
                multiply: spec.name == "fcmla",
                rotation: immediate(spec.arg(first + 2)?).ok_or(OPERANDS)? as u32,
                bits: spec.bits,
                vector_bits: vl,
                index,
            },
            mask.as_ref(),
        )?;
        self.sve_publish(live, spec.reg(0)?, &result.value, inputs.tainted)?;
        self.fp_exceptions_live(live, &result.exceptions, inputs.tainted)
    }
}
