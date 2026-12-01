//! SVE data and predicate permutations with symbolic indices and compaction masks.

use super::*;

pub(super) fn supports(name: &str) -> bool {
    matches!(
        name,
        "zip1"
            | "zip2"
            | "uzp1"
            | "uzp2"
            | "trn1"
            | "trn2"
            | "rev"
            | "ext"
            | "tbl"
            | "tbx"
            | "compact"
            | "splice"
            | "lasta"
            | "lastb"
            | "clasta"
            | "clastb"
            | "insr"
    )
}

impl ArmContext {
    /// Select a lane without concretizing an index; indices beyond the table select zero.
    pub(super) fn sve_lookup_lane(
        &self,
        table: &NodeHandle,
        index: &NodeHandle,
        bits: u32,
    ) -> Result<NodeHandle, String> {
        let width = table.bitvector_size();
        let index = self.sve_resize(index, width, false)?;
        // Widen before scaling so an out-of-range byte index cannot wrap to a valid entry.
        let shift = AstContext::binary(
            &self.ast,
            BinaryOp::Mul,
            &index,
            &self.sve_constant(bits.into(), width)?,
        )?;
        let shifted = AstContext::binary(&self.ast, BinaryOp::Lshr, table, &shift)?;
        AstContext::extract(&self.ast, bits - 1, 0, &shifted)
    }

