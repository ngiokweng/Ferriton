//! AArch64 scalar field construction and extensions with native AST/read ordering.

use super::*;

/// Return whether native `kind` belongs to the field and extension capability.
pub(super) fn supports(kind: u32) -> bool {
    matches!(kind, 17 | 265 | 399 | 465..=470 | 479..=481 | 483..=485)
}

impl ArmContext {
    /// Validate decoded scalar shapes before clearing previous instruction effects.
    pub(super) fn validate_field_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let valid = live.edit(|i| {
            let ops = i.operands();
            let scalar = |index: usize| {
                ops.get(index).is_some_and(|op| {
                    if op.kind() != OperandType::Register {
                        return false;
                    }
                    let reg = op.register();
                    let name = reg.get_name();
                    matches!(op.bit_size(), 32 | 64)
                        && (name.starts_with('x') || name.starts_with('w'))
                        && reg.properties().get_vas_type() == 0
                        && reg.properties().get_vector_index() == -1
                })
            };
            if !scalar(0) || !scalar(1) {
                return false;
            }
            let width = ops[0].bit_size();
            if matches!(kind, 17 | 265 | 399) {
                ops.len() == 4
                    && ops[1].bit_size() == width
                    && ops[2..].iter().all(|op| {
                        op.kind() == OperandType::Immediate
                            && op.immediate().get_value() < u64::from(width)
                    })
            } else if matches!(kind, 465..=470) {
                if ops.len() != 4
                    || ops[1].bit_size() != width
                    || ops[2..]
                        .iter()
                        .any(|op| op.kind() != OperandType::Immediate)
                {
                    return false;
                }
                // Values, including zero widths, reach native semantic/AST diagnostics after IR.
                true
            } else {
                ops.len() == 2 && (kind != 481 || width == 64)
            }
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    /// Execute a validated field/extension operation; shared dispatch advances PC.
    pub(super) fn fields_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let dst = Self::operand_live(live, 0)?;
        let width = dst.bit_size();
        let (node, comment) = if matches!(kind, 17 | 265 | 399) {
            let r = Self::operand_live(live, 2)?.immediate().get_value() as u32;
            let s = Self::operand_live(live, 3)?.immediate().get_value() as u32;
            let source = self.input_at(live, 1)?;
            let previous = if kind == 17 {
                Some(self.input_at(live, 0)?)
            } else {
                None
            };
            let ones = |bits| (BigUint::from(1u32) << bits) - BigUint::from(1u32);
            let low_mask = ones(s + 1);
            let limit = ones(width);
            let wmask = ((&low_mask >> r) | (&low_mask << (width - r))) & &limit;
            let tmask = ones((s + width - r) % width + 1);
            let w = AstContext::bitvector(&self.ast, wmask, width)?;
            let t = AstContext::bitvector(&self.ast, tmask, width)?;
            let rotated = AstContext::bvror(&self.ast, &source, r)?;
            let bottom = AstContext::binary(&self.ast, BinaryOp::And, &rotated, &w)?;
            let bottom = if kind == 17 {
                let old = previous.as_ref().ok_or(OPERANDS)?;
                AstContext::binary(
                    &self.ast,
                    BinaryOp::Or,
                    &bottom,
                    &AstContext::binary(
                        &self.ast,
                        BinaryOp::And,
                        old,
                        &AstContext::unary(&self.ast, UnaryOp::Not, &w)?,
                    )?,
                )?
            } else {
                bottom
            };
            let top = if kind == 265 {
                AstContext::sx(
                    &self.ast,
                    width - 1,
                    &AstContext::extract(&self.ast, s, s, &source)?,
                )?
            } else if kind == 17 {
                previous.ok_or(OPERANDS)?
            } else {
                AstContext::bitvector(&self.ast, 0u32.into(), width)?
            };
            let result = AstContext::binary(
                &self.ast,
                BinaryOp::Or,
                &AstContext::binary(
                    &self.ast,
                    BinaryOp::And,
                    &top,
                    &AstContext::unary(&self.ast, UnaryOp::Not, &t)?,
                )?,
                &AstContext::binary(&self.ast, BinaryOp::And, &bottom, &t)?,
            )?;
            (
                result,
                match kind {
                    17 => "BFM operation",
                    265 => "SBFM operation",
                    _ => "UBFM operation",
                },
            )
        } else if matches!(kind, 465..=470) {
            let lsb = Self::operand_live(live, 2)?.immediate().get_value() as u32;
            let field = Self::operand_live(live, 3)?.immediate().get_value() as u32;
            let comment = match kind {
                465 => "SBFIZ operation",
                466 => "UBFIZ operation",
                467 => "SBFX operation",
                468 => "UBFX operation",
                469 => "BFI operation",
                _ => "BFXIL operation",
            };
            let end = lsb.wrapping_add(field);
            if end > width {
                let handler = match kind {
                    465 => "sbfiz",
                    466 => "ubfiz",
                    467 => "sbfx",
                    468 => "ubfx",
                    469 => "bfi",
                    _ => "bfxil",
                };
                return Err(format!(
                    "AArch64Semantics::{handler}_s(): Invalid lsb and width."
                ));
            }
            // Native field immediates are metadata, so only registers produce read effects.
            let source = self.input_at(live, 1)?;
            let node = match kind {
                469 | 470 => {
                    let old = self.input_at(live, 0)?;
                    if kind == 470 {
                        let field =
                            AstContext::extract(&self.ast, end.wrapping_sub(1), lsb, &source)?;
                        if field.bitvector_size() < width {
                            let high = AstContext::extract(
                                &self.ast,
                                width - 1,
                                field.bitvector_size(),
                                &old,
                            )?;
                            AstContext::concat_many(&self.ast, &[high, field])?
                        } else {
                            field
                        }
                    } else {
                        let mut chunks = Vec::with_capacity(3);
                        if end < width {
                            chunks.push(AstContext::extract(&self.ast, width - 1, end, &old)?);
                        }
                        chunks.push(AstContext::extract(
                            &self.ast,
                            field.wrapping_sub(1),
                            0,
                            &source,
                        )?);
                        // Native unsigned subtraction reaches the AST diagnostic for prepared lsb=0.
                        chunks.push(AstContext::extract(
                            &self.ast,
                            lsb.wrapping_sub(1),
                            0,
                            &old,
                        )?);
                        AstContext::concat_many(&self.ast, &chunks)?
                    }
                }
                467 | 468 => {
                    let extracted =
                        AstContext::extract(&self.ast, end.wrapping_sub(1), lsb, &source)?;
                    if kind == 467 {
                        AstContext::sx(&self.ast, width - field, &extracted)?
                    } else {
                        AstContext::zx(&self.ast, width - field, &extracted)?
                    }
                }
                465 => {
                    let mut node =
                        AstContext::extract(&self.ast, field.wrapping_sub(1), 0, &source)?;
                    if end < width {
                        node = AstContext::sx(&self.ast, width - end, &node)?;
                    }
                    if lsb != 0 {
                        node = AstContext::concat_many(
                            &self.ast,
                            &[node, AstContext::bitvector(&self.ast, 0u32.into(), lsb)?],
                        )?;
                    }
                    node
                }
                _ => {
                    let mut chunks = Vec::with_capacity(3);
                    if end < width {
                        chunks.push(AstContext::bitvector(&self.ast, 0u32.into(), width - end)?);
                    }
                    chunks.push(AstContext::extract(
                        &self.ast,
                        field.wrapping_sub(1),
                        0,
                        &source,
                    )?);
                    if lsb != 0 {
                        chunks.push(AstContext::bitvector(&self.ast, 0u32.into(), lsb)?);
                    }
                    AstContext::concat_many(&self.ast, &chunks)?
                }
            };
            (node, comment)
        } else {
            let source = self.input_at(live, 1)?;
            let (bits, signed, comment) = match kind {
                479 => (8, true, "SXTB operation"),
                480 => (16, true, "SXTH operation"),
                481 => (32, true, "SXTW operation"),
                483 => (8, false, "UXTB operation"),
                485 => (32, false, "UXTW operation"),
                _ => (16, false, "UXTH operation"),
            };
            let extracted = AstContext::extract(&self.ast, bits - 1, 0, &source)?;
            let node = if signed {
                AstContext::sx(&self.ast, width - bits, &extracted)?
            } else {
                AstContext::zx(&self.ast, width - bits, &extracted)?
            };
            (node, comment)
        };
        let expression = self.expression_live(live, &node, &dst, comment)?;
        let source = Self::operand_live(live, 1)?;
        // Publication callbacks can change source/destination taint before native propagation.
        expression.set_tainted(self.transfer_taint(
            &dst,
            &source,
            matches!(kind, 17 | 469 | 470),
        )?);
        Ok(())
    }
}
