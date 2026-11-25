//! ARM32 conditional integer and word-memory handlers using the shared live factories.

use super::*;

impl ArmContext {
    /// Execute a supported ARM32 data-flow handler and preserve completed partial effects.
    pub(super) fn arm32_dataflow(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        match kind {
            82..=84 => self.arm32_move(live, kind),
            1 | 2 | 22 | 23 | 117 | 118 | 122 | 215 | 407 | 418 => {
                self.arm32_arithmetic(live, kind)
            }
            75 | 214 => self.arm32_memory(live, kind == 75),
            413 | 414 => self.arm32_shift(live, kind == 413),
            _ => Err(OPERANDS.into()),
        }
    }

    fn arm32_move(&mut self, live: &mut LiveInstruction<'_>, kind: u32) -> Result<(), String> {
        if kind == 83 {
            live.edit(|i| {
                i.operands_mut()
                    .get_mut(1)
                    .ok_or(OPERANDS)?
                    .immediate_mut()
                    .set_bits(15, 0)
            })??;
        }
        let dst = Self::operand_live(live, 0)?;
        let old = self.arm32_source_at(live, 0)?;
        let source = self.arm32_source_at(live, 1)?;
        let src = Self::operand_live(live, 1)?;
        let value = if kind == 83 {
            AstContext::concat_many(
                &self.ast,
                &[source.clone(), AstContext::extract(&self.ast, 15, 0, &old)?],
            )?
        } else {
            source.clone()
        };
        let node = self.arm32_conditional(live, &dst, &value)?;
        let expression = self.expression_live(
            live,
            &node,
            &dst,
            if kind == 83 {
                "MOVT operation"
            } else {
                "MOV(s) operation"
            },
        )?;
        let condition = self.arm32_condition(live)?;
        let tainted = self.state()?.taint.is_tainted(&src);
        self.arm32_spread(live, &condition, &expression, &dst, tainted)?;
        if live.edit(|i| i.is_update_flag())? {
            self.arm32_nz(live, &condition, &expression, &dst, true)?;
            self.arm32_nz(live, &condition, &expression, &dst, false)?;
            if kind != 83 {
                if src.kind() == OperandType::Immediate && dst.register().get_name() != "pc" {
                    self.arm32_mov_carry(live, &condition, &expression)?;
                }
                if dst.register().get_name() == "pc" {
                    self.arm32_carry(live, &condition, &expression, &dst, (&old, &source), false)?;
                    self.arm32_overflow(
                        live,
                        &condition,
                        &expression,
                        &dst,
                        (&old, &source),
                        false,
                    )?;
                }
            }
        }
        if condition.evaluate() != BigUint::default() {
            live.edit(|i| i.set_condition_taken(true))?;
            if kind != 83 {
                self.arm32_update_state(&dst, &source)?;
            }
        }
        self.arm32_finish(live, &condition, &dst)
    }

