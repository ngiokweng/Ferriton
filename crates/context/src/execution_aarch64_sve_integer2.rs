//! SVE2 integer arithmetic, shifts and three-input Boolean operations.

use super::*;

/// Match integer families whose lane semantics extend the base SVE dispatcher.
pub(super) fn supports(name: &str) -> bool {
    matches!(
        name,
        "shadd"
            | "uhadd"
            | "srhadd"
            | "urhadd"
            | "shsub"
            | "uhsub"
            | "shsubr"
            | "uhsubr"
            | "addp"
            | "smaxp"
            | "sminp"
            | "umaxp"
            | "uminp"
            | "sadalp"
            | "uadalp"
            | "saba"
            | "uaba"
            | "smulh"
            | "umulh"
            | "sqdmulh"
            | "sqrdmulh"
            | "sqrdmlah"
            | "sqrdmlsh"
            | "sqabs"
            | "sqneg"
            | "suqadd"
            | "usqadd"
            | "srshl"
            | "urshl"
            | "sqshl"
            | "uqshl"
            | "sqrshl"
            | "uqrshl"
            | "srshlr"
            | "urshlr"
            | "sqshlr"
            | "uqshlr"
            | "sqrshlr"
            | "uqrshlr"
            | "srshr"
            | "urshr"
            | "asrd"
            | "sqshlu"
            | "sli"
            | "sri"
            | "ssra"
            | "usra"
            | "srsra"
            | "ursra"
            | "sxtb"
            | "sxth"
            | "sxtw"
            | "uxtb"
            | "uxth"
            | "uxtw"
            | "eor3"
            | "bcax"
            | "bsl"
            | "bsl1n"
            | "bsl2n"
            | "nbsl"
    )
}

fn shift_name(name: &str) -> bool {
    matches!(
        name,
        "srshl"
            | "urshl"
            | "sqshl"
            | "uqshl"
            | "sqrshl"
            | "uqrshl"
            | "srshlr"
            | "urshlr"
            | "sqshlr"
            | "uqshlr"
            | "sqrshlr"
            | "uqrshlr"
            | "srshr"
            | "urshr"
            | "asrd"
            | "sqshlu"
            | "sli"
            | "sri"
            | "ssra"
            | "usra"
            | "srsra"
            | "ursra"
    )
}

