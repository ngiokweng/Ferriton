//! Saturating SIMD arithmetic with symbolic cumulative FPSR.QC updates.

use super::*;

/// Whether `kind` is one of the saturating arithmetic or narrowing families.
pub(super) fn supports(kind: u32) -> bool {
    matches!(kind,303..=313 | 325..=329 | 376 | 420 | 427..=429 | 440) || rdm_name(kind).is_some()
}

fn rdm_name(kind: u32) -> Option<&'static str> {
    ferriton_aarch64_core::aarch64_instructions()
        .iter()
        .find(|i| i.id == kind)
        .map(|i| i.mnemonic)
        .filter(|n| matches!(*n, "sqrdmlah" | "sqrdmlsh"))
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
    matches!(kind,303|312|326..=329|376|428..=429|440)
}
fn narrow(kind: u32) -> bool {
    matches!(kind,326..=329|428..=429)
}
fn upper(kind: u32) -> bool {
    matches!(kind, 306 | 308 | 311 | 326 | 328 | 428)
}
fn accumulating(kind: u32) -> bool {
    matches!(kind, 305..=308 | 376 | 440)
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
    /// Validate widths and arrangements before changing the instruction's effects.
    pub(super) fn validate_simd_saturating_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        if rdm_name(kind).is_some() {
            let valid = live.edit(|i| {
                let ops = i.operands();
                if ops.len() != 3 {
                    return false;
                }
                let Some((lanes, bits)) = unindexed_shape(&ops[0]) else {
                    return false;
                };
                matches!(bits, 16 | 32)
                    && unindexed_shape(&ops[1]) == Some((lanes, bits))
                    && (unindexed_shape(&ops[2]) == Some((lanes, bits))
                        || indexed_element(&ops[2], bits))
            })?;
            return if valid { Ok(()) } else { Err(OPERANDS.into()) };
        }
        let valid = live.edit(|i| {
            let ops = i.operands();
            if ops.len() != if unary(kind) { 2 } else { 3 } {
                return false;
            }
            let Some((lanes, bits)) = unindexed_shape(&ops[0]) else {
                return false;
            };
            let Some((source_lanes, source_bits)) = unindexed_shape(&ops[1]) else {
                return false;
            };
            let scalar = ops[0].register().properties().get_vas_type() == 0;
            if narrow(kind) {
                return bits <= 32
                    && source_bits == bits * 2
                    && if scalar {
                        source_lanes == 1 && lanes == 1 && !upper(kind)
                    } else {
                        lanes * bits == if upper(kind) { 128 } else { 64 }
                            && source_lanes * source_bits == 128
                    };
            }
            let multiply = matches!(kind, 305..=311 | 313);
            let mul_high = matches!(kind, 309 | 313);
            if multiply && !mul_high {
                let source_shape = (lanes * if upper(kind) { 2 } else { 1 }, bits / 2);
                return matches!(bits, 32 | 64)
                    && (scalar || lanes * bits == 128)
                    && (source_lanes, source_bits) == source_shape
                    && (unindexed_shape(&ops[2]) == Some(source_shape)
                        || indexed_element(&ops[2], bits / 2));
            }
            if (source_lanes, source_bits) != (lanes, bits) {
                return false;
            }
            if unary(kind) {
                return true;
            }
            (!multiply || matches!(bits, 16 | 32))
                && (unindexed_shape(&ops[2]) == Some((lanes, bits))
                    || (mul_high && indexed_element(&ops[2], bits)))
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    /// Compute saturating lanes and OR every saturation condition into FPSR.QC.
    pub(super) fn simd_saturating_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        if let Some(name) = rdm_name(kind) {
            return self.simd_rdm_live(live, name);
        }
        let dst = Self::operand_live(live, 0)?;
        let (mut lanes, bits) = shape(&dst).ok_or(OPERANDS)?;
        let is_narrow = narrow(kind);
        if is_narrow && dst.register().properties().get_vas_type() != 0 {
            lanes = 64 / bits;
        }
        let old = if accumulating(kind) || (is_narrow && upper(kind)) {
            Some(self.input_at(live, 0)?)
        } else {
            None
        };
        let a = self.input_at(live, 1)?;
        let b = if unary(kind) {
            None
        } else {
            Some(self.input_at(live, 2)?)
        };
        let mut any = AstContext::equal(
            &self.ast,
            &AstContext::bitvector(&self.ast, 0u32.into(), 1)?,
            &AstContext::bitvector(&self.ast, 1u32.into(), 1)?,
        )?;
        let mut parts = Vec::new();
        for lane in (0..lanes).rev() {
            let multiply = matches!(kind, 305..=311 | 313);
            let mul_high = matches!(kind, 309 | 313);
            let source_bits = if is_narrow {
                bits * 2
            } else if multiply && !mul_high {
                bits / 2
            } else {
                bits
            };
            let offset = if multiply && !mul_high && upper(kind) {
                64 / source_bits
            } else {
                0
            };
            let source = AstContext::extract(
                &self.ast,
                (lane + offset + 1) * source_bits - 1,
                (lane + offset) * source_bits,
                &a,
            )?;
            let wide = if multiply {
                source_bits * 2 + 2
            } else {
                source_bits + 2
            };
            let signed_input = !matches!(kind, 420 | 427 | 428 | 429 | 440);
            let x = self.saturation_extend(&source, wide, signed_input)?;
            let mut value = if matches!(kind, 303 | 312) {
                if kind == 312 {
                    AstContext::unary(&self.ast, UnaryOp::Neg, &x)?
                } else {
                    let zero = AstContext::bitvector(&self.ast, 0u32.into(), wide)?;
                    AstContext::ite(
                        &self.ast,
                        &AstContext::bvslt(&self.ast, &x, &zero)?,
                        &AstContext::unary(&self.ast, UnaryOp::Neg, &x)?,
                        &x,
                    )?
                }
            } else if let Some(b) = &b {
                let indexed = Self::operand_live(live, 2)?
                    .register()
                    .properties()
                    .get_vector_index()
                    != -1;
                let index = if indexed { 0 } else { lane + offset };
                let y = AstContext::extract(
                    &self.ast,
                    (index + 1) * source_bits - 1,
                    index * source_bits,
                    b,
                )?;
                let y = self.saturation_extend(&y, wide, signed_input)?;
                let mut value = AstContext::binary(
                    &self.ast,
                    if multiply {
                        BinaryOp::Mul
                    } else if matches!(kind, 325 | 427) {
                        BinaryOp::Sub
                    } else {
                        BinaryOp::Add
                    },
                    &x,
                    &y,
                )?;
                if multiply {
                    value = AstContext::binary(&self.ast, BinaryOp::Add, &value, &value)?;
                    if mul_high {
                        if kind == 313 {
                            let rounding = AstContext::bitvector(
                                &self.ast,
                                BigUint::from(1u32) << (bits - 1),
                                wide,
                            )?;
                            value =
                                AstContext::binary(&self.ast, BinaryOp::Add, &value, &rounding)?;
                        }
                        value = AstContext::binary(
                            &self.ast,
                            BinaryOp::Ashr,
                            &value,
                            &AstContext::bitvector(&self.ast, bits.into(), wide)?,
                        )?;
                    } else if accumulating(kind) {
                        // The doubled product saturates before the separate accumulation.
                        let (product, overflow) = self.saturate_node(&value, bits, true)?;
                        any = AstContext::lor(&self.ast, &any, &overflow)?;
                        let previous = AstContext::extract(
                            &self.ast,
                            (lane + 1) * bits - 1,
                            lane * bits,
                            old.as_ref().ok_or(OPERANDS)?,
                        )?;
                        let previous = self.saturation_extend(&previous, wide, true)?;
                        value = AstContext::binary(
                            &self.ast,
                            if matches!(kind, 307 | 308) {
                                BinaryOp::Sub
                            } else {
                                BinaryOp::Add
                            },
                            &previous,
                            &self.saturation_extend(&product, wide, true)?,
                        )?;
                    }
                }
                value
            } else {
                x
            };
            if matches!(kind, 376 | 440) {
                let previous = AstContext::extract(
                    &self.ast,
                    (lane + 1) * bits - 1,
                    lane * bits,
                    old.as_ref().ok_or(OPERANDS)?,
                )?;
                // SUQADD has a signed accumulator and unsigned input; USQADD reverses them.
                let previous = self.saturation_extend(&previous, wide, kind == 376)?;
                let operand = self.saturation_extend(&source, wide, kind == 440)?;
                value = AstContext::binary(&self.ast, BinaryOp::Add, &previous, &operand)?;
            }
            let signed_output = !matches!(kind, 328 | 329 | 420 | 427..=429 | 440);
            let (part, overflow) = self.saturate_node(&value, bits, signed_output)?;
            any = AstContext::lor(&self.ast, &any, &overflow)?;
            parts.push(part);
        }
        let mut node = AstContext::concat_many(&self.ast, &parts)?;
        if is_narrow && upper(kind) {
            node = AstContext::concat_many(
                &self.ast,
                &[
                    node,
                    AstContext::extract(&self.ast, 63, 0, old.as_ref().ok_or(OPERANDS)?)?,
                ],
            )?;
        }
        let parent = self.parent_register(dst.register())?;
        node = self.saturation_extend(&node, parent.get_bit_size(), false)?;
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
        let expression = self.create_register_expression_live(
            live,
            &node,
            &parent,
            "Saturating SIMD operation".into(),
        )?;
        expression.set_tainted(self.set_register_taint(&parent, tainted)?);
        self.simd_cumulative_saturation(live, &any, tainted)
    }

    fn simd_rdm_live(&mut self, live: &mut LiveInstruction<'_>, name: &str) -> Result<(), String> {
        let dst = Self::operand_live(live, 0)?;
        let (lanes, bits) = shape(&dst).ok_or(OPERANDS)?;
        let old = self.input_at(live, 0)?;
        let a = self.input_at(live, 1)?;
        let b = self.input_at(live, 2)?;
        let indexed = Self::operand_live(live, 2)?
            .register()
            .properties()
            .get_vector_index()
            >= 0;
        let width = bits * 2 + 2;
        let binary = |op, a: &NodeHandle, b: &NodeHandle| AstContext::binary(&self.ast, op, a, b);
        let lane = |value: &NodeHandle, index: u32| {
            AstContext::extract(&self.ast, (index + 1) * bits - 1, index * bits, value)
        };
        let mut output = Vec::new();
        let mut overflow = AstContext::equal(
            &self.ast,
            &AstContext::bitvector(&self.ast, 0u32.into(), 1)?,
            &AstContext::bitvector(&self.ast, 1u32.into(), 1)?,
        )?;
        for e in 0..lanes {
            let x = self.saturation_extend(&lane(&a, e)?, width, true)?;
            let y = self.saturation_extend(&lane(&b, if indexed { 0 } else { e })?, width, true)?;
            let product = binary(BinaryOp::Mul, &x, &y)?;
            let product = binary(BinaryOp::Add, &product, &product)?;
            let acc = binary(
                BinaryOp::Shl,
                &self.saturation_extend(&lane(&old, e)?, width, true)?,
                &AstContext::bitvector(&self.ast, bits.into(), width)?,
            )?;
            let sum = binary(
                if name == "sqrdmlsh" {
                    BinaryOp::Sub
                } else {
                    BinaryOp::Add
                },
                &acc,
                &product,
            )?;
            let rounded = binary(
                BinaryOp::Add,
                &sum,
                &AstContext::bitvector(&self.ast, BigUint::from(1u32) << (bits - 1), width)?,
            )?;
            let high = binary(
                BinaryOp::Ashr,
                &rounded,
                &AstContext::bitvector(&self.ast, bits.into(), width)?,
            )?;
            let (value, saturated) = self.saturate_node(&high, bits, true)?;
            overflow = AstContext::lor(&self.ast, &overflow, &saturated)?;
            output.push(value);
        }
        output.reverse();
        let parent = self.parent_register(dst.register())?;
        let value = AstContext::concat_many(&self.ast, &output)?;
        let value = self.saturation_extend(&value, parent.get_bit_size(), false)?;
        let mut tainted = false;
        for i in 0..3 {
            tainted |= self
                .state()?
                .taint
                .is_tainted(&Self::operand_live(live, i)?);
        }
        let expression = self.create_register_expression_live(
            live,
            &value,
            &parent,
            "Rounded saturating multiply accumulate".into(),
        )?;
        expression.set_tainted(self.set_register_taint(&parent, tainted)?);
        self.simd_cumulative_saturation(live, &overflow, tainted)
    }

    fn saturation_extend(
        &self,
        node: &NodeHandle,
        bits: u32,
        signed: bool,
    ) -> Result<NodeHandle, String> {
        let extra = bits.checked_sub(node.bitvector_size()).ok_or(OPERANDS)?;
        if signed {
            AstContext::sx(&self.ast, extra, node)
        } else {
            AstContext::zx(&self.ast, extra, node)
        }
    }

    /// Clamp a mathematically extended signed value and return its saturation predicate.
    pub(super) fn saturate_node(
        &self,
        value: &NodeHandle,
        bits: u32,
        signed: bool,
    ) -> Result<(NodeHandle, NodeHandle), String> {
        let width = value.bitvector_size();
        let maximum = (BigUint::from(1u32) << (bits - u32::from(signed))) - BigUint::from(1u32);
        let minimum = if signed {
            (BigUint::from(1u32) << width) - (BigUint::from(1u32) << (bits - 1))
        } else {
            0u32.into()
        };
        let low = AstContext::bitvector(&self.ast, minimum, width)?;
        let high = AstContext::bitvector(&self.ast, maximum, width)?;
        // Every input was extended into a spare sign bit, including unsigned values.
        let below = AstContext::bvslt(&self.ast, value, &low)?;
        let above = AstContext::bvsgt(&self.ast, value, &high)?;
        let bounded = AstContext::ite(
            &self.ast,
            &below,
            &low,
            &AstContext::ite(&self.ast, &above, &high, value)?,
        )?;
        Ok((
            AstContext::extract(&self.ast, bits - 1, 0, &bounded)?,
            AstContext::lor(&self.ast, &below, &above)?,
        ))
    }

    /// OR a symbolic lane saturation predicate into the existing FPSR.QC bit.
    pub(super) fn simd_cumulative_saturation(
        &mut self,
        live: &mut LiveInstruction<'_>,
        overflow: &NodeHandle,
        tainted: bool,
    ) -> Result<(), String> {
        let fpsr = self.register("fpsr")?;
        let mut operand = OperandWrapper::from_register(&fpsr);
        let previous = self.input_live(live, &mut operand)?;
        let qc = AstContext::ite(
            &self.ast,
            overflow,
            &AstContext::bitvector(&self.ast, (1u64 << 27).into(), fpsr.get_bit_size())?,
            &AstContext::bitvector(&self.ast, 0u32.into(), fpsr.get_bit_size())?,
        )?;
        let node = AstContext::binary(&self.ast, BinaryOp::Or, &previous, &qc)?;
        let old_taint = self.state()?.taint.is_register_tainted(&fpsr);
        let expression = self.create_register_expression_live(
            live,
            &node,
            &fpsr,
            "Cumulative saturation flag".into(),
        )?;
        expression.set_tainted(self.set_register_taint(&fpsr, old_taint || tainted)?);
        Ok(())
    }
}