    fn arm32_arithmetic(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let compare = matches!(kind, 22 | 23);
        let subtract = matches!(kind, 23 | 117 | 118 | 122 | 215 | 418);
        let carry_input = matches!(kind, 1 | 118 | 122);
        let reverse = matches!(kind, 117 | 118);
        let count = live.edit(|i| i.operands().len())?;
        if !compare && count == 4 {
            let value = Self::operand_live(live, 2)?;
            let rotate = Self::operand_live(live, 3)?;
            if value.kind() != OperandType::Immediate || rotate.kind() != OperandType::Immediate {
                return Err(format!(
                    "Arm32Semantics::{}_s(): Invalid operand type.",
                    match kind {
                        1 => "adc",
                        117 => "rsb",
                        118 => "rsc",
                        122 => "sbc",
                        _ if subtract => "sub",
                        _ => "add",
                    }
                ));
            }
            let immediate = Immediate::new(
                u64::from(
                    (value.immediate().get_value() as u32)
                        .rotate_right(rotate.immediate().get_value() as u32),
                ),
                value.size(),
            )?;
            live.edit(|i| {
                *i.operands_mut().get_mut(2).ok_or(OPERANDS)? =
                    OperandWrapper::from_immediate(&immediate);
                Ok::<_, String>(())
            })??;
        }
        let first = usize::from(!compare);
        let first_node = self.arm32_source_at(live, first)?;
        let second_node = self.arm32_source_at(live, first + 1)?;
        let carry_dst = OperandWrapper::from_register(&self.register("c")?);
        let carry = if carry_input {
            Some(self.input_live(live, &mut carry_dst.clone())?)
        } else {
            None
        };
        let (a, b) = if reverse {
            (second_node, first_node)
        } else {
            (first_node, second_node)
        };
        let dst = Self::operand_live(live, 0)?;
        let condition = if compare {
            Some(self.arm32_condition(live)?)
        } else {
            None
        };
        let value = if let Some(carry) = carry {
            let rhs = if subtract {
                AstContext::unary(&self.ast, UnaryOp::Not, &b)?
            } else {
                b.clone()
            };
            AstContext::binary(
                &self.ast,
                BinaryOp::Add,
                &AstContext::binary(&self.ast, BinaryOp::Add, &a, &rhs)?,
                &AstContext::zx(&self.ast, dst.bit_size() - 1, &carry)?,
            )?
        } else {
            AstContext::binary(
                &self.ast,
                if subtract {
                    BinaryOp::Sub
                } else {
                    BinaryOp::Add
                },
                &a,
                &b,
            )?
        };
        let (condition, expression) = if let Some(condition) = condition {
            let expression = self.create_volatile_expression_live(
                live,
                Some(&value),
                if subtract {
                    "CMP operation"
                } else {
                    "CMN operation"
                }
                .into(),
            )?;
            if condition.evaluate() != BigUint::default() {
                let second = Self::operand_live(live, 1)?;
                expression.set_tainted(
                    self.state()?.taint.is_tainted(&dst) | self.state()?.taint.is_tainted(&second),
                );
            }
            (condition, expression)
        } else {
            let node = self.arm32_conditional(live, &dst, &value)?;
            let expression = self.expression_live(
                live,
                &node,
                &dst,
                match kind {
                    1 => "ADC(S) operation",
                    117 | 118 => "RSB(S) operation",
                    122 => "SBC(S) operation",
                    _ if subtract => "SUB(S) operation",
                    _ => "ADD(S) operation",
                },
            )?;
            let condition = self.arm32_condition(live)?;
            let first = Self::operand_live(live, 1)?;
            let second = Self::operand_live(live, 2)?;
            let tainted = self.state()?.taint.is_tainted(&first)
                | self.state()?.taint.is_tainted(&second)
                | (carry_input && self.state()?.taint.is_tainted(&carry_dst));
            self.arm32_spread(live, &condition, &expression, &dst, tainted)?;
            (condition, expression)
        };
        if compare || live.edit(|i| i.is_update_flag())? {
            if compare || !subtract || reverse || dst.register().get_name() != "pc" {
                self.arm32_carry(live, &condition, &expression, &dst, (&a, &b), subtract)?;
            }
            self.arm32_nz(live, &condition, &expression, &dst, true)?;
            self.arm32_overflow(live, &condition, &expression, &dst, (&a, &b), subtract)?;
            self.arm32_nz(live, &condition, &expression, &dst, false)?;
        }
        if condition.evaluate() != BigUint::default() {
            live.edit(|i| i.set_condition_taken(true))?;
            if !compare {
                self.arm32_update_state(&dst, &value)?;
            }
        }
        if compare {
            self.execution_pc(live)
        } else {
            self.arm32_finish(live, &condition, &dst)
        }
    }

    /// Publish one conditional flag from `value`, inheriting the returned parent's taint.
    pub(super) fn arm32_flag(
        &mut self,
        live: &mut LiveInstruction<'_>,
        condition: &NodeHandle,
        parent: &ExpressionHandle,
        flag: (&str, &str),
        value: &NodeHandle,
    ) -> Result<(), String> {
        let register = self.register(flag.0)?;
        // Old flag reads dispatch callbacks but do not enter the instruction's read set.
        let old = self.register_ast(&register)?;
        let node = AstContext::ite(&self.ast, condition, value, &old)?;
        let dst = OperandWrapper::from_register(&register);
        let expression = self.expression_live(live, &node, &dst, flag.1)?;
        self.arm32_spread(live, condition, &expression, &dst, parent.is_tainted())
    }

