//! Advanced SIMD shifts, inserts, widening and narrowing with symbolic shift counts.

use super::*;

/// Return whether this family implements the AArch64 instruction kind.
pub(super) fn supports(kind: u32) -> bool {
    matches!(kind, 247 | 248 | 279..=283 | 285 | 314..=324 | 331..=339 | 421..=426 | 432 | 433 | 435..=439 | 441)
}

fn shape(op: &OperandWrapper) -> Option<(u32, u32)> {
    if op.kind() != OperandType::Register || op.register().properties().get_vector_index() != -1 {
        return None;
    }
    let scalar = matches!(
        (op.register().get_name().as_bytes().first(), op.bit_size()),
        (Some(b'b'), 8) | (Some(b'h'), 16) | (Some(b's'), 32) | (Some(b'd'), 64)
    );
    let vector = op.bit_size() == 128
        && matches!(
            op.register().get_name().as_bytes(),
            [b'q' | b'v', b'0'..=b'9', ..]
        );
    if !(scalar && op.register().properties().get_vas_type() == 0 || vector) {
        return None;
    }
    match op.register().properties().get_vas_type() {
        0 if matches!(
            op.register().get_name().as_bytes().first(),
            Some(b'b' | b'h' | b's' | b'd')
        ) =>
        {
            Some((1, op.bit_size()))
        }
        1 => Some((16, 8)),
        2 => Some((8, 8)),
        5 => Some((8, 16)),
        6 => Some((4, 16)),
        9 => Some((4, 32)),
        10 => Some((2, 32)),
        12 => Some((2, 64)),
        13 => Some((1, 64)),
        _ => None,
    }
}

fn variable(kind: u32) -> bool {
    matches!(kind, 314 | 332 | 337 | 421 | 432 | 438)
}
fn narrow(kind: u32) -> bool {
    matches!(kind, 247 | 248 | 282 | 283 | 315..=318 | 321..=324 | 422 | 423 | 425 | 426)
}
fn widening(kind: u32) -> bool {
    matches!(kind, 279 | 280 | 335 | 336 | 436 | 437)
}
fn upper(kind: u32) -> bool {
    matches!(
        kind,
        247 | 279 | 282 | 316 | 318 | 322 | 324 | 335 | 423 | 426 | 436
    )
}
fn accumulate(kind: u32) -> bool {
    matches!(kind, 334 | 339 | 435 | 441)
}
fn rounding(kind: u32) -> bool {
    matches!(kind, 247 | 248 | 314..=318 | 332..=334 | 421..=423 | 432 | 433 | 435)
}
fn signed(kind: u32) -> bool {
    matches!(kind, 314..=324 | 332..=339)
}
fn insertion(kind: u32) -> bool {
    matches!(kind, 285 | 331)
}

fn saturating(kind: u32) -> bool {
    matches!(kind, 314..=324 | 421..=426)
}
fn signed_output(kind: u32) -> bool {
    matches!(kind, 314..=316 | 320..=322)
}

