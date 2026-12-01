//! Scalable address generation, memory-dependency predicates and indexed predicate selection.

use super::*;

/// Recognize address generation and predicates derived from scalar addresses or indices.
pub(super) fn supports(name: &str) -> bool {
    matches!(name, "adr" | "whilerw" | "whilewr" | "psel")
}

fn bracket(text: &str) -> Result<Vec<String>, String> {
    let (_, rest) = text.split_once('[').ok_or(OPERANDS)?;
    Ok(split_arguments(rest.strip_suffix(']').ok_or(OPERANDS)?))
}

/// Validate vector arrangements, address operands and predicate-index syntax.
pub(super) fn validate(spec: &Sve) -> Result<(), String> {
    let dst = spec.reg(0)?;
    match spec.name.as_str() {
        "adr" => {
            if spec.args.len() != 2 || !dst.starts_with('z') || !matches!(spec.bits, 32 | 64) {
                return Err(OPERANDS.into());
            }
            let args = bracket(spec.arg(1)?)?;
            if !(2..=3).contains(&args.len())
                || args[..2].iter().any(|s| {
                    !register_name(s).is_some_and(|n| n.starts_with('z'))
                        || element_bits(s) != Some(spec.bits)
                })
            {
                return Err(OPERANDS.into());
            }
        }
        "psel" => {
            if spec.args.len() != 3
                || !dst.starts_with('p')
                || !spec.reg(1)?.starts_with('p')
                || !spec.reg(2)?.starts_with('p')
            {
                return Err(OPERANDS.into());
            }
            let args = bracket(spec.arg(2)?)?;
            if args.len() != 2
                || !matches!(args[0].as_str(), "w12" | "w13" | "w14" | "w15")
                || immediate(&args[1]).is_none()
            {
                return Err(OPERANDS.into());
            }
        }
        _ => {
            if spec.args.len() != 3
                || !dst.starts_with('p')
                || (1..=2).any(|i| !spec.reg(i).is_ok_and(|n| n.starts_with('x')))
            {
                return Err(OPERANDS.into());
            }
        }
    }
    Ok(())
}

impl ArmContext {
    /// Keep address arithmetic and variable predicate selection in the expression graph.
    pub(super) fn sve_address_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        spec: &Sve,
        vl: u32,
        inputs: &mut Inputs,
    ) -> Result<(), String> {
        validate(spec)?;
        let bits = spec.bits;
        let pl = vl / 8;
        let lanes = vl / bits;
        let dst = spec.reg(0)?;
        if spec.name == "adr" {
            let args = bracket(spec.arg(1)?)?;
            let base = inputs.read(self, live, register_name(&args[0]).ok_or(OPERANDS)?)?;
            let offsets = inputs.read(self, live, register_name(&args[1]).ok_or(OPERANDS)?)?;
            let mode = (spec.word >> 22) & 3;
            let shift = (spec.word >> 10) & 3;
            let mut parts = Vec::new();
            for lane in (0..lanes).rev() {
                let address = self.sve_lane(&base, lane, bits)?;
                let offset = self.sve_lane(&offsets, lane, bits)?;
                let offset = if mode < 2 {
                    self.sve_resize(&self.sve_resize(&offset, 32, false)?, bits, mode == 0)?
                } else {
                    offset
                };
                let offset = AstContext::binary(
                    &self.ast,
                    BinaryOp::Shl,
                    &offset,
                    &self.sve_constant(shift.into(), bits)?,
                )?;
                parts.push(AstContext::binary(
                    &self.ast,
                    BinaryOp::Add,
                    &address,
                    &offset,
                )?);
            }
            return self.sve_publish(
                live,
                dst,
                &AstContext::concat_many(&self.ast, &parts)?,
                inputs.tainted,
            );
        }
        if spec.name == "psel" {
            let source = inputs.read(self, live, spec.reg(1)?)?;
            let select = inputs.read(self, live, spec.reg(2)?)?;
            let args = bracket(spec.arg(2)?)?;
            let index = inputs.read(self, live, &args[0])?;
            // The index addition is mathematical, so preserve carry out of W12-W15.
            let index = AstContext::binary(
                &self.ast,
                BinaryOp::Add,
                &self.sve_resize(&index, 33, false)?,
                &self.sve_constant(immediate(&args[1]).ok_or(OPERANDS)?, 33)?,
            )?;
            let index = AstContext::binary(
                &self.ast,
                BinaryOp::Urem,
                &index,
                &self.sve_constant(lanes.into(), 33)?,
            )?;
            let selected = self.sve_lookup_lane(&select, &index, bits / 8)?;
            let active = AstContext::equal(
                &self.ast,
                &self.sve_lane(&selected, 0, 1)?,
                &self.sve_constant(1, 1)?,
            )?;
            let node = AstContext::ite(&self.ast, &active, &source, &self.sve_constant(0, pl)?)?;
            return self.sve_publish(live, dst, &node, inputs.tainted);
        }
        let a = inputs.read(self, live, spec.reg(1)?)?;
        let b = inputs.read(self, live, spec.reg(2)?)?;
        // Addresses are unsigned 64-bit integers; their mathematical difference needs 65 bits.
        let difference = AstContext::binary(
            &self.ast,
            BinaryOp::Sub,
            &self.sve_resize(&b, 65, false)?,
            &self.sve_resize(&a, 65, false)?,
        )?;
        let readwrite = spec.name == "whilerw";
        let difference = if readwrite {
            self.sve_unary("abs", &difference)?
        } else {
            difference
        };
        let difference = AstContext::binary(
            &self.ast,
            BinaryOp::Ashr,
            &difference,
            &self.sve_constant((bits / 8).ilog2().into(), 65)?,
        )?;
        let zero = self.sve_constant(0, 65)?;
        let unrestricted = if readwrite {
            AstContext::equal(&self.ast, &difference, &zero)?
        } else {
            AstContext::bvsle(&self.ast, &difference, &zero)?
        };
        let mut parts = Vec::new();
        for lane in (0..lanes).rev() {
            let active = AstContext::lor(
                &self.ast,
                &unrestricted,
                &AstContext::bvslt(&self.ast, &self.sve_constant(lane.into(), 65)?, &difference)?,
            )?;
            parts.push(AstContext::ite(
                &self.ast,
                &active,
                &self.sve_constant(1, bits / 8)?,
                &self.sve_constant(0, bits / 8)?,
            )?);
        }
        let node = AstContext::concat_many(&self.ast, &parts)?;
        self.sve_publish(live, dst, &node, inputs.tainted)?;
        self.sve_predicate_flags(
            live,
            &self.sve_constant(-1, pl)?,
            &node,
            bits,
            inputs.tainted,
        )
    }
}
