//! Predicate logic, break propagation, and iteration with symbolic predicate bits.

use super::*;

pub(super) fn supports(spec: &Sve) -> bool {
    spec.args
        .first()
        .and_then(|a| register_name(a))
        .is_some_and(|n| n.starts_with('p'))
        && matches!(
            spec.name.as_str(),
            "and"
                | "ands"
                | "bic"
                | "bics"
                | "eor"
                | "eors"
                | "orr"
                | "orrs"
                | "orn"
                | "orns"
                | "nand"
                | "nands"
                | "nor"
                | "nors"
                | "not"
                | "nots"
                | "mov"
                | "movs"
                | "sel"
                | "pfirst"
                | "pnext"
                | "punpklo"
                | "punpkhi"
                | "brka"
                | "brkas"
                | "brkb"
                | "brkbs"
                | "brkpa"
                | "brkpas"
                | "brkpb"
                | "brkpbs"
                | "brkn"
                | "brkns"
        )
}

impl ArmContext {
    pub(super) fn sve_predicate_data_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        spec: &Sve,
        vl: u32,
        inputs: &mut Inputs,
    ) -> Result<(), String> {
        let dst = spec.reg(0)?;
        let bits = spec.bits;
        let pl = vl / 8;
        let lanes = vl / bits;
        let name = spec.name.as_str();
        let one = self.sve_constant(1, 1)?;
        let zero = self.sve_constant(0, 1)?;
        if name.starts_with("punpk") {
            let input = inputs.read(self, live, spec.reg(1)?)?;
            let base = if name == "punpkhi" { pl / 2 } else { 0 };
            let mut parts = Vec::new();
            for lane in 0..pl / 2 {
                parts.push(self.sve_resize(&self.sve_lane(&input, base + lane, 1)?, 2, false)?);
            }
            parts.reverse();
            return self.sve_publish(
                live,
                dst,
                &AstContext::concat_many(&self.ast, &parts)?,
                inputs.tainted,
            );
        }
        let implicit = spec.args.len() == 2;
        let mask = if implicit {
            self.sve_constant(-1, pl)?
        } else {
            inputs.read(self, live, spec.reg(1)?)?
        };
        let a = inputs.read(self, live, spec.reg(if implicit { 1 } else { 2 })?)?;
        let b = if spec.args.len() > 3 {
            Some(inputs.read(self, live, spec.reg(3)?)?)
        } else {
            None
        };
        let old = if !spec.zeroing() || matches!(name, "pfirst" | "pnext") {
            Some(inputs.read(self, live, dst)?)
        } else {
            None
        };
        let mut last = self.sve_constant(0, 1)?;
        let mut last_index = self.sve_constant(-1, 32)?;
        for lane in 0..lanes {
            let active = self.sve_active(&mask, lane, bits)?;
            let bit = self.sve_lane(&a, lane * (bits / 8), 1)?;
            last = AstContext::ite(&self.ast, &active, &bit, &last)?;
            let set = AstContext::equal(&self.ast, &bit, &one)?;
            last_index = AstContext::ite(
                &self.ast,
                &set,
                &self.sve_constant(lane.into(), 32)?,
                &last_index,
            )?;
        }
        if name.starts_with("brkn") {
            let result = AstContext::ite(
                &self.ast,
                &AstContext::equal(&self.ast, &last, &one)?,
                b.as_ref().or(old.as_ref()).ok_or(OPERANDS)?,
                &self.sve_constant(0, pl)?,
            )?;
            self.sve_publish(live, dst, &result, inputs.tainted)?;
            if name.ends_with('s') {
                self.sve_predicate_flags(
                    live,
                    &self.sve_constant(-1, pl)?,
                    &result,
                    bits,
                    inputs.tainted,
                )?;
            }
            return Ok(());
        }
        let break_propagating = name.starts_with("brkp");
        let mut running = if break_propagating { last } else { one.clone() };
        let mut seen = zero.clone();
        let mut parts = Vec::new();
        for lane in 0..lanes {
            let active = self.sve_active(&mask, lane, bits)?;
            let left = self.sve_lane(&a, lane * (bits / 8), 1)?;
            let right = if let Some(b) = &b {
                self.sve_lane(b, lane * (bits / 8), 1)?
            } else {
                zero.clone()
            };
            let mut value = if name.starts_with("brk") {
                let element = if break_propagating { &right } else { &left };
                let keep = AstContext::unary(&self.ast, UnaryOp::Not, element)?;
                let next = AstContext::binary(&self.ast, BinaryOp::And, &running, &keep)?;
                let before = name.starts_with("brkb") || name.starts_with("brkpb");
                let value = if before {
                    next.clone()
                } else {
                    running.clone()
                };
                running = AstContext::ite(&self.ast, &active, &next, &running)?;
                value
            } else if matches!(name, "pfirst" | "pnext") {
                let first = AstContext::equal(&self.ast, &seen, &zero)?;
                let eligible = if name == "pnext" {
                    AstContext::bvsgt(&self.ast, &self.sve_constant(lane.into(), 32)?, &last_index)?
                } else {
                    AstContext::equal(&self.ast, &one, &one)?
                };
                let choose = AstContext::land(
                    &self.ast,
                    &active,
                    &AstContext::land(&self.ast, &first, &eligible)?,
                )?;
                seen = AstContext::ite(&self.ast, &choose, &one, &seen)?;
                AstContext::ite(
                    &self.ast,
                    &choose,
                    &one,
                    &if name == "pfirst" {
                        self.sve_lane(old.as_ref().ok_or(OPERANDS)?, lane * (bits / 8), 1)?
                    } else {
                        zero.clone()
                    },
                )?
            } else if name == "sel" {
                AstContext::ite(&self.ast, &active, &left, &right)?
            } else if name.starts_with("mov") {
                left.clone()
            } else if name.starts_with("not") {
                AstContext::unary(&self.ast, UnaryOp::Not, &left)?
            } else {
                let op = if name.starts_with("and")
                    || name.starts_with("bic")
                    || name.starts_with("nand")
                {
                    BinaryOp::And
                } else if name.starts_with("eor") {
                    BinaryOp::Xor
                } else {
                    BinaryOp::Or
                };
                let right = if name.starts_with("bic") || name.starts_with("orn") {
                    AstContext::unary(&self.ast, UnaryOp::Not, &right)?
                } else {
                    right
                };
                let result = AstContext::binary(&self.ast, op, &left, &right)?;
                if name.starts_with("nand") || name.starts_with("nor") {
                    AstContext::unary(&self.ast, UnaryOp::Not, &result)?
                } else {
                    result
                }
            };
            if !matches!(name, "sel" | "pfirst" | "pnext") {
                let inactive = if spec.zeroing() {
                    zero.clone()
                } else if let Some(old) = &old {
                    self.sve_lane(old, lane * (bits / 8), 1)?
                } else {
                    zero.clone()
                };
                value = AstContext::ite(&self.ast, &active, &value, &inactive)?;
            }
            parts.push(self.sve_resize(&value, bits / 8, false)?);
        }
        parts.reverse();
        let node = AstContext::concat_many(&self.ast, &parts)?;
        self.sve_publish(live, dst, &node, inputs.tainted)?;
        if name.ends_with('s') || matches!(name, "pfirst" | "pnext") {
            self.sve_predicate_flags(live, &mask, &node, bits, inputs.tainted)?;
        }
        Ok(())
    }
}
