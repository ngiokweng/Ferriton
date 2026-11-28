//! ARM32 scalar field, extension and byte-permutation handlers with native staging.

use super::*;

/// Return whether `kind` belongs to the ARM32 scalar field capability.
pub(super) fn supports(kind: u32) -> bool {
    matches!(kind, 9 | 10 | 109..=112 | 123 | 219..=224 | 231 | 256..=261)
}

impl ArmContext {
    /// Check prepared operand shapes before common IR mutates instruction state.
    pub(super) fn validate_arm32_field_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let valid = live.edit(|instruction| {
            let operands = instruction.operands();
            let register = |index: usize| {
                operands.get(index).is_some_and(|operand| {
                    operand.kind() == OperandType::Register
                        && operand.bit_size() == 32
                        && self
                            .state()
                            .and_then(|state| state.cpu.get_register(operand.register().get_id()))
                            .is_ok()
                })
            };
            let immediate = |index: usize| {
                operands.get(index).is_some_and(|operand| {
                    operand.kind() == OperandType::Immediate
                        && matches!(operand.bit_size(), 8 | 16 | 32)
                })
            };
            if !register(0) {
                return false;
            }
            match kind {
                9 => operands.len() == 3 && immediate(1) && immediate(2),
                10 | 123 | 231 => {
                    operands.len() == 4 && register(1) && immediate(2) && immediate(3)
                }
                219..=221 | 256..=258 => operands.len() == 3 && register(1) && register(2),
                111 => operands.len() == 2 && operands[1].bit_size() != 0,
                _ => operands.len() == 2 && register(1),
            }
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    /// Execute validated `kind`, preserving source reads, conditional publication and PC order.
    pub(super) fn arm32_fields(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let dst = Self::operand_live(live, 0)?;
        let (node, comment) = match kind {
            9 | 10 | 123 | 231 => self.arm32_field_value(live, kind, &dst)?,
            109..=112 => self.arm32_permutation_value(live, kind)?,
            _ => self.arm32_extension_value(live, kind)?,
        };
        let conditional = self.arm32_conditional(live, &dst, &node)?;
        // Native RBIT/REV16 snapshot their second condition before publication callbacks.
        let before = if matches!(kind, 109 | 111) {
            Some(self.arm32_condition(live)?)
        } else {
            None
        };
        let expression = self.expression_live(live, &conditional, &dst, comment)?;
        let condition = match before {
            Some(condition) => condition,
            None => self.arm32_condition(live)?,
        };
        // BFC deliberately takes taint from its lsb immediate; retained destination bits
        // do not contribute taint for either BFC or BFI in the pinned native source.
        let mut tainted = self
            .state()?
            .taint
            .is_tainted(&Self::operand_live(live, 1)?);
        if matches!(kind, 219..=221 | 256..=258) {
            tainted |= self
                .state()?
                .taint
                .is_tainted(&Self::operand_live(live, 2)?);
        }
        self.arm32_spread(live, &condition, &expression, &dst, tainted)?;
        if matches!(kind, 110 | 112 | 219..=221 | 223 | 256..=258 | 260)
            && condition.evaluate() != BigUint::default()
        {
            live.edit(|instruction| instruction.set_condition_taken(true))?;
            if kind == 110 {
                self.arm32_update_state(&dst, &node)?;
            }
        }
        if kind == 110 {
            self.arm32_finish(live, &condition, &dst)
        } else {
            self.execution_pc(live)
        }
    }

    fn arm32_field_value(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
        dst: &OperandWrapper,
    ) -> Result<(NodeHandle, &'static str), String> {
        let index = if kind == 9 { 1 } else { 2 };
        let lsb = Self::operand_live(live, index)?.immediate().get_value() as u32;
        let width = Self::operand_live(live, index + 1)?.immediate().get_value() as u32;
        let end = lsb.wrapping_add(width);
        let (name, comment) = match kind {
            9 => ("bfc", "BFC operation"),
            10 => ("bfi", "BFI operation"),
            123 => ("sbfx", "SBFX operation"),
            _ => ("ubfx", "UBFX operation"),
        };
        // Bounds fail before operand AST reads, although common IR has already run.
        if end > dst.bit_size() {
            return Err(format!(
                "Arm32Semantics::{name}_s(): Invalid lsb and width."
            ));
        }
        if matches!(kind, 123 | 231) {
            let source = self.input_at(live, 1)?;
            let extracted = AstContext::extract(&self.ast, end.wrapping_sub(1), lsb, &source)?;
            let node = if kind == 123 {
                AstContext::sx(&self.ast, dst.bit_size().wrapping_sub(width), &extracted)?
            } else {
                AstContext::zx(&self.ast, dst.bit_size().wrapping_sub(width), &extracted)?
            };
            return Ok((node, comment));
        }
        let source = if kind == 10 {
            Some(self.input_at(live, 1)?)
        } else {
            None
        };
        let old = self.input_at(live, 0)?;
        let mut chunks = Vec::with_capacity(3);
        if end < dst.bit_size() {
            chunks.push(AstContext::extract(
                &self.ast,
                dst.bit_size() - 1,
                end,
                &old,
            )?);
        }
        chunks.push(if let Some(source) = source {
            AstContext::extract(&self.ast, width.wrapping_sub(1), 0, &source)?
        } else {
            AstContext::bitvector(&self.ast, 0u32.into(), width)?
        });
        if lsb > 0 {
            chunks.push(AstContext::extract(&self.ast, lsb - 1, 0, &old)?);
        }
        let node = if chunks.len() == 1 {
            chunks.remove(0)
        } else {
            AstContext::concat_many(&self.ast, &chunks)?
        };
        Ok((node, comment))
    }

    fn arm32_extension_value(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(NodeHandle, &'static str), String> {
        let adding = matches!(kind, 219..=221 | 256..=258);
        let first = self.input_at(live, 1)?;
        let second = if adding {
            Some(self.input_at(live, 2)?)
        } else {
            None
        };
        let source = second.as_ref().unwrap_or(&first);
        let signed = kind < 256;
        let paired = matches!(kind, 220 | 223 | 257 | 260);
        let bits = if matches!(kind, 221 | 224 | 258 | 261) {
            16
        } else {
            8
        };
        let extend = if signed {
            AstContext::sx
        } else {
            AstContext::zx
        };
        let node = if paired {
            let mut lanes = Vec::with_capacity(2);
            for low in [16, 0] {
                let value = extend(
                    &self.ast,
                    8,
                    &AstContext::extract(&self.ast, low + 7, low, source)?,
                )?;
                lanes.push(if adding {
                    AstContext::binary(
                        &self.ast,
                        BinaryOp::Add,
                        &AstContext::extract(&self.ast, low + 15, low, &first)?,
                        &value,
                    )?
                } else {
                    value
                });
            }
            AstContext::concat_many(&self.ast, &lanes)?
        } else {
            let value = extend(
                &self.ast,
                32 - bits,
                &AstContext::extract(&self.ast, bits - 1, 0, source)?,
            )?;
            if adding {
                AstContext::binary(&self.ast, BinaryOp::Add, &first, &value)?
            } else {
                value
            }
        };
        let comment = match kind {
            219 => "SXTAB operation",
            220 => "SXTAB16 operation",
            221 => "SXTAH operation",
            222 => "SXTB operation",
            223 => "SXTB16 operation",
            224 => "SXTH operation",
            256 => "UXTAB operation",
            257 => "UXTAB16 operation",
            258 => "UXTAH operation",
            259 => "UXTB operation",
            260 => "UXTB16 operation",
            _ => "UXTH operation",
        };
        Ok((node, comment))
    }

    fn arm32_permutation_value(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(NodeHandle, &'static str), String> {
        let source = if kind == 110 {
            self.arm32_source_at(live, 1)?
        } else {
            self.input_at(live, 1)?
        };
        if kind == 111 && Self::operand_live(live, 1)?.size() != 4 {
            return Err("Arm32Semantic::rev16_s(): Invalid operand size.".into());
        }
        let (node, comment) = match kind {
            109 => {
                let bits = (0..source.bitvector_size())
                    .map(|index| AstContext::extract(&self.ast, index, index, &source))
                    .collect::<Result<Vec<_>, _>>()?;
                (AstContext::concat_many(&self.ast, &bits)?, "RBIT operation")
            }
            110 | 111 => {
                let order = if kind == 110 {
                    [0, 8, 16, 24]
                } else {
                    [16, 24, 0, 8]
                };
                let bytes = order
                    .into_iter()
                    .map(|low| AstContext::extract(&self.ast, low + 7, low, &source))
                    .collect::<Result<Vec<_>, _>>()?;
                (
                    AstContext::concat_many(&self.ast, &bytes)?,
                    if kind == 110 {
                        "REV operation"
                    } else {
                        "REV16 operation"
                    },
                )
            }
            _ => (
                AstContext::sx(
                    &self.ast,
                    16,
                    &AstContext::concat_many(
                        &self.ast,
                        &[
                            AstContext::extract(&self.ast, 7, 0, &source)?,
                            AstContext::extract(&self.ast, 15, 8, &source)?,
                        ],
                    )?,
                )?,
                "REVSH operation",
            ),
        };
        Ok((node, comment))
    }
}
