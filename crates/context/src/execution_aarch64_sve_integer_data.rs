//! Scalable unpacking, clamping, conditional inversion and 128-bit element reversal.

use super::*;

/// Recognize scalable unpack, clamp, estimate and element transformation families.
pub(super) fn supports(name: &str) -> bool {
    matches!(
        name,
        "sunpkhi"
            | "sunpklo"
            | "uunpkhi"
            | "uunpklo"
            | "sclamp"
            | "uclamp"
            | "cnot"
            | "revd"
            | "sqsubr"
            | "uqsubr"
            | "dupm"
            | "urecpe"
            | "ursqrte"
    )
}

/// Check source arrangements, predicate forms and tied destinations before execution.
pub(super) fn validate(spec: &Sve) -> Result<(), String> {
    let name = spec.name.as_str();
    let predicated = matches!(
        name,
        "cnot" | "revd" | "sqsubr" | "uqsubr" | "urecpe" | "ursqrte"
    );
    let clamp = matches!(name, "sclamp" | "uclamp");
    let reverse_sub = matches!(name, "sqsubr" | "uqsubr");
    let unpack = name.contains("unpk");
    let count = if reverse_sub {
        4
    } else if predicated || clamp {
        3
    } else {
        2
    };
    if spec.args.len() != count
        || predicated != spec.predicated()
        || (predicated && !spec.arg(1)?.ends_with("/m"))
        || (name == "revd" && spec.bits != 128)
        || (name != "revd" && !matches!(spec.bits, 8 | 16 | 32 | 64))
        || (unpack && spec.bits == 8)
        || (matches!(name, "urecpe" | "ursqrte") && spec.bits != 32)
    {
        return Err(OPERANDS.into());
    }
    for (i, arg) in spec.args.iter().enumerate() {
        if predicated && i == 1 {
            continue;
        }
        if name == "dupm" && i == 1 {
            if immediate(arg).is_none() {
                return Err(OPERANDS.into());
            }
            continue;
        }
        let bits = if unpack && i == 1 {
            spec.bits / 2
        } else {
            spec.bits
        };
        if !spec.reg(i)?.starts_with('z') || element_bits(arg) != Some(bits) || arg.contains('[') {
            return Err(OPERANDS.into());
        }
    }
    if reverse_sub && spec.reg(0)? != spec.reg(2)? {
        return Err(OPERANDS.into());
    }
    Ok(())
}

impl ArmContext {
    /// Build symbolic element transformations and merge inactive destination elements.
    pub(super) fn sve_integer_data_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        spec: &Sve,
        vl: u32,
        inputs: &mut Inputs,
    ) -> Result<(), String> {
        validate(spec)?;
        let name = spec.name.as_str();
        let bits = spec.bits;
        let unpack = name.contains("unpk");
        let clamp = matches!(name, "sclamp" | "uclamp");
        let reverse_sub = matches!(name, "sqsubr" | "uqsubr");
        let predicate = if spec.predicated() {
            Some(inputs.read(self, live, spec.reg(1)?)?)
        } else {
            None
        };
        let old = if predicate.is_some() || clamp {
            Some(inputs.read(self, live, spec.reg(0)?)?)
        } else {
            None
        };
        let first = if predicate.is_some() { 2 } else { 1 };
        let a = if name == "dupm" {
            self.sve_constant(immediate(spec.arg(1)?).ok_or(OPERANDS)?, bits)?
        } else {
            inputs.read(self, live, spec.reg(first)?)?
        };
        let b = if clamp || reverse_sub {
            Some(inputs.read(self, live, spec.reg(first + 1)?)?)
        } else {
            None
        };
        let mut result = Vec::new();
        for lane in 0..vl / bits {
            let previous = if let Some(old) = &old {
                Some(self.sve_lane(old, lane, bits)?)
            } else {
                None
            };
            let mut value = if unpack {
                let offset = if name.ends_with("hi") { vl / bits } else { 0 };
                self.sve_resize(
                    &self.sve_lane(&a, offset + lane, bits / 2)?,
                    bits,
                    name.starts_with('s'),
                )?
            } else if name == "dupm" {
                a.clone()
            } else {
                let left = self.sve_lane(&a, lane, bits)?;
                if name == "revd" {
                    AstContext::concat(
                        &self.ast,
                        &AstContext::extract(&self.ast, 63, 0, &left)?,
                        &AstContext::extract(&self.ast, 127, 64, &left)?,
                    )?
                } else if matches!(name, "urecpe" | "ursqrte") {
                    self.unsigned_reciprocal_estimate(&left, name == "ursqrte")?
                } else if name == "cnot" {
                    AstContext::ite(
                        &self.ast,
                        &AstContext::equal(&self.ast, &left, &self.sve_constant(0, bits)?)?,
                        &self.sve_constant(1, bits)?,
                        &self.sve_constant(0, bits)?,
                    )?
                } else {
                    let right = self.sve_lane(b.as_ref().ok_or(OPERANDS)?, lane, bits)?;
                    if clamp {
                        let signed = name.starts_with('s');
                        let lower = self.sve_binary(
                            if signed { "smax" } else { "umax" },
                            previous.as_ref().ok_or(OPERANDS)?,
                            &left,
                        )?;
                        self.sve_binary(if signed { "smin" } else { "umin" }, &lower, &right)?
                    } else {
                        self.sve_binary(name.trim_end_matches('r'), &right, &left)?
                    }
                }
            };
            if let Some(predicate) = &predicate {
                value = AstContext::ite(
                    &self.ast,
                    &self.sve_active(predicate, lane, bits)?,
                    &value,
                    previous.as_ref().ok_or(OPERANDS)?,
                )?;
            }
            result.push(value);
        }
        result.reverse();
        self.sve_publish(
            live,
            spec.reg(0)?,
            &AstContext::concat_many(&self.ast, &result)?,
            inputs.tainted,
        )
    }
}
