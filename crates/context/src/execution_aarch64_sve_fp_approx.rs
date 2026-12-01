//! SVE scale, exponential and trigonometric approximation operand forms.

use super::*;

/// Identify SVE scale and approximation families by decoded mnemonic.
pub(super) fn supports(name: &str) -> bool {
    matches!(name, "fscale" | "fexpa" | "ftmad" | "ftsmul" | "ftssel")
}

/// Validate floating element widths, source ties, predicate forms and coefficient indices.
pub(super) fn validate(spec: &Sve) -> Result<(), String> {
    if !matches!(spec.bits, 16 | 32 | 64) {
        return Err(OPERANDS.into());
    }
    let count = match spec.name.as_str() {
        "fscale" | "ftmad" => 4,
        "fexpa" => 2,
        _ => 3,
    };
    if spec.args.len() != count || spec.zeroing() {
        return Err(OPERANDS.into());
    }
    for (index, arg) in spec.args.iter().enumerate() {
        if spec.name == "fscale" && index == 1 {
            if !spec.reg(index)?.starts_with('p') || !arg.ends_with("/m") {
                return Err(OPERANDS.into());
            }
        } else if spec.name == "ftmad" && index == 3 {
            if !immediate(arg).is_some_and(|i| (0..8).contains(&i)) {
                return Err(OPERANDS.into());
            }
        } else if !spec.reg(index)?.starts_with('z')
            || element_bits(arg) != Some(spec.bits)
            || arg.contains('[')
        {
            return Err(OPERANDS.into());
        }
    }
    let tied = if spec.name == "fscale" { 2 } else { 1 };
    if matches!(spec.name.as_str(), "fscale" | "ftmad") && spec.reg(0)? != spec.reg(tied)? {
        return Err(OPERANDS.into());
    }
    Ok(())
}

impl ArmContext {
    /// Publish scalable approximation values, taint and active-lane FPSR increments.
    pub(super) fn sve_fp_approx_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        spec: &Sve,
        vl: u32,
        inputs: &mut Inputs,
    ) -> Result<(), String> {
        validate(spec)?;
        let fmt = match spec.bits {
            16 => fp_arithmetic::FpFormat::Half,
            32 => fp_arithmetic::FpFormat::Single,
            _ => fp_arithmetic::FpFormat::Double,
        };
        let first = if spec.name == "fscale" { 2 } else { 1 };
        let a = inputs.read(self, live, spec.reg(first)?)?;
        let b = if spec.name != "fexpa" {
            Some(inputs.read(self, live, spec.reg(first + 1)?)?)
        } else {
            None
        };
        let fpcr = if spec.name != "fexpa" {
            inputs.read(self, live, "fpcr")?
        } else {
            self.sve_constant(0, 32)?
        };
        let predicate = if spec.name == "fscale" {
            Some(inputs.read(self, live, spec.reg(1)?)?)
        } else {
            None
        };
        let immediate = if spec.name == "ftmad" {
            immediate(spec.arg(3)?).ok_or(OPERANDS)? as u32
        } else {
            0
        };
        let mut parts = Vec::new();
        let mut exceptions = self.sve_constant(0, 32)?;
        for lane in 0..vl / spec.bits {
            let a = self.sve_lane(&a, lane, spec.bits)?;
            if spec.name == "fexpa" {
                parts.push(self.fp_exp_approximation(&a, fmt)?);
                continue;
            }
            let b = self.sve_lane(b.as_ref().ok_or(OPERANDS)?, lane, spec.bits)?;
            let mut result = if spec.name == "fscale" {
                self.fp_scale(&a, &b, fmt, &fpcr)?
            } else {
                self.fp_trig(&spec.name, &a, &b, immediate, &fpcr)?
            };
            if let Some(predicate) = &predicate {
                let active = self.sve_active(predicate, lane, spec.bits)?;
                result.value = AstContext::ite(&self.ast, &active, &result.value, &a)?;
                result.exceptions = AstContext::ite(
                    &self.ast,
                    &active,
                    &result.exceptions,
                    &self.sve_constant(0, 32)?,
                )?;
            }
            parts.push(result.value);
            exceptions =
                AstContext::binary(&self.ast, BinaryOp::Or, &exceptions, &result.exceptions)?;
        }
        parts.reverse();
        self.sve_publish(
            live,
            spec.reg(0)?,
            &AstContext::concat_many(&self.ast, &parts)?,
            inputs.tainted,
        )?;
        if matches!(spec.name.as_str(), "fexpa" | "ftssel") {
            Ok(())
        } else {
            self.fp_exceptions_live(live, &exceptions, inputs.tainted)
        }
    }
}
