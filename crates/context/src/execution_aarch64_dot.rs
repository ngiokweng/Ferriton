//! Integer dot products and matrix multiply-add, shared by SIMD and SVE.

use super::*;

/// Resolve implemented dot-product and integer matrix instruction identities.
pub(super) fn name(kind: u32) -> Option<&'static str> {
    ferriton_aarch64_core::aarch64_instructions()
        .iter()
        .find(|instruction| instruction.id == kind)
        .map(|instruction| instruction.mnemonic)
        .filter(|name| supports_name(name))
}

/// Match integer dot-product and matrix mnemonics shared with SVE.
pub(super) fn supports_name(name: &str) -> bool {
    matches!(
        name,
        "sdot" | "udot" | "usdot" | "sudot" | "smmla" | "ummla" | "usmmla"
    )
}

pub(super) struct DotSpec<'a> {
    pub name: &'a str,
    pub bits: u32,
    pub vector_bits: u32,
    pub index: Option<u32>,
}

impl ArmContext {
    /// Check fixed vector arrangements before reading or publishing any state.
    pub(super) fn validate_aarch64_dot_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let name = name(kind).ok_or(OPERANDS)?;
        let valid = live.edit(|instruction| {
            let ops = instruction.operands();
            if ops.len() != 3
                || ops.iter().any(|op| {
                    op.kind() != OperandType::Register
                        || op.bit_size() != 128
                        || op.register().properties().get_shift_type() != 0
                        || op.register().properties().get_extend_type() != 0
                })
            {
                return false;
            }
            let dst = ops[0].register().properties();
            let a = ops[1].register().properties();
            let b = ops[2].register().properties();
            let bytes = match dst.get_vas_type() {
                9 => 16,
                10 => 8,
                _ => return false,
            };
            if dst.get_vector_index() != -1
                || a.get_vector_index() != -1
                || a.get_vas_type() != if bytes == 16 { 1 } else { 2 }
            {
                return false;
            }
            if name.ends_with("mmla") {
                bytes == 16 && b.get_vas_type() == 1 && b.get_vector_index() == -1
            } else if b.get_vector_index() >= 0 {
                b.get_vas_type() == 3 && b.get_vector_index() < 4
            } else {
                name != "sudot" && b.get_vas_type() == a.get_vas_type()
            }
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    /// Accumulate integer products without concretizing lanes or discarding taint.
    pub(super) fn aarch64_dot_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        self.validate_aarch64_dot_operands(live, kind)?;
        let ops = live.edit(|instruction| instruction.operands().to_vec())?;
        let mut values = Vec::new();
        let mut tainted = false;
        for op in &ops {
            let mut source = op.clone();
            source.register_mut().properties_mut().set_vector_index(-1);
            values.push(self.input_live(live, &mut source)?);
            tainted |= self.state()?.taint.is_tainted(op);
        }
        let properties = ops[0].register().properties();
        let result = self.integer_dot_vector(
            &values[0],
            &values[1],
            &values[2],
            &DotSpec {
                name: name(kind).ok_or(OPERANDS)?,
                bits: 32,
                vector_bits: properties.get_vas_size() * 8,
                index: u32::try_from(ops[2].register().properties().get_vector_index()).ok(),
            },
        )?;
        let parent = self.parent_register(ops[0].register())?;
        let result = AstContext::zx(
            &self.ast,
            parent.get_bit_size() - result.bitvector_size(),
            &result,
        )?;
        let expression = self.create_register_expression_live(
            live,
            &result,
            &parent,
            "Integer dot product".into(),
        )?;
        expression.set_tainted(self.set_register_taint(&parent, tainted)?);
        Ok(())
    }

    /// Build dot or matrix products with encoded signedness and per-segment indexing.
    pub(super) fn integer_dot_vector(
        &self,
        acc: &NodeHandle,
        a: &NodeHandle,
        b: &NodeHandle,
        spec: &DotSpec<'_>,
    ) -> Result<NodeHandle, String> {
        let signed_a = matches!(spec.name, "sdot" | "sudot" | "smmla");
        let signed_b = matches!(spec.name, "sdot" | "usdot" | "smmla" | "usmmla");
        let matrix = spec.name.ends_with("mmla");
        let bits = spec.bits;
        let element_bits = if matrix { 8 } else { bits / 4 };
        let lane = |value: &NodeHandle, index: u32, width: u32| {
            AstContext::extract(&self.ast, (index + 1) * width - 1, index * width, value)
        };
        let extend = |value: &NodeHandle, signed: bool| {
            if signed {
                AstContext::sx(&self.ast, bits - element_bits, value)
            } else {
                AstContext::zx(&self.ast, bits - element_bits, value)
            }
        };
        let mut output = Vec::new();
        for e in 0..spec.vector_bits / bits {
            let mut sum = lane(acc, e, bits)?;
            let segment = e / (128 / bits);
            for k in 0..if matrix { 8 } else { 4 } {
                let (ai, bi) = if matrix {
                    (
                        segment * 16 + (e % 4 / 2) * 8 + k,
                        segment * 16 + (e % 2) * 8 + k,
                    )
                } else {
                    let selected = spec.index.map_or(e, |index| segment * (128 / bits) + index);
                    (e * 4 + k, selected * 4 + k)
                };
                let product = AstContext::binary(
                    &self.ast,
                    BinaryOp::Mul,
                    &extend(&lane(a, ai, element_bits)?, signed_a)?,
                    &extend(&lane(b, bi, element_bits)?, signed_b)?,
                )?;
                sum = AstContext::binary(&self.ast, BinaryOp::Add, &sum, &product)?;
            }
            output.push(sum);
        }
        output.reverse();
        AstContext::concat_many(&self.ast, &output)
    }
}
