//! SVE predicate construction, integer comparisons, counters and NZCV publication.

use super::*;

pub(super) fn supports(name: &str) -> bool {
    name.starts_with("while")
        || matches!(
            name,
            "ptrue"
                | "ptrues"
                | "pfalse"
                | "ptest"
                | "setffr"
                | "rdffr"
                | "rdffrs"
                | "wrffr"
                | "cmpeq"
                | "cmpne"
                | "cmpge"
                | "cmpgt"
                | "cmple"
                | "cmplt"
                | "cmphi"
                | "cmphs"
                | "cmplo"
                | "cmpls"
                | "addvl"
                | "addpl"
                | "rdvl"
        )
}

impl ArmContext {
    pub(super) fn sve_predicate_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        spec: &Sve,
        vl: u32,
        inputs: &mut Inputs,
    ) -> Result<(), String> {
        let bits = spec.bits;
        let lanes = vl / bits;
        let pl = vl / 8;
        match spec.name.as_str() {
            "setffr" => return self.sve_publish(live, "ffr", &self.sve_constant(-1, pl)?, false),
            "wrffr" => {
                let node = inputs.read(self, live, spec.reg(0)?)?;
                return self.sve_publish(live, "ffr", &node, inputs.tainted);
            }
            "rdffr" | "rdffrs" => {
                let mut node = inputs.read(self, live, "ffr")?;
                let mask = if spec.args.len() > 1 {
                    inputs.read(self, live, spec.reg(1)?)?
                } else {
                    self.sve_constant(-1, pl)?
                };
                node = AstContext::binary(&self.ast, BinaryOp::And, &node, &mask)?;
                self.sve_publish(live, spec.reg(0)?, &node, inputs.tainted)?;
                if spec.name == "rdffrs" {
                    self.sve_predicate_flags(live, &mask, &node, 8, inputs.tainted)?;
                }
                return Ok(());
            }
            "ptest" => {
                let mask = inputs.read(self, live, spec.reg(0)?)?;
                let node = inputs.read(self, live, spec.reg(1)?)?;
                return self.sve_predicate_flags(live, &mask, &node, bits, inputs.tainted);
            }
            "pfalse" => {
                return self.sve_publish(live, spec.reg(0)?, &self.sve_constant(0, pl)?, false);
            }
            "addvl" | "addpl" | "rdvl" => {
                let base = if spec.name == "rdvl" {
                    self.sve_constant(0, 64)?
                } else {
                    inputs.read(self, live, spec.reg(1)?)?
                };
                let factor = immediate(spec.args.last().ok_or(OPERANDS)?).ok_or(OPERANDS)?;
                let stride = if spec.name == "addpl" {
                    vl / 64
                } else {
                    vl / 8
                };
                let node = AstContext::binary(
                    &self.ast,
                    BinaryOp::Add,
                    &base,
                    &self.sve_constant(factor * i128::from(stride), 64)?,
                )?;
                return self.sve_publish(live, spec.reg(0)?, &node, inputs.tainted);
            }
            _ => {}
        }
        let mask = if spec.name.starts_with("cmp") {
            inputs.read(self, live, spec.reg(1)?)?
        } else {
            self.sve_constant(-1, pl)?
        };
        let mut previous = self.sve_constant(1, 1)?;
        let mut scalar = if spec.name.starts_with("while") {
            Some(inputs.read(self, live, spec.reg(1)?)?)
        } else {
            None
        };
        let end = if spec.name.starts_with("while") {
            Some(inputs.read(self, live, spec.reg(2)?)?)
        } else {
            None
        };
        let a = if spec.name.starts_with("cmp") {
            Some(inputs.read(self, live, spec.reg(2)?)?)
        } else {
            None
        };
        let b = if spec.name.starts_with("cmp") {
            Some(if let Some(name) = register_name(spec.arg(3)?) {
                inputs.read(self, live, name)?
            } else {
                self.sve_constant(immediate(spec.arg(3)?).ok_or(OPERANDS)?, bits)?
            })
        } else {
            None
        };
        let count = count::pattern(spec, lanes);
        let mut parts = Vec::new();
        for lane in 0..lanes {
            let active = if matches!(spec.name.as_str(), "ptrue" | "ptrues") {
                AstContext::equal(
                    &self.ast,
                    &self.sve_constant(i128::from(lane < count), 1)?,
                    &self.sve_constant(1, 1)?,
                )?
            } else if let (Some(start), Some(end)) = (&scalar, &end) {
                let compare =
                    self.sve_compare(spec.name.strip_prefix("while").unwrap(), start, end)?;
                let active = AstContext::land(
                    &self.ast,
                    &AstContext::equal(&self.ast, &previous, &self.sve_constant(1, 1)?)?,
                    &compare,
                )?;
                previous = AstContext::ite(
                    &self.ast,
                    &active,
                    &self.sve_constant(1, 1)?,
                    &self.sve_constant(0, 1)?,
                )?;
                scalar = Some(AstContext::binary(
                    &self.ast,
                    BinaryOp::Add,
                    start,
                    &self.sve_constant(
                        if matches!(
                            spec.name.as_str(),
                            "whilegt" | "whilege" | "whilehi" | "whilehs"
                        ) {
                            -1
                        } else {
                            1
                        },
                        start.bitvector_size(),
                    )?,
                )?);
                active
            } else {
                let mut left = self.sve_lane(a.as_ref().ok_or(OPERANDS)?, lane, bits)?;
                let right = b.as_ref().ok_or(OPERANDS)?;
                let right = if right.bitvector_size() == vl {
                    let wide = element_bits(spec.arg(3)?) == Some(64) && bits != 64;
                    if wide {
                        // Every group of narrow elements uses the doubleword at that bit position.
                        let signed = !matches!(
                            spec.name.as_str(),
                            "cmphi" | "cmphs" | "cmplo" | "cmpls" | "cmlo" | "cmls"
                        );
                        left = self.sve_resize(&left, 64, signed)?;
                        self.sve_lane(right, lane * bits / 64, 64)?
                    } else {
                        self.sve_lane(right, lane, bits)?
                    }
                } else {
                    self.sve_resize(right, bits, false)?
                };
                AstContext::land(
                    &self.ast,
                    &self.sve_active(&mask, lane, bits)?,
                    &self.sve_compare(
                        spec.name.strip_prefix("cmp").ok_or(OPERANDS)?,
                        &left,
                        &right,
                    )?,
                )?
            };
            parts.push(AstContext::ite(
                &self.ast,
                &active,
                &self.sve_constant(1, bits / 8)?,
                &self.sve_constant(0, bits / 8)?,
            )?);
        }
        parts.reverse();
        if matches!(
            spec.name.as_str(),
            "whilegt" | "whilege" | "whilehi" | "whilehs"
        ) {
            parts.reverse();
        }
        let node = AstContext::concat_many(&self.ast, &parts)?;
        self.sve_publish(live, spec.reg(0)?, &node, inputs.tainted)?;
        if spec.name != "ptrue" {
            self.sve_predicate_flags(
                live,
                if spec.name == "ptrues" { &node } else { &mask },
                &node,
                bits,
                inputs.tainted,
            )?;
        }
        Ok(())
    }

    fn sve_compare(
        &self,
        name: &str,
        a: &NodeHandle,
        b: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        match name {
            "eq" => AstContext::equal(&self.ast, a, b),
            "ne" => AstContext::distinct(&self.ast, a, b),
            "lt" => AstContext::bvslt(&self.ast, a, b),
            "le" => AstContext::bvsle(&self.ast, a, b),
            "gt" => AstContext::bvsgt(&self.ast, a, b),
            "ge" => AstContext::bvsge(&self.ast, a, b),
            "lo" => AstContext::bvult(&self.ast, a, b),
            "ls" => AstContext::bvule(&self.ast, a, b),
            "hi" => AstContext::bvugt(&self.ast, a, b),
            "hs" => AstContext::bvuge(&self.ast, a, b),
            _ => Err(OPERANDS.into()),
        }
    }

    pub(super) fn sve_predicate_flags(
        &mut self,
        live: &mut LiveInstruction<'_>,
        mask: &NodeHandle,
        result: &NodeHandle,
        bits: u32,
        tainted: bool,
    ) -> Result<(), String> {
        let zero = self.sve_constant(0, 1)?;
        let one = self.sve_constant(1, 1)?;
        let mut first = zero.clone();
        let mut last = zero.clone();
        let mut seen = AstContext::equal(&self.ast, &zero, &one)?;
        let mut any = seen.clone();
        for lane in 0..mask.bitvector_size() / (bits / 8) {
            let active = self.sve_active(mask, lane, bits)?;
            let bit = self.sve_lane(result, lane * (bits / 8), 1)?;
            let first_active =
                AstContext::land(&self.ast, &active, &AstContext::lnot(&self.ast, &seen)?)?;
            first = AstContext::ite(&self.ast, &first_active, &bit, &first)?;
            last = AstContext::ite(&self.ast, &active, &bit, &last)?;
            any = AstContext::lor(
                &self.ast,
                &any,
                &AstContext::land(
                    &self.ast,
                    &active,
                    &AstContext::equal(&self.ast, &bit, &one)?,
                )?,
            )?;
            seen = AstContext::lor(&self.ast, &seen, &active)?;
        }
        for (name, node) in [
            ("n", first),
            ("z", AstContext::ite(&self.ast, &any, &zero, &one)?),
            ("c", AstContext::unary(&self.ast, UnaryOp::Not, &last)?),
            ("v", zero),
        ] {
            self.sve_publish(live, name, &node, tainted && name != "v")?;
        }
        Ok(())
    }
}
