//! SIMD lane arithmetic, structure memory access and symbolic/taint publication.

use super::*;

/// Select dedicated SIMD handlers and vector forms of already ported scalar handlers.
pub(super) fn handles(live: &mut LiveInstruction<'_>, kind: u32) -> Result<bool, String> {
    if matches!(kind, 124 | 155..=158 | 205 | 244 | 415 | 449) {
        return Ok(true);
    }
    if !matches!(
        kind,
        6 | 14
            | 18
            | 39
            | 40
            | 50
            | 71
            | 212
            | 214
            | 216
            | 217
            | 240
            | 242
            | 243
            | 302
            | 375
            | 419
            | 472
    ) {
        return Ok(false);
    }
    live.edit(|i| {
        i.operands().iter().any(|op| {
            op.kind() == OperandType::Register
                && matches!(
                    op.register().get_name().as_bytes(),
                    [b'v' | b'q' | b'd' | b's' | b'h' | b'b', b'0'..=b'9', ..]
                )
        })
    })
}

fn arrangement(vas: u32) -> Option<(u32, u32)> {
    match vas {
        1 => Some((16, 1)),
        2 => Some((8, 1)),
        5 => Some((8, 2)),
        6 => Some((4, 2)),
        9 => Some((4, 4)),
        10 => Some((2, 4)),
        12 => Some((2, 8)),
        13 => Some((1, 8)),
        _ => None,
    }
}

