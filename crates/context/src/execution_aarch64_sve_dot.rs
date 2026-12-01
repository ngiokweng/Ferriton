//! SVE integer and BF16 dot/matrix arithmetic preserves each 128-bit segment.

use super::*;

pub(super) fn supports(name: &str) -> bool {
    super::super::dot::supports_name(name)
        || matches!(
            name,
            "bfdot" | "bfmmla" | "bfmlalb" | "bfmlalt" | "fmlalb" | "fmlalt" | "fmlslb" | "fmlslt"
        )
}

pub(super) fn validate(spec: &Sve) -> Result<(), String> {
    if spec.args.len() != 3 || !(0..3).all(|i| spec.reg(i).is_ok_and(|r| r.starts_with('z'))) {
        return Err(OPERANDS.into());
    }
    let name = spec.name.as_str();
    let half = matches!(name, "fmlalb" | "fmlalt" | "fmlslb" | "fmlslt");
    let source_bits = if name.starts_with("bf") || half {
        16
    } else if name.ends_with("mmla") {
        8
    } else {
        spec.bits / 4
    };
    if !matches!(spec.bits, 32 | 64)
        || (spec.bits != 32 && !matches!(name, "sdot" | "udot"))
        || element_bits(spec.arg(1)?) != Some(source_bits)
        || element_bits(spec.arg(2)?) != Some(source_bits)
        || spec.arg(0)?.contains('[')
        || spec.arg(1)?.contains('[')
    {
        return Err(OPERANDS.into());
    }
    if let Some(index) = index(spec.arg(2)?)? {
        let count = if matches!(name, "bfmlalb" | "bfmlalt") || half {
            8
        } else {
            128 / spec.bits
        };
        if name.ends_with("mmla") || index >= count {
            return Err(OPERANDS.into());
        }
    } else if name == "sudot" {
        return Err(OPERANDS.into());
    }
    Ok(())
}

fn index(text: &str) -> Result<Option<u32>, String> {
    if let Some((_, tail)) = text.split_once('[') {
        Ok(Some(
            tail.strip_suffix(']')
                .ok_or(OPERANDS)?
                .parse()
                .map_err(|_| OPERANDS)?,
        ))
    } else {
        Ok(None)
    }
}

impl ArmContext {
    pub(super) fn sve_dot_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        spec: &Sve,
        vl: u32,
        inputs: &mut Inputs,
    ) -> Result<(), String> {
        validate(spec)?;
        let old = inputs.read(self, live, spec.reg(0)?)?;
        let a = inputs.read(self, live, spec.reg(1)?)?;
        let b = inputs.read(self, live, spec.reg(2)?)?;
        let index = index(spec.arg(2)?)?;
        let name = spec.name.as_str();
        let half = matches!(name, "fmlalb" | "fmlalt" | "fmlslb" | "fmlslt");
        if !name.starts_with("bf") && !half {
            let result = self.integer_dot_vector(
                &old,
                &a,
                &b,
                &super::super::dot::DotSpec {
                    name,
                    bits: spec.bits,
                    vector_bits: vl,
                    index,
                },
            )?;
            return self.sve_publish(live, spec.reg(0)?, &result, inputs.tainted);
        }
        let fpcr = inputs.read(self, live, "fpcr")?;
        let mut output = Vec::new();
        let mut flags = self.sve_constant(0, 32)?;
        for lane in 0..vl / 32 {
            let mut acc = self.sve_lane(&old, lane, 32)?;
            let segment = lane / 4;
            if matches!(name, "bfmlalb" | "bfmlalt") || half {
                let element = lane * 2 + u32::from(name.ends_with('t'));
                if half {
                    let a = self.sve_lane(&a, element, 16)?;
                    let a = if name.starts_with("fmlsl") {
                        self.fp_negate_controlled(&a, &fpcr)?
                    } else {
                        a
                    };
                    let r = self.fp_half_fma(
                        &a,
                        &self.sve_lane(&b, index.map_or(element, |i| segment * 8 + i), 16)?,
                        &acc,
                        &fpcr,
                    )?;
                    flags = AstContext::binary(&self.ast, BinaryOp::Or, &flags, &r.exceptions)?;
                    output.push(r.value);
                    continue;
                }
                let a = AstContext::concat(
                    &self.ast,
                    &self.sve_lane(&a, element, 16)?,
                    &self.sve_constant(0, 16)?,
                )?;
                let b = AstContext::concat(
                    &self.ast,
                    &self.sve_lane(&b, index.map_or(element, |i| segment * 8 + i), 16)?,
                    &self.sve_constant(0, 16)?,
                )?;
                let result = self.fp_bfloat_fma(&a, &b, &acc, &fpcr)?;
                acc = result.value;
                flags = AstContext::binary(&self.ast, BinaryOp::Or, &flags, &result.exceptions)?;
            } else {
                for k in 0..if name == "bfmmla" { 2 } else { 1 } {
                    let ai = if name == "bfmmla" {
                        segment * 4 + (lane % 4 / 2) * 2 + k
                    } else {
                        lane
                    };
                    let bi = index.map_or_else(
                        || {
                            if name == "bfmmla" {
                                segment * 4 + (lane % 2) * 2 + k
                            } else {
                                lane
                            }
                        },
                        |i| segment * 4 + i,
                    );
                    acc = self
                        .fp_bfloat_dot(
                            &acc,
                            &self.sve_lane(&a, ai, 32)?,
                            &self.sve_lane(&b, bi, 32)?,
                            &fpcr,
                        )?
                        .value;
                }
            }
            output.push(acc);
        }
        output.reverse();
        self.sve_publish(
            live,
            spec.reg(0)?,
            &AstContext::concat_many(&self.ast, &output)?,
            inputs.tainted,
        )?;
        if matches!(name, "bfmlalb" | "bfmlalt") || half {
            self.fp_exceptions_live(live, &flags, inputs.tainted)?;
        }
        Ok(())
    }
}
