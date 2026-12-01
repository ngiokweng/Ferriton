//! Advanced SIMD element moves, permutations, bit selection and table lookup.

use super::*;

/// Return whether this family implements the decoded AArch64 instruction kind.
pub(super) fn supports(kind: u32) -> bool {
    matches!(
        kind,
        19 | 20
            | 33
            | 69
            | 74
            | 149
            | 215
            | 298
            | 380
            | 382
            | 384
            | 385
            | 446
            | 447
            | 448
            | 453
            | 454
    )
}

fn shape(op: &OperandWrapper) -> Option<(u32, u32)> {
    if op.kind() != OperandType::Register {
        return None;
    }
    match op.register().properties().get_vas_type() {
        1 => Some((16, 8)),
        2 => Some((8, 8)),
        3 => Some((4, 8)),
        4 => Some((1, 8)),
        5 => Some((8, 16)),
        6 => Some((4, 16)),
        7 => Some((2, 16)),
        8 => Some((1, 16)),
        9 => Some((4, 32)),
        10 => Some((2, 32)),
        11 => Some((1, 32)),
        12 => Some((2, 64)),
        13 => Some((1, 64)),
        _ => None,
    }
}

fn vector(op: &OperandWrapper) -> bool {
    op.kind() == OperandType::Register
        && matches!(
            op.register().get_name().as_bytes(),
            [b'q' | b'v' | b'd' | b's' | b'h' | b'b', b'0'..=b'9', ..]
        )
        && matches!(op.bit_size(), 8 | 16 | 32 | 64 | 128)
}

fn whole(op: &OperandWrapper) -> Option<(u32, u32)> {
    if !vector(op) || op.bit_size() != 128 || op.register().properties().get_vector_index() != -1 {
        return None;
    }
    shape(op).filter(|(lanes, bits)| matches!(lanes * bits, 64 | 128))
}

fn lane(op: &OperandWrapper) -> Option<(u32, u32)> {
    if !vector(op) || op.bit_size() != 128 {
        return None;
    }
    let index = u32::try_from(op.register().properties().get_vector_index()).ok()?;
    let (_, bits) = shape(op)?;
    (index < 128 / bits).then_some((index, bits))
}

fn general(op: &OperandWrapper) -> bool {
    op.kind() == OperandType::Register
        && matches!(
            op.register().get_name().as_bytes(),
            [b'w' | b'x', b'0'..=b'9' | b'z', ..]
        )
        && matches!(op.bit_size(), 32 | 64)
        && op.register().properties().get_vas_type() == 0
        && op.register().properties().get_vector_index() == -1
}