    /// Publish N or Z from the actual returned expression and destination range.
    pub(super) fn arm32_nz(
        &mut self,
        live: &mut LiveInstruction<'_>,
        condition: &NodeHandle,
        parent: &ExpressionHandle,
        dst: &OperandWrapper,
        negative_only: bool,
    ) -> Result<(), String> {
        if negative_only {
            let value = AstContext::extract(
                &self.ast,
                dst.high(),
                dst.high(),
                &AstContext::reference(&self.ast, parent.clone())?,
            )?;
            self.arm32_flag(live, condition, parent, ("n", "Negative flag"), &value)
        } else {
            let value = AstContext::ite(
                &self.ast,
                &AstContext::equal(
                    &self.ast,
                    &AstContext::extract(
                        &self.ast,
                        dst.high(),
                        dst.low(),
                        &AstContext::reference(&self.ast, parent.clone())?,
                    )?,
                    &AstContext::bitvector(&self.ast, 0u32.into(), dst.bit_size())?,
                )?,
                &AstContext::bitvector(&self.ast, 1u32.into(), 1)?,
                &AstContext::bitvector(&self.ast, 0u32.into(), 1)?,
            )?;
            self.arm32_flag(live, condition, parent, ("z", "Zero flag"), &value)
        }
    }

    fn arm32_carry(
        &mut self,
        live: &mut LiveInstruction<'_>,
        condition: &NodeHandle,
        parent: &ExpressionHandle,
        dst: &OperandWrapper,
        inputs: (&NodeHandle, &NodeHandle),
        subtract: bool,
    ) -> Result<(), String> {
        let (a, b) = inputs;
        let result = || {
            AstContext::extract(
                &self.ast,
                dst.high(),
                dst.low(),
                &AstContext::reference(&self.ast, parent.clone())?,
            )
        };
        let binary = |op, a: &NodeHandle, b: &NodeHandle| AstContext::binary(&self.ast, op, a, b);
        let msb = |n: &NodeHandle| {
            AstContext::extract(&self.ast, dst.bit_size() - 1, dst.bit_size() - 1, n)
        };
        let value = if subtract {
            binary(
                BinaryOp::Xor,
                &msb(&binary(
                    BinaryOp::Xor,
                    &binary(BinaryOp::Xor, a, &binary(BinaryOp::Xor, b, &result()?)?)?,
                    &binary(
                        BinaryOp::And,
                        &binary(BinaryOp::Xor, a, &result()?)?,
                        &binary(BinaryOp::Xor, a, b)?,
                    )?,
                )?)?,
                &AstContext::bitvector(&self.ast, 1u32.into(), 1)?,
            )?
        } else {
            msb(&binary(
                BinaryOp::Xor,
                &binary(BinaryOp::And, a, b)?,
                &binary(
                    BinaryOp::And,
                    &binary(BinaryOp::Xor, &binary(BinaryOp::Xor, a, b)?, &result()?)?,
                    &binary(BinaryOp::Xor, a, b)?,
                )?,
            )?)?
        };
        self.arm32_flag(live, condition, parent, ("c", "Carry flag"), &value)
    }

    fn arm32_overflow(
        &mut self,
        live: &mut LiveInstruction<'_>,
        condition: &NodeHandle,
        parent: &ExpressionHandle,
        dst: &OperandWrapper,
        inputs: (&NodeHandle, &NodeHandle),
        subtract: bool,
    ) -> Result<(), String> {
        let (a, b) = inputs;
        let result = AstContext::extract(
            &self.ast,
            dst.high(),
            dst.low(),
            &AstContext::reference(&self.ast, parent.clone())?,
        )?;
        let sign_b = if subtract {
            b.clone()
        } else {
            AstContext::unary(&self.ast, UnaryOp::Not, b)?
        };
        let value = AstContext::extract(
            &self.ast,
            dst.bit_size() - 1,
            dst.bit_size() - 1,
            &AstContext::binary(
                &self.ast,
                BinaryOp::And,
                &AstContext::binary(&self.ast, BinaryOp::Xor, a, &sign_b)?,
                &AstContext::binary(&self.ast, BinaryOp::Xor, a, &result)?,
            )?,
        )?;
        self.arm32_flag(live, condition, parent, ("v", "Overflow flag"), &value)
    }

