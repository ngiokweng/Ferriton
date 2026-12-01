//! Scalable floating immediates retain their exact VFPExpandImm bit patterns.

use super::*;

/// Recognize the scalable floating copy and duplicate mnemonics and their FMOV alias.
pub(super) fn supports(name: &str) -> bool {
    matches!(name, "fmov" | "fcpy" | "fdup")
}

fn encoding(spec: &Sve) -> Result<u64, String> {
    let first = if spec.predicated() { 2 } else { 1 };
    let value = spec
        .arg(first)?
        .trim_start_matches('#')
        .parse::<f64>()
        .map_err(|_| OPERANDS)?;
    let raw = value.to_bits();
    let exponent = (raw >> 52) & 0x7ff;
    // Every architectural immediate has four fraction bits and exponent -3 through +4.
    if !(1020..=1027).contains(&exponent) || raw & ((1u64 << 48) - 1) != 0 {
        return Err(OPERANDS.into());
    }
    let (fraction, bias) = match spec.bits {
        16 => (10, 15),
        32 => (23, 127),
        64 => (52, 1023),
        _ => return Err(OPERANDS.into()),
    };
    Ok(((raw >> 63) << (spec.bits - 1))
        | ((exponent + bias - 1023) << fraction)
        | ((raw & ((1u64 << 52) - 1)) >> (52 - fraction)))
}

/// Validate immediate range, element width and the merging predicate form before execution.
pub(super) fn validate(spec: &Sve) -> Result<(), String> {
    let predicated = spec.predicated();
    if spec.args.len() != if predicated { 3 } else { 2 }
        || !spec.reg(0)?.starts_with('z')
        || spec.arg(0)?.contains('[')
        || spec.name == "fcpy" && !predicated
        || spec.name == "fdup" && predicated
        || predicated && !spec.arg(1)?.ends_with("/m")
    {
        return Err(OPERANDS.into());
    }
    encoding(spec)?;
    Ok(())
}

impl ArmContext {
    /// Duplicate an exact FP immediate, merging inactive elements without reading FPCR or FPSR.
    pub(super) fn sve_fp_move_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        spec: &Sve,
        vl: u32,
        inputs: &mut Inputs,
    ) -> Result<(), String> {
        validate(spec)?;
        let immediate = AstContext::bitvector(&self.ast, encoding(spec)?.into(), spec.bits)?;
        let predicate = if spec.predicated() {
            Some(inputs.read(self, live, spec.reg(1)?)?)
        } else {
            None
        };
        let old = if predicate.is_some() {
            Some(inputs.read(self, live, spec.reg(0)?)?)
        } else {
            None
        };
        let mut output = Vec::new();
        for lane in 0..vl / spec.bits {
            output.push(if let Some(predicate) = &predicate {
                AstContext::ite(
                    &self.ast,
                    &self.sve_active(predicate, lane, spec.bits)?,
                    &immediate,
                    &self.sve_lane(old.as_ref().ok_or(OPERANDS)?, lane, spec.bits)?,
                )?
            } else {
                immediate.clone()
            });
        }
        output.reverse();
        self.sve_publish(
            live,
            spec.reg(0)?,
            &AstContext::concat_many(&self.ast, &output)?,
            inputs.tainted,
        )
    }
}
