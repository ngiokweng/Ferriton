//! Integer Advanced SIMD operations expressed as bitvectors, including symbolic lanes.

use super::*;

/// Whether `kind` belongs to the integer SIMD families implemented here.
pub(super) fn supports(kind: u32) -> bool {
    matches!(kind, 1 | 3..=5 | 7 | 41..=49 | 203 | 204 | 213 | 238 | 239
        | 249..=263 | 278 | 284 | 287..=289 | 291..=297 | 301 | 330
        | 340..=343 | 373 | 374 | 386..=398 | 402 | 403 | 405..=414 | 418 | 431 | 442..=445)
}

fn shape(op: &OperandWrapper) -> Option<(u32, u32)> {
    if op.kind() != OperandType::Register {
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

fn unary(kind: u32) -> bool {
    matches!(kind, 1 | 7 | 49 | 213 | 257..=259 | 288 | 292 | 392..=394 | 406 | 409)
}

fn reduction(kind: u32) -> bool {
    matches!(kind, 7 | 259 | 288 | 292 | 394 | 406 | 409)
}

fn pairwise(kind: u32) -> bool {
    matches!(kind, 5 | 257 | 258 | 287 | 291 | 392 | 393 | 405 | 408)
}

fn narrowing(kind: u32) -> bool {
    matches!(kind, 3 | 4 | 238 | 239 | 249 | 250 | 373 | 374)
}

fn long(kind: u32) -> bool {
    matches!(kind, 251 | 252 | 254 | 255 | 260..=263 | 294..=297 | 301
        | 340..=343 | 386 | 387 | 389 | 390 | 395..=398 | 411..=414 | 418 | 442..=445)
}

fn upper(kind: u32) -> bool {
    matches!(
        kind,
        4 | 239
            | 250
            | 251
            | 254
            | 260
            | 262
            | 294
            | 296
            | 301
            | 374
            | 340
            | 342
            | 386
            | 389
            | 395
            | 397
            | 411
            | 413
            | 418
            | 442
            | 444
    )
}

fn accumulate(kind: u32) -> bool {
    matches!(kind, 203 | 204 | 251..=253 | 257 | 294..=297 | 386..=388 | 392 | 411..=414)
}

fn signed(kind: u32) -> bool {
    matches!(kind, 1 | 42 | 43 | 46 | 47 | 251..=263 | 278 | 284 | 287..=289
        | 291..=297 | 301 | 330 | 340..=343)
}

fn unindexed_shape(op: &OperandWrapper) -> Option<(u32, u32)> {
    let shape = shape(op)?;
    let properties = op.register().properties();
    (properties.get_vector_index() == -1
        && properties.get_shift_type() == 0
        && properties.get_extend_type() == 0
        && shape.0 * shape.1 <= op.bit_size())
    .then_some(shape)
}

fn indexed_element(op: &OperandWrapper, bits: u32) -> bool {
    if op.kind() != OperandType::Register {
        return false;
    }
    let properties = op.register().properties();
    let index = properties.get_vector_index();
    index >= 0
        && properties.get_vas_size() * 8 == bits
        && (index as u32) < op.bit_size() / bits
        && properties.get_shift_type() == 0
        && properties.get_extend_type() == 0
}

impl ArmContext {
    /// Check prepared register arrangements before clearing earlier instruction effects.
    pub(super) fn validate_simd_integer_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let valid = live.edit(|i| {
            let ops = i.operands();
            let scalar_pair = kind == 5
                && ops
                    .first()
                    .is_some_and(|op| op.register().properties().get_vas_type() == 0);
            if ops.len() != if unary(kind) || scalar_pair { 2 } else { 3 } {
                return false;
            }
            let Some((lanes, bits)) = unindexed_shape(&ops[0]) else {
                return false;
            };
            if kind == 213 {
                return lanes * bits >= 64
                    && matches!(bits, 16 | 32)
                    && ops[1].kind() == OperandType::Immediate;
            }
            let Some((source_lanes, source_bits)) = unindexed_shape(&ops[1]) else {
                return false;
            };
            let source_shape = (source_lanes, source_bits);
            if reduction(kind) {
                return lanes == 1
                    && ops[0].register().properties().get_vas_type() == 0
                    && source_lanes >= 2
                    && source_bits <= 32
                    && bits == source_bits * if matches!(kind, 259 | 394) { 2 } else { 1 };
            }
            if scalar_pair {
                return (lanes, bits) == (1, 64) && source_shape == (2, 64);
            }
            if pairwise(kind) {
                if matches!(kind, 257 | 258 | 392 | 393) {
                    return source_lanes == lanes * 2 && source_bits * 2 == bits;
                }
                return lanes >= 2
                    && source_shape == (lanes, bits)
                    && unindexed_shape(&ops[2]) == Some(source_shape);
            }
            if narrowing(kind) {
                return bits <= 32
                    && lanes * bits == if upper(kind) { 128 } else { 64 }
                    && source_bits == bits * 2
                    && source_lanes * source_bits == 128
                    && unindexed_shape(&ops[2]) == Some(source_shape);
            }
            if long(kind) {
                let half_lanes = lanes * if upper(kind) { 2 } else { 1 };
                let narrow_shape = (half_lanes, bits / 2);
                let wide_first = matches!(kind, 262 | 263 | 342 | 343 | 397 | 398 | 444 | 445);
                let indexed = matches!(kind, 294..=297 | 301 | 411..=414 | 418)
                    && indexed_element(&ops[2], bits / 2);
                return bits >= 16
                    && lanes * bits == 128
                    && source_shape
                        == if wide_first {
                            (lanes, bits)
                        } else {
                            narrow_shape
                        }
                    && (unindexed_shape(&ops[2]) == Some(narrow_shape) || indexed);
            }
            if source_shape != (lanes, bits) || (kind == 49 && bits != 8) {
                return false;
            }
            if unary(kind) {
                return true;
            }
            unindexed_shape(&ops[2]) == Some((lanes, bits))
                || (matches!(kind, 203 | 204) && indexed_element(&ops[2], bits))
                || (matches!(kind, 41..=43 | 46 | 47)
                    && ops[2].kind() == OperandType::Immediate
                    && ops[2].immediate().get_value() == 0)
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    /// Execute one SIMD family, preserving lane boundaries and symbolic dependencies.
    pub(super) fn simd_integer_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let dst = Self::operand_live(live, 0)?;
        let (lanes, bits) = shape(&dst).ok_or(OPERANDS)?;
        let old = if accumulate(kind) || (narrowing(kind) && upper(kind)) {
            Some(self.input_at(live, 0)?)
        } else {
            None
        };
        let a = self.input_at(live, 1)?;
        let b = if live.edit(|i| i.operands().len())? == 2 {
            None
        } else {
            Some(self.input_at(live, 2)?)
        };
        let node = if kind == 213 {
            let lane = AstContext::unary(&self.ast, UnaryOp::Not, &self.simd_lane(&a, 0, bits)?)?;
            AstContext::concat_many(&self.ast, &vec![lane; lanes as usize])?
        } else if reduction(kind) {
            let src = Self::operand_live(live, 1)?;
            let (count, width) = shape(&src).ok_or(OPERANDS)?;
            let mut result =
                self.simd_extend(&self.simd_lane(&a, 0, width)?, bits, signed(kind))?;
            for lane in 1..count {
                let next =
                    self.simd_extend(&self.simd_lane(&a, lane, width)?, bits, signed(kind))?;
                result = self.simd_integer_binary(kind, &result, &next)?;
            }
            result
        } else if pairwise(kind) {
            let (source_lanes, source_bits) =
                shape(&Self::operand_live(live, 1)?).ok_or(OPERANDS)?;
            let mut parts = Vec::new();
            for lane in (0..lanes).rev() {
                let (source, index) = if b.is_some() && lane >= source_lanes / 2 {
                    (b.as_ref().ok_or(OPERANDS)?, (lane - source_lanes / 2) * 2)
                } else {
                    (&a, lane * 2)
                };
                let x = self.simd_extend(
                    &self.simd_lane(source, index, source_bits)?,
                    bits,
                    signed(kind),
                )?;
                let y = self.simd_extend(
                    &self.simd_lane(source, index + 1, source_bits)?,
                    bits,
                    signed(kind),
                )?;
                let mut part = self.simd_integer_binary(kind, &x, &y)?;
                if let Some(old) = &old {
                    part = AstContext::binary(
                        &self.ast,
                        BinaryOp::Add,
                        &self.simd_lane(old, lane, bits)?,
                        &part,
                    )?;
                }
                parts.push(part);
            }
            AstContext::concat_many(&self.ast, &parts)?
        } else if narrowing(kind) {
            let count = 64 / bits;
            let mut parts = Vec::new();
            for lane in (0..count).rev() {
                let x = self.simd_lane(&a, lane, bits * 2)?;
                let y = self.simd_lane(b.as_ref().ok_or(OPERANDS)?, lane, bits * 2)?;
                let sub = matches!(kind, 249 | 250 | 373 | 374);
                let mut result = AstContext::binary(
                    &self.ast,
                    if sub { BinaryOp::Sub } else { BinaryOp::Add },
                    &x,
                    &y,
                )?;
                if matches!(kind, 238 | 239 | 249 | 250) {
                    let round = AstContext::bitvector(
                        &self.ast,
                        BigUint::from(1u32) << (bits - 1),
                        bits * 2,
                    )?;
                    result = AstContext::binary(&self.ast, BinaryOp::Add, &result, &round)?;
                }
                parts.push(AstContext::extract(&self.ast, bits * 2 - 1, bits, &result)?);
            }
            let result = AstContext::concat_many(&self.ast, &parts)?;
            if upper(kind) {
                AstContext::concat_many(
                    &self.ast,
                    &[
                        result,
                        AstContext::extract(&self.ast, 63, 0, old.as_ref().ok_or(OPERANDS)?)?,
                    ],
                )?
            } else {
                result
            }
        } else {
            let mut parts = Vec::new();
            for lane in (0..lanes).rev() {
                let widening = long(kind);
                let wide_first = matches!(kind, 262 | 263 | 342 | 343 | 397 | 398 | 444 | 445);
                let source_bits = if widening { bits / 2 } else { bits };
                let offset = if widening && upper(kind) {
                    64 / source_bits
                } else {
                    0
                };
                let x = if wide_first {
                    self.simd_lane(&a, lane, bits)?
                } else {
                    self.simd_extend(
                        &self.simd_lane(&a, lane + offset, source_bits)?,
                        bits,
                        signed(kind),
                    )?
                };
                let y = b
                    .as_ref()
                    .map(|value| {
                        if Self::operand_live(live, 2)?.kind() == OperandType::Immediate {
                            AstContext::bitvector(&self.ast, 0u32.into(), bits)
                        } else {
                            let index = if Self::operand_live(live, 2)?
                                .register()
                                .properties()
                                .get_vector_index()
                                != -1
                            {
                                0
                            } else {
                                lane + offset
                            };
                            self.simd_extend(
                                &self.simd_lane(value, index, source_bits)?,
                                bits,
                                signed(kind),
                            )
                        }
                    })
                    .transpose()?;
                let mut part = if kind == 1 {
                    self.simd_abs(&x)?
                } else if kind == 49 {
                    let mut count = AstContext::bitvector(&self.ast, 0u32.into(), bits)?;
                    for bit in 0..bits {
                        let value = AstContext::zx(
                            &self.ast,
                            bits - 1,
                            &AstContext::extract(&self.ast, bit, bit, &x)?,
                        )?;
                        count = AstContext::binary(&self.ast, BinaryOp::Add, &count, &value)?;
                    }
                    count
                } else {
                    self.simd_integer_binary(kind, &x, y.as_ref().ok_or(OPERANDS)?)?
                };
                if let Some(old) = &old {
                    let sub = matches!(kind, 204 | 296 | 297 | 413 | 414);
                    part = AstContext::binary(
                        &self.ast,
                        if sub { BinaryOp::Sub } else { BinaryOp::Add },
                        &self.simd_lane(old, lane, bits)?,
                        &part,
                    )?;
                }
                parts.push(part);
            }
            AstContext::concat_many(&self.ast, &parts)?
        };
        // Instruction writes clear the unused vector bits; the raw subregister API
        // intentionally preserves them for callers that edit an individual slice.
        let parent = self.parent_register(dst.register())?;
        let node = self.simd_extend(&node, parent.get_bit_size(), false)?;
        let destination = OperandWrapper::from_register(&parent);
        let name = live.edit(|i| {
            i.disassembly()
                .split_whitespace()
                .next()
                .unwrap_or("SIMD")
                .to_ascii_uppercase()
        })?;
        let expression =
            self.expression_live(live, &node, &destination, &format!("{name} operation"))?;
        let mut tainted = self
            .state()?
            .taint
            .is_tainted(&Self::operand_live(live, 1)?);
        if b.is_some() {
            tainted |= self
                .state()?
                .taint
                .is_tainted(&Self::operand_live(live, 2)?);
        }
        if old.is_some() {
            tainted |= self.state()?.taint.is_tainted(&dst);
        }
        expression.set_tainted(self.set_register_taint(dst.register(), tainted)?);
        Ok(())
    }

    fn simd_lane(&self, source: &NodeHandle, index: u32, bits: u32) -> Result<NodeHandle, String> {
        AstContext::extract(&self.ast, (index + 1) * bits - 1, index * bits, source)
    }

    fn simd_extend(
        &self,
        source: &NodeHandle,
        bits: u32,
        sign: bool,
    ) -> Result<NodeHandle, String> {
        let extra = bits.checked_sub(source.bitvector_size()).ok_or(OPERANDS)?;
        if sign {
            AstContext::sx(&self.ast, extra, source)
        } else {
            AstContext::zx(&self.ast, extra, source)
        }
    }

    fn simd_abs(&self, source: &NodeHandle) -> Result<NodeHandle, String> {
        let zero = AstContext::bitvector(&self.ast, 0u32.into(), source.bitvector_size())?;
        AstContext::ite(
            &self.ast,
            &AstContext::bvslt(&self.ast, source, &zero)?,
            &AstContext::unary(&self.ast, UnaryOp::Neg, source)?,
            source,
        )
    }

    fn simd_integer_binary(
        &self,
        kind: u32,
        a: &NodeHandle,
        b: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        let bits = a.bitvector_size();
        if matches!(kind, 41..=48) {
            let zero = AstContext::bitvector(&self.ast, 0u32.into(), bits)?;
            let predicate = match kind {
                41 => AstContext::equal(&self.ast, a, b)?,
                42 => AstContext::bvsge(&self.ast, a, b)?,
                43 => AstContext::bvsgt(&self.ast, a, b)?,
                44 => AstContext::bvugt(&self.ast, a, b)?,
                45 => AstContext::bvuge(&self.ast, a, b)?,
                46 => AstContext::bvsle(&self.ast, a, b)?,
                47 => AstContext::bvslt(&self.ast, a, b)?,
                _ => AstContext::distinct(
                    &self.ast,
                    &AstContext::binary(&self.ast, BinaryOp::And, a, b)?,
                    &zero,
                )?,
            };
            let ones = AstContext::unary(&self.ast, UnaryOp::Not, &zero)?;
            return AstContext::ite(&self.ast, &predicate, &ones, &zero);
        }
        if matches!(kind, 287..=289 | 291..=293 | 405..=410) {
            let maximum = matches!(kind, 287..=289 | 405..=407);
            let predicate = if signed(kind) {
                AstContext::bvsgt(&self.ast, a, b)?
            } else {
                AstContext::bvugt(&self.ast, a, b)?
            };
            return AstContext::ite(
                &self.ast,
                &predicate,
                if maximum { a } else { b },
                if maximum { b } else { a },
            );
        }
        if matches!(kind, 251..=256 | 386..=391) {
            // One extra bit retains the full signed difference before taking its magnitude.
            let x = self.simd_extend(a, bits + 1, signed(kind))?;
            let y = self.simd_extend(b, bits + 1, signed(kind))?;
            let difference = AstContext::binary(&self.ast, BinaryOp::Sub, &x, &y)?;
            return AstContext::extract(&self.ast, bits - 1, 0, &self.simd_abs(&difference)?);
        }
        if matches!(kind, 278 | 284 | 330 | 402 | 403 | 431) {
            let x = self.simd_extend(a, bits + 1, signed(kind))?;
            let y = self.simd_extend(b, bits + 1, signed(kind))?;
            let sub = matches!(kind, 284 | 403);
            let mut value = AstContext::binary(
                &self.ast,
                if sub { BinaryOp::Sub } else { BinaryOp::Add },
                &x,
                &y,
            )?;
            if matches!(kind, 330 | 431) {
                value = AstContext::binary(
                    &self.ast,
                    BinaryOp::Add,
                    &value,
                    &AstContext::bitvector(&self.ast, 1u32.into(), bits + 1)?,
                )?;
            }
            return AstContext::extract(&self.ast, bits, 1, &value);
        }
        let operation = if matches!(kind, 203 | 204 | 294..=297 | 301 | 411..=414 | 418) {
            BinaryOp::Mul
        } else if matches!(kind,340..=343|442..=445) {
            BinaryOp::Sub
        } else {
            BinaryOp::Add
        };
        AstContext::binary(&self.ast, operation, a, b)
    }
}
