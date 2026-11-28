//! Scalar conditional selection with native read order and distinct alias taint rules.

use super::*;

/// Return whether native `kind` belongs to the conditional-selection capability.
pub(super) fn supports(kind: u32) -> bool {
    matches!(kind, 59..=62 | 474..=478)
}

impl ArmContext {
    /// Validate scalar prepared register shapes before changing common IR state.
    pub(super) fn validate_select_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let valid = live.edit(|i| {
            let ops = i.operands();
            let count = match kind {
                59..=62 => 3,
                474 | 476 => 1,
                _ => 2,
            };
            let Some(dst) = ops.first() else { return false };
            let width = dst.bit_size();
            ops.len() == count
                && matches!(width, 32 | 64)
                && ops.iter().all(|op| {
                    let register = op.register();
                    op.kind() == OperandType::Register
                        && op.bit_size() == width
                        && (register.get_name().starts_with('x')
                            || register.get_name().starts_with('w'))
                        && register.properties().get_vas_type() == 0
                        && register.properties().get_vector_index() == -1
                })
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    /// Publish a validated selection; the shared dispatcher advances PC afterwards.
    pub(super) fn select_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let dst = Self::operand_live(live, 0)?;
        let width = dst.bit_size();
        let (yes, no) = match kind {
            474 | 476 => {
                let value = if kind == 474 {
                    1u32.into()
                } else {
                    (BigUint::from(1u32) << width) - BigUint::from(1u32)
                };
                (
                    AstContext::bitvector(&self.ast, value, width)?,
                    AstContext::bitvector(&self.ast, 0u32.into(), width)?,
                )
            }
            475 | 477 | 478 => {
                let input = self.input_at(live, 1)?;
                let changed = self.select_transform(&input, kind, width)?;
                // CNEG intentionally reads twice: callbacks may change the second value.
                let unchanged = if kind == 478 {
                    self.input_at(live, 1)?
                } else {
                    input
                };
                (changed, unchanged)
            }
            _ => {
                let first = self.input_at(live, 1)?;
                let second = self.input_at(live, 2)?;
                (first, self.select_transform(&second, kind, width)?)
            }
        };
        let node = if let Some(condition) = self.condition_predicate_live(live)? {
            AstContext::ite(&self.ast, &condition, &yes, &no)?
        } else {
            yes
        };
        let comment = match kind {
            59 => "CSEL operation",
            60 => "CSINC operation",
            61 => "CSINV operation",
            62 => "CSNEG operation",
            474 => "CSET operation",
            475 => "CINC operation",
            476 => "CSETM operation",
            477 => "CINV operation",
            _ => "CNEG operation",
        };
        let expression = self.expression_live(live, &node, &dst, comment)?;
        // Native aliases have different policies, all queried after publication callbacks.
        let tainted = match kind {
            474..=476 => {
                let condition = live.edit(|i| i.condition())?;
                let mut tainted = false;
                for name in controlflow::condition_registers(condition) {
                    tainted |= self
                        .state()?
                        .taint
                        .is_register_tainted(&self.register(name)?);
                }
                self.state_mut()?.taint.set_taint(&dst, tainted)
            }
            477 | 478 => self.transfer_taint(&dst, &Self::operand_live(live, 1)?, true)?,
            _ => {
                let first = Self::operand_live(live, 1)?;
                let second = Self::operand_live(live, 2)?;
                let taint = &self.state()?.taint;
                let tainted = taint.is_tainted(&first) | taint.is_tainted(&second);
                self.state_mut()?.taint.set_taint(&dst, tainted)
            }
        };
        expression.set_tainted(tainted);
        Ok(())
    }

    fn select_transform(
        &self,
        input: &NodeHandle,
        kind: u32,
        source_width: u32,
    ) -> Result<NodeHandle, String> {
        match kind {
            60 | 475 => AstContext::binary(
                &self.ast,
                BinaryOp::Add,
                input,
                // Validation makes source and destination operand widths equal.
                &AstContext::bitvector(&self.ast, 1u32.into(), source_width)?,
            ),
            61 | 477 => AstContext::unary(&self.ast, UnaryOp::Not, input),
            62 | 478 => AstContext::unary(&self.ast, UnaryOp::Neg, input),
            _ => Ok(input.clone()),
        }
    }
}
