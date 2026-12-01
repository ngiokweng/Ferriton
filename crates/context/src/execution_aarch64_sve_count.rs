//! Vector-length and predicate counts with wrapping or signed/unsigned saturation.

use super::*;

/// Recognize count instructions, including scalar forms without explicit SVE registers.
pub(super) fn supports(name: &str) -> bool {
    let plain = name
        .strip_prefix("sq")
        .or_else(|| name.strip_prefix("uq"))
        .unwrap_or(name);
    matches!(
        plain,
        "incb" | "inch" | "incw" | "incd" | "decb" | "dech" | "decw" | "decd" | "incp" | "decp"
    ) || matches!(name, "cntb" | "cnth" | "cntw" | "cntd" | "cntp")
}

/// Decode the architectural pattern, returning zero for unavailable or reserved counts.
pub(super) fn pattern(spec: &Sve, elements: u32) -> u32 {
    match (spec.word >> 5) & 31 {
        0 => 1 << (31 - elements.leading_zeros()),
        n @ 1..=8 => {
            if n <= elements {
                n
            } else {
                0
            }
        }
        n @ 9..=13 => {
            let n = 16 << (n - 9);
            if n <= elements { n } else { 0 }
        }
        29 => elements - elements % 4,
        30 => elements - elements % 3,
        31 => elements,
        _ => 0,
    }
}

/// Validate scalar source widths, destructive register aliases and predicate arrangements.
pub(super) fn validate(spec: &Sve) -> Result<(), String> {
    let dst = spec.reg(0)?;
    let saturating = spec.name.starts_with("sq") || spec.name.starts_with("uq");
    let signed = spec.name.starts_with("sq");
    let predicate = spec.name.ends_with('p');
    let vector = dst.starts_with('z');
    if !(dst.starts_with('x') || dst.starts_with('w') || vector)
        || dst == "sp"
        || vector && (spec.bits == 8 || spec.name.starts_with("cnt"))
        || dst.starts_with('w') && !(saturating && !signed)
        || signed && !vector && !dst.starts_with('x')
    {
        return Err(OPERANDS.into());
    }
    if predicate {
        let count = if spec.name == "cntp" { 3 } else { 2 };
        if spec.args.len() != count && !(signed && !vector && spec.args.len() == 3)
            || !spec.reg(1)?.starts_with('p')
            || spec.arg(1)?.contains('/')
            || spec.name == "cntp" && !spec.reg(2)?.starts_with('p')
        {
            return Err(OPERANDS.into());
        }
    }
    if signed && !vector {
        let source = spec
            .args
            .get(if predicate { 2 } else { 1 })
            .and_then(|s| register_name(s));
        if source.is_some_and(|n| n.strip_prefix('w') != dst.strip_prefix('x')) {
            return Err(OPERANDS.into());
        }
    }
    Ok(())
}

impl ArmContext {
    /// Apply decoded or symbolic counts without changing NZCV or Advanced SIMD QC.
    pub(super) fn sve_count_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        spec: &Sve,
        vl: u32,
        inputs: &mut Inputs,
    ) -> Result<(), String> {
        validate(spec)?;
        let dst = spec.reg(0)?;
        let bits = spec.bits;
        let signed = spec.name.starts_with("sq");
        let saturating = signed || spec.name.starts_with("uq");
        let vector = dst.starts_with('z');
        let predicate = spec.name.ends_with('p');
        let counting = spec.name.starts_with("cnt");
        let subtract = spec.name.contains("dec");
        let amount = if predicate {
            let mask = inputs.read(self, live, spec.reg(1)?)?;
            let source = if counting {
                Some(inputs.read(self, live, spec.reg(2)?)?)
            } else {
                None
            };
            let mut count = self.sve_constant(0, 64)?;
            for lane in 0..vl / bits {
                let mut active = self.sve_active(&mask, lane, bits)?;
                if let Some(source) = &source {
                    active = AstContext::land(
                        &self.ast,
                        &active,
                        &self.sve_active(source, lane, bits)?,
                    )?;
                }
                count = AstContext::binary(
                    &self.ast,
                    BinaryOp::Add,
                    &count,
                    &AstContext::ite(
                        &self.ast,
                        &active,
                        &self.sve_constant(1, 64)?,
                        &self.sve_constant(0, 64)?,
                    )?,
                )?;
            }
            count
        } else {
            let multiplier = i128::from(((spec.word >> 16) & 15) + 1);
            self.sve_constant(i128::from(pattern(spec, vl / bits)) * multiplier, 64)?
        };
        if counting {
            return self.sve_publish(live, dst, &amount, inputs.tainted);
        }
        let source = if signed && !vector {
            spec.args
                .get(if predicate { 2 } else { 1 })
                .and_then(|s| register_name(s))
                .unwrap_or(dst)
        } else {
            dst
        };
        let old = inputs.read(self, live, source)?;
        let width = if vector { bits } else { old.bitvector_size() };
        // Extra sign bits distinguish unsigned underflow from values above the maximum.
        let amount = self.sve_resize(&amount, width + 2, false)?;
        let mut parts = Vec::new();
        for lane in (0..if vector { vl / bits } else { 1 }).rev() {
            let element = if vector {
                self.sve_lane(&old, lane, bits)?
            } else {
                old.clone()
            };
            let exact = AstContext::binary(
                &self.ast,
                if subtract {
                    BinaryOp::Sub
                } else {
                    BinaryOp::Add
                },
                &self.sve_resize(&element, width + 2, signed)?,
                &amount,
            )?;
            let value = if saturating {
                self.saturate_node(&exact, width, signed)?.0
            } else {
                self.sve_resize(&exact, width, false)?
            };
            parts.push(value);
        }
        let node = AstContext::concat_many(&self.ast, &parts)?;
        if vector {
            self.sve_publish(live, dst, &node, inputs.tainted)
        } else {
            let parent = format!("x{}", &dst[1..]);
            self.sve_publish(
                live,
                &parent,
                &self.sve_resize(&node, 64, signed)?,
                inputs.tainted,
            )
        }
    }
}