    pub(super) fn sve_data_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        spec: &Sve,
        vl: u32,
        inputs: &mut Inputs,
    ) -> Result<(), String> {
        let dst = spec.reg(0)?;
        let predicate_view = dst.starts_with('p');
        let bits = if predicate_view {
            spec.bits / 8
        } else {
            spec.bits
        };
        let width = if predicate_view { vl / 8 } else { vl };
        let lanes = width / bits;
        let name = spec.name.as_str();
        let mut parts = Vec::new();
        if matches!(
            name,
            "zip1" | "zip2" | "uzp1" | "uzp2" | "trn1" | "trn2" | "rev"
        ) {
            let a = inputs.read(self, live, spec.reg(1)?)?;
            let b = if name == "rev" {
                a.clone()
            } else {
                inputs.read(self, live, spec.reg(2)?)?
            };
            let upper = u32::from(name.ends_with('2'));
            for lane in 0..lanes {
                let (source, index) = if name.starts_with("zip") {
                    (
                        if lane % 2 == 0 { &a } else { &b },
                        upper * (lanes / 2) + lane / 2,
                    )
                } else if name.starts_with("uzp") {
                    (
                        if lane < lanes / 2 { &a } else { &b },
                        2 * (lane % (lanes / 2)) + upper,
                    )
                } else if name.starts_with("trn") {
                    (if lane % 2 == 0 { &a } else { &b }, 2 * (lane / 2) + upper)
                } else {
                    (&a, lanes - 1 - lane)
                };
                parts.push(self.sve_lane(source, index, bits)?);
            }
        } else if name == "ext" {
            let a = inputs.read(self, live, spec.reg(1)?)?;
            let (second, offset_arg) = if spec.args.len() == 3 {
                (
                    spec.arg(1)?
                        .split(',')
                        .nth(1)
                        .and_then(|s| register_name(s.trim()))
                        .ok_or(OPERANDS)?,
                    2,
                )
            } else {
                (spec.reg(2)?, 3)
            };
            let b = inputs.read(self, live, second)?;
            let offset = immediate(spec.arg(offset_arg)?).ok_or(OPERANDS)?;
            if !(0..=255).contains(&offset) {
                return Err(OPERANDS.into());
            }
            // The immediate is independent of runtime VL; offsets at or above VL select Zn.
            if offset >= i128::from(vl / 8) {
                return self.sve_publish(live, dst, &a, inputs.tainted);
            }
            let table = AstContext::concat(&self.ast, &b, &a)?;
            let node = AstContext::extract(
                &self.ast,
                offset as u32 * 8 + vl - 1,
                offset as u32 * 8,
                &table,
            )?;
            return self.sve_publish(live, dst, &node, inputs.tainted);
        } else if matches!(name, "tbl" | "tbx") {
            let names = spec
                .arg(1)?
                .trim_matches(['{', '}', ' '])
                .split(',')
                .collect::<Vec<_>>();
            let mut tables = Vec::new();
            for text in names {
                tables.push(inputs.read(
                    self,
                    live,
                    register_name(text.trim()).ok_or(OPERANDS)?,
                )?);
            }
            tables.reverse();
            let table = AstContext::concat_many(&self.ast, &tables)?;
            let indices = inputs.read(self, live, spec.reg(2)?)?;
            let old = if name == "tbx" {
                Some(inputs.read(self, live, dst)?)
            } else {
                None
            };
            for lane in 0..lanes {
                let index = self.sve_lane(&indices, lane, bits)?;
                let mut value = self.sve_lookup_lane(&table, &index, bits)?;
                if let Some(old) = &old {
                    let widened = self.sve_resize(&index, 64, false)?;
                    let valid = AstContext::bvult(
                        &self.ast,
                        &widened,
                        &self.sve_constant((table.bitvector_size() / bits).into(), 64)?,
                    )?;
                    value = AstContext::ite(
                        &self.ast,
                        &valid,
                        &value,
                        &self.sve_lane(old, lane, bits)?,
                    )?;
                }
                parts.push(value);
            }
        } else if name == "insr" {
            let old = inputs.read(self, live, dst)?;
            let scalar = inputs.scalar(self, live, spec.arg(1)?, bits)?;
            parts.push(scalar);
            for lane in 1..lanes {
                parts.push(self.sve_lane(&old, lane - 1, bits)?);
            }
        } else {
            let predicate = inputs.read(self, live, spec.reg(1)?)?;
            let conditional = name.starts_with('c') && name != "compact";
            let source_name = if name == "splice" && spec.args.len() == 3 {
                spec.arg(2)?
                    .split(',')
                    .nth(1)
                    .and_then(|s| register_name(s.trim()))
                    .ok_or(OPERANDS)?
            } else {
                spec.reg(if conditional || name == "splice" {
                    3
                } else {
                    2
                })?
            };
            let source = inputs.read(self, live, source_name)?;
            let mut any = self.sve_constant(0, 1)?;
            let mut last = self.sve_constant(0, 32)?;
            let mut first = self.sve_constant(0, 32)?;
            let mut count = self.sve_constant(0, 32)?;
            let mut compact = self.sve_constant(0, vl)?;
            for lane in 0..lanes {
                let active = self.sve_active(&predicate, lane, bits)?;
                let active_bit = AstContext::ite(
                    &self.ast,
                    &active,
                    &self.sve_constant(1, 1)?,
                    &self.sve_constant(0, 1)?,
                )?;
                let first_active = AstContext::land(
                    &self.ast,
                    &active,
                    &AstContext::equal(&self.ast, &any, &self.sve_constant(0, 1)?)?,
                )?;
                first = AstContext::ite(
                    &self.ast,
                    &first_active,
                    &self.sve_constant(lane.into(), 32)?,
                    &first,
                )?;
                last = AstContext::ite(
                    &self.ast,
                    &active,
                    &self.sve_constant(lane.into(), 32)?,
                    &last,
                )?;
                any = AstContext::binary(&self.ast, BinaryOp::Or, &any, &active_bit)?;
                if name == "compact" {
                    let shift = AstContext::binary(
                        &self.ast,
                        BinaryOp::Mul,
                        &self.sve_resize(&count, vl, false)?,
                        &self.sve_constant(bits.into(), vl)?,
                    )?;
                    let value = AstContext::binary(
                        &self.ast,
                        BinaryOp::Shl,
                        &self.sve_resize(&self.sve_lane(&source, lane, bits)?, vl, false)?,
                        &shift,
                    )?;
                    let selected =
                        AstContext::ite(&self.ast, &active, &value, &self.sve_constant(0, vl)?)?;
                    compact = AstContext::binary(&self.ast, BinaryOp::Or, &compact, &selected)?;
                }
                count = AstContext::binary(
                    &self.ast,
                    BinaryOp::Add,
                    &count,
                    &self.sve_resize(&active_bit, 32, false)?,
                )?;
            }
            if name == "compact" {
                return self.sve_publish(live, dst, &compact, inputs.tainted);
            }
            let active = AstContext::equal(&self.ast, &any, &self.sve_constant(1, 1)?)?;
            if name == "splice" {
                let a = inputs.read(self, live, spec.reg(2)?)?;
                let span = AstContext::binary(
                    &self.ast,
                    BinaryOp::Add,
                    &AstContext::binary(&self.ast, BinaryOp::Sub, &last, &first)?,
                    &self.sve_constant(1, 32)?,
                )?;
                let span = AstContext::ite(&self.ast, &active, &span, &self.sve_constant(0, 32)?)?;
                for lane in 0..lanes {
                    let n = self.sve_constant(lane.into(), 32)?;
                    let from_a = AstContext::bvult(&self.ast, &n, &span)?;
                    let a_index = AstContext::binary(&self.ast, BinaryOp::Add, &first, &n)?;
                    let b_index = AstContext::binary(&self.ast, BinaryOp::Sub, &n, &span)?;
                    parts.push(AstContext::ite(
                        &self.ast,
                        &from_a,
                        &self.sve_lookup_lane(&a, &a_index, bits)?,
                        &self.sve_lookup_lane(&source, &b_index, bits)?,
                    )?);
                }
            } else {
                let before = name.ends_with('b');
                let mut index = if before {
                    last
                } else {
                    AstContext::binary(&self.ast, BinaryOp::Add, &last, &self.sve_constant(1, 32)?)?
                };
                if !before {
                    index = AstContext::ite(
                        &self.ast,
                        &AstContext::equal(
                            &self.ast,
                            &index,
                            &self.sve_constant(lanes.into(), 32)?,
                        )?,
                        &self.sve_constant(0, 32)?,
                        &index,
                    )?;
                }
                index = AstContext::ite(
                    &self.ast,
                    &active,
                    &index,
                    &self.sve_constant(if before { (lanes - 1).into() } else { 0 }, 32)?,
                )?;
                let selected = self.sve_lookup_lane(&source, &index, bits)?;
                let old = if conditional {
                    Some(inputs.read(self, live, spec.reg(2)?)?)
                } else {
                    None
                };
                if dst.starts_with('z') {
                    for lane in 0..lanes {
                        parts.push(if let Some(old) = &old {
                            AstContext::ite(
                                &self.ast,
                                &active,
                                &selected,
                                &self.sve_lane(old, lane, bits)?,
                            )?
                        } else {
                            selected.clone()
                        });
                    }
                } else {
                    let result = if let Some(old) = old {
                        AstContext::ite(
                            &self.ast,
                            &active,
                            &selected,
                            &self.sve_resize(&old, bits, false)?,
                        )?
                    } else {
                        selected
                    };
                    return self.sve_publish(live, dst, &result, inputs.tainted);
                }
            }
        }
        parts.reverse();
        self.sve_publish(
            live,
            dst,
            &AstContext::concat_many(&self.ast, &parts)?,
            inputs.tainted,
        )
    }
}