    fn arm32_mov_carry(
        &mut self,
        live: &mut LiveInstruction<'_>,
        condition: &NodeHandle,
        parent: &ExpressionHandle,
    ) -> Result<(), String> {
        let source = self.arm32_source_at(live, 1)?;
        let thumb = self.is_thumb();
        let rotated = live.edit(|i| {
            let opcode = i.opcode_buffer();
            if thumb {
                i.size() == 4 && ((opcode[1] & 4) != 0 || (opcode[3] & 0x40) != 0)
            } else {
                opcode[1] & 15 != 0
            }
        })?;
        let value = if rotated {
            AstContext::extract(&self.ast, 31, 31, &source)?
        } else {
            self.register_ast(&self.register("c")?)?
        };
        self.arm32_flag(live, condition, parent, ("c", "Carry flag"), &value)
    }

    fn arm32_shift(&mut self, live: &mut LiveInstruction<'_>, left: bool) -> Result<(), String> {
        let dst = Self::operand_live(live, 0)?;
        let mut base_operand = Self::operand_live(live, 1)?;
        if base_operand.kind() != OperandType::Register {
            return Err(
                "Arm32Semantics::getArm32SourceBaseOperandAst(): Invalid operand type.".into(),
            );
        }
        // Carry uses a separate unshifted read made before the decorated source read.
        base_operand
            .register_mut()
            .properties_mut()
            .set_shift_type(0)?;
        let base = self.input_live(live, &mut base_operand)?;
        let source = self.arm32_source_at(live, 1)?;
        let count = live.edit(|i| i.operands().len())?;
        let value = if count == 2 {
            source
        } else {
            let amount = self.arm32_source_at(live, 2)?;
            let amount = AstContext::zx(
                &self.ast,
                24,
                &AstContext::extract(&self.ast, 7, 0, &amount)?,
            )?;
            AstContext::binary(
                &self.ast,
                if left { BinaryOp::Shl } else { BinaryOp::Lshr },
                &source,
                &amount,
            )?
        };
        let node = self.arm32_conditional(live, &dst, &value)?;
        let expression = self.expression_live(
            live,
            &node,
            &dst,
            if left {
                "LSL(S) operation"
            } else {
                "LSR(S) operation"
            },
        )?;
        let condition = self.arm32_condition(live)?;
        let source = Self::operand_live(live, 1)?;
        let mut tainted = self.state()?.taint.is_tainted(&source);
        if count == 3 {
            tainted |= self
                .state()?
                .taint
                .is_tainted(&Self::operand_live(live, 2)?);
        }
        self.arm32_spread(live, &condition, &expression, &dst, tainted)?;
        if live.edit(|i| i.is_update_flag())? {
            let (shift, amount) = self.arm32_shift_carry_amount(
                live,
                if count == 2 { 1 } else { 2 },
                if left { 2 } else { 3 },
            )?;
            let value = self.arm32_shift_carry_value(&base, shift, &amount)?;
            self.arm32_flag(live, &condition, &expression, ("c", "Carry flag"), &value)?;
            self.arm32_nz(live, &condition, &expression, &dst, true)?;
            self.arm32_nz(live, &condition, &expression, &dst, false)?;
        }
        if condition.evaluate() != BigUint::default() {
            live.edit(|i| i.set_condition_taken(true))?;
            self.arm32_update_state(&dst, &node)?;
        }
        self.arm32_finish(live, &condition, &dst)
    }