impl ArmContext {
    /// Check element widths, source arrangements and encoded shift bounds before effects.
    pub(super) fn validate_simd_shift_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let valid = live.edit(|i| {
            let ops = i.operands();
            if ops.len() != 3 {
                return false;
            }
            let Some((lanes, bits)) = shape(&ops[0]) else {
                return false;
            };
            let Some((source_lanes, source_bits)) = shape(&ops[1]) else {
                return false;
            };
            if variable(kind)
                || (matches!(kind, 320 | 424) && ops[2].kind() == OperandType::Register)
            {
                return (lanes, bits) == (source_lanes, source_bits)
                    && shape(&ops[2]) == Some((lanes, bits));
            }
            if ops[2].kind() != OperandType::Immediate {
                return false;
            }
            let amount = ops[2].immediate().get_value();
            if narrow(kind) {
                if saturating(kind) && ops[0].bit_size() < 128 {
                    return !upper(kind)
                        && lanes == 1
                        && source_lanes == 1
                        && source_bits == bits * 2
                        && (1..=u64::from(bits)).contains(&amount);
                }
                return bits <= 32
                    && lanes * bits == if upper(kind) { 128 } else { 64 }
                    && source_bits == bits * 2
                    && source_lanes * source_bits == 128
                    && (1..=u64::from(bits)).contains(&amount);
            }
            if widening(kind) {
                return bits >= 16
                    && lanes * bits == 128
                    && source_bits * 2 == bits
                    && source_lanes * source_bits == if upper(kind) { 128 } else { 64 }
                    && if matches!(kind, 279 | 280) {
                        amount == u64::from(source_bits)
                    } else {
                        amount < u64::from(source_bits)
                    };
            }
            (lanes, bits) == (source_lanes, source_bits)
                && if matches!(kind, 281 | 285 | 319 | 320 | 424) {
                    amount < u64::from(bits)
                } else {
                    (1..=u64::from(bits)).contains(&amount)
                }
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    /// Execute per-element shifts without concretizing source data or shift-register bytes.
    pub(super) fn simd_shift_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        // Pre-IR address resolution can dispatch callbacks after the initial validation.
        self.validate_simd_shift_operands(live, kind)?;
        // Snapshot before read callbacks so changing a live immediate cannot alter its bounds.
        let operands = live.edit(|i| i.operands().to_vec())?;
        let dst = operands.first().ok_or(OPERANDS)?.clone();
        let mut source_operand = operands.get(1).ok_or(OPERANDS)?.clone();
        let mut shift_operand = operands.get(2).ok_or(OPERANDS)?.clone();
        let (lanes, bits) = shape(&dst).ok_or(OPERANDS)?;
        let source = self.input_live(live, &mut source_operand)?;
        let shift = self.input_live(live, &mut shift_operand)?;
        let is_variable = variable(kind)
            || (matches!(kind, 320 | 424) && shift_operand.kind() == OperandType::Register);
        let needs_old = accumulate(kind) || insertion(kind) || (narrow(kind) && upper(kind));
        let old = if needs_old {
            let mut previous = dst.clone();
            Some(self.input_live(live, &mut previous)?)
        } else {
            None
        };
        let amount = if is_variable {
            0
        } else {
            shift_operand.immediate().get_value() as u32
        };
        let count = if narrow(kind) && dst.bit_size() == 128 {
            64 / bits
        } else {
            lanes
        };
        let source_bits = if narrow(kind) {
            bits * 2
        } else if widening(kind) {
            bits / 2
        } else {
            bits
        };
        let offset = if widening(kind) && upper(kind) {
            64 / source_bits
        } else {
            0
        };
        let mut parts = Vec::with_capacity(count as usize + 1);
        let mut any_saturation = AstContext::equal(
            &self.ast,
            &AstContext::bitvector(&self.ast, 0u32.into(), 1)?,
            &AstContext::bitvector(&self.ast, 1u32.into(), 1)?,
        )?;
        for lane in (0..count).rev() {
            let input = self.simd_shift_lane(&source, lane + offset, source_bits)?;
            let mut result = if saturating(kind) {
                let (result, overflow) = self.simd_shift_saturated(
                    &input,
                    if is_variable {
                        Some(self.simd_shift_lane(&shift, lane, bits)?)
                    } else {
                        None
                    },
                    amount,
                    bits,
                    kind,
                )?;
                any_saturation = AstContext::lor(&self.ast, &any_saturation, &overflow)?;
                result
            } else if is_variable {
                let raw_count = self.simd_shift_lane(&shift, lane, bits)?;
                self.simd_shift_variable(&input, &raw_count, signed(kind), rounding(kind))?
            } else if widening(kind) {
                let extended = if signed(kind) {
                    AstContext::sx(&self.ast, source_bits, &input)?
                } else {
                    AstContext::zx(&self.ast, source_bits, &input)?
                };
                AstContext::binary(
                    &self.ast,
                    BinaryOp::Shl,
                    &extended,
                    &AstContext::bitvector(&self.ast, amount.into(), bits)?,
                )?
            } else if matches!(kind, 281 | 285) {
                AstContext::binary(
                    &self.ast,
                    BinaryOp::Shl,
                    &input,
                    &AstContext::bitvector(&self.ast, amount.into(), source_bits)?,
                )?
            } else {
                self.simd_shift_right(&input, amount, signed(kind), rounding(kind))?
            };
            if narrow(kind) {
                result = AstContext::extract(&self.ast, bits - 1, 0, &result)?;
            }
            if accumulate(kind) {
                result = AstContext::binary(
                    &self.ast,
                    BinaryOp::Add,
                    &result,
                    &self.simd_shift_lane(old.as_ref().ok_or(OPERANDS)?, lane, bits)?,
                )?;
            } else if insertion(kind) {
                let mask = if kind == 285 {
                    (1u128 << amount) - 1
                } else {
                    ((1u128 << bits) - 1) ^ ((1u128 << (bits - amount)) - 1)
                };
                let preserved = AstContext::binary(
                    &self.ast,
                    BinaryOp::And,
                    &self.simd_shift_lane(old.as_ref().ok_or(OPERANDS)?, lane, bits)?,
                    &AstContext::bitvector(&self.ast, mask.into(), bits)?,
                )?;
                result = AstContext::binary(&self.ast, BinaryOp::Or, &result, &preserved)?;
            }
            parts.push(result);
        }
        if narrow(kind) && upper(kind) {
            parts.push(AstContext::extract(
                &self.ast,
                63,
                0,
                old.as_ref().ok_or(OPERANDS)?,
            )?);
        }
        let node = AstContext::concat_many(&self.ast, &parts)?;
        let parent = self.parent_register(dst.register())?;
        let node = AstContext::zx(
            &self.ast,
            parent
                .get_bit_size()
                .checked_sub(node.bitvector_size())
                .ok_or(OPERANDS)?,
            &node,
        )?;
        let destination = OperandWrapper::from_register(&parent);
        let mut tainted = self.state()?.taint.is_tainted(&source_operand);
        if is_variable {
            tainted |= self.state()?.taint.is_tainted(&shift_operand);
        }
        if needs_old {
            tainted |= self.state()?.taint.is_tainted(&dst);
        }
        let expression =
            self.expression_live(live, &node, &destination, "Advanced SIMD shift operation")?;
        expression.set_tainted(self.set_register_taint(dst.register(), tainted)?);
        if saturating(kind) {
            self.simd_cumulative_saturation(live, &any_saturation, tainted)?;
        }
        Ok(())
    }

    fn simd_shift_saturated(
        &self,
        input: &NodeHandle,
        raw_count: Option<NodeHandle>,
        amount: u32,
        bits: u32,
        kind: u32,
    ) -> Result<(NodeHandle, NodeHandle), String> {
        let input_bits = input.bitvector_size();
        // A shift count uses a signed byte: 127 extra bits cover every exact left result.
        let width = input_bits + 129;
        let extended = if signed(kind) {
            AstContext::sx(&self.ast, width - input_bits, input)?
        } else {
            AstContext::zx(&self.ast, width - input_bits, input)?
        };
        let value = if let Some(raw_count) = raw_count {
            let byte = AstContext::extract(&self.ast, 7, 0, &raw_count)?;
            let count = AstContext::sx(&self.ast, width - 8, &byte)?;
            let negative_count = AstContext::unary(&self.ast, UnaryOp::Neg, &count)?;
            let left = AstContext::binary(&self.ast, BinaryOp::Shl, &extended, &count)?;
            let right_input = if rounding(kind) {
                let one = AstContext::bitvector(&self.ast, 1u32.into(), width)?;
                let bias_count =
                    AstContext::binary(&self.ast, BinaryOp::Sub, &negative_count, &one)?;
                let bias = AstContext::binary(&self.ast, BinaryOp::Shl, &one, &bias_count)?;
                AstContext::binary(&self.ast, BinaryOp::Add, &extended, &bias)?
            } else {
                extended.clone()
            };
            let right = AstContext::binary(
                &self.ast,
                if signed(kind) {
                    BinaryOp::Ashr
                } else {
                    BinaryOp::Lshr
                },
                &right_input,
                &negative_count,
            )?;
            let zero = AstContext::bitvector(&self.ast, 0u32.into(), width)?;
            AstContext::ite(
                &self.ast,
                &AstContext::bvsge(&self.ast, &count, &zero)?,
                &left,
                &right,
            )?
        } else if narrow(kind) {
            let value = if rounding(kind) {
                let bias = AstContext::bitvector(&self.ast, (1u128 << (amount - 1)).into(), width)?;
                AstContext::binary(&self.ast, BinaryOp::Add, &extended, &bias)?
            } else {
                extended
            };
            AstContext::binary(
                &self.ast,
                if signed(kind) {
                    BinaryOp::Ashr
                } else {
                    BinaryOp::Lshr
                },
                &value,
                &AstContext::bitvector(&self.ast, amount.into(), width)?,
            )?
        } else {
            AstContext::binary(
                &self.ast,
                BinaryOp::Shl,
                &extended,
                &AstContext::bitvector(&self.ast, amount.into(), width)?,
            )?
        };
        self.saturate_node(&value, bits, signed_output(kind))
    }

    fn simd_shift_lane(
        &self,
        node: &NodeHandle,
        lane: u32,
        bits: u32,
    ) -> Result<NodeHandle, String> {
        AstContext::extract(&self.ast, (lane + 1) * bits - 1, lane * bits, node)
    }

    fn simd_shift_right(
        &self,
        node: &NodeHandle,
        amount: u32,
        sign: bool,
        round: bool,
    ) -> Result<NodeHandle, String> {
        let bits = node.bitvector_size();
        let width = bits + 1;
        let mut extended = if sign {
            AstContext::sx(&self.ast, 1, node)?
        } else {
            AstContext::zx(&self.ast, 1, node)?
        };
        if round {
            let bias = AstContext::bitvector(&self.ast, (1u128 << (amount - 1)).into(), width)?;
            extended = AstContext::binary(&self.ast, BinaryOp::Add, &extended, &bias)?;
        }
        let result = AstContext::binary(
            &self.ast,
            if sign { BinaryOp::Ashr } else { BinaryOp::Lshr },
            &extended,
            &AstContext::bitvector(&self.ast, amount.into(), width)?,
        )?;
        AstContext::extract(&self.ast, bits - 1, 0, &result)
    }

    fn simd_shift_variable(
        &self,
        node: &NodeHandle,
        raw_count: &NodeHandle,
        sign: bool,
        round: bool,
    ) -> Result<NodeHandle, String> {
        let bits = node.bitvector_size();
        let width = (bits + 1).max(9);
        // The architecture interprets only the low signed byte of each shift lane.
        let byte = AstContext::extract(&self.ast, 7, 0, raw_count)?;
        let count = AstContext::sx(&self.ast, width - 8, &byte)?;
        let right_count = AstContext::unary(&self.ast, UnaryOp::Neg, &count)?;
        let zero = AstContext::bitvector(&self.ast, 0u32.into(), width)?;
        let extended = if sign {
            AstContext::sx(&self.ast, width - bits, node)?
        } else {
            AstContext::zx(&self.ast, width - bits, node)?
        };
        let left = AstContext::binary(&self.ast, BinaryOp::Shl, &extended, &count)?;
        let mut right_input = extended;
        if round {
            let one = AstContext::bitvector(&self.ast, 1u32.into(), width)?;
            let bias_count = AstContext::binary(&self.ast, BinaryOp::Sub, &right_count, &one)?;
            let bias = AstContext::binary(&self.ast, BinaryOp::Shl, &one, &bias_count)?;
            right_input = AstContext::binary(&self.ast, BinaryOp::Add, &right_input, &bias)?;
        }
        let mut right = AstContext::binary(
            &self.ast,
            if sign { BinaryOp::Ashr } else { BinaryOp::Lshr },
            &right_input,
            &right_count,
        )?;
        if round {
            // Beyond an element's width even a negative rounded input becomes zero.
            let oversized = AstContext::bvugt(
                &self.ast,
                &right_count,
                &AstContext::bitvector(&self.ast, bits.into(), width)?,
            )?;
            right = AstContext::ite(&self.ast, &oversized, &zero, &right)?;
        }
        let nonnegative = AstContext::bvsge(&self.ast, &count, &zero)?;
        let result = AstContext::ite(&self.ast, &nonnegative, &left, &right)?;
        AstContext::extract(&self.ast, bits - 1, 0, &result)
    }
}
