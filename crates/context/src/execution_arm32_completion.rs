//! Remaining native ARM32 stack, table-dispatch and packed-integer execution.

use super::*;

/// Return whether `kind` belongs to the characterized ARM32 completion capability.
pub(super) fn supports(kind: u32) -> bool {
    matches!(
        kind,
        3 | 59 | 94 | 95 | 144 | 145 | 155 | 156 | 202 | 203 | 240 | 419 | 420 | 423 | 424
    )
}

impl ArmContext {
    /// Check decoded `kind`'s operand widths and layout before changing live effects.
    pub(super) fn validate_arm32_completion_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let valid = live.edit(|i| {
            let ops = i.operands();
            let reg = |o: &OperandWrapper| {
                o.kind() == OperandType::Register
                    && o.bit_size() == 32
                    && self
                        .state()
                        .and_then(|s| s.cpu.get_register(o.register().get_id()))
                        .is_ok()
            };
            match kind {
                419 | 420 => {
                    ops.len() == 1
                        && ops[0].kind() == OperandType::Memory
                        && ops[0].bit_size() == if kind == 419 { 8 } else { 16 }
                }
                3 => {
                    ops.len() == 2
                        && reg(&ops[0])
                        && ops[1].kind() == OperandType::Immediate
                        && ops[1].bit_size() == 32
                }
                59 | 202 | 203 => (2..=17).contains(&ops.len()) && ops.iter().all(reg),
                423 | 424 => (1..=16).contains(&ops.len()) && ops.iter().all(reg),
                94 | 95 => ops.len() == 3 && ops.iter().all(reg),
                _ => ops.len() == 4 && ops.iter().all(reg),
            }
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    /// Execute validated `kind`, retaining native publication order and partial effects.
    pub(super) fn arm32_completion(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        match kind {
            59 | 202 | 203 => self.arm32_multiple(live, kind),
            423 | 424 => self.arm32_stack(live, kind == 424),
            419 | 420 => self.arm32_table(live, kind),
            240 => self.arm32_multiply(live, kind),
            144 | 145 | 155 | 156 => self.arm32_half_multiply(live, kind),
            _ => self.arm32_pack_or_address(live, kind),
        }
    }

    fn arm32_pack_or_address(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let dst = Self::operand_live(live, 0)?;
        let pc = OperandWrapper::from_register(&self.register("pc")?);
        let (a, b) = if kind == 3 {
            let a = self.arm32_source_at(live, 1)?;
            self.input_live(live, &mut pc.clone())?;
            let address = live.edit(|i| {
                i.address()
                    .wrapping_add(if self.is_thumb() { 4 } else { 8 })
            })?;
            let b = AstContext::bitvector(&self.ast, address.into(), 32)?;
            (a, b)
        } else {
            (self.input_at(live, 1)?, self.input_at(live, 2)?)
        };
        let value = if kind == 3 {
            AstContext::binary(&self.ast, BinaryOp::Add, &a, &b)?
        } else {
            let (hi, lo) = if kind == 94 { (&b, &a) } else { (&a, &b) };
            AstContext::concat_many(
                &self.ast,
                &[
                    AstContext::extract(&self.ast, 31, 16, hi)?,
                    AstContext::extract(&self.ast, 15, 0, lo)?,
                ],
            )?
        };
        let node = self.arm32_conditional(live, &dst, &value)?;
        let expression = self.expression_live(
            live,
            &node,
            &dst,
            match kind {
                3 => "ADR operation",
                94 => "PKHBT operation",
                _ => "PKHTB operation",
            },
        )?;
        let condition = self.arm32_condition(live)?;
        let taint = self
            .state()?
            .taint
            .is_tainted(&Self::operand_live(live, 1)?)
            | self.state()?.taint.is_tainted(&if kind == 3 {
                pc
            } else {
                Self::operand_live(live, 2)?
            });
        self.arm32_spread(live, &condition, &expression, &dst, taint)?;
        if kind != 3 && condition.evaluate() != BigUint::default() {
            live.edit(|i| i.set_condition_taken(true))?;
        }
        self.execution_pc(live)
    }

    fn arm32_half_multiply(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let dst = Self::operand_live(live, 0)?;
        let a = self.arm32_source_at(live, 1)?;
        let b = self.arm32_source_at(live, 2)?;
        let accumulator = self.arm32_source_at(live, 3)?;
        let half = |value: &NodeHandle, top: bool| {
            AstContext::sx(
                &self.ast,
                80,
                &AstContext::extract(
                    &self.ast,
                    if top { 31 } else { 15 },
                    if top { 16 } else { 0 },
                    value,
                )?,
            )
        };
        let product = AstContext::binary(
            &self.ast,
            BinaryOp::Mul,
            &half(&a, matches!(kind, 155 | 156))?,
            &half(&b, matches!(kind, 145 | 156))?,
        )?;
        let sum = AstContext::binary(
            &self.ast,
            BinaryOp::Add,
            &product,
            &AstContext::sx(&self.ast, 64, &accumulator)?,
        )?;
        let value = AstContext::extract(&self.ast, 31, 0, &sum)?;
        let node = self.arm32_conditional(live, &dst, &value)?;
        let expression = self.expression_live(
            live,
            &node,
            &dst,
            match kind {
                144 => "SMLABB operation",
                145 => "SMLABT operation",
                155 => "SMLATB operation",
                _ => "SMLATT operation",
            },
        )?;
        // Native keeps the pre-publication condition and deliberately omits accumulator taint.
        let condition = node
            .children()
            .first()
            .and_then(Clone::clone)
            .ok_or(OPERANDS)?;
        let taint = self
            .state()?
            .taint
            .is_tainted(&Self::operand_live(live, 1)?)
            | self
                .state()?
                .taint
                .is_tainted(&Self::operand_live(live, 2)?);
        self.arm32_spread(live, &condition, &expression, &dst, taint)?;
        if condition.evaluate() != BigUint::default() {
            live.edit(|i| i.set_condition_taken(true))?;
        }
        self.arm32_finish(live, &condition, &dst)
    }

    fn arm32_table(&mut self, live: &mut LiveInstruction<'_>, kind: u32) -> Result<(), String> {
        let dst = OperandWrapper::from_register(&self.register("pc")?);
        let next = AstContext::bitvector(&self.ast, live.edit(|i| i.next_address())?.into(), 32)?;
        let input = self.arm32_source_at(live, 0)?;
        let offset = AstContext::binary(
            &self.ast,
            BinaryOp::Mul,
            &AstContext::bitvector(&self.ast, 2u32.into(), 32)?,
            &AstContext::zx(&self.ast, 32 - input.bitvector_size(), &input)?,
        )?;
        let node = AstContext::binary(&self.ast, BinaryOp::Add, &next, &offset)?;
        let expression = self.expression_live(
            live,
            &node,
            &dst,
            if kind == 419 {
                "TBB operation - Program Counter"
            } else {
                "TBH operation - Program Counter"
            },
        )?;
        let taint = self
            .state()?
            .taint
            .is_tainted(&Self::operand_live(live, 0)?);
        expression.set_tainted(self.state_mut()?.taint.set_taint(&dst, taint));
        live.edit(|i| i.set_condition_taken(true))?;
        self.push_execution_path(live, &expression)
    }

    fn arm32_multiple(&mut self, live: &mut LiveInstruction<'_>, kind: u32) -> Result<(), String> {
        let base = Self::operand_live(live, 0)?;
        let base_node = self.input_at(live, 0)?;
        let condition = self.arm32_condition(live)?;
        let count = live.edit(|i| i.operands().len())?;
        let mut update_pc = true;
        let name = match kind {
            59 => "LDM",
            202 => "STM",
            _ => "STMIB",
        };
        for index in 1..count {
            // Reevaluate the captured AST; callbacks can alter symbolic variables between transfers.
            let address = base_node
                .evaluate()
                .iter_u64_digits()
                .next()
                .unwrap_or(0)
                .wrapping_add(4 * (index - usize::from(kind != 203)) as u64);
            let mut memory = OperandWrapper::from_memory(&MemoryAccess::new(address, 4)?);
            let register = Self::operand_live(live, index)?;
            let (dst, source, old, raw) = if kind == 59 {
                let value = self.input_live(live, &mut memory)?;
                let old = self.arm32_source_at(live, index)?;
                let adjusted = if register.register().get_name() == "pc" {
                    self.arm32_clear_issb(&value)?
                } else {
                    value.clone()
                };
                (register.clone(), adjusted, old, Some(value))
            } else {
                let value = self.input_at(live, index)?;
                let old = self.input_live(live, &mut memory)?;
                (memory.clone(), value, old, None)
            };
            let node = AstContext::ite(&self.ast, &condition, &source, &old)?;
            let expression = self.expression_live(
                live,
                &node,
                &dst,
                &format!(
                    "{name} operation - {} access",
                    if kind == 59 { "LOAD" } else { "STORE" }
                ),
            )?;
            let taint = self.state()?.taint.is_tainted(&base)
                | self
                    .state()?
                    .taint
                    .is_tainted(if kind == 59 { &memory } else { &register });
            self.arm32_spread(live, &condition, &expression, &dst, taint)?;
            if let Some(value) = raw
                && condition.evaluate() != BigUint::default()
                && register.register().get_name() == "pc"
            {
                update_pc = false;
                self.arm32_update_state(&register, &value)?;
            }
        }
        if live.edit(|i| i.is_write_back())? {
            let increment = AstContext::bitvector(&self.ast, (4 * (count - 1)).into(), 32)?;
            let value = AstContext::binary(&self.ast, BinaryOp::Add, &base_node, &increment)?;
            let node = AstContext::ite(&self.ast, &condition, &value, &base_node)?;
            let expression = self.expression_live(
                live,
                &node,
                &base,
                &format!("{name} operation - Base register computation"),
            )?;
            let taint = self.state()?.taint.is_tainted(&base);
            self.arm32_spread(live, &condition, &expression, &base, taint)?;
        }
        if condition.evaluate() != BigUint::default() {
            live.edit(|i| i.set_condition_taken(true))?;
        }
        if update_pc {
            self.execution_pc(live)?;
        }
        Ok(())
    }

    fn arm32_align_stack(
        &mut self,
        live: &mut LiveInstruction<'_>,
        condition: &NodeHandle,
        subtract: bool,
    ) -> Result<u64, String> {
        let dst = OperandWrapper::from_register(&self.register("sp")?);
        let old = self.input_live(live, &mut dst.clone())?;
        let value = AstContext::binary(
            &self.ast,
            if subtract {
                BinaryOp::Sub
            } else {
                BinaryOp::Add
            },
            &old,
            &AstContext::bitvector(&self.ast, 4u32.into(), 32)?,
        )?;
        let node = AstContext::ite(&self.ast, condition, &value, &old)?;
        let expression = self.expression_live(live, &node, &dst, "Stack alignment")?;
        let taint = self.state()?.taint.is_tainted(&dst);
        self.state_mut()?.taint.set_taint(&dst, taint);
        self.arm32_spread(live, condition, &expression, &dst, taint)?;
        // Return the original node, since a simplifier may replace only the published expression.
        Ok(node.evaluate().iter_u64_digits().next().unwrap_or(0))
    }

    fn arm32_stack(&mut self, live: &mut LiveInstruction<'_>, push: bool) -> Result<(), String> {
        let condition = self.arm32_condition(live)?;
        let count = live.edit(|i| i.operands().len())?;
        let mut update_pc = true;
        for i in 0..count {
            let index = if push { count - i - 1 } else { i };
            let register = Self::operand_live(live, index)?;
            if push {
                let source = self.arm32_source_at(live, index)?;
                let address = self.arm32_align_stack(live, &condition, true)?;
                let dst = OperandWrapper::from_memory(&MemoryAccess::new(address, 4)?);
                // Native false PUSH publishes the address constant rather than old memory.
                let old = AstContext::bitvector(&self.ast, address.into(), 32)?;
                let node = AstContext::ite(&self.ast, &condition, &source, &old)?;
                let expression =
                    self.expression_live(live, &node, &dst, "PUSH operation - Push register")?;
                let taint = self.state()?.taint.is_tainted(&register);
                self.arm32_spread(live, &condition, &expression, &dst, taint)?;
            } else {
                let address = self
                    .read_register(&self.register("sp")?, true)?
                    .iter_u64_digits()
                    .next()
                    .unwrap_or(0);
                let mut memory = OperandWrapper::from_memory(&MemoryAccess::new(address, 4)?);
                let old = self.arm32_source_at(live, index)?;
                let source = self.input_live(live, &mut memory)?;
                let value = if register.register().get_name() == "pc" {
                    self.arm32_clear_issb(&source)?
                } else {
                    source.clone()
                };
                let node = AstContext::ite(&self.ast, &condition, &value, &old)?;
                let expression =
                    self.expression_live(live, &node, &register, "POP operation - Pop register")?;
                let taint = self.state()?.taint.is_tainted(&memory);
                self.arm32_spread(live, &condition, &expression, &register, taint)?;
                self.arm32_align_stack(live, &condition, false)?;
                if condition.evaluate() != BigUint::default()
                    && register.register().get_name() == "pc"
                {
                    update_pc = false;
                    self.arm32_update_state(&register, &source)?;
                }
            }
        }
        if update_pc {
            self.execution_pc(live)?;
        }
        Ok(())
    }
}
