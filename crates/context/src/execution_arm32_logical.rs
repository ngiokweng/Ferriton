//! Conditional ARM32 logical, count and shift handlers using live symbolic state.

use super::*;

impl ArmContext {
    /// Execute one validated logical or shift handler, retaining native partial effects.
    pub(super) fn arm32_logical(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        match kind {
            8 | 11 | 34 | 92 | 93 | 225 | 227 | 415 => self.arm32_bitwise(live, kind),
            21 => self.arm32_clz(live),
            408 | 416 | 417 => self.arm32_other_shift(live, kind),
            _ => Err(OPERANDS.into()),
        }
    }

    fn arm32_bitwise(&mut self, live: &mut LiveInstruction<'_>, kind: u32) -> Result<(), String> {
        let testing = matches!(kind, 225 | 227);
        let first = usize::from(!testing);
        let second = if kind == 92 { first } else { first + 1 };
        if matches!(kind, 8 | 11 | 34 | 93) && live.edit(|i| i.operands().len())? == 4 {
            let value = Self::operand_live(live, 2)?;
            let rotate = Self::operand_live(live, 3)?;
            if value.kind() != OperandType::Immediate || rotate.kind() != OperandType::Immediate {
                let name = match kind {
                    8 => "and",
                    11 => "bic",
                    34 => "eor",
                    _ => "orr",
                };
                return Err(format!("Arm32Semantics::{name}_s(): Invalid operand type."));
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
        // BIC and ORN deliberately use raw PC reads, unlike the other logical handlers.
        let left = if matches!(kind, 11 | 415) {
            self.input_at(live, first)?
        } else {
            self.arm32_source_at(live, first)?
        };
        let right = if kind == 92 {
            None
        } else if matches!(kind, 11 | 415) {
            Some(self.input_at(live, second)?)
        } else {
            Some(self.arm32_source_at(live, second)?)
        };
        let condition = if testing {
            Some(self.arm32_condition(live)?)
        } else {
            None
        };
        let node = if kind == 92 {
            AstContext::unary(&self.ast, UnaryOp::Not, &left)?
        } else {
            let mut right = right.ok_or(OPERANDS)?;
            if matches!(kind, 11 | 415) {
                right = AstContext::unary(&self.ast, UnaryOp::Not, &right)?;
            }
            let operation = match kind {
                8 | 11 | 227 => BinaryOp::And,
                34 | 225 => BinaryOp::Xor,
                _ => BinaryOp::Or,
            };
            AstContext::binary(&self.ast, operation, &left, &right)?
        };
        let comment = match kind {
            8 => "AND(S) operation",
            11 => "BIC(S) operation",
            34 => "EOR(S) operation",
            92 => "MVN(S) operation",
            // The pinned native implementation uses this spelling in expression comments.
            93 => "OOR(S) operation",
            225 => "TEQ operation",
            227 => "TST operation",
            _ => "ORN operation",
        };
        let dst = Self::operand_live(live, 0)?;
        // Capture the shifter result before publishing an overlapping destination register.
        let carry = if kind != 415 && (testing || live.edit(|i| i.is_update_flag())?) {
            Some(self.arm32_bitwise_carry_value(live, second)?)
        } else {
            None
        };
        let (condition, expression) = if let Some(condition) = condition {
            let expression =
                self.create_volatile_expression_live(live, Some(&node), comment.into())?;
            if condition.evaluate() != BigUint::default() {
                expression.set_tainted(self.arm32_logical_sources_taint(live, first, second)?);
            }
            (condition, expression)
        } else {
            let conditional = self.arm32_conditional(live, &dst, &node)?;
            // ORN snapshots its second condition before destination publication callbacks.
            let condition = if kind == 415 {
                Some(self.arm32_condition(live)?)
            } else {
                None
            };
            let expression = self.expression_live(live, &conditional, &dst, comment)?;
            let condition = match condition {
                Some(condition) => condition,
                None => self.arm32_condition(live)?,
            };
            let tainted = self.arm32_logical_sources_taint(live, first, second)?;
            self.arm32_spread(live, &condition, &expression, &dst, tainted)?;
            (condition, expression)
        };
        if let Some(carry) = carry {
            self.arm32_flag(live, &condition, &expression, ("c", "Carry flag"), &carry)?;
            self.arm32_nz(live, &condition, &expression, &dst, true)?;
            self.arm32_nz(live, &condition, &expression, &dst, false)?;
        }
        if kind == 415 {
            return self.execution_pc(live);
        }
        if condition.evaluate() != BigUint::default() {
            live.edit(|i| i.set_condition_taken(true))?;
            if !testing {
                self.arm32_update_state(&dst, &node)?;
            }
        }
        if testing {
            self.execution_pc(live)
        } else {
            self.arm32_finish(live, &condition, &dst)
        }
    }

    fn arm32_logical_sources_taint(
        &self,
        live: &mut LiveInstruction<'_>,
        first: usize,
        second: usize,
    ) -> Result<bool, String> {
        let first = Self::operand_live(live, first)?;
        let second = Self::operand_live(live, second)?;
        Ok(self.state()?.taint.is_tainted(&first) | self.state()?.taint.is_tainted(&second))
    }

    fn arm32_unshifted_source(
        &mut self,
        live: &mut LiveInstruction<'_>,
        index: usize,
    ) -> Result<NodeHandle, String> {
        let mut source = Self::operand_live(live, index)?;
        if source.kind() != OperandType::Register {
            return Err(
                "Arm32Semantics::getArm32SourceBaseOperandAst(): Invalid operand type.".into(),
            );
        }
        source.register_mut().properties_mut().set_shift_type(0)?;
        self.input_live(live, &mut source)
    }

    fn arm32_bitwise_carry_value(
        &mut self,
        live: &mut LiveInstruction<'_>,
        index: usize,
    ) -> Result<NodeHandle, String> {
        let value = self.arm32_source_at(live, index)?;
        let source = Self::operand_live(live, index)?;
        Ok(match source.kind() {
            OperandType::Immediate => {
                let thumb = self.is_thumb();
                let rotated = live.edit(|i| {
                    let opcode = i.opcode_buffer();
                    if thumb {
                        i.size() == 4 && ((opcode[1] & 4) != 0 || (opcode[3] & 0x40) != 0)
                    } else {
                        opcode[1] & 15 != 0
                    }
                })?;
                if rotated {
                    AstContext::extract(&self.ast, 31, 31, &value)?
                } else {
                    self.register_ast(&self.register("c")?)?
                }
            }
            OperandType::Register => {
                let (base, shift, amount) = if source.register().properties().get_shift_type() != 0
                {
                    let base = self.arm32_unshifted_source(live, index)?;
                    let (shift, amount) = self.arm32_shift_carry_amount(live, index, 2)?;
                    (base, shift, amount)
                } else {
                    (
                        value.clone(),
                        2,
                        AstContext::bitvector(&self.ast, 0u32.into(), value.bitvector_size())?,
                    )
                };
                self.arm32_shift_carry_value(&base, shift, &amount)?
            }
            _ => return Err("Arm32Semantics::cfBitwise_s(): Invalid operand type.".into()),
        })
    }

    fn arm32_other_shift(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let base = self.arm32_unshifted_source(live, 1)?;
        let source = self.arm32_source_at(live, 1)?;
        let count = live.edit(|i| i.operands().len())?;
        let node = if kind == 417 {
            let carry = self.register("c")?;
            let carry = self.input_live(live, &mut OperandWrapper::from_register(&carry))?;
            let joined = AstContext::concat_many(&self.ast, &[source.clone(), carry])?;
            AstContext::extract(
                &self.ast,
                source.bitvector_size(),
                1,
                &AstContext::bvror(&self.ast, &joined, 1)?,
            )?
        } else if count == 2 {
            source
        } else {
            let amount = self.arm32_source_at(live, 2)?;
            let amount = AstContext::zx(
                &self.ast,
                24,
                &AstContext::extract(&self.ast, 7, 0, &amount)?,
            )?;
            if kind == 416 {
                AstContext::bvror_node(&self.ast, &source, &amount)?
            } else {
                AstContext::binary(&self.ast, BinaryOp::Ashr, &source, &amount)?
            }
        };
        let dst = Self::operand_live(live, 0)?;
        let conditional = self.arm32_conditional(live, &dst, &node)?;
        let expression = self.expression_live(
            live,
            &conditional,
            &dst,
            match kind {
                408 => "ASR(S) operation",
                416 => "ROR(S) operation",
                _ => "RRX(S) operation",
            },
        )?;
        let condition = self.arm32_condition(live)?;
        let mut tainted = self
            .state()?
            .taint
            .is_tainted(&Self::operand_live(live, 1)?);
        if count == 3 {
            tainted |= self
                .state()?
                .taint
                .is_tainted(&Self::operand_live(live, 2)?);
        }
        self.arm32_spread(live, &condition, &expression, &dst, tainted)?;
        if live.edit(|i| i.is_update_flag())? {
            let index = if count == 2 { 1 } else { 2 };
            let fallback = match kind {
                408 => 1,
                416 => 4,
                _ => 5,
            };
            let (shift, mut amount) = self.arm32_shift_carry_amount(live, index, fallback)?;
            let operand = Self::operand_live(live, index)?;
            if kind == 417
                && operand.kind() == OperandType::Register
                && operand.register().properties().get_shift_type() == 0
            {
                // Native rereads this register first even though RRX then forces count one.
                amount = AstContext::bitvector(&self.ast, 1u32.into(), base.bitvector_size())?;
            }
            let carry = self.arm32_shift_carry_value(&base, shift, &amount)?;
            self.arm32_flag(live, &condition, &expression, ("c", "Carry flag"), &carry)?;
            self.arm32_nz(live, &condition, &expression, &dst, true)?;
            self.arm32_nz(live, &condition, &expression, &dst, false)?;
        }
        if condition.evaluate() != BigUint::default() {
            live.edit(|i| i.set_condition_taken(true))?;
            self.arm32_update_state(&dst, &conditional)?;
        }
        self.arm32_finish(live, &condition, &dst)
    }

    fn arm32_clz(&mut self, live: &mut LiveInstruction<'_>) -> Result<(), String> {
        let source = self.arm32_source_at(live, 1)?;
        let dst = Self::operand_live(live, 0)?;
        let mut node = AstContext::bitvector(&self.ast, 32u32.into(), dst.bit_size())?;
        // Building from bit zero leaves native's bit-31 test outermost in the final AST.
        for index in 0..32 {
            let condition = AstContext::equal(
                &self.ast,
                &AstContext::extract(&self.ast, index, index, &source)?,
                &AstContext::bitvector(&self.ast, 1u32.into(), 1)?,
            )?;
            node = AstContext::ite(
                &self.ast,
                &condition,
                &AstContext::bitvector(&self.ast, (31 - index).into(), dst.bit_size())?,
                &node,
            )?;
        }
        let conditional = self.arm32_conditional(live, &dst, &node)?;
        let expression = self.expression_live(live, &conditional, &dst, "CLZ operation")?;
        let condition = self.arm32_condition(live)?;
        let tainted = self
            .state()?
            .taint
            .is_tainted(&Self::operand_live(live, 1)?);
        self.arm32_spread(live, &condition, &expression, &dst, tainted)?;
        if condition.evaluate() != BigUint::default() {
            live.edit(|i| i.set_condition_taken(true))?;
        }
        self.arm32_finish(live, &condition, &dst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> ArmContext {
        let mut context = ArmContext::new();
        context.set_architecture(Architecture::Arm32);
        context
    }

    fn write(context: &mut ArmContext, name: &str, value: u32) {
        let register = context.register(name).unwrap();
        context
            .write_register(&register, &value.into(), false)
            .unwrap();
    }

    fn read(context: &mut ArmContext, name: &str) -> u32 {
        let register = context.register(name).unwrap();
        context
            .read_register(&register, false)
            .unwrap()
            .iter_u32_digits()
            .next()
            .unwrap_or(0)
    }

    fn execute(context: &mut ArmContext, opcode: u32) -> InstructionHandle {
        let mut instruction = Instruction::default();
        instruction.set_opcode(&opcode.to_le_bytes()).unwrap();
        instruction.set_address(0x4000);
        let instruction = Rc::new(RefCell::new(instruction));
        assert_eq!(
            context.processing(&instruction).unwrap(),
            ExecutionFault::NoFault
        );
        instruction
    }

    #[test]
    fn logical_flag_writes_preserve_overflow_and_unshifted_carry() {
        for (opcode, expected) in [
            (0xe0110002, 0x80000000),
            (0xe1d10002, 0x40000001),
            (0xe0310002, 0x40000001),
            (0xe1910002, 0xc0000001),
            (0xe1f00001, 0x3ffffffe),
        ] {
            let mut context = context();
            write(&mut context, "r1", 0xc0000001);
            write(&mut context, "r2", 0x80000000);
            write(&mut context, "c", 1);
            write(&mut context, "v", 1);
            execute(&mut context, opcode);
            assert_eq!(read(&mut context, "r0"), expected);
            assert_eq!(read(&mut context, "c"), 1);
            assert_eq!(read(&mut context, "v"), 1);
            assert_eq!(read(&mut context, "n"), expected >> 31);
            assert_eq!(read(&mut context, "z"), u32::from(expected == 0));
        }
    }

    #[test]
    fn logical_carry_uses_the_original_overlapping_source() {
        let mut context = context();
        write(&mut context, "r1", 3);
        write(&mut context, "r2", 2);
        let source = context.register("r2").unwrap();
        context
            .symbolize_register(&source, "shifted source".into())
            .unwrap();
        execute(&mut context, 0xe01120a2);
        assert_eq!(read(&mut context, "r2"), 1);
        assert_eq!(read(&mut context, "c"), 0);
        assert!(
            context
                .register_ast(&context.register("c").unwrap())
                .unwrap()
                .is_symbolized()
        );
        execute(&mut context, 0xe2a00000);
        assert_eq!(read(&mut context, "r0"), 0);
    }

    #[test]
    fn logical_carry_captures_an_aliased_register_shift_amount() {
        let mut context = context();
        write(&mut context, "r1", 3);
        write(&mut context, "r2", 2);
        execute(&mut context, 0xe0112232);
        assert_eq!(read(&mut context, "r2"), 0);
        assert_eq!(read(&mut context, "c"), 1);
    }

    #[test]
    fn rrx_uses_carry_value_without_spreading_carry_taint() {
        for (source, carry, expected) in [(2, 1, 0x80000001), (3, 0, 1), (0, 1, 0x80000000)] {
            let mut context = context();
            write(&mut context, "r1", source);
            write(&mut context, "c", carry);
            let carry = context.register("c").unwrap();
            context.set_register_taint(&carry, true).unwrap();
            execute(&mut context, 0xe1b00061);
            assert_eq!(read(&mut context, "r0"), expected);
            assert_eq!(read(&mut context, "c"), source & 1);
            let destination = context.register("r0").unwrap();
            assert!(
                !context
                    .taint_engine()
                    .unwrap()
                    .is_register_tainted(&destination)
            );
        }
    }

    #[test]
    fn logical_tests_update_flags_without_overwriting_inputs_or_overflow() {
        for (opcode, zero) in [(0xe1110002, 0), (0xe1310002, 1)] {
            let mut context = context();
            write(&mut context, "r1", 7);
            write(&mut context, "r2", 7);
            write(&mut context, "v", 1);
            execute(&mut context, opcode);
            assert_eq!(read(&mut context, "r1"), 7);
            assert_eq!(read(&mut context, "r2"), 7);
            assert_eq!(read(&mut context, "z"), zero);
            assert_eq!(read(&mut context, "v"), 1);
        }
    }

    #[test]
    fn asr_and_ror_register_counts_follow_low_byte_and_full_width_rules() {
        let source = 0x80000003u32;
        for count in [0u32, 1, 31, 32, 33, 255, 256, 257] {
            let amount = count & 255;
            for (opcode, rotate) in [(0xe1b00351, false), (0xe1b00371, true)] {
                let mut context = context();
                write(&mut context, "r1", source);
                write(&mut context, "r3", count);
                write(&mut context, "c", 1);
                execute(&mut context, opcode);
                let expected = if rotate {
                    source.rotate_right(amount)
                } else {
                    ((source as i32) >> amount.min(31)) as u32
                };
                let carry = if amount == 0 {
                    1
                } else if rotate {
                    source.rotate_right(amount) >> 31
                } else {
                    source >> (amount - 1).min(31) & 1
                };
                assert_eq!(read(&mut context, "r0"), expected, "count={count}");
                assert_eq!(read(&mut context, "c"), carry, "count={count}");
            }
        }
    }

    #[test]
    fn clz_counts_every_boundary_without_changing_flags() {
        for source in [0u32, 1, 2, 3, 0x8000, 0x40000000, 0x80000000, u32::MAX] {
            let mut context = context();
            write(&mut context, "r1", source);
            for name in ["c", "n", "v", "z"] {
                write(&mut context, name, 1);
            }
            execute(&mut context, 0xe16f0f11);
            assert_eq!(read(&mut context, "r0"), source.leading_zeros());
            for name in ["c", "n", "v", "z"] {
                assert_eq!(read(&mut context, name), 1);
            }
        }
    }

    #[test]
    fn carry_write_failure_retains_destination_and_skips_later_flags_and_pc() {
        let mut context = context();
        write(&mut context, "r1", 0x80000000);
        write(&mut context, "r2", u32::MAX);
        write(&mut context, "pc", 0x7000);
        context.on_register_write(CallbackId(9801), |_, register, _| {
            if register.get_name() == "c" {
                Err("stop carry".into())
            } else {
                Ok(())
            }
        });
        let mut instruction = Instruction::default();
        instruction
            .set_opcode(&0xe0110002u32.to_le_bytes())
            .unwrap();
        instruction.set_address(0x4000);
        let instruction = Rc::new(RefCell::new(instruction));
        assert_eq!(context.processing(&instruction).unwrap_err(), "stop carry");
        assert_eq!(read(&mut context, "r0"), 0x80000000);
        assert_eq!(read(&mut context, "n"), 0);
        assert_eq!(read(&mut context, "pc"), 0x7000);
        assert_eq!(instruction.borrow().expressions().len(), 1);
    }
}
