//! ARM32 conditional execution and interworking through the shared live engines.

use super::*;

#[path = "execution_arm32_dataflow.rs"]
mod dataflow;

#[path = "execution_arm32_logical.rs"]
mod logical;

#[path = "execution_arm32_multiply.rs"]
mod multiply;

#[path = "execution_arm32_fields.rs"]
mod fields;

#[path = "execution_arm32_memory.rs"]
mod packet_memory;

#[path = "execution_arm32_completion.rs"]
mod completion;

/// Return whether the pinned native ARM32 dispatcher has a semantics handler for `kind`.
pub(super) fn supports(kind: u32) -> bool {
    completion::supports(kind)
        || packet_memory::supports(kind)
        || fields::supports(kind)
        || matches!(kind, 1 | 2 | 8 | 11 | 13..=15 | 17 | 21..=23 | 34 | 42 | 75 | 80..=84 | 91..=93 | 117 | 118 | 122 | 124 | 148 | 173 | 214 | 215 | 225 | 227 | 233 | 241 | 242 | 407 | 408 | 412..=418 | 421 | 422 | 425)
}

impl ArmContext {
    pub(super) fn validate_arm32_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        if completion::supports(kind) {
            return self.validate_arm32_completion_operands(live, kind);
        }
        if packet_memory::supports(kind) {
            return self.validate_arm32_memory_operands(live, kind);
        }
        if fields::supports(kind) {
            return self.validate_arm32_field_operands(live, kind);
        }
        if !matches!(kind, 1 | 2 | 8 | 11 | 13..=15 | 17 | 21..=23 | 34 | 75 | 80..=84 | 91..=93 | 117 | 118 | 122 | 124 | 148 | 173 | 214 | 215 | 225 | 227 | 233 | 241 | 242 | 407 | 408 | 412..=418 | 421 | 422 | 425)
        {
            return Err(OPERANDS.into());
        }
        let valid = live.edit(|i| {
            let ops = i.operands();
            if ops.iter().any(|o| {
                o.bit_size() == 0
                    || o.bit_size() > 32
                    || (o.kind() == OperandType::Register
                        && self
                            .state()
                            .and_then(|s| s.cpu.get_register(o.register().get_id()))
                            .is_err())
            }) {
                return false;
            }
            let reg = |n: usize| {
                ops.get(n)
                    .is_some_and(|o| o.kind() == OperandType::Register && o.bit_size() == 32)
            };
            let value = |n: usize| {
                ops.get(n).is_some_and(|o| {
                    matches!(o.kind(), OperandType::Register | OperandType::Immediate)
                })
            };
            match kind {
                1 | 2 | 8 | 11 | 34 | 93 | 117 | 118 | 122 | 215 | 407 | 418 => {
                    // Four-operand type errors belong to the handler, after common IR.
                    matches!(ops.len(), 3 | 4)
                        && reg(0)
                        && value(1)
                        && (value(2) || ops[2].kind() == OperandType::Memory)
                }
                21..=23 | 82..=84 | 92 | 225 | 227 | 417 => {
                    ops.len() == 2
                        && reg(0)
                        && value(1)
                        && (kind != 83 || ops[1].kind() == OperandType::Immediate)
                        && (!matches!(kind, 21 | 417) || reg(1))
                }
                80 | 81 | 148 | 173 | 241 | 242 => ops.len() == 4 && (0..4).all(reg),
                91 | 124 | 233 => ops.len() == 3 && (0..3).all(reg),
                415 => ops.len() == 3 && reg(0) && reg(1) && value(2),
                13..=15 | 17 => ops.len() == 1,
                421 | 422 => ops.len() == 2 && reg(0) && ops[1].kind() == OperandType::Immediate,
                408 | 413 | 414 | 416 => matches!(ops.len(), 2 | 3) && reg(0),
                75 | 214 => {
                    matches!(ops.len(), 2 | 3)
                        && reg(0)
                        && ops[1].kind() == OperandType::Memory
                        && ops[1].bit_size() == 32
                        && (ops.len() == 2 || value(2))
                }
                _ => ops.is_empty(),
            }
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    pub(super) fn arm32_execution(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        match kind {
            kind if completion::supports(kind) => self.arm32_completion(live, kind),
            kind if packet_memory::supports(kind) => self.arm32_packet_memory(live, kind),
            kind if fields::supports(kind) => self.arm32_fields(live, kind),
            412 | 425 => self.execution_pc(live),
            13..=15 | 17 | 421 | 422 => self.arm32_branch(live, kind),
            8 | 11 | 21 | 34 | 92 | 93 | 225 | 227 | 408 | 415..=417 => {
                self.arm32_logical(live, kind)
            }
            80 | 81 | 91 | 124 | 148 | 173 | 233 | 241 | 242 => self.arm32_multiply(live, kind),
            _ => self.arm32_dataflow(live, kind),
        }
    }

    fn arm32_condition(&mut self, live: &mut LiveInstruction<'_>) -> Result<NodeHandle, String> {
        if let Some(node) = self.condition_predicate_live(live)? {
            return Ok(node);
        }
        let one = AstContext::bitvector(&self.ast, 1u32.into(), 1)?;
        // Native bvtrue() is called twice; DOT exposes the two allocation identities.
        AstContext::equal(
            &self.ast,
            &one,
            &AstContext::bitvector(&self.ast, 1u32.into(), 1)?,
        )
    }

    fn arm32_condition_taint(&self, live: &mut LiveInstruction<'_>) -> Result<bool, String> {
        let code = live.edit(|i| i.condition())?;
        let mut tainted = false;
        for name in controlflow::condition_registers(code) {
            tainted |= self
                .state()?
                .taint
                .is_register_tainted(&self.register(name)?);
        }
        Ok(tainted)
    }

    fn arm32_spread(
        &mut self,
        live: &mut LiveInstruction<'_>,
        condition: &NodeHandle,
        expression: &ExpressionHandle,
        dst: &OperandWrapper,
        requested: bool,
    ) -> Result<(), String> {
        let tainted = if self.arm32_condition_taint(live)? {
            self.state_mut()?.taint.set_taint(dst, true)
        } else if condition.evaluate() != BigUint::default() {
            let result = self.state_mut()?.taint.set_taint(dst, requested);
            live.edit(|i| i.set_condition_taken(true))?;
            result
        } else {
            self.state()?.taint.is_tainted(dst)
        };
        expression.set_tainted(tainted);
        Ok(())
    }

    fn arm32_clear_issb(&self, value: &NodeHandle) -> Result<NodeHandle, String> {
        AstContext::binary(
            &self.ast,
            BinaryOp::And,
            value,
            &AstContext::bitvector(&self.ast, 0xfffffffeu32.into(), 32)?,
        )
    }

    fn arm32_conditional(
        &mut self,
        live: &mut LiveInstruction<'_>,
        dst: &OperandWrapper,
        value: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        // Conditional memory writes still read and publish their old destination.
        let condition = self.arm32_condition(live)?;
        let old = self.input_at(live, usize::from(dst.kind() == OperandType::Memory))?;
        let value = if dst.kind() == OperandType::Register && dst.register().get_name() == "pc" {
            self.arm32_clear_issb(value)?
        } else {
            value.clone()
        };
        AstContext::ite(&self.ast, &condition, &value, &old)
    }

    fn arm32_source_at(
        &mut self,
        live: &mut LiveInstruction<'_>,
        index: usize,
    ) -> Result<NodeHandle, String> {
        let thumb = self.is_thumb();
        let node = self.input_at(live, index)?;
        let operand = Self::operand_live(live, index)?;
        if operand.kind() != OperandType::Register || operand.register().get_name() != "pc" {
            return Ok(node);
        }
        let address = live.edit(|i| i.address().wrapping_add(if thumb { 4 } else { 8 }))?;
        let node = AstContext::bitvector(&self.ast, address.into(), operand.bit_size())?;
        let ast = self.ast.clone();
        SymbolicRegistry::decorate_register_ast_with_reader(&ast, operand.register(), node, |id| {
            let register = self.state()?.cpu.get_register(id)?;
            self.register_ast(&register)
        })
    }

    fn arm32_exchange(&mut self, src: &OperandWrapper, node: &NodeHandle) -> Result<(), String> {
        let thumb = match src.kind() {
            OperandType::Immediate => !self.is_thumb(),
            OperandType::Register => node.evaluate().bit(0),
            _ => return Err("Arm32Semantics::Arm32Semantics(): Invalid operand type.".into()),
        };
        self.set_thumb(thumb);
        Ok(())
    }

    fn arm32_update_state(
        &mut self,
        dst: &OperandWrapper,
        node: &NodeHandle,
    ) -> Result<(), String> {
        if dst.kind() == OperandType::Register && dst.register().get_name() == "pc" {
            self.arm32_exchange(dst, node)?;
        }
        Ok(())
    }

    fn arm32_finish(
        &mut self,
        live: &mut LiveInstruction<'_>,
        condition: &NodeHandle,
        dst: &OperandWrapper,
    ) -> Result<(), String> {
        if condition.evaluate() == BigUint::default() || dst.register().get_name() != "pc" {
            return self.execution_pc(live);
        }
        let pc = self.register("pc")?;
        let node = self.input_live(live, &mut OperandWrapper::from_register(&pc))?;
        let expression =
            self.create_register_expression_live(live, &node, &pc, "Program Counter".into())?;
        expression.set_tainted(self.set_register_taint(&pc, false)?);
        Ok(())
    }

    fn arm32_branch(&mut self, live: &mut LiveInstruction<'_>, kind: u32) -> Result<(), String> {
        let pc = OperandWrapper::from_register(&self.register("pc")?);
        let target = self.arm32_source_at(live, 0)?;
        if matches!(kind, 421 | 422) {
            let destination = self.arm32_source_at(live, 1)?;
            let next =
                AstContext::bitvector(&self.ast, live.edit(|i| i.next_address())?.into(), 32)?;
            let predicate = AstContext::equal(
                &self.ast,
                &target,
                &AstContext::bitvector(&self.ast, 0u32.into(), 32)?,
            )?;
            let (yes, no) = if kind == 422 {
                (&destination, &next)
            } else {
                (&next, &destination)
            };
            let node = AstContext::ite(&self.ast, &predicate, yes, no)?;
            let expression = self.expression_live(
                live,
                &node,
                &pc,
                if kind == 422 {
                    "CBZ operation - Program Counter"
                } else {
                    "CBNZ operation - Program Counter"
                },
            )?;
            let tainted = self
                .state()?
                .taint
                .is_tainted(&Self::operand_live(live, 0)?)
                | self
                    .state()?
                    .taint
                    .is_tainted(&Self::operand_live(live, 1)?);
            expression.set_tainted(self.state_mut()?.taint.set_taint(&pc, tainted));
            // Native CBNZ marks taken on zero too, although its target arm is nonzero.
            if target.evaluate() == BigUint::default() {
                live.edit(|i| i.set_condition_taken(true))?;
            }
            return self.push_execution_path(live, &expression);
        }
        let link = if matches!(kind, 13 | 14) {
            let dst = OperandWrapper::from_register(&self.register("r14")?);
            let old = self.input_live(live, &mut dst.clone())?;
            let old_pc = self.input_live(live, &mut pc.clone())?;
            Some((dst, old, old_pc))
        } else {
            None
        };
        let next = AstContext::bitvector(&self.ast, live.edit(|i| i.next_address())?.into(), 32)?;
        let condition = self.arm32_condition(live)?;
        let link = if let Some((dst, old, old_pc)) = link {
            let size = AstContext::bitvector(&self.ast, live.edit(|i| i.size())?.into(), 32)?;
            let add = AstContext::binary(&self.ast, BinaryOp::Add, &old_pc, &size)?;
            let adjusted = AstContext::binary(
                &self.ast,
                BinaryOp::Or,
                &add,
                &AstContext::bitvector(&self.ast, u32::from(self.is_thumb()).into(), 32)?,
            )?;
            Some((
                dst,
                AstContext::ite(&self.ast, &condition, &adjusted, &old)?,
            ))
        } else {
            None
        };
        let value = if kind == 17 {
            target.clone()
        } else {
            self.arm32_clear_issb(&target)?
        };
        let node = AstContext::ite(&self.ast, &condition, &value, &next)?;
        let link = if let Some((dst, node)) = link {
            let expression =
                self.expression_live(live, &node, &dst, "BL(X) operation - Link Register")?;
            Some((dst, expression))
        } else {
            None
        };
        let expression = self.expression_live(
            live,
            &node,
            &pc,
            match kind {
                13 | 14 => "BL(X) operation - Program Counter",
                15 => "BX operation - Program Counter",
                _ => "B operation - Program Counter",
            },
        )?;
        if let Some((dst, link)) = link {
            let taint = self.arm32_condition_taint(live)?;
            self.arm32_spread(live, &condition, &link, &dst, taint)?;
        }
        let taint = self.arm32_condition_taint(live)?;
        self.arm32_spread(live, &condition, &expression, &pc, taint)?;
        if condition.evaluate() != BigUint::default() {
            live.edit(|i| i.set_condition_taken(true))?;
            if matches!(kind, 14 | 15) {
                self.arm32_exchange(&Self::operand_live(live, 0)?, &target)?;
            }
        }
        self.push_execution_path(live, &expression)
    }
}