impl ArmContext {
    /// Validate register arrangements and immediate ranges before publishing effects.
    pub(super) fn validate_simd_data_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let valid = live.edit(|i| {
            let ops = i.operands();
            let Some(dst) = ops.first() else { return false };
            if kind == 69 {
                if ops.len() != 2 || !vector(dst) {
                    return false;
                }
                let bits = whole(dst).map(|(_, bits)| bits).or_else(|| {
                    (dst.bit_size() == 64
                        && dst.register().properties().get_vas_type() == 0
                        && dst.register().properties().get_vector_index() == -1)
                        .then_some(64)
                });
                return bits.is_some_and(|bits| {
                    lane(&ops[1]).is_some_and(|(_, n)| n == bits)
                        || (general(&ops[1])
                            && ops[1].bit_size() == if bits == 64 { 64 } else { 32 })
                });
            }
            if kind == 149 {
                return ops.len() == 2
                    && lane(dst).is_some_and(|(_, bits)| {
                        lane(&ops[1]).is_some_and(|(_, n)| n == bits)
                            || (general(&ops[1])
                                && ops[1].bit_size() == if bits == 64 { 64 } else { 32 })
                    });
            }
            if kind == 298 {
                return ops.len() == 2
                    && general(dst)
                    && lane(&ops[1]).is_some_and(|(_, bits)| bits < dst.bit_size());
            }
            let Some((lanes, bits)) = whole(dst) else {
                return false;
            };
            match kind {
                19 | 20 | 33 => {
                    ops.len() == 3
                        && bits == 8
                        && ops[1..].iter().all(|op| whole(op) == Some((lanes, bits)))
                }
                215 => ops.len() == 2 && bits == 8 && whole(&ops[1]) == Some((lanes, bits)),
                74 => {
                    ops.len() == 4
                        && bits == 8
                        && whole(&ops[1]) == Some((lanes, bits))
                        && whole(&ops[2]) == Some((lanes, bits))
                        && ops[3].kind() == OperandType::Immediate
                        && ops[3].immediate().get_value() < u64::from(lanes)
                }
                380 | 382 => {
                    (3..=6).contains(&ops.len())
                        && bits == 8
                        && whole(ops.last().unwrap()) == Some((lanes, bits))
                        && ops[1..ops.len() - 1]
                            .iter()
                            .all(|op| whole(op) == Some((16, 8)))
                }
                448 => {
                    ops.len() == 2
                        && lanes * bits == 128
                        && bits <= 32
                        && whole(&ops[1]) == Some((lanes / 2, bits * 2))
                }
                384 | 385 | 446 | 447 | 453 | 454 => {
                    ops.len() == 3
                        && lanes >= 2
                        && ops[1..].iter().all(|op| whole(op) == Some((lanes, bits)))
                }
                _ => false,
            }
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    /// Execute validated element operations while retaining symbolic indices and inputs.
    pub(super) fn simd_data_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        // Resolving an address of zero can dispatch a PC callback after initial validation.
        self.validate_simd_data_operands(live, kind)?;
        // Callbacks can edit live operands. Keep the validated instruction tuple coherent.
        let operands = live.edit(|i| i.operands().to_vec())?;
        let dst = operands.first().ok_or(OPERANDS)?.clone();
        let mut taint_inputs = vec![1];
        let node = match kind {
            149 => {
                let (index, bits) = lane(&dst).ok_or(OPERANDS)?;
                let source = self.simd_data_input(live, &operands, 1)?;
                let source = AstContext::extract(&self.ast, bits - 1, 0, &source)?;
                let previous = self.simd_data_full_input(live, &operands, 0)?;
                taint_inputs.push(0);
                let low = index * bits;
                let mut parts = Vec::new();
                if low + bits < 128 {
                    parts.push(AstContext::extract(&self.ast, 127, low + bits, &previous)?);
                }
                parts.push(source);
                if low > 0 {
                    parts.push(AstContext::extract(&self.ast, low - 1, 0, &previous)?);
                }
                AstContext::concat_many(&self.ast, &parts)?
            }
            69 => {
                let (lanes, bits) = whole(&dst).unwrap_or((1, dst.bit_size()));
                let source = self.simd_data_input(live, &operands, 1)?;
                let element = AstContext::extract(&self.ast, bits - 1, 0, &source)?;
                let node = AstContext::concat_many(&self.ast, &vec![element; lanes as usize])?;
                AstContext::zx(
                    &self.ast,
                    dst.bit_size().checked_sub(lanes * bits).ok_or(OPERANDS)?,
                    &node,
                )?
            }
            298 => {
                let source = self.simd_data_input(live, &operands, 1)?;
                AstContext::sx(
                    &self.ast,
                    dst.bit_size()
                        .checked_sub(source.bitvector_size())
                        .ok_or(OPERANDS)?,
                    &source,
                )?
            }
            19 | 20 | 33 => {
                let previous = self.simd_data_full_input(live, &operands, 0)?;
                let first = self.simd_data_input(live, &operands, 1)?;
                let second = self.simd_data_input(live, &operands, 2)?;
                taint_inputs.extend([0, 2]);
                // Each instruction chooses a different operand as the per-bit selector.
                let (selector, yes, no) = match kind {
                    19 => (&second, &previous, &first),
                    20 => (&second, &first, &previous),
                    _ => (&previous, &first, &second),
                };
                let yes = AstContext::binary(&self.ast, BinaryOp::And, selector, yes)?;
                let inverted = AstContext::unary(&self.ast, UnaryOp::Not, selector)?;
                let no = AstContext::binary(&self.ast, BinaryOp::And, &inverted, no)?;
                let result = AstContext::binary(&self.ast, BinaryOp::Or, &yes, &no)?;
                self.simd_data_finish_width(&dst, &result)?
            }
            215 => {
                let source = self.simd_data_input(live, &operands, 1)?;
                let result = AstContext::unary(&self.ast, UnaryOp::Not, &source)?;
                self.simd_data_finish_width(&dst, &result)?
            }
            74 => {
                let (_, bits) = whole(&dst).ok_or(OPERANDS)?;
                let width = dst.register().properties().get_vas_size() * 8;
                let first = self.simd_data_input(live, &operands, 1)?;
                let second = self.simd_data_input(live, &operands, 2)?;
                self.simd_data_input(live, &operands, 3)?;
                taint_inputs.push(2);
                let first = AstContext::extract(&self.ast, width - 1, 0, &first)?;
                let second = AstContext::extract(&self.ast, width - 1, 0, &second)?;
                let combined = AstContext::concat_many(&self.ast, &[second, first])?;
                let offset = operands.get(3).ok_or(OPERANDS)?.immediate().get_value() as u32 * bits;
                let result = AstContext::extract(&self.ast, offset + width - 1, offset, &combined)?;
                AstContext::zx(
                    &self.ast,
                    dst.bit_size().checked_sub(width).ok_or(OPERANDS)?,
                    &result,
                )?
            }
            380 | 382 => {
                let count = operands.len();
                let old = if kind == 382 {
                    taint_inputs.push(0);
                    Some(self.simd_data_full_input(live, &operands, 0)?)
                } else {
                    None
                };
                let mut tables = Vec::new();
                for index in 1..count - 1 {
                    tables.push(self.simd_data_input(live, &operands, index)?);
                    if index != 1 {
                        taint_inputs.push(index);
                    }
                }
                let indices = self.simd_data_input(live, &operands, count - 1)?;
                taint_inputs.push(count - 1);
                let (lanes, _) = whole(&dst).ok_or(OPERANDS)?;
                let mut parts = Vec::new();
                for lane in (0..lanes).rev() {
                    let index = AstContext::extract(&self.ast, lane * 8 + 7, lane * 8, &indices)?;
                    let mut byte = if let Some(old) = &old {
                        AstContext::extract(&self.ast, lane * 8 + 7, lane * 8, old)?
                    } else {
                        AstContext::bitvector(&self.ast, 0u32.into(), 8)?
                    };
                    // A finite ITE tree retains symbolic lookup indices and out-of-range cases.
                    for (table_index, table) in tables.iter().enumerate() {
                        for offset in 0..16 {
                            let key = AstContext::bitvector(
                                &self.ast,
                                (table_index as u32 * 16 + offset).into(),
                                8,
                            )?;
                            let condition = AstContext::equal(&self.ast, &index, &key)?;
                            let value =
                                AstContext::extract(&self.ast, offset * 8 + 7, offset * 8, table)?;
                            byte = AstContext::ite(&self.ast, &condition, &value, &byte)?;
                        }
                    }
                    parts.push(byte);
                }
                let result = AstContext::concat_many(&self.ast, &parts)?;
                AstContext::zx(
                    &self.ast,
                    dst.bit_size().checked_sub(lanes * 8).ok_or(OPERANDS)?,
                    &result,
                )?
            }
            448 => {
                let (lanes, bits) = whole(&dst).ok_or(OPERANDS)?;
                let source = self.simd_data_input(live, &operands, 1)?;
                let previous = self.simd_data_full_input(live, &operands, 0)?;
                taint_inputs.push(0);
                let mut parts = Vec::new();
                for lane in (0..lanes / 2).rev() {
                    let low = lane * bits * 2;
                    parts.push(AstContext::extract(
                        &self.ast,
                        low + bits - 1,
                        low,
                        &source,
                    )?);
                }
                parts.push(AstContext::extract(&self.ast, 63, 0, &previous)?);
                AstContext::concat_many(&self.ast, &parts)?
            }
            _ => {
                let (lanes, bits) = whole(&dst).ok_or(OPERANDS)?;
                let first = self.simd_data_input(live, &operands, 1)?;
                let second = self.simd_data_input(live, &operands, 2)?;
                taint_inputs.push(2);
                let part = u32::from(matches!(kind, 385 | 447 | 454));
                let mut parts = Vec::new();
                for lane in (0..lanes).rev() {
                    let (source, index) = match kind {
                        384 | 385 => (
                            if lane % 2 == 0 { &first } else { &second },
                            (lane / 2) * 2 + part,
                        ),
                        446 | 447 => (
                            if lane < lanes / 2 { &first } else { &second },
                            (lane % (lanes / 2)) * 2 + part,
                        ),
                        _ => (
                            if lane % 2 == 0 { &first } else { &second },
                            lane / 2 + part * (lanes / 2),
                        ),
                    };
                    parts.push(AstContext::extract(
                        &self.ast,
                        index * bits + bits - 1,
                        index * bits,
                        source,
                    )?);
                }
                let result = AstContext::concat_many(&self.ast, &parts)?;
                AstContext::zx(
                    &self.ast,
                    dst.bit_size().checked_sub(lanes * bits).ok_or(OPERANDS)?,
                    &result,
                )?
            }
        };
        let tainted = taint_inputs.into_iter().try_fold(false, |tainted, index| {
            Ok::<_, String>(
                tainted
                    | self
                        .state()?
                        .taint
                        .is_tainted(operands.get(index).ok_or(OPERANDS)?),
            )
        })?;
        let (destination, node) = if vector(&dst)
            && dst.bit_size() < 128
            && dst.register().properties().get_vector_index() == -1
        {
            // Scalar SIMD writes replace the vector state; the raw slice API preserves it.
            let parent = self.parent_register(dst.register())?;
            let extended = AstContext::zx(
                &self.ast,
                128u32.checked_sub(node.bitvector_size()).ok_or(OPERANDS)?,
                &node,
            )?;
            (OperandWrapper::from_register(&parent), extended)
        } else {
            (dst.clone(), node)
        };
        let expression =
            self.expression_live(live, &node, &destination, "Advanced SIMD data operation")?;
        expression.set_tainted(self.set_register_taint(dst.register(), tainted)?);
        Ok(())
    }

    fn simd_data_full_input(
        &mut self,
        live: &mut LiveInstruction<'_>,
        operands: &[OperandWrapper],
        index: usize,
    ) -> Result<NodeHandle, String> {
        let operand = operands.get(index).ok_or(OPERANDS)?;
        let parent = self.parent_register(operand.register())?;
        let mut whole = OperandWrapper::from_register(&parent);
        self.input_live(live, &mut whole)
    }

    fn simd_data_input(
        &mut self,
        live: &mut LiveInstruction<'_>,
        operands: &[OperandWrapper],
        index: usize,
    ) -> Result<NodeHandle, String> {
        let mut operand = operands.get(index).ok_or(OPERANDS)?.clone();
        self.input_live(live, &mut operand)
    }

    fn simd_data_finish_width(
        &self,
        dst: &OperandWrapper,
        node: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        let (lanes, bits) = whole(dst).ok_or(OPERANDS)?;
        let width = lanes * bits;
        let low = AstContext::extract(&self.ast, width - 1, 0, node)?;
        AstContext::zx(
            &self.ast,
            dst.bit_size().checked_sub(width).ok_or(OPERANDS)?,
            &low,
        )
    }
}
