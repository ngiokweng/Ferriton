//! Complex floating-point vector operations with symbolic rotations and FP controls.

use super::*;
use fp_arithmetic::{FpBinaryOp, FpFormat, FpResult};

/// Resolve the fixed SIMD complex floating-point instruction families.
pub(super) fn name(kind: u32) -> Option<&'static str> {
    ferriton_aarch64_core::aarch64_instructions()
        .iter()
        .find(|i| i.id == kind)
        .map(|i| i.mnemonic)
        .filter(|name| matches!(*name, "fcadd" | "fcmla"))
}

pub(super) struct ComplexSpec {
    pub multiply: bool,
    pub rotation: u32,
    pub bits: u32,
    pub vector_bits: u32,
    pub index: Option<u32>,
}

fn shape(op: &OperandWrapper) -> Option<(u32, u32)> {
    if op.kind() != OperandType::Register || op.bit_size() != 128 {
        return None;
    }
    let p = op.register().properties();
    if p.get_vector_index() != -1 || p.get_shift_type() != 0 || p.get_extend_type() != 0 {
        return None;
    }
    match p.get_vas_type() {
        5 => Some((128, 16)),
        6 => Some((64, 16)),
        9 => Some((128, 32)),
        10 => Some((64, 32)),
        12 => Some((128, 64)),
        _ => None,
    }
}

