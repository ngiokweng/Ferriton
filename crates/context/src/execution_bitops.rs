//! Scalar AArch64 bit manipulation using native-shaped ASTs and live factories.

use super::*;

/// Return whether the native instruction `kind` belongs to this scalar capability.
pub(super) fn supports(kind: u32) -> bool {
    matches!(
        kind,
        14 | 15
            | 18
            | 39
            | 40
            | 70
            | 71
            | 73
            | 200
            | 201
            | 216
            | 217
            | 240
            | 242
            | 243
            | 245
            | 246
            | 472
    )
}

impl ArmContext {
    /// Reject unsupported prepared shapes before mutating the instruction's IR state.
    pub(super) fn validate_bitops_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let valid = live.edit(|i| {
            let ops = i.operands();
            let Some(dst) = ops.first() else { return false };
            let width = dst.bit_size();
            let scalar = |index: usize, register_only: bool| {
                ops.get(index).is_some_and(|op| {
                    op.bit_size() == width
                        && match op.kind() {
                            OperandType::Register => {
                                let register = op.register();
                                let name = register.get_name();
                                (name.starts_with('x') || name.starts_with('w') || name == "sp")
                                    && register.properties().get_vas_type() == 0
                                    && register.properties().get_vector_index() == -1
                            }
                            OperandType::Immediate => !register_only,
                            OperandType::Memory => false,
                        }
                })
            };
            if !matches!(width, 32 | 64) || !scalar(0, true) || !scalar(1, true) {
                return false;
            }
            match kind {
                14 | 15 | 18 | 70 | 71 | 200 | 201 | 216 | 217 | 246 => {
                    ops.len() == 3 && scalar(2, false)
                }
                73 => {
                    ops.len() == 4
                        && scalar(2, true)
                        && ops[3].kind() == OperandType::Immediate
                        && ops[3].immediate().get_value() < u64::from(width)
                }
                243 => ops.len() == 2 && width == 64,
                _ => ops.len() == 2,
            }
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    /// Execute a validated scalar handler, leaving PC advancement to shared dispatch.
    pub(super) fn bitops_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let dst = Self::operand_live(live, 0)?;
        let offset = if kind == 73 {
            Some(Self::operand_live(live, 3)?.immediate().get_value() as u32)
        } else {
            None
        };
        let left = self.input_at(live, 1)?;
        let (node, comment) = match kind {
            14 | 18 | 70 | 71 | 216 | 217 => {
                let mut right = self.input_at(live, 2)?;
                if matches!(kind, 18 | 216) {
                    right = AstContext::unary(&self.ast, UnaryOp::Not, &right)?;
                }
                let (operation, comment) = match kind {
                    14 => (BinaryOp::And, "AND(S) operation"),
                    18 => (BinaryOp::And, "BIC(S) operation"),
                    70 => (BinaryOp::Xnor, "EON operation"),
                    71 => (BinaryOp::Xor, "EOR operation"),
                    216 => (BinaryOp::Or, "ORN operation"),
                    _ => (BinaryOp::Or, "ORR operation"),
                };
                (
                    AstContext::binary(&self.ast, operation, &left, &right)?,
                    comment,
                )
            }
            15 | 200 | 201 | 246 => {
                let count = self.input_at(live, 2)?;
                if kind == 246 {
                    // This helper preserves native symbolic-index rotation policy and AST shape.
                    (
                        AstContext::bvror_node(&self.ast, &left, &count)?,
                        "ROR operation",
                    )
                } else {
                    let width = Self::operand_live(live, 2)?.bit_size();
                    let maximum = width.checked_sub(1).ok_or(OPERANDS)?;
                    let mask = AstContext::bitvector(&self.ast, maximum.into(), width)?;
                    let count = AstContext::binary(&self.ast, BinaryOp::And, &count, &mask)?;
                    let (operation, comment) = match kind {
                        15 => (BinaryOp::Ashr, "ASR operation"),
                        200 => (BinaryOp::Shl, "LSL operation"),
                        _ => (BinaryOp::Lshr, "LSR operation"),
                    };
                    (
                        AstContext::binary(&self.ast, operation, &left, &count)?,
                        comment,
                    )
                }
            }
            73 => {
                let right = self.input_at(live, 2)?;
                // Native EXTR reads the offset metadata without recording an immediate effect.
                let offset = offset.ok_or(OPERANDS)?;
                let source = AstContext::concat_many(&self.ast, &[left, right])?;
                (
                    AstContext::extract(&self.ast, offset + dst.bit_size() - 1, offset, &source)?,
                    "EXTR operation",
                )
            }
            472 => (
                AstContext::unary(&self.ast, UnaryOp::Not, &left)?,
                "MVN operation",
            ),
            _ => self.bit_transform(kind, dst.bit_size(), &left)?,
        };
        let expression = self.expression_live(live, &node, &dst, comment)?;
        let source = Self::operand_live(live, 1)?;
        if matches!(kind, 39 | 40 | 240 | 242 | 243 | 245 | 472) {
            expression.set_tainted(self.transfer_taint(&dst, &source, false)?);
        } else {
            // Query current taint only after publication callbacks, including destination aliases.
            let mut tainted = self.state()?.taint.is_tainted(&source)
                | self
                    .state()?
                    .taint
                    .is_tainted(&Self::operand_live(live, 2)?);
            if kind == 73 {
                tainted |= self
                    .state()?
                    .taint
                    .is_tainted(&Self::operand_live(live, 3)?);
            }
            expression.set_tainted(self.set_register_taint(dst.register(), tainted)?);
        }
        if matches!(kind, 14 | 18) && live.edit(|i| i.is_update_flag())? {
            let source = if kind == 14 {
                dst
            } else {
                Self::operand_live(live, 1)?
            };
            self.logical_flags(live, &expression, &source)?;
        }
        Ok(())
    }

    fn bit_transform(
        &self,
        kind: u32,
        width: u32,
        source: &NodeHandle,
    ) -> Result<(NodeHandle, &'static str), String> {
        if matches!(kind, 39 | 40) {
            let (bits, count, comment) = if kind == 39 {
                (
                    AstContext::binary(
                        &self.ast,
                        BinaryOp::Xor,
                        &AstContext::extract(&self.ast, width - 1, 1, source)?,
                        &AstContext::extract(&self.ast, width - 2, 0, source)?,
                    )?,
                    width - 1,
                    "CLS operation",
                )
            } else {
                (source.clone(), width, "CLZ operation")
            };
            let mut result = AstContext::bitvector(&self.ast, count.into(), width)?;
            // Ascending construction leaves the most significant test outermost, as in native IR.
            for index in 0..count {
                let condition = AstContext::equal(
                    &self.ast,
                    &AstContext::extract(&self.ast, index, index, &bits)?,
                    &AstContext::bitvector(&self.ast, 1u32.into(), 1)?,
                )?;
                let value = AstContext::bitvector(&self.ast, (count - 1 - index).into(), width)?;
                result = AstContext::ite(&self.ast, &condition, &value, &result)?;
            }
            return Ok((result, comment));
        }
        let (indices, unit, comment): (Vec<u32>, u32, _) = match kind {
            240 => ((0..width).collect(), 1, "RBIT operation"),
            242 => (
                (0..width / 8).rev().map(|i| i ^ 1).collect(),
                8,
                "REV16 operation",
            ),
            243 => (vec![4, 5, 6, 7, 0, 1, 2, 3], 8, "REV32 operation"),
            245 => ((0..width / 8).collect(), 8, "REV operation"),
            _ => return Err(OPERANDS.into()),
        };
        let parts = indices
            .into_iter()
            .map(|index| {
                AstContext::extract(&self.ast, index * unit + unit - 1, index * unit, source)
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok((AstContext::concat_many(&self.ast, &parts)?, comment))
    }

    fn logical_flags(
        &mut self,
        live: &mut LiveInstruction<'_>,
        parent: &ExpressionHandle,
        source: &OperandWrapper,
    ) -> Result<(), String> {
        for (name, comment) in [
            ("c", "Clears carry flag"),
            ("n", "Negative flag"),
            ("v", "Clears overflow flag"),
            ("z", "Zero flag"),
        ] {
            let node = match name {
                "n" => AstContext::extract(
                    &self.ast,
                    source.high(),
                    source.high(),
                    &AstContext::reference(&self.ast, parent.clone())?,
                )?,
                "z" => {
                    let result = AstContext::extract(
                        &self.ast,
                        source.high(),
                        source.low(),
                        &AstContext::reference(&self.ast, parent.clone())?,
                    )?;
                    AstContext::ite(
                        &self.ast,
                        &AstContext::equal(
                            &self.ast,
                            &result,
                            &AstContext::bitvector(&self.ast, 0u32.into(), source.bit_size())?,
                        )?,
                        &AstContext::bitvector(&self.ast, 1u32.into(), 1)?,
                        &AstContext::bitvector(&self.ast, 0u32.into(), 1)?,
                    )?
                }
                _ => AstContext::bitvector(&self.ast, 0u32.into(), 1)?,
            };
            if matches!(name, "c" | "v") {
                let register = self.register(name)?;
                let expression =
                    self.create_register_expression_live(live, &node, &register, comment.into())?;
                expression.set_tainted(self.set_register_taint(&register, false)?);
            } else {
                self.flag_live(live, parent, name, comment, &node)?;
            }
        }
        Ok(())
    }
}