    /// Read native carry-count metadata or a live count, preserving read effects and errors.
    pub(super) fn arm32_shift_carry_amount(
        &mut self,
        live: &mut LiveInstruction<'_>,
        index: usize,
        fallback: u32,
    ) -> Result<(u32, NodeHandle), String> {
        let source = Self::operand_live(live, index)?;
        match source.kind() {
            OperandType::Immediate => Ok((
                fallback,
                AstContext::bitvector(&self.ast, source.immediate().get_value().into(), 32)?,
            )),
            OperandType::Register => {
                let properties = source.register().properties();
                let kind = properties.get_shift_type();
                if kind == 0 {
                    let node = self.arm32_source_at(live, index)?;
                    let amount = AstContext::zx(
                        &self.ast,
                        24,
                        &AstContext::extract(&self.ast, 7, 0, &node)?,
                    )?;
                    return Ok((fallback, amount));
                }
                let immediate =
                    AstContext::bitvector(&self.ast, properties.get_shift_immediate().into(), 32)?;
                let register = if properties.get_shift_register() != 0 {
                    let register = self.state()?.cpu.get_register(
                        ferriton_architecture_values_core::RegisterId(
                            properties.get_shift_register(),
                        ),
                    )?;
                    let node = self.register_ast(&register)?;
                    Some(AstContext::zx(
                        &self.ast,
                        register.get_bit_size().checked_sub(8).ok_or(OPERANDS)?,
                        &AstContext::extract(&self.ast, 7, 0, &node)?,
                    )?)
                } else {
                    None
                };
                match kind {
                    1..=5 => Ok((kind, immediate)),
                    6..=9 => Ok((kind - 5, register.ok_or(OPERANDS)?)),
                    10 => Err("Arm32Semantics::getShiftCAmountAst(): ID_SHIFT_RRX_REG is an invalid shift operand.".into()),
                    _ => Err("Arm32Semantics::getShiftCAmountAst(): Invalid shift operand.".into()),
                }
            }
            _ => Err("Arm32Semantics::cfShift_s(): Invalid operand type.".into()),
        }
    }

    /// Read incoming carry and build the native outgoing carry for `source` and count.
    pub(super) fn arm32_shift_carry_value(
        &mut self,
        source: &NodeHandle,
        shift: u32,
        amount: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        // Native eagerly reads carry-in before deciding whether the count needs it.
        let carry = self.register_ast(&self.register("c")?)?;
        if amount.evaluate() == BigUint::default() {
            return Ok(carry);
        }
        match shift {
            1 | 3 => {
                let count = AstContext::binary(
                    &self.ast,
                    BinaryOp::Sub,
                    amount,
                    &AstContext::bitvector(&self.ast, 1u32.into(), amount.bitvector_size())?,
                )?;
                AstContext::extract(
                    &self.ast,
                    0,
                    0,
                    &AstContext::binary(
                        &self.ast,
                        if shift == 1 {
                            BinaryOp::Ashr
                        } else {
                            BinaryOp::Lshr
                        },
                        source,
                        &count,
                    )?,
                )
            }
            2 => {
                // The native zx argument adds 33 bits to a 32-bit source; retain its tree.
                let extra = source.bitvector_size() + 1;
                AstContext::extract(
                    &self.ast,
                    32,
                    32,
                    &AstContext::binary(
                        &self.ast,
                        BinaryOp::Shl,
                        &AstContext::zx(&self.ast, extra, source)?,
                        &AstContext::zx(&self.ast, extra, amount)?,
                    )?,
                )
            }
            4 => {
                let count = AstContext::binary(
                    &self.ast,
                    BinaryOp::Urem,
                    amount,
                    &AstContext::bitvector(&self.ast, 32u32.into(), amount.bitvector_size())?,
                )?;
                AstContext::extract(
                    &self.ast,
                    31,
                    31,
                    &AstContext::bvror_node(&self.ast, source, &count)?,
                )
            }
            5 => AstContext::extract(&self.ast, 0, 0, source),
            _ => Err("Arm32Semantics::getShiftCAst(): Invalid shift operand.".into()),
        }
    }