impl ArmContext {
    /// Reject invalid rotations and arrangements before execution callbacks.
    pub(super) fn validate_aarch64_complex_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let name = name(kind).ok_or(OPERANDS)?;
        let valid = live.edit(|i| {
            let ops = i.operands();
            if ops.len() != 4 || ops[3].kind() != OperandType::Immediate {
                return false;
            }
            let Some((width, bits)) = shape(&ops[0]) else {
                return false;
            };
            let rotation = ops[3].immediate().get_value();
            if shape(&ops[1]) != Some((width, bits))
                || !matches!(rotation, 0 | 90 | 180 | 270)
                || (name == "fcadd" && !matches!(rotation, 90 | 270))
            {
                return false;
            }
            if shape(&ops[2]) == Some((width, bits)) {
                return true;
            }
            let b = &ops[2];
            let p = b.register().properties();
            name == "fcmla"
                && b.kind() == OperandType::Register
                && b.bit_size() == 128
                && matches!(bits, 16 | 32)
                && (bits != 32 || width == 128)
                && p.get_shift_type() == 0
                && p.get_extend_type() == 0
                && p.get_vas_size() * 8 == bits
                && (0..(width / (bits * 2)) as i32).contains(&p.get_vector_index())
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    /// Publish fixed SIMD complex results and cumulative FP exception expressions.
    pub(super) fn aarch64_complex_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        self.validate_aarch64_complex_operands(live, kind)?;
        let ops = live.edit(|i| i.operands().to_vec())?;
        let multiply = name(kind) == Some("fcmla");
        let (width, bits) = shape(&ops[0]).ok_or(OPERANDS)?;
        let zero = AstContext::bitvector(&self.ast, 0u32.into(), width)?;
        let mut read = |op: &OperandWrapper| {
            let mut source = op.clone();
            source.register_mut().properties_mut().set_vector_index(-1);
            self.input_live(live, &mut source)
        };
        let old = if multiply { read(&ops[0])? } else { zero };
        let a = read(&ops[1])?;
        let b = read(&ops[2])?;
        let control = self.register("fpcr")?;
        let fpcr = self.input_live(live, &mut OperandWrapper::from_register(&control))?;
        let tainted = ops.iter().take(3).enumerate().any(|(i, op)| {
            (i != 0 || multiply) && self.state().is_ok_and(|s| s.taint.is_tainted(op))
        }) || self.state()?.taint.is_register_tainted(&control);
        let result = self.fp_complex_vector(
            &old,
            &a,
            &b,
            &fpcr,
            &ComplexSpec {
                multiply,
                rotation: ops[3].immediate().get_value() as u32,
                bits,
                vector_bits: width,
                index: u32::try_from(ops[2].register().properties().get_vector_index()).ok(),
            },
            None,
        )?;
        let parent = self.parent_register(ops[0].register())?;
        let value = AstContext::zx(&self.ast, parent.get_bit_size() - width, &result.value)?;
        let expression = self.create_register_expression_live(
            live,
            &value,
            &parent,
            "Complex floating-point operation".into(),
        )?;
        expression.set_tainted(self.set_register_taint(&parent, tainted)?);
        self.fp_exceptions_live(live, &result.exceptions, tainted)
    }

    /// Implement FPNeg's NaN-sign rule when alternative handling is enabled.
    pub(super) fn fp_negate_controlled(
        &self,
        value: &NodeHandle,
        fpcr: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        self.fp_sign_controlled(value, false, fpcr)
    }

    /// Build real and imaginary lanes independently, including predicate-masked exceptions.
    pub(super) fn fp_complex_vector(
        &self,
        old: &NodeHandle,
        a: &NodeHandle,
        b: &NodeHandle,
        fpcr: &NodeHandle,
        spec: &ComplexSpec,
        mask: Option<&NodeHandle>,
    ) -> Result<FpResult, String> {
        let bits = spec.bits;
        let format = match bits {
            16 => FpFormat::Half,
            32 => FpFormat::Single,
            64 => FpFormat::Double,
            _ => return Err(OPERANDS.into()),
        };
        let lane = |v: &NodeHandle, i: u32| {
            AstContext::extract(&self.ast, (i + 1) * bits - 1, i * bits, v)
        };
        let zero = AstContext::bitvector(&self.ast, 0u32.into(), 32)?;
        let mut flags = zero.clone();
        let mut output = Vec::new();
        for e in 0..spec.vector_bits / bits {
            let pair = e / 2;
            let side = e % 2;
            let selected = spec.index.map_or(pair, |index| {
                pair / (128 / (bits * 2)) * (128 / (bits * 2)) + index
            });
            let sel = (spec.rotation / 90) % 2;
            let (ai, bi, negate) = if spec.multiply {
                (
                    pair * 2 + sel,
                    selected * 2 + if side == 0 { sel } else { 1 - sel },
                    if side == 0 {
                        matches!(spec.rotation, 90 | 180)
                    } else {
                        matches!(spec.rotation, 180 | 270)
                    },
                )
            } else {
                (
                    e,
                    pair * 2 + 1 - side,
                    if side == 0 {
                        spec.rotation == 90
                    } else {
                        spec.rotation == 270
                    },
                )
            };
            let left = lane(a, ai)?;
            let right = lane(b, bi)?;
            let right = if negate {
                self.fp_negate_controlled(&right, fpcr)?
            } else {
                right
            };
            let previous = lane(old, e)?;
            let mut result = if spec.multiply {
                self.fp_fma(&left, &right, &previous, format, fpcr)?
            } else {
                self.fp_binary(FpBinaryOp::Add, &left, &right, format, fpcr)?
            };
            if let Some(mask) = mask {
                let bit = AstContext::extract(&self.ast, e * (bits / 8), e * (bits / 8), mask)?;
                let active = AstContext::equal(
                    &self.ast,
                    &bit,
                    &AstContext::bitvector(&self.ast, 1u32.into(), 1)?,
                )?;
                result.value = AstContext::ite(&self.ast, &active, &result.value, &previous)?;
                result.exceptions = AstContext::ite(&self.ast, &active, &result.exceptions, &zero)?;
            }
            flags = AstContext::binary(&self.ast, BinaryOp::Or, &flags, &result.exceptions)?;
            output.push(result.value);
        }
        output.reverse();
        Ok(FpResult {
            value: AstContext::concat_many(&self.ast, &output)?,
            exceptions: flags,
        })
    }
}