impl ArmContext {
    /// Reject malformed prepared shapes before common IR clears prior effects.
    pub(super) fn validate_simd_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let valid = live.edit(|i| {
            let ops = i.operands();
            let reg = |n: usize| {
                ops.get(n).is_some_and(|o| {
                    o.kind() == OperandType::Register
                        && matches!(o.bit_size(), 8 | 16 | 32 | 64 | 128)
                })
            };
            if matches!(kind, 155..=158) {
                let count = if kind <= 156 { 3 } else { 4 };
                return (ops.len() == count + 1 || ops.len() == count + 2)
                    && (0..count).all(|n| reg(n) && ops[n].bit_size() == 128)
                    && ops[count].kind() == OperandType::Memory
                    && (ops.len() == count + 1 || reg(count + 1));
            }
            let binary = matches!(kind, 6 | 14 | 18 | 71 | 212 | 216 | 217 | 302 | 375 | 419);
            reg(0)
                && ops.len() == if binary { 3 } else { 2 }
                && ops.iter().skip(1).all(|o| match o.kind() {
                    OperandType::Register => matches!(o.bit_size(), 8 | 16 | 32 | 64 | 128),
                    OperandType::Immediate => matches!(kind, 124 | 205),
                    OperandType::Memory => false,
                })
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    /// Execute native SIMD behavior; return whether ordinary fallthrough PC is required.
    pub(super) fn simd_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<bool, String> {
        match kind {
            155..=158 => self.structure_load_live(live, kind)?,
            6 | 212 | 214 | 302 | 375 | 419 => self.simd_arithmetic_live(live, kind)?,
            50 => self.move_live(live, kind)?,
            39 | 240 | 243 | 472 => self.bitops_live(live, kind)?,
            40 | 242 | 244 => {
                self.input_at(live, 1)?;
                let name = match kind {
                    40 => "clz",
                    242 => "rev16",
                    _ => "rev",
                };
                return Err(format!(
                    "AArch64Semantics::{name}_s(): Invalid operand size."
                ));
            }
            14 | 18 | 71 | 216 | 217 => {
                let dst = Self::operand_live(live, 0)?;
                let left = self.input_at(live, 1)?;
                let mut right = self.input_at(live, 2)?;
                if matches!(kind, 18 | 216) {
                    right = AstContext::unary(&self.ast, UnaryOp::Not, &right)?;
                }
                let (operation, comment) = match kind {
                    14 => (BinaryOp::And, "AND(S) operation"),
                    18 => (BinaryOp::And, "BIC(S) operation"),
                    71 => (BinaryOp::Xor, "EOR operation"),
                    216 => (BinaryOp::Or, "ORN operation"),
                    _ => (BinaryOp::Or, "ORR operation"),
                };
                let mut node = AstContext::binary(&self.ast, operation, &left, &right)?;
                if dst.register().properties().get_vas_size() == 8 {
                    node = AstContext::extract(&self.ast, 63, 0, &node)?;
                }
                let expression = self.expression_live(live, &node, &dst, comment)?;
                let taint = self
                    .state()?
                    .taint
                    .is_tainted(&Self::operand_live(live, 1)?)
                    | self
                        .state()?
                        .taint
                        .is_tainted(&Self::operand_live(live, 2)?);
                expression.set_tainted(self.set_register_taint(dst.register(), taint)?);
            }
            _ => {
                let dst = Self::operand_live(live, 0)?;
                let mut src = Self::operand_live(live, 1)?;
                let (node, comment) = if kind == 415 {
                    // UMOV deliberately uses the overload that does not link a read effect.
                    let bits = src.register().properties().get_vas_size() * 8;
                    let extra = dst.bit_size().checked_sub(bits).ok_or(OPERANDS)?;
                    let source = self.operand_ast(&mut src)?;
                    (AstContext::zx(&self.ast, extra, &source)?, "")
                } else if kind == 449 {
                    let bits = match src.register().properties().get_vas_type() {
                        5 => 8,
                        9 => 16,
                        12 => 32,
                        _ => {
                            self.state_mut()?.aarch64_fault = ExecutionFault::UndefinedInstruction;
                            return Ok(false);
                        }
                    };
                    let source = self.input_at(live, 1)?;
                    let mut node = AstContext::extract(&self.ast, bits - 1, 0, &source)?;
                    for low in (bits * 2..128).step_by((bits * 2) as usize) {
                        let part = AstContext::extract(&self.ast, low + bits - 1, low, &source)?;
                        node = AstContext::concat_many(&self.ast, &[part, node])?;
                    }
                    (AstContext::zx(&self.ast, 64, &node)?, "XTN operation")
                } else {
                    let source = self.input_at(live, 1)?;
                    if kind == 205 {
                        let (lanes, bytes) =
                            arrangement(dst.register().properties().get_vas_type())
                                .ok_or("AArch64Semantics::movi_s(): Invalid VAS encoding.")?;
                        let parts = (0..lanes)
                            .map(|_| AstContext::extract(&self.ast, bytes * 8 - 1, 0, &source))
                            .collect::<Result<Vec<_>, _>>()?;
                        (
                            AstContext::concat_many(&self.ast, &parts)?,
                            "MOVI operation",
                        )
                    } else {
                        (source, "FMOV operation")
                    }
                };
                let expression = self.expression_live(live, &node, &dst, comment)?;
                expression.set_tainted(self.transfer_taint(&dst, &src, false)?);
            }
        }
        Ok(true)
    }

    fn simd_arithmetic_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let destination = Self::operand_live(live, 0)?;
        let vas = destination.register().properties().get_vas_type();
        let (lanes, bits) = if vas == 0 {
            (1, destination.bit_size())
        } else {
            let (lanes, bytes) = arrangement(vas).ok_or(OPERANDS)?;
            (lanes, bytes * 8)
        };
        let widening = matches!(kind, 302 | 419);
        let source_bits = if widening { bits / 2 } else { bits };
        let left = self.input_at(live, 1)?;
        let right = if kind == 214 {
            None
        } else {
            Some(self.input_at(live, 2)?)
        };
        let indexed = if right.is_some() {
            Self::operand_live(live, 2)?
                .register()
                .properties()
                .get_vector_index()
                != -1
        } else {
            false
        };
        let mut parts = Vec::with_capacity(lanes as usize);
        for lane in (0..lanes).rev() {
            // Separate bitvectors keep carries and signed extension inside each element.
            let low = lane * source_bits;
            let mut a = AstContext::extract(&self.ast, low + source_bits - 1, low, &left)?;
            let mut b = right
                .as_ref()
                .map(|node| {
                    let low = if indexed { 0 } else { low };
                    AstContext::extract(&self.ast, low + source_bits - 1, low, node)
                })
                .transpose()?;
            if widening {
                let extend = if kind == 302 {
                    AstContext::sx
                } else {
                    AstContext::zx
                };
                a = extend(&self.ast, source_bits, &a)?;
                b = Some(extend(&self.ast, source_bits, b.as_ref().ok_or(OPERANDS)?)?);
            }
            let node = if kind == 214 {
                AstContext::unary(&self.ast, UnaryOp::Neg, &a)?
            } else {
                let operation = match kind {
                    6 => BinaryOp::Add,
                    375 => BinaryOp::Sub,
                    _ => BinaryOp::Mul,
                };
                AstContext::binary(&self.ast, operation, &a, b.as_ref().ok_or(OPERANDS)?)?
            };
            parts.push(node);
        }
        let node = AstContext::concat_many(&self.ast, &parts)?;
        // A 64-bit arrangement replaces the whole vector and clears its upper half.
        let extra = destination
            .bit_size()
            .checked_sub(lanes * bits)
            .ok_or(OPERANDS)?;
        let node = AstContext::zx(&self.ast, extra, &node)?;
        let comment = match kind {
            6 => "ADD operation",
            214 => "NEG operation",
            375 => "SUB operation",
            302 => "SMULL operation",
            419 => "UMULL operation",
            _ => "MUL operation",
        };
        let expression = self.expression_live(live, &node, &destination, comment)?;
        let mut tainted = self
            .state()?
            .taint
            .is_tainted(&Self::operand_live(live, 1)?);
        if right.is_some() {
            tainted |= self
                .state()?
                .taint
                .is_tainted(&Self::operand_live(live, 2)?);
        }
        expression.set_tainted(self.set_register_taint(destination.register(), tainted)?);
        Ok(())
    }

    fn structure_load_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let count = if kind <= 156 { 3 } else { 4 };
        let replicate = matches!(kind, 155 | 158);
        let name = match kind {
            155 => "LD3R",
            156 => "LD3",
            157 => "LD4",
            _ => "LD4R",
        };
        let dst = Self::operand_live(live, 0)?;
        let vas = dst.register().properties().get_vas_type();
        // A lane selector on LD3/LD4 is rejected even when its VAS is otherwise supported.
        let shape = arrangement(vas).filter(|_| {
            replicate || (vas != 13 && dst.register().properties().get_vector_index() == -1)
        });
        let (lanes, bytes) = shape.ok_or_else(|| {
            format!(
                "AArch64Semantics::{}_s(): Invalid VAS encoding.",
                name.to_lowercase()
            )
        })?;
        let source = Self::operand_live(live, count)?;
        let memory = source.memory();
        let mut parts = vec![Vec::with_capacity(lanes as usize); count];
        let mut taints = vec![false; count];
        for lane in 0..lanes {
            let mut accesses = Vec::with_capacity(count);
            for (index, values) in parts.iter_mut().enumerate() {
                let offset = (if replicate {
                    0
                } else {
                    lane as u64 * count as u64
                }) + index as u64;
                let access = MemoryAccess::new(
                    memory.address().wrapping_add(offset * u64::from(bytes)),
                    bytes,
                )?;
                let mut operand = OperandWrapper::from_memory(&access);
                values.push(self.input_live(live, &mut operand)?);
                accesses.push(access);
            }
            // All channels are read before sampling any channel's taint for this lane.
            for (taint, access) in taints.iter_mut().zip(accesses) {
                *taint |= self.state()?.taint.is_memory_tainted(&access);
            }
        }
        let mut nodes = Vec::with_capacity(count);
        for values in &mut parts {
            values.reverse();
            nodes.push(AstContext::concat_many(&self.ast, values)?);
        }
        let mut expressions = Vec::with_capacity(count);
        for (index, node) in nodes.iter().enumerate() {
            let destination = Self::operand_live(live, index)?;
            expressions.push(self.expression_live(
                live,
                node,
                &destination,
                &format!("{name} operation - LOAD access"),
            )?);
        }
        for (index, (expression, taint)) in expressions.iter().zip(taints).enumerate() {
            let destination = Self::operand_live(live, index)?;
            expression.set_tainted(self.set_register_taint(destination.register(), taint)?);
        }
        let explicit = live.edit(|i| i.operands().len() == count + 2)?;
        if explicit || live.edit(|i| i.is_write_back())? {
            let base = memory.base();
            let mut base_operand = OperandWrapper::from_register(base);
            let base_node = self.input_live(live, &mut base_operand)?;
            let offset = if explicit {
                self.input_at(live, count + 1)?
            } else {
                let stride = count as u32 * bytes * if replicate { 1 } else { lanes };
                AstContext::bitvector(&self.ast, stride.into(), base.get_bit_size())?
            };
            let node = AstContext::binary(&self.ast, BinaryOp::Add, &base_node, &offset)?;
            let expression = self.create_register_expression_live(
                live,
                &node,
                base,
                format!("{name} operation - Post Index"),
            )?;
            expression.set_tainted(
                self.state()?.taint.is_register_tainted(base)
                    | (explicit
                        && self
                            .state()?
                            .taint
                            .is_tainted(&Self::operand_live(live, count + 1)?)),
            );
        }
        Ok(())
    }
}