    fn arm32_memory(&mut self, live: &mut LiveInstruction<'_>, load: bool) -> Result<(), String> {
        let (dst_index, src_index) = if load { (0, 1) } else { (1, 0) };
        let value = self.arm32_source_at(live, src_index)?;
        let dst = Self::operand_live(live, dst_index)?;
        let node = self.arm32_conditional(live, &dst, &value)?;
        let dst = Self::operand_live(live, dst_index)?;
        let expression = self.expression_live(
            live,
            &node,
            &dst,
            if load {
                "LDR operation - LOAD access"
            } else {
                "STR operation - STORE access"
            },
        )?;
        let condition = self.arm32_condition(live)?;
        let source = Self::operand_live(live, src_index)?;
        let tainted = self.state()?.taint.is_tainted(&source);
        self.arm32_spread(live, &condition, &expression, &dst, tainted)?;
        let memory = Self::operand_live(live, 1)?;
        let base = memory.memory().base().clone();
        let base_dst = OperandWrapper::from_register(&base);
        let count = live.edit(|i| i.operands().len())?;
        let post = count == 3;
        let writeback = post || live.edit(|i| i.is_write_back())?;
        if writeback {
            let base_node = self.input_live(live, &mut base_dst.clone())?;
            let value = if post {
                let offset = Self::operand_live(live, 2)?;
                let offset_node = self.input_at(live, 2)?;
                let (offset_node, subtracted) = match offset.kind() {
                    OperandType::Immediate => (
                        AstContext::sx(
                            &self.ast,
                            base.get_bit_size()
                                .checked_sub(offset.bit_size())
                                .ok_or(OPERANDS)?,
                            &offset_node,
                        )?,
                        offset.immediate().properties().is_subtracted(),
                    ),
                    OperandType::Register if load => {
                        (offset_node, offset.register().properties().is_subtracted())
                    }
                    _ => return Err(OPERANDS.into()),
                };
                AstContext::binary(
                    &self.ast,
                    if subtracted {
                        BinaryOp::Sub
                    } else {
                        BinaryOp::Add
                    },
                    &base_node,
                    &offset_node,
                )?
            } else {
                memory.memory().lea().ok_or(OPERANDS)?
            };
            let node = AstContext::ite(&self.ast, &condition, &value, &base_node)?;
            let comment = match (load, post) {
                (true, true) => "LDR operation - Post-indexed base register computation",
                (true, false) => "LDR operation - Pre-indexed base register computation",
                _ => "STR operation - Base register computation",
            };
            let expression = self.expression_live(live, &node, &base_dst, comment)?;
            let tainted = self.state()?.taint.is_tainted(&base_dst);
            self.arm32_spread(live, &condition, &expression, &base_dst, tainted)?;
        }
        if condition.evaluate() != BigUint::default() {
            live.edit(|i| i.set_condition_taken(true))?;
            if load {
                self.arm32_update_state(&dst, &value)?;
            }
        }
        if load {
            self.arm32_finish(live, &condition, &dst)
        } else {
            self.execution_pc(live)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_carry_retains_zero_and_full_width_boundary_behavior() {
        let mut ctx = ArmContext::new();
        ctx.set_architecture(Architecture::Arm32);
        let carry = ctx.register("c").unwrap();
        ctx.write_register(&carry, &1u32.into(), false).unwrap();
        let source = AstContext::bitvector(&ctx.ast, 0x80000001u32.into(), 32).unwrap();
        for (count, expected) in [(0u32, 1u32), (1, 1), (31, 0), (32, 1), (33, 0), (255, 0)] {
            let amount = AstContext::bitvector(&ctx.ast, count.into(), 32).unwrap();
            for shift in [2, 3] {
                let value = ctx
                    .arm32_shift_carry_value(&source, shift, &amount)
                    .unwrap();
                assert_eq!(
                    value.evaluate(),
                    expected.into(),
                    "shift={shift}, count={count}"
                );
            }
        }
        let amount = AstContext::bitvector(&ctx.ast, 1u32.into(), 32).unwrap();
        let value = ctx.arm32_shift_carry_value(&source, 2, &amount).unwrap();
        assert_eq!(value.children()[2].as_ref().unwrap().bitvector_size(), 65);
    }

    #[test]
    fn nonzero_shift_still_dispatches_the_native_carry_in_read() {
        let mut ctx = ArmContext::new();
        ctx.set_architecture(Architecture::Arm32);
        ctx.on_register_read(CallbackId(9901), |_, register| {
            if register.get_name() == "c" {
                Err("carry callback failed".into())
            } else {
                Ok(())
            }
        });
        let source = AstContext::bitvector(&ctx.ast, 0x80000001u32.into(), 32).unwrap();
        let amount = AstContext::bitvector(&ctx.ast, 1u32.into(), 32).unwrap();
        assert_eq!(
            ctx.arm32_shift_carry_value(&source, 2, &amount).err(),
            Some("carry callback failed".into())
        );
    }
}
