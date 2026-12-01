//! Symbolic SVE bit permutation, histogram, match, carry and complex integer operations.

use super::*;

/// Match SVE2 algorithm families with cross-element or data-dependent selection.
pub(super) fn supports(name: &str) -> bool {
    matches!(
        name,
        "bdep"
            | "bext"
            | "bgrp"
            | "histcnt"
            | "histseg"
            | "match"
            | "nmatch"
            | "adclb"
            | "adclt"
            | "sbclb"
            | "sbclt"
            | "eorbt"
            | "eortb"
            | "cadd"
            | "sqcadd"
            | "cdot"
            | "sqrdcmlah"
            | "cmla"
    )
}

impl ArmContext {
    /// Execute data-dependent selections as AST operations, including predicate flags.
    pub(super) fn sve_algorithms_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        spec: &Sve,
        vl: u32,
        inputs: &mut Inputs,
    ) -> Result<(), String> {
        let name = spec.name.as_str();
        let bits = spec.bits;
        let first = if spec.predicated() { 2 } else { 1 };
        let mask = if spec.predicated() {
            Some(inputs.read(self, live, spec.reg(1)?)?)
        } else {
            None
        };
        let a = inputs.read(self, live, spec.reg(first)?)?;
        let b = inputs.read(self, live, spec.reg(first + 1)?)?;
        let old = if matches!(
            name,
            "adclb"
                | "adclt"
                | "sbclb"
                | "sbclt"
                | "eorbt"
                | "eortb"
                | "cdot"
                | "sqrdcmlah"
                | "cmla"
        ) {
            Some(inputs.read(self, live, spec.reg(0)?)?)
        } else {
            None
        };
        let binary = |op, a: &NodeHandle, b: &NodeHandle| AstContext::binary(&self.ast, op, a, b);
        let mut output = Vec::new();
        if matches!(name, "adclb" | "adclt" | "sbclb" | "sbclt") {
            if !matches!(bits, 32 | 64) {
                return Err(OPERANDS.into());
            }
            for pair in 0..vl / (bits * 2) {
                let left = self.sve_resize(
                    &self.sve_lane(old.as_ref().ok_or(OPERANDS)?, pair * 2, bits)?,
                    bits + 1,
                    false,
                )?;
                let right = self.sve_lane(&a, pair * 2 + u32::from(name.ends_with('t')), bits)?;
                let right = if name.starts_with('s') {
                    AstContext::unary(&self.ast, UnaryOp::Not, &right)?
                } else {
                    right
                };
                let carry = self.sve_resize(
                    &self.sve_lane(&self.sve_lane(&b, pair * 2 + 1, bits)?, 0, 1)?,
                    bits + 1,
                    false,
                )?;
                let sum = binary(
                    BinaryOp::Add,
                    &binary(
                        BinaryOp::Add,
                        &left,
                        &self.sve_resize(&right, bits + 1, false)?,
                    )?,
                    &carry,
                )?;
                output.push(self.sve_resize(&sum, bits, false)?);
                output.push(self.sve_resize(&self.sve_lane(&sum, bits, 1)?, bits, false)?);
            }
        } else if matches!(name, "cdot" | "sqrdcmlah" | "cmla" | "cadd" | "sqcadd") {
            return self.sve_integer_complex_live(live, spec, vl, inputs, &a, &b, old.as_ref());
        } else {
            for e in 0..vl / bits {
                let left = self.sve_lane(&a, e, bits)?;
                let value = if matches!(name, "bdep" | "bext" | "bgrp") {
                    self.sve_bit_permute(name, &left, &self.sve_lane(&b, e, bits)?)?
                } else if matches!(name, "eorbt" | "eortb") {
                    let side = u32::from(name == "eortb");
                    if e % 2 == side {
                        binary(
                            BinaryOp::Xor,
                            &left,
                            &self.sve_lane(&b, e + 1 - side * 2, bits)?,
                        )?
                    } else {
                        self.sve_lane(old.as_ref().ok_or(OPERANDS)?, e, bits)?
                    }
                } else {
                    let (begin, end) = if name == "histcnt" {
                        (0, e + 1)
                    } else {
                        (
                            e / (128 / bits) * (128 / bits),
                            (e / (128 / bits) + 1) * (128 / bits),
                        )
                    };
                    let mut count = self.sve_constant(0, bits)?;
                    for i in begin..end {
                        let equal =
                            AstContext::equal(&self.ast, &left, &self.sve_lane(&b, i, bits)?)?;
                        let active = if name == "histcnt" {
                            AstContext::land(
                                &self.ast,
                                &equal,
                                &self.sve_active(mask.as_ref().ok_or(OPERANDS)?, i, bits)?,
                            )?
                        } else {
                            equal
                        };
                        let term = AstContext::ite(
                            &self.ast,
                            &active,
                            &self.sve_constant(1, bits)?,
                            &self.sve_constant(0, bits)?,
                        )?;
                        count = binary(BinaryOp::Add, &count, &term)?;
                    }
                    if matches!(name, "match" | "nmatch") {
                        let matched =
                            AstContext::distinct(&self.ast, &count, &self.sve_constant(0, bits)?)?;
                        let matched = if name == "nmatch" {
                            AstContext::lnot(&self.ast, &matched)?
                        } else {
                            matched
                        };
                        let active = AstContext::land(
                            &self.ast,
                            &matched,
                            &self.sve_active(mask.as_ref().ok_or(OPERANDS)?, e, bits)?,
                        )?;
                        AstContext::ite(
                            &self.ast,
                            &active,
                            &self.sve_constant(1, bits / 8)?,
                            &self.sve_constant(0, bits / 8)?,
                        )?
                    } else if name == "histcnt" {
                        AstContext::ite(
                            &self.ast,
                            &self.sve_active(mask.as_ref().ok_or(OPERANDS)?, e, bits)?,
                            &count,
                            &self.sve_constant(0, bits)?,
                        )?
                    } else {
                        count
                    }
                };
                output.push(value);
            }
        }
        output.reverse();
        let result = AstContext::concat_many(&self.ast, &output)?;
        self.sve_publish(live, spec.reg(0)?, &result, inputs.tainted)?;
        if matches!(name, "match" | "nmatch") {
            self.sve_predicate_flags(
                live,
                mask.as_ref().ok_or(OPERANDS)?,
                &result,
                bits,
                inputs.tainted,
            )?;
        }
        Ok(())
    }

    fn sve_bit_permute(
        &self,
        name: &str,
        data: &NodeHandle,
        mask: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        let bits = data.bitvector_size();
        let binary = |op, a: &NodeHandle, b: &NodeHandle| AstContext::binary(&self.ast, op, a, b);
        let zero = self.sve_constant(0, bits)?;
        let one = self.sve_constant(1, bits)?;
        let mut cursor = zero.clone();
        let mut output = zero.clone();
        for bit in 0..bits {
            let selected = AstContext::equal(
                &self.ast,
                &self.sve_lane(mask, bit, 1)?,
                &self.sve_constant(1, 1)?,
            )?;
            let term = if name == "bdep" {
                let shifted = binary(BinaryOp::Lshr, data, &cursor)?;
                let value = self.sve_resize(&self.sve_lane(&shifted, 0, 1)?, bits, false)?;
                binary(BinaryOp::Shl, &value, &self.sve_constant(bit.into(), bits)?)?
            } else {
                let value = self.sve_resize(&self.sve_lane(data, bit, 1)?, bits, false)?;
                binary(BinaryOp::Shl, &value, &cursor)?
            };
            output = binary(
                BinaryOp::Or,
                &output,
                &AstContext::ite(&self.ast, &selected, &term, &zero)?,
            )?;
            cursor = binary(
                BinaryOp::Add,
                &cursor,
                &AstContext::ite(&self.ast, &selected, &one, &zero)?,
            )?;
        }
        if name == "bgrp" {
            let other = self.sve_bit_permute(
                "bext",
                data,
                &AstContext::unary(&self.ast, UnaryOp::Not, mask)?,
            )?;
            output = binary(
                BinaryOp::Or,
                &output,
                &binary(BinaryOp::Shl, &other, &cursor)?,
            )?;
        }
        Ok(output)
    }

    #[allow(clippy::too_many_arguments)]
    fn sve_integer_complex_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        spec: &Sve,
        vl: u32,
        inputs: &mut Inputs,
        a: &NodeHandle,
        b: &NodeHandle,
        old: Option<&NodeHandle>,
    ) -> Result<(), String> {
        let bits = spec.bits;
        let name = spec.name.as_str();
        let rotation = immediate(spec.arg(3)?).ok_or(OPERANDS)?;
        if !matches!(rotation, 0 | 90 | 180 | 270) {
            return Err(OPERANDS.into());
        }
        let selected = (rotation / 90) as u32 % 2;
        let index = spec
            .arg(2)?
            .split_once('[')
            .map(|(_, s)| s.trim_end_matches(']').parse::<u32>().map_err(|_| OPERANDS))
            .transpose()?;
        let binary = |op, a: &NodeHandle, b: &NodeHandle| AstContext::binary(&self.ast, op, a, b);
        let mut output = Vec::new();
        for e in 0..vl / bits {
            let width = bits * 2 + 3;
            let value = if name == "cdot" {
                if !matches!(bits, 32 | 64) {
                    return Err(OPERANDS.into());
                }
                let source_bits = bits / 4;
                let i = index.map_or(e, |i| e / (128 / bits) * (128 / bits) + i);
                if index.is_some_and(|i| i >= 128 / bits) {
                    return Err(OPERANDS.into());
                }
                let mut sum = self.sve_lane(old.ok_or(OPERANDS)?, e, bits)?;
                for pair in 0..2 {
                    let mut products = Vec::new();
                    for side in 0..2 {
                        let left = self.sve_resize(
                            &self.sve_lane(a, e * 4 + pair * 2 + side, source_bits)?,
                            bits,
                            true,
                        )?;
                        let right = self.sve_resize(
                            &self.sve_lane(
                                b,
                                i * 4 + pair * 2 + if side == 0 { selected } else { 1 - selected },
                                source_bits,
                            )?,
                            bits,
                            true,
                        )?;
                        products.push(binary(BinaryOp::Mul, &left, &right)?);
                    }
                    sum = binary(BinaryOp::Add, &sum, &products[0])?;
                    sum = binary(
                        if matches!(rotation, 0 | 270) {
                            BinaryOp::Sub
                        } else {
                            BinaryOp::Add
                        },
                        &sum,
                        &products[1],
                    )?;
                }
                sum
            } else if matches!(name, "sqrdcmlah" | "cmla") {
                if (name == "sqrdcmlah" || index.is_some()) && !matches!(bits, 16 | 32) {
                    return Err(OPERANDS.into());
                }
                let pair = e / 2;
                let i = index.map_or(pair, |i| pair / (128 / (bits * 2)) * (128 / (bits * 2)) + i);
                if index.is_some_and(|i| i >= 128 / (bits * 2)) {
                    return Err(OPERANDS.into());
                }
                let left =
                    self.sve_resize(&self.sve_lane(a, pair * 2 + selected, bits)?, width, true)?;
                let right = self.sve_resize(
                    &self.sve_lane(
                        b,
                        i * 2 + if e % 2 == 0 { selected } else { 1 - selected },
                        bits,
                    )?,
                    width,
                    true,
                )?;
                let product = binary(BinaryOp::Mul, &left, &right)?;
                let product = if name == "cmla" {
                    product
                } else {
                    binary(BinaryOp::Shl, &product, &self.sve_constant(1, width)?)?
                };
                let acc = binary(
                    BinaryOp::Shl,
                    &self.sve_resize(
                        &self.sve_lane(old.ok_or(OPERANDS)?, e, bits)?,
                        width,
                        true,
                    )?,
                    &self.sve_constant(if name == "cmla" { 0 } else { bits.into() }, width)?,
                )?;
                let subtract = if e % 2 == 0 {
                    matches!(rotation, 90 | 180)
                } else {
                    matches!(rotation, 180 | 270)
                };
                let exact = binary(
                    if subtract {
                        BinaryOp::Sub
                    } else {
                        BinaryOp::Add
                    },
                    &acc,
                    &product,
                )?;
                if name == "cmla" {
                    output.push(self.sve_resize(&exact, bits, false)?);
                    continue;
                }
                let rounded = binary(
                    BinaryOp::Add,
                    &exact,
                    &self.sve_constant(1i128 << (bits - 1), width)?,
                )?;
                self.saturate_node(
                    &binary(
                        BinaryOp::Ashr,
                        &rounded,
                        &self.sve_constant(bits.into(), width)?,
                    )?,
                    bits,
                    true,
                )?
                .0
            } else {
                if !matches!(rotation, 90 | 270) || index.is_some() {
                    return Err(OPERANDS.into());
                }
                let left = self.sve_resize(&self.sve_lane(a, e, bits)?, width, true)?;
                let right = self.sve_resize(&self.sve_lane(b, e ^ 1, bits)?, width, true)?;
                let subtract = if e % 2 == 0 {
                    rotation == 90
                } else {
                    rotation == 270
                };
                let exact = binary(
                    if subtract {
                        BinaryOp::Sub
                    } else {
                        BinaryOp::Add
                    },
                    &left,
                    &right,
                )?;
                if name == "sqcadd" {
                    self.saturate_node(&exact, bits, true)?.0
                } else {
                    self.sve_resize(&exact, bits, false)?
                }
            };
            output.push(value);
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