impl ArmContext {
    pub(super) fn sve_integer2_live(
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
        let needs_old = mask.is_some() && !spec.zeroing()
            || matches!(
                name,
                "sadalp"
                    | "uadalp"
                    | "saba"
                    | "uaba"
                    | "sqrdmlah"
                    | "sqrdmlsh"
                    | "sli"
                    | "sri"
                    | "ssra"
                    | "usra"
                    | "srsra"
                    | "ursra"
            );
        let old = if needs_old {
            inputs.read(self, live, spec.reg(0)?)?
        } else {
            self.sve_constant(0, vl)?
        };
        let mut values = Vec::new();
        for arg in spec.args.iter().skip(first) {
            values.push(if let Some(reg) = register_name(arg) {
                inputs.read(self, live, reg)?
            } else {
                self.sve_constant(immediate(arg).ok_or(OPERANDS)?, bits)?
            });
        }
        let source = |context: &ArmContext, i: usize, e: u32| -> Result<NodeHandle, String> {
            let text = spec.arg(first + i)?;
            let value = values.get(i).ok_or(OPERANDS)?;
            let width = element_bits(text).unwrap_or(bits);
            if register_name(text).is_none() {
                return Ok(value.clone());
            }
            let index = if let Some((_, tail)) = text.split_once('[') {
                let index: u32 = tail.trim_end_matches(']').parse().map_err(|_| OPERANDS)?;
                if index >= 128 / width {
                    return Err(OPERANDS.into());
                }
                e * bits / 128 * (128 / width) + index
            } else {
                e * bits / width
            };
            context.sve_lane(value, index, width)
        };
        let pairwise = matches!(name, "addp" | "smaxp" | "sminp" | "umaxp" | "uminp");
        let mut output = Vec::new();
        for e in 0..vl / bits {
            let previous = self.sve_lane(&old, e, bits)?;
            let a = source(self, 0, e)?;
            let mut value = if matches!(name, "eor3" | "bcax" | "bsl" | "bsl1n" | "bsl2n" | "nbsl")
            {
                let b = source(self, 1, e)?;
                let c = source(self, 2, e)?;
                let binary =
                    |op, a: &NodeHandle, b: &NodeHandle| AstContext::binary(&self.ast, op, a, b);
                let not = |v| AstContext::unary(&self.ast, UnaryOp::Not, v);
                match name {
                    "eor3" => binary(BinaryOp::Xor, &binary(BinaryOp::Xor, &a, &b)?, &c)?,
                    "bcax" => binary(BinaryOp::Xor, &a, &binary(BinaryOp::And, &b, &not(&c)?)?)?,
                    _ => {
                        let a = if name == "bsl1n" { not(&a)? } else { a };
                        let b = if name == "bsl2n" { not(&b)? } else { b };
                        let selected = binary(
                            BinaryOp::Or,
                            &binary(BinaryOp::And, &a, &c)?,
                            &binary(BinaryOp::And, &b, &not(&c)?)?,
                        )?;
                        if name == "nbsl" {
                            not(&selected)?
                        } else {
                            selected
                        }
                    }
                }
            } else if pairwise {
                let node = values.get((e % 2) as usize).ok_or(OPERANDS)?;
                self.sve_binary(
                    name.trim_end_matches('p'),
                    &self.sve_lane(node, e - e % 2, bits)?,
                    &self.sve_lane(node, e - e % 2 + 1, bits)?,
                )?
            } else if matches!(name, "sadalp" | "uadalp") {
                if bits < 16 {
                    return Err(OPERANDS.into());
                }
                let signed = name.starts_with('s');
                let x =
                    self.sve_resize(&self.sve_lane(&values[0], e * 2, bits / 2)?, bits, signed)?;
                let y = self.sve_resize(
                    &self.sve_lane(&values[0], e * 2 + 1, bits / 2)?,
                    bits,
                    signed,
                )?;
                AstContext::binary(
                    &self.ast,
                    BinaryOp::Add,
                    &previous,
                    &AstContext::binary(&self.ast, BinaryOp::Add, &x, &y)?,
                )?
            } else if name.starts_with("sxt") || name.starts_with("uxt") {
                let width = match name.as_bytes()[3] {
                    b'b' => 8,
                    b'h' => 16,
                    b'w' => 32,
                    _ => return Err(OPERANDS.into()),
                };
                if width >= bits {
                    return Err(OPERANDS.into());
                }
                self.sve_resize(
                    &self.sve_resize(&a, width, false)?,
                    bits,
                    name.starts_with('s'),
                )?
            } else if matches!(name, "sqabs" | "sqneg") {
                let exact = self.sve_resize(&a, bits + 1, true)?;
                let exact = self.sve_unary(if name == "sqabs" { "abs" } else { "neg" }, &exact)?;
                self.saturate_node(&exact, bits, true)?.0
            } else if shift_name(name) {
                let b = source(self, 1, e)?;
                self.sve_integer2_shift(
                    name,
                    &a,
                    &b,
                    &previous,
                    register_name(spec.arg(first + 1)?).is_none(),
                )?
            } else {
                let b = source(self, 1, e)?;
                self.sve_integer2_binary(name, &a, &b, &previous)?
            };
            if let Some(mask) = &mask {
                value = AstContext::ite(
                    &self.ast,
                    &self.sve_active(mask, e, bits)?,
                    &value,
                    &if spec.zeroing() {
                        self.sve_constant(0, bits)?
                    } else {
                        previous
                    },
                )?;
            }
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

    fn sve_integer2_binary(
        &self,
        name: &str,
        a: &NodeHandle,
        b: &NodeHandle,
        old: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        let bits = a.bitvector_size();
        let binary = |op, a: &NodeHandle, b: &NodeHandle| AstContext::binary(&self.ast, op, a, b);
        if matches!(name, "saba" | "uaba") {
            let diff = self.sve_binary(if name == "saba" { "sabd" } else { "uabd" }, a, b)?;
            return binary(BinaryOp::Add, old, &diff);
        }
        let width = bits * 2 + 2;
        let signed = name.starts_with('s');
        let left = self.sve_resize(a, width, signed)?;
        let right = self.sve_resize(
            b,
            width,
            if matches!(name, "suqadd" | "usqadd") {
                !signed
            } else {
                signed
            },
        )?;
        if matches!(name, "suqadd" | "usqadd") {
            return Ok(self
                .saturate_node(&binary(BinaryOp::Add, &left, &right)?, bits, signed)?
                .0);
        }
        if name.contains("mulh") || matches!(name, "sqrdmlah" | "sqrdmlsh") {
            let mut product = binary(BinaryOp::Mul, &left, &right)?;
            if name.contains('q') {
                product = binary(BinaryOp::Shl, &product, &self.sve_constant(1, width)?)?;
            }
            if matches!(name, "sqrdmlah" | "sqrdmlsh") {
                let acc = binary(
                    BinaryOp::Shl,
                    &self.sve_resize(old, width, true)?,
                    &self.sve_constant(bits.into(), width)?,
                )?;
                product = binary(
                    if name == "sqrdmlsh" {
                        BinaryOp::Sub
                    } else {
                        BinaryOp::Add
                    },
                    &acc,
                    &product,
                )?;
            }
            if name.contains('r') {
                product = binary(
                    BinaryOp::Add,
                    &product,
                    &self.sve_constant(1i128 << (bits - 1), width)?,
                )?;
            }
            let high = binary(
                BinaryOp::Ashr,
                &product,
                &self.sve_constant(bits.into(), width)?,
            )?;
            return if name.contains('q') {
                Ok(self.saturate_node(&high, bits, true)?.0)
            } else {
                self.sve_resize(&high, bits, false)
            };
        }
        let reverse = name.ends_with('r');
        let (a, b) = if reverse {
            (&right, &left)
        } else {
            (&left, &right)
        };
        let mut exact = binary(
            if name.contains("sub") {
                BinaryOp::Sub
            } else {
                BinaryOp::Add
            },
            a,
            b,
        )?;
        if matches!(name, "srhadd" | "urhadd") {
            exact = binary(BinaryOp::Add, &exact, &self.sve_constant(1, width)?)?;
        }
        let half = binary(BinaryOp::Ashr, &exact, &self.sve_constant(1, width)?)?;
        self.sve_resize(&half, bits, false)
    }

    fn sve_integer2_shift(
        &self,
        name: &str,
        a: &NodeHandle,
        b: &NodeHandle,
        old: &NodeHandle,
        immediate: bool,
    ) -> Result<NodeHandle, String> {
        let bits = old.bitvector_size();
        let width = bits * 2 + 3;
        let binary = |op, a: &NodeHandle, b: &NodeHandle| AstContext::binary(&self.ast, op, a, b);
        let reversed = name.ends_with("lr");
        let (value, count) = if reversed { (b, a) } else { (a, b) };
        let signed = name.starts_with('s') || name == "asrd";
        let extended = self.sve_resize(value, width, signed)?;
        let count = self.sve_resize(count, width, true)?;
        if immediate {
            let shift = count.evaluate().iter_u32_digits().next().unwrap_or(0);
            let right = matches!(
                name,
                "srshr" | "urshr" | "asrd" | "sri" | "ssra" | "usra" | "srsra" | "ursra"
            );
            if shift > bits || (!right && shift == bits) {
                return Err(OPERANDS.into());
            }
            if matches!(name, "sli" | "sri") {
                let mask = self.sve_constant(-1, bits)?;
                let amount = self.sve_constant(shift.into(), bits)?;
                let mask = binary(
                    if right { BinaryOp::Lshr } else { BinaryOp::Shl },
                    &mask,
                    &amount,
                )?;
                let shifted = binary(
                    if right { BinaryOp::Lshr } else { BinaryOp::Shl },
                    value,
                    &amount,
                )?;
                return binary(
                    BinaryOp::Or,
                    &binary(
                        BinaryOp::And,
                        old,
                        &AstContext::unary(&self.ast, UnaryOp::Not, &mask)?,
                    )?,
                    &shifted,
                );
            }
            let mut exact = extended;
            if matches!(name, "srshr" | "urshr" | "srsra" | "ursra") && shift > 0 {
                exact = binary(
                    BinaryOp::Add,
                    &exact,
                    &self.sve_constant(1i128 << (shift - 1), width)?,
                )?;
            } else if name == "asrd" {
                let correction = AstContext::ite(
                    &self.ast,
                    &AstContext::bvslt(&self.ast, &exact, &self.sve_constant(0, width)?)?,
                    &self.sve_constant((1i128 << shift) - 1, width)?,
                    &self.sve_constant(0, width)?,
                )?;
                exact = binary(BinaryOp::Add, &exact, &correction)?;
            }
            exact = binary(
                if right { BinaryOp::Ashr } else { BinaryOp::Shl },
                &exact,
                &count,
            )?;
            if name.contains('q') {
                return Ok(self
                    .saturate_node(&exact, bits, name.starts_with('s') && name != "sqshlu")?
                    .0);
            }
            let mut result = self.sve_resize(&exact, bits, false)?;
            if name.ends_with("sra") {
                result = binary(BinaryOp::Add, old, &result)?;
            }
            return Ok(result);
        }
        // SVE uses the full signed shift element, clamped by ShiftSat; SIMD uses its low byte.
        let limit = self.sve_constant((bits + 1).into(), width)?;
        let negative_limit = self.sve_constant(-i128::from(bits + 1), width)?;
        let count = AstContext::ite(
            &self.ast,
            &AstContext::bvsgt(&self.ast, &count, &limit)?,
            &limit,
            &AstContext::ite(
                &self.ast,
                &AstContext::bvslt(&self.ast, &count, &negative_limit)?,
                &negative_limit,
                &count,
            )?,
        )?;
        let right = AstContext::bvslt(&self.ast, &count, &self.sve_constant(0, width)?)?;
        let magnitude = AstContext::unary(&self.ast, UnaryOp::Neg, &count)?;
        let mut right_value = extended.clone();
        if name.contains("rshl") {
            let one = self.sve_constant(1, width)?;
            let round = binary(
                BinaryOp::Shl,
                &one,
                &binary(BinaryOp::Sub, &magnitude, &one)?,
            )?;
            right_value = binary(BinaryOp::Add, &right_value, &round)?;
        }
        right_value = binary(BinaryOp::Ashr, &right_value, &magnitude)?;
        let left_value = binary(BinaryOp::Shl, &extended, &count)?;
        let exact = AstContext::ite(&self.ast, &right, &right_value, &left_value)?;
        if name.contains('q') {
            Ok(self.saturate_node(&exact, bits, signed)?.0)
        } else {
            self.sve_resize(&exact, bits, false)
        }
    }
}
