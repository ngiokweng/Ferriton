//! AArch64 branch, call, return and test semantics using the existing live factories.

use super::*;

impl CallbackContext<'_> {
    /// Set `register`'s parent taint on the active owner and return the resulting state.
    pub fn set_register_taint(
        &mut self,
        register: &Register,
        enabled: bool,
    ) -> Result<bool, String> {
        self.owner.set_register_taint(register, enabled)
    }
}

impl ArmContext {
    pub(super) fn controlflow_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        match kind {
            16 => self.branch_condition_live(live),
            21 | 22 | 27 | 241 => self.branch_register_live(live, kind),
            _ => self.branch_test_live(live, kind),
        }
    }

    pub(super) fn push_execution_path(
        &mut self,
        live: &mut LiveInstruction<'_>,
        expression: &ExpressionHandle,
    ) -> Result<(), String> {
        live.edit(|instruction| {
            self.state_mut()?
                .symbolic
                .path_manager_mut()
                .push_expression(instruction, expression)
        })?
    }

    fn branch_condition_live(&mut self, live: &mut LiveInstruction<'_>) -> Result<(), String> {
        let target = self.input_at(live, 0)?;
        let next = self.next_branch_node(live)?;
        let condition = self.condition_predicate_live(live)?;
        let node = if let Some(condition) = condition {
            AstContext::ite(&self.ast, &condition, &target, &next)?
        } else {
            target
        };
        let pc = self.register("pc")?;
        let expression = self.create_register_expression_live(
            live,
            &node,
            &pc,
            "B operation - Program Counter".into(),
        )?;
        let condition = live.edit(|i| i.condition())?;
        let mut tainted = false;
        for name in condition_registers(condition) {
            tainted |= self
                .state()?
                .taint
                .is_register_tainted(&self.register(name)?);
        }
        expression.set_tainted(self.set_register_taint(&pc, tainted)?);
        // Native B only marks a true conditional branch; unconditional B leaves this flag alone.
        if node.node_type() == NodeType::Ite {
            let children = node.children();
            let predicate = children.first().and_then(Option::as_ref).ok_or(OPERANDS)?;
            if predicate.evaluate() != BigUint::default() {
                live.edit(|i| i.set_condition_taken(true))?;
            }
        }
        self.push_execution_path(live, &expression)
    }

    pub(super) fn condition_predicate_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
    ) -> Result<Option<NodeHandle>, String> {
        let code = live.edit(|i| i.condition())?;
        let mut inputs = Vec::new();
        for name in condition_registers(code) {
            let register = self.register(name)?;
            inputs.push(self.input_live(live, &mut OperandWrapper::from_register(&register))?);
        }
        if inputs.is_empty() {
            return Ok(None);
        }
        let equal_bit = |input: &NodeHandle, value: u32| {
            AstContext::equal(
                &self.ast,
                input,
                &AstContext::bitvector(&self.ast, value.into(), 1)?,
            )
        };
        let predicate = match code {
            2 | 6 | 11 | 15 => equal_bit(&inputs[0], 1)?,
            8 | 12 | 13 | 14 => equal_bit(&inputs[0], 0)?,
            3 | 10 => {
                let same = AstContext::equal(&self.ast, &inputs[0], &inputs[1])?;
                if code == 10 {
                    AstContext::lnot(&self.ast, &same)?
                } else {
                    same
                }
            }
            4 | 7 => {
                let zero = equal_bit(&inputs[0], u32::from(code == 7))?;
                let same = AstContext::equal(&self.ast, &inputs[1], &inputs[2])?;
                if code == 7 {
                    AstContext::lor(&self.ast, &zero, &AstContext::lnot(&self.ast, &same)?)?
                } else {
                    AstContext::land(&self.ast, &zero, &same)?
                }
            }
            5 | 9 => {
                let carry = equal_bit(&inputs[0], u32::from(code == 5))?;
                let zero = equal_bit(&inputs[1], u32::from(code == 9))?;
                if code == 9 {
                    AstContext::lor(&self.ast, &carry, &zero)?
                } else {
                    AstContext::land(&self.ast, &carry, &zero)?
                }
            }
            _ => return Ok(None),
        };
        Ok(Some(predicate))
    }

    pub(super) fn branch_register_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let pc = self.register("pc")?;
        let call = matches!(kind, 21..=26);
        let source = if (kind == 241 && live.edit(|i| i.operands().is_empty())?)
            || matches!(kind, 0x1_02de | 0x1_02df)
        {
            OperandWrapper::from_register(&self.register("x30")?)
        } else {
            Self::operand_live(live, 0)?
        };
        let next = if call {
            Some(self.next_branch_node(live)?)
        } else {
            None
        };
        let node = self.input_live(live, &mut source.clone())?;
        let (node, authenticated_taint) = if system::branches(kind) {
            let tainted = self.state()?.taint.is_tainted(&source);
            let (node, tainted) = self.pauth_branch_target_live(live, &node, tainted, kind)?;
            (node, Some(tainted))
        } else {
            (node, None)
        };
        let mnemonic = match kind {
            21 => "BL",
            22 => "BLR",
            23 => "BLRAA",
            24 => "BLRAAZ",
            25 => "BLRAB",
            26 => "BLRABZ",
            27 => "BR",
            28 => "BRAA",
            29 => "BRAAZ",
            30 => "BRAB",
            31 => "BRABZ",
            0x1_02de => "RETAA",
            0x1_02df => "RETAB",
            _ => "RET",
        };
        let link = if let Some(next) = next {
            let register = self.register("x30")?;
            let expression = self.create_register_expression_live(
                live,
                &next,
                &register,
                format!("{mnemonic} operation - Link Register"),
            )?;
            Some((OperandWrapper::from_register(&register), expression))
        } else {
            None
        };
        let expression = self.create_register_expression_live(
            live,
            &node,
            &pc,
            format!("{mnemonic} operation - Program Counter"),
        )?;
        // Both call expressions must finish before either taint assignment can run.
        if let Some((register, link)) = link {
            link.set_tainted(if system::branches(kind) {
                // Authenticated calls publish the return address independently
                // of the target, modifier, authentication key and enable state.
                self.set_register_taint(register.register(), false)?
            } else {
                self.transfer_taint(&register, &source, false)?
            });
        }
        expression.set_tainted(if let Some(tainted) = authenticated_taint {
            self.set_register_taint(&pc, tainted)?
        } else {
            self.transfer_taint(&OperandWrapper::from_register(&pc), &source, false)?
        });
        if kind != 241 && !matches!(kind, 0x1_02de | 0x1_02df) {
            live.edit(|i| i.set_condition_taken(true))?;
            self.push_execution_path(live, &expression)?;
        }
        Ok(())
    }

    fn next_branch_node(&self, live: &mut LiveInstruction<'_>) -> Result<NodeHandle, String> {
        let next = live.edit(|i| i.next_address())?;
        AstContext::bitvector(&self.ast, next.into(), 64)
    }

    fn branch_test_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let bit_test = matches!(kind, 381 | 383);
        let extend = kind != 381;
        let mut operands = Vec::new();
        for index in 0..if bit_test { 3 } else { 2 } {
            let node = self.input_at(live, index)?;
            operands.push(if extend {
                AstContext::zx(&self.ast, 64 - node.bitvector_size(), &node)?
            } else {
                node
            });
        }
        let predicate = if bit_test {
            let shifted =
                AstContext::binary(&self.ast, BinaryOp::Lshr, &operands[0], &operands[1])?;
            let bit = AstContext::extract(&self.ast, 0, 0, &shifted)?;
            AstContext::equal(
                &self.ast,
                &bit,
                &AstContext::bitvector(&self.ast, u32::from(kind == 381).into(), 1)?,
            )?
        } else {
            let equal = AstContext::equal(
                &self.ast,
                &operands[0],
                &AstContext::bitvector(&self.ast, 0u32.into(), operands[0].bitvector_size())?,
            )?;
            if kind == 34 {
                AstContext::lnot(&self.ast, &equal)?
            } else {
                equal
            }
        };
        let target = operands.last().ok_or(OPERANDS)?;
        let target = if bit_test {
            AstContext::zx(&self.ast, 64 - target.bitvector_size(), target)?
        } else {
            target.clone()
        };
        let node = AstContext::ite(
            &self.ast,
            &predicate,
            &target,
            &self.next_branch_node(live)?,
        )?;
        let mnemonic = match kind {
            34 => "CBNZ",
            35 => "CBZ",
            381 => "TBNZ",
            _ => "TBZ",
        };
        let pc = self.register("pc")?;
        let expression = self.create_register_expression_live(
            live,
            &node,
            &pc,
            format!("{mnemonic} operation - Program Counter"),
        )?;
        let tainted = self
            .state()?
            .taint
            .is_tainted(&Self::operand_live(live, 0)?)
            | self
                .state()?
                .taint
                .is_tainted(&Self::operand_live(live, 1)?);
        expression.set_tainted(self.set_register_taint(&pc, tainted)?);
        if predicate.evaluate() != BigUint::default() {
            live.edit(|i| i.set_condition_taken(true))?;
        }
        self.push_execution_path(live, &expression)
    }

    pub(super) fn test_live(&mut self, live: &mut LiveInstruction<'_>) -> Result<(), String> {
        let left = self.input_at(live, 0)?;
        let right = self.input_at(live, 1)?;
        let node = AstContext::binary(&self.ast, BinaryOp::And, &left, &right)?;
        let expression =
            self.create_volatile_expression_live(live, Some(&node), "TST operation".into())?;
        expression.set_tainted(
            self.state()?
                .taint
                .is_tainted(&Self::operand_live(live, 0)?)
                | self
                    .state()?
                    .taint
                    .is_tainted(&Self::operand_live(live, 1)?),
        );
        if live.edit(|i| i.is_update_flag())? {
            self.clear_test_flag(live, "c", "Clears carry flag")?;
            let source = Self::operand_live(live, 0)?;
            let negative = AstContext::extract(
                &self.ast,
                source.high(),
                source.high(),
                &AstContext::reference(&self.ast, expression.clone())?,
            )?;
            self.flag_live(live, &expression, "n", "Negative flag", &negative)?;
            self.clear_test_flag(live, "v", "Clears overflow flag")?;
            let result = AstContext::extract(
                &self.ast,
                source.high(),
                source.low(),
                &AstContext::reference(&self.ast, expression.clone())?,
            )?;
            let zero = AstContext::ite(
                &self.ast,
                &AstContext::equal(
                    &self.ast,
                    &result,
                    &AstContext::bitvector(&self.ast, 0u32.into(), source.bit_size())?,
                )?,
                &AstContext::bitvector(&self.ast, 1u32.into(), 1)?,
                &AstContext::bitvector(&self.ast, 0u32.into(), 1)?,
            )?;
            self.flag_live(live, &expression, "z", "Zero flag", &zero)?;
        }
        Ok(())
    }

    fn clear_test_flag(
        &mut self,
        live: &mut LiveInstruction<'_>,
        name: &str,
        comment: &str,
    ) -> Result<(), String> {
        let node = AstContext::bitvector(&self.ast, 0u32.into(), 1)?;
        let register = self.register(name)?;
        let expression =
            self.create_register_expression_live(live, &node, &register, comment.into())?;
        expression.set_tainted(self.set_register_taint(&register, false)?);
        Ok(())
    }
}

pub(super) fn condition_registers(condition: u32) -> &'static [&'static str] {
    match condition {
        2 | 12 => &["z"],
        3 | 10 => &["n", "v"],
        4 | 7 => &["z", "n", "v"],
        5 | 9 => &["c", "z"],
        6 | 8 => &["c"],
        11 | 13 => &["n"],
        14 | 15 => &["v"],
        _ => &[],
    }
}
