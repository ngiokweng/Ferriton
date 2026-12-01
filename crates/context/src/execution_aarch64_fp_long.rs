//! FP16-to-FP32 fused multiply-accumulate forms for fixed SIMD.

use super::*;

/// Resolve implemented widening floating-point instruction families.
pub(super) fn name(kind: u32) -> Option<&'static str> {
    ferriton_aarch64_core::aarch64_instructions()
        .iter()
        .find(|i| i.id == kind)
        .map(|i| i.mnemonic)
        .filter(|name| matches!(*name, "fmlal" | "fmlal2" | "fmlsl" | "fmlsl2"))
}

impl ArmContext {
    /// Validate FP16 source lists and FP32 destination arrangements.
    pub(super) fn validate_aarch64_fp_long_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        _kind: u32,
    ) -> Result<(), String> {
        let valid = live.edit(|i| {
            let ops = i.operands();
            if ops.len() != 3
                || ops.iter().any(|o| {
                    o.kind() != OperandType::Register
                        || o.bit_size() != 128
                        || o.register().properties().get_shift_type() != 0
                        || o.register().properties().get_extend_type() != 0
                })
            {
                return false;
            }
            let dst = ops[0].register().properties();
            let a = ops[1].register().properties();
            let b = ops[2].register().properties();
            let src_shape = match dst.get_vas_type() {
                9 => 6,
                10 => 7,
                _ => return false,
            };
            dst.get_vector_index() == -1
                && a.get_vector_index() == -1
                && a.get_vas_type() == src_shape
                && if b.get_vector_index() == -1 {
                    b.get_vas_type() == src_shape
                } else {
                    b.get_vas_type() == 8 && b.get_vector_index() < 8
                }
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    /// Accumulate FP16 products with one FP32 rounding and symbolic FPSR updates.
    pub(super) fn aarch64_fp_long_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        self.validate_aarch64_fp_long_operands(live, kind)?;
        let name = name(kind).ok_or(OPERANDS)?;
        let ops = live.edit(|i| i.operands().to_vec())?;
        let lanes = if ops[0].register().properties().get_vas_type() == 9 {
            4
        } else {
            2
        };
        let mut values = Vec::new();
        let mut tainted = false;
        for op in &ops {
            let mut source = op.clone();
            source.register_mut().properties_mut().set_vector_index(-1);
            values.push(self.input_live(live, &mut source)?);
            tainted |= self.state()?.taint.is_tainted(op);
        }
        let control = self.register("fpcr")?;
        let fpcr = self.input_live(live, &mut OperandWrapper::from_register(&control))?;
        tainted |= self.state()?.taint.is_register_tainted(&control);
        let index = u32::try_from(ops[2].register().properties().get_vector_index()).ok();
        let offset = if name.ends_with('2') { 4 } else { 0 };
        let mut flags = AstContext::bitvector(&self.ast, 0u32.into(), 32)?;
        let mut output = Vec::new();
        let lane = |v: &NodeHandle, i: u32, bits: u32| {
            AstContext::extract(&self.ast, (i + 1) * bits - 1, i * bits, v)
        };
        for e in 0..lanes {
            let a = lane(&values[1], offset + e, 16)?;
            let a = if name.starts_with("fmlsl") {
                self.fp_negate_controlled(&a, &fpcr)?
            } else {
                a
            };
            let r = self.fp_half_fma(
                &a,
                &lane(&values[2], index.unwrap_or(offset + e), 16)?,
                &lane(&values[0], e, 32)?,
                &fpcr,
            )?;
            output.push(r.value);
            flags = AstContext::binary(&self.ast, BinaryOp::Or, &flags, &r.exceptions)?;
        }
        output.reverse();
        let value = AstContext::concat_many(&self.ast, &output)?;
        let parent = self.parent_register(ops[0].register())?;
        let value = AstContext::zx(&self.ast, parent.get_bit_size() - lanes * 32, &value)?;
        let expression = self.create_register_expression_live(
            live,
            &value,
            &parent,
            "Widening floating-point FMA".into(),
        )?;
        expression.set_tainted(self.set_register_taint(&parent, tainted)?);
        self.fp_exceptions_live(live, &flags, tainted)
    }
}
