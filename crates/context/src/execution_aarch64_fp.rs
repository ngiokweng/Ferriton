//! Scalar and Advanced SIMD floating-point execution with symbolic IEEE encodings.

use super::*;
use fp_arithmetic::{FpBinaryOp, FpFormat, FpResult};

#[path = "execution_aarch64_fp_merge.rs"]
mod merge;

/// Identify floating-point families whose operand forms this dispatcher implements.
pub(super) fn supports(kind: u32) -> bool {
    matches!(kind, 75..=123 | 125..=145 | 266 | 400) || extended_name(kind).is_some()
}

fn extended_name(kind: u32) -> Option<&'static str> {
    ferriton_aarch64_core::aarch64_instructions()
        .iter()
        .find(|i| i.id == kind)
        .map(|i| i.mnemonic)
        .filter(|n| {
            matches!(
                *n,
                "bfcvt"
                    | "bfcvtn"
                    | "bfcvtn2"
                    | "bfdot"
                    | "bfmmla"
                    | "bfmlalb"
                    | "bfmlalt"
                    | "frint32x"
                    | "frint32z"
                    | "frint64x"
                    | "frint64z"
                    | "fjcvtzs"
                    | "urecpe"
                    | "ursqrte"
            )
        })
}

fn shape(op: &OperandWrapper) -> Option<(u32, u32)> {
    if op.kind() != OperandType::Register {
        return None;
    }
    let p = op.register().properties();
    if p.get_shift_type() != 0 || p.get_extend_type() != 0 {
        return None;
    }
    if p.get_vector_index() >= 0 {
        let bits = p.get_vas_size() * 8;
        return (matches!(bits, 16 | 32 | 64)
            && (p.get_vector_index() as u32) < op.bit_size() / bits)
            .then_some((1, bits));
    }
    let value = match p.get_vas_type() {
        0 if matches!(
            op.register().get_name().as_bytes().first(),
            Some(b'h' | b's' | b'd')
        ) =>
        {
            (1, op.bit_size())
        }
        5 => (8, 16),
        6 => (4, 16),
        9 => (4, 32),
        10 => (2, 32),
        12 => (2, 64),
        _ => return None,
    };
    (matches!(value.1, 16 | 32 | 64) && value.0 * value.1 <= op.bit_size()).then_some(value)
}

fn format(bits: u32) -> Result<FpFormat, String> {
    match bits {
        16 => Ok(FpFormat::Half),
        32 => Ok(FpFormat::Single),
        64 => Ok(FpFormat::Double),
        _ => Err(OPERANDS.into()),
    }
}

fn fraction(bits: u32) -> u32 {
    match bits {
        16 => 10,
        32 => 23,
        _ => 52,
    }
}

fn pairwise(kind: u32) -> bool {
    matches!(kind, 80 | 112 | 114 | 118 | 120)
}

fn reduction(kind: u32) -> bool {
    matches!(kind, 113 | 115 | 119 | 121)
}

impl ArmContext {
    /// Validate arrangements before callbacks or publication of instruction effects.
    pub(super) fn validate_aarch64_fp_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        if let Some(name) = extended_name(kind) {
            return self.validate_fp_extended(live, name);
        }
        if matches!(kind, 91..=107 | 135..=141 | 266 | 400) {
            return self.validate_aarch64_fp_conversion(live, kind);
        }
        let valid = live.edit(|i| {
            let ops = i.operands();
            let first = ops.first().and_then(shape);
            let Some((lanes, bits)) = first else {
                return false;
            };
            let scalar = |op: &OperandWrapper| {
                shape(op) == Some((1, bits)) && op.register().properties().get_vector_index() == -1
            };
            let source = |n: usize| {
                ops.get(n).is_some_and(|op| {
                    shape(op) == first
                        || (shape(op) == Some((1, bits))
                            && op.register().properties().get_vector_index() >= 0)
                })
            };
            let zero = |op: &OperandWrapper| {
                op.kind() == OperandType::Immediate && op.immediate().get_value() == 0
            };
            if matches!(kind, 81 | 82) {
                return lanes == 1
                    && ops.len() == 3
                    && scalar(&ops[1])
                    && ops[2].kind() == OperandType::Immediate
                    && ops[2].immediate().get_value() < 16;
            }
            if matches!(kind, 88 | 89) {
                return lanes == 1 && ops.len() == 2 && (scalar(&ops[1]) || zero(&ops[1]));
            }
            if matches!(kind, 76 | 128 | 132 | 134 | 142 | 144) {
                return ops.len() == 2 && source(1);
            }
            if reduction(kind) {
                return lanes == 1
                    && ops.len() == 2
                    && ops[1].register().properties().get_vector_index() == -1
                    && shape(&ops[1]).is_some_and(|s| s.1 == bits && s.0 >= 4);
            }
            if pairwise(kind) && lanes == 1 {
                return ops.len() == 2 && shape(&ops[1]) == Some((2, bits));
            }
            if matches!(kind, 109 | 125 | 129 | 130) {
                return lanes == 1 && ops.len() == 4 && (1..4).all(source);
            }
            ops.len() == 3
                && source(1)
                && (source(2) || (matches!(kind, 83..=87) && zero(&ops[2])))
                && (!pairwise(kind) || (lanes >= 2 && shape(&ops[2]) == first))
                && (kind != 90 || lanes == 1)
                && ops[0].register().properties().get_vector_index() == -1
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    /// Execute each FP lane while retaining FPCR, exceptions and taint dependencies.
    pub(super) fn aarch64_fp_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        self.validate_aarch64_fp_operands(live, kind)?;
        if let Some(name) = extended_name(kind) {
            return self.fp_extended_live(live, name);
        }
        if matches!(kind, 91..=107 | 135..=141 | 266 | 400) {
            return self.aarch64_fp_conversion_live(live, kind);
        }
        let ops = live.edit(|i| i.operands().to_vec())?;
        let (lanes, bits) = shape(&ops[0]).ok_or(OPERANDS)?;
        let mut values = Vec::with_capacity(ops.len());
        let mut tainted = false;
        // Snapshot the input tuple before publishing any register or flag expression.
        for (index, op) in ops.iter().enumerate() {
            let read = index != 0 || matches!(kind, 81 | 82 | 88 | 89 | 122 | 123);
            if read {
                let mut op = op.clone();
                values.push(Some(self.input_live(live, &mut op)?));
                tainted |= self.state()?.taint.is_tainted(&op);
            } else {
                values.push(None);
            }
        }
        if kind == 90 {
            let condition = self
                .condition_predicate_live(live)?
                .unwrap_or(self.fp_constant(1, 1)?);
            let a = values[1].as_ref().ok_or(OPERANDS)?;
            let b = values[2].as_ref().ok_or(OPERANDS)?;
            let result = AstContext::ite(&self.ast, &condition, a, b)?;
            for flag in ["n", "z", "c", "v"] {
                tainted |= self
                    .state()?
                    .taint
                    .is_register_tainted(&self.register(flag)?);
            }
            return self.fp_publish(live, &ops[0], &result, tainted);
        }
        let fpcr_reg = self.register("fpcr")?;
        let fpcr = self.input_live(live, &mut OperandWrapper::from_register(&fpcr_reg))?;
        tainted |= self.state()?.taint.is_register_tainted(&fpcr_reg);
        if matches!(kind, 76 | 128) {
            let source = values[1].as_ref().ok_or(OPERANDS)?;
            let mut result = Vec::new();
            for lane in 0..lanes {
                let value = self.fp_lane(source, lane, bits)?;
                result.push(self.fp_sign_controlled(&value, kind == 76, &fpcr)?);
            }
            let result = self.fp_pack(result)?;
            return self.fp_publish_merging_live(live, &ops[0], &result, &ops[0], &fpcr, tainted);
        }
        let mut exceptions = self.fp_constant(0, 32)?;
        if matches!(kind, 81 | 82 | 88 | 89) {
            let a = values[0].as_ref().ok_or(OPERANDS)?;
            let b = values[1].as_ref().ok_or(OPERANDS)?;
            let b = self.fp_resize_zero(b, bits)?;
            let (eq, lt, unordered, flags) =
                self.fp_relation(a, &b, &fpcr, matches!(kind, 82 | 89))?;
            let mut nibble = AstContext::ite(
                &self.ast,
                &lt,
                &self.fp_constant(8, 4)?,
                &self.fp_constant(2, 4)?,
            )?;
            nibble = AstContext::ite(&self.ast, &eq, &self.fp_constant(6, 4)?, &nibble)?;
            nibble = AstContext::ite(&self.ast, &unordered, &self.fp_constant(3, 4)?, &nibble)?;
            exceptions = flags;
            if matches!(kind, 81 | 82) {
                let condition = self
                    .condition_predicate_live(live)?
                    .unwrap_or(self.fp_constant(1, 1)?);
                let fallback =
                    AstContext::extract(&self.ast, 3, 0, values[2].as_ref().ok_or(OPERANDS)?)?;
                nibble = AstContext::ite(&self.ast, &condition, &nibble, &fallback)?;
                exceptions = AstContext::ite(
                    &self.ast,
                    &condition,
                    &exceptions,
                    &self.fp_constant(0, 32)?,
                )?;
                for flag in ["n", "z", "c", "v"] {
                    tainted |= self
                        .state()?
                        .taint
                        .is_register_tainted(&self.register(flag)?);
                }
            }
            for (name, index) in [("n", 3), ("z", 2), ("c", 1), ("v", 0)] {
                let flag = self.register(name)?;
                let node = AstContext::extract(&self.ast, index, index, &nibble)?;
                let expression = self.create_register_expression_live(
                    live,
                    &node,
                    &flag,
                    "Floating-point comparison".into(),
                )?;
                expression.set_tainted(self.set_register_taint(&flag, tainted)?);
            }
            return self.fp_exceptions_live(live, &exceptions, tainted);
        }
        let source = values[1].as_ref().ok_or(OPERANDS)?;
        let mut output = Vec::new();
        if reduction(kind) {
            let count = shape(&ops[1]).ok_or(OPERANDS)?.0;
            let mut level = (0..count)
                .map(|lane| self.fp_lane(source, lane, bits))
                .collect::<Result<Vec<_>, _>>()?;
            while level.len() > 1 {
                let mut next = Vec::new();
                for pair in level.as_chunks::<2>().0 {
                    let result = self.fp_lane_operation(kind, &pair[0], &pair[1], None, &fpcr)?;
                    exceptions = AstContext::binary(
                        &self.ast,
                        BinaryOp::Or,
                        &exceptions,
                        &result.exceptions,
                    )?;
                    next.push(result.value);
                }
                level = next;
            }
            output = level;
        } else {
            for lane in 0..lanes {
                let (a, b) = if pairwise(kind) {
                    let (node, index) = if lanes == 1 {
                        (source, 0)
                    } else if lane < lanes / 2 {
                        (source, lane * 2)
                    } else {
                        (values[2].as_ref().ok_or(OPERANDS)?, (lane - lanes / 2) * 2)
                    };
                    (
                        self.fp_lane(node, index, bits)?,
                        self.fp_lane(node, index + 1, bits)?,
                    )
                } else {
                    let a = self.fp_lane(source, lane, bits)?;
                    let b = if let Some(value) = values.get(2).and_then(Option::as_ref) {
                        self.fp_lane(&self.fp_resize_zero(value, bits)?, lane, bits)?
                    } else {
                        self.fp_constant(0, bits)?
                    };
                    (a, b)
                };
                let addend = if matches!(kind, 122 | 123) {
                    Some(self.fp_lane(values[0].as_ref().ok_or(OPERANDS)?, lane, bits)?)
                } else if matches!(kind, 109 | 125 | 129 | 130) {
                    Some(self.fp_lane(values[3].as_ref().ok_or(OPERANDS)?, lane, bits)?)
                } else {
                    None
                };
                let result = self.fp_lane_operation(kind, &a, &b, addend.as_ref(), &fpcr)?;
                exceptions =
                    AstContext::binary(&self.ast, BinaryOp::Or, &exceptions, &result.exceptions)?;
                output.push(result.value);
            }
        }
        let value = self.fp_pack(output)?;
        let merge_source = if lanes != 1 || pairwise(kind) || reduction(kind) {
            None
        } else if matches!(kind, 109 | 125 | 129 | 130) {
            Some(&ops[3])
        } else if matches!(kind, 122 | 123 | 132 | 134 | 142 | 144) {
            Some(&ops[0])
        } else if matches!(kind, 77 | 78 | 83..=87) {
            ops.get(2).filter(|op| op.kind() == OperandType::Register)
        } else {
            Some(&ops[1])
        };
        if let Some(source) = merge_source {
            self.fp_publish_merging_live(live, &ops[0], &value, source, &fpcr, tainted)?;
        } else {
            self.fp_publish(live, &ops[0], &value, tainted)?;
        }
        self.fp_exceptions_live(live, &exceptions, tainted)
    }

    pub(super) fn fp_lane_operation(
        &self,
        kind: u32,
        a: &NodeHandle,
        b: &NodeHandle,
        c: Option<&NodeHandle>,
        fpcr: &NodeHandle,
    ) -> Result<FpResult, String> {
        let bits = a.bitvector_size();
        let fmt = format(bits)?;
        match kind {
            79 | 80 => self.fp_binary(FpBinaryOp::Add, a, b, fmt, fpcr),
            75 | 145 => {
                let mut result = self.fp_binary(FpBinaryOp::Sub, a, b, fmt, fpcr)?;
                if kind == 75 {
                    result.value = self.fp_sign_controlled(&result.value, true, fpcr)?;
                }
                Ok(result)
            }
            108 => self.fp_binary(FpBinaryOp::Div, a, b, fmt, fpcr),
            127 => self.fp_multiply_extended(a, b, fmt, fpcr),
            126 | 131 => {
                let mut result = self.fp_binary(FpBinaryOp::Mul, a, b, fmt, fpcr)?;
                if kind == 131 {
                    result.value = self.fp_sign_controlled(&result.value, false, fpcr)?;
                }
                Ok(result)
            }
            109 | 122 | 123 | 125 | 129 | 130 => {
                let n = if matches!(kind, 123 | 125 | 129) {
                    self.fp_sign_controlled(a, false, fpcr)?
                } else {
                    a.clone()
                };
                let c = c.ok_or(OPERANDS)?;
                let c = if matches!(kind, 129 | 130) {
                    self.fp_sign_controlled(c, false, fpcr)?
                } else {
                    c.clone()
                };
                self.fp_fma(&n, b, &c, fmt, fpcr)
            }
            133 => self.fp_reciprocal_step(a, b, fmt, fpcr, false),
            144 => self.fp_sqrt(a, fmt, fpcr),
            132 | 134 | 142 => self.fp_estimate(kind, a, fmt, fpcr),
            143 => self.fp_reciprocal_sqrt_step(a, b, fmt, fpcr),
            110..=121 => self.fp_minmax(
                a,
                b,
                fpcr,
                matches!(kind, 110..=115),
                matches!(kind,111..=113 | 117..=119),
            ),
            77 | 78 | 83..=87 => {
                let a = if matches!(kind, 77 | 78) {
                    self.fp_sign_controlled(a, true, fpcr)?
                } else {
                    a.clone()
                };
                let b = if matches!(kind, 77 | 78) {
                    self.fp_sign_controlled(b, true, fpcr)?
                } else {
                    b.clone()
                };
                let (eq, lt, unordered, exceptions) = self.fp_relation(&a, &b, fpcr, kind != 83)?;
                let predicate = match kind {
                    83 => eq,
                    86 => AstContext::lor(&self.ast, &lt, &eq)?,
                    87 => lt,
                    _ => {
                        let negative = if matches!(kind, 77 | 84) {
                            lt
                        } else {
                            AstContext::lor(&self.ast, &lt, &eq)?
                        };
                        AstContext::lnot(
                            &self.ast,
                            &AstContext::lor(&self.ast, &negative, &unordered)?,
                        )?
                    }
                };
                Ok(FpResult {
                    value: AstContext::ite(
                        &self.ast,
                        &predicate,
                        &AstContext::bitvector(
                            &self.ast,
                            (BigUint::from(1u8) << bits) - 1u8,
                            bits,
                        )?,
                        &self.fp_constant(0, bits)?,
                    )?,
                    exceptions,
                })
            }
            _ => Err(OPERANDS.into()),
        }
    }

    fn validate_fp_extended(
        &self,
        live: &mut LiveInstruction<'_>,
        name: &str,
    ) -> Result<(), String> {
        if matches!(name, "bfdot" | "bfmmla" | "bfmlalb" | "bfmlalt") {
            return self.validate_fp_bfloat_math(live, name);
        }
        let valid = live.edit(|i| {
            let ops = i.operands();
            if ops.len() != 2
                || ops.iter().any(|op| {
                    op.kind() != OperandType::Register
                        || op.register().properties().get_vector_index() != -1
                })
            {
                return false;
            }
            if name == "fjcvtzs" {
                return ops[0].register().get_name().starts_with('w')
                    && ops[0].bit_size() == 32
                    && ops[0].register().properties().get_vas_type() == 0
                    && shape(&ops[1]) == Some((1, 64));
            }
            let (Some(dst), Some(src)) = (shape(&ops[0]), shape(&ops[1])) else {
                return false;
            };
            match name {
                "bfcvt" => dst == (1, 16) && src == (1, 32),
                "bfcvtn" => dst == (4, 16) && src == (4, 32),
                "bfcvtn2" => dst == (8, 16) && src == (4, 32),
                "urecpe" | "ursqrte" => dst == src && matches!(dst, (2 | 4, 32)),
                _ => dst == src && matches!(dst.1, 32 | 64),
            }
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    fn fp_extended_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        name: &str,
    ) -> Result<(), String> {
        if matches!(name, "bfdot" | "bfmmla" | "bfmlalb" | "bfmlalt") {
            return self.fp_bfloat_math_live(live, name);
        }
        self.validate_fp_extended(live, name)?;
        let ops = live.edit(|i| i.operands().to_vec())?;
        let source = self.input_live(live, &mut ops[1].clone())?;
        let (lanes, bits) = shape(&ops[1]).ok_or(OPERANDS)?;
        if matches!(name, "urecpe" | "ursqrte") {
            let mut output = Vec::new();
            for lane in 0..lanes {
                output.push(self.unsigned_reciprocal_estimate(
                    &self.fp_lane(&source, lane, bits)?,
                    name == "ursqrte",
                )?);
            }
            let tainted = self.state()?.taint.is_tainted(&ops[1]);
            return self.fp_publish(live, &ops[0], &self.fp_pack(output)?, tainted);
        }
        let control = self.register("fpcr")?;
        let fpcr = self.input_live(live, &mut OperandWrapper::from_register(&control))?;
        let mut tainted = self.state()?.taint.is_tainted(&ops[1])
            || self.state()?.taint.is_register_tainted(&control);
        if name == "fjcvtzs" {
            let (result, z) = self.fp_to_integer_js(&source, &fpcr)?;
            self.fp_publish(live, &ops[0], &result.value, tainted)?;
            for name in ["n", "z", "c", "v"] {
                let flag = self.register(name)?;
                let value = if name == "z" {
                    z.clone()
                } else {
                    self.fp_constant(0, 1)?
                };
                let expression = self.create_register_expression_live(
                    live,
                    &value,
                    &flag,
                    "JavaScript conversion flags".into(),
                )?;
                expression.set_tainted(self.set_register_taint(&flag, name == "z" && tainted)?);
            }
            return self.fp_exceptions_live(live, &result.exceptions, tainted);
        }
        let old = if name == "bfcvtn2" {
            tainted |= self.state()?.taint.is_tainted(&ops[0]);
            Some(self.input_live(live, &mut ops[0].clone())?)
        } else {
            None
        };
        let mut result = Vec::new();
        let mut flags = self.fp_constant(0, 32)?;
        for lane in 0..lanes {
            let input = self.fp_lane(&source, lane, bits)?;
            let value = if name.starts_with("bfcvt") {
                self.fp_bfloat_convert(&input, &fpcr)?
            } else {
                let intbits = if name.starts_with("frint32") { 32 } else { 64 };
                let mut value =
                    self.fp_round_to_integral_n(&input, format(bits)?, intbits, 3, &fpcr)?;
                if name.ends_with('x') {
                    let mode = AstContext::extract(&self.ast, 23, 22, &fpcr)?;
                    for m in 0..3 {
                        let alternative =
                            self.fp_round_to_integral_n(&input, format(bits)?, intbits, m, &fpcr)?;
                        let selected =
                            AstContext::equal(&self.ast, &mode, &self.fp_constant(m as u64, 2)?)?;
                        value.value = AstContext::ite(
                            &self.ast,
                            &selected,
                            &alternative.value,
                            &value.value,
                        )?;
                        value.exceptions = AstContext::ite(
                            &self.ast,
                            &selected,
                            &alternative.exceptions,
                            &value.exceptions,
                        )?;
                    }
                }
                value
            };
            result.push(value.value);
            flags = AstContext::binary(&self.ast, BinaryOp::Or, &flags, &value.exceptions)?;
        }
        let mut result = self.fp_pack(result)?;
        if let Some(old) = old {
            result = AstContext::concat(
                &self.ast,
                &result,
                &AstContext::extract(&self.ast, 63, 0, &old)?,
            )?;
        }
        if lanes == 1 {
            self.fp_publish_merging_live(live, &ops[0], &result, &ops[0], &fpcr, tainted)?;
        } else {
            self.fp_publish(live, &ops[0], &result, tainted)?;
        }
        self.fp_exceptions_live(live, &flags, tainted)
    }

    fn validate_fp_bfloat_math(
        &self,
        live: &mut LiveInstruction<'_>,
        name: &str,
    ) -> Result<(), String> {
        let valid = live.edit(|i| {
            let ops = i.operands();
            if ops.len() != 3
                || ops
                    .iter()
                    .any(|o| o.kind() != OperandType::Register || o.bit_size() != 128)
            {
                return false;
            }
            let Some((lanes, 32)) = shape(&ops[0]) else {
                return false;
            };
            if name == "bfmmla" {
                return lanes == 4
                    && shape(&ops[1]) == Some((8, 16))
                    && shape(&ops[2]) == Some((8, 16));
            }
            if shape(&ops[1]) != Some((lanes * 2, 16)) {
                return false;
            }
            let p = ops[2].register().properties();
            if p.get_vector_index() == -1 {
                shape(&ops[2]) == Some((lanes * 2, 16))
            } else {
                (0..if name == "bfdot" { 4 } else { 8 }).contains(&p.get_vector_index())
            }
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    fn fp_bfloat_math_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        name: &str,
    ) -> Result<(), String> {
        self.validate_fp_bfloat_math(live, name)?;
        let ops = live.edit(|i| i.operands().to_vec())?;
        let old = self.input_live(live, &mut ops[0].clone())?;
        let a = self.input_live(live, &mut ops[1].clone())?;
        let index = ops[2].register().properties().get_vector_index();
        let mut source = ops[2].clone();
        source.register_mut().properties_mut().set_vector_index(-1);
        let b = self.input_live(live, &mut source)?;
        let control = self.register("fpcr")?;
        let fpcr = self.input_live(live, &mut OperandWrapper::from_register(&control))?;
        let tainted = ops
            .iter()
            .any(|o| self.state().is_ok_and(|s| s.taint.is_tainted(o)))
            || self.state()?.taint.is_register_tainted(&control);
        let (lanes, _) = shape(&ops[0]).ok_or(OPERANDS)?;
        let mut output = Vec::new();
        let mut flags = self.fp_constant(0, 32)?;
        for lane in 0..lanes {
            let mut acc = self.fp_lane(&old, lane, 32)?;
            if matches!(name, "bfmlalb" | "bfmlalt") {
                let element = lane * 2 + u32::from(name == "bfmlalt");
                let a = AstContext::concat(
                    &self.ast,
                    &self.fp_lane(&a, element, 16)?,
                    &self.fp_constant(0, 16)?,
                )?;
                let b = AstContext::concat(
                    &self.ast,
                    &self.fp_lane(&b, if index >= 0 { index as u32 } else { element }, 16)?,
                    &self.fp_constant(0, 16)?,
                )?;
                let result = self.fp_bfloat_fma(&a, &b, &acc, &fpcr)?;
                acc = result.value;
                flags = AstContext::binary(&self.ast, BinaryOp::Or, &flags, &result.exceptions)?;
            } else {
                for k in 0..if name == "bfmmla" { 2 } else { 1 } {
                    let alane = if name == "bfmmla" {
                        (lane / 2) * 2 + k
                    } else {
                        lane
                    };
                    let blane = if index >= 0 {
                        index as u32
                    } else if name == "bfmmla" {
                        (lane % 2) * 2 + k
                    } else {
                        lane
                    };
                    acc = self
                        .fp_bfloat_dot(
                            &acc,
                            &self.fp_lane(&a, alane, 32)?,
                            &self.fp_lane(&b, blane, 32)?,
                            &fpcr,
                        )?
                        .value;
                }
            }
            output.push(acc);
        }
        self.fp_publish(live, &ops[0], &self.fp_pack(output)?, tainted)?;
        if matches!(name, "bfmlalb" | "bfmlalt") {
            self.fp_exceptions_live(live, &flags, tainted)?;
        }
        Ok(())
    }

    fn validate_aarch64_fp_conversion(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let valid = live.edit(|i| {
            let ops = i.operands();
            if !(2..=3).contains(&ops.len()) {
                return false;
            }
            let plain = |op: &OperandWrapper| {
                op.kind() == OperandType::Register
                    && op.register().properties().get_vector_index() == -1
                    && op.register().properties().get_shift_type() == 0
                    && op.register().properties().get_extend_type() == 0
            };
            if !plain(&ops[0]) || !plain(&ops[1]) {
                return false;
            }
            let integer = |op: &OperandWrapper| {
                if matches!(
                    op.register().get_name().as_bytes().first(),
                    Some(b'x' | b'w')
                ) && matches!(op.bit_size(), 32 | 64)
                {
                    Some((1, op.bit_size()))
                } else {
                    shape(op)
                }
            };
            let dst = if matches!(kind, 91 | 92 | 96..=99 | 102 | 103 | 106 | 107) {
                integer(&ops[0])
            } else {
                shape(&ops[0])
            };
            let src = if matches!(kind, 266 | 400) {
                integer(&ops[1])
            } else {
                shape(&ops[1])
            };
            let (Some((dl, db)), Some((sl, sb))) = (dst, src) else {
                return false;
            };
            if ops.len() == 3
                && !(matches!(kind, 106 | 107 | 266 | 400)
                    && ops[2].kind() == OperandType::Immediate
                    && (1..=if matches!(kind, 266 | 400) { sb } else { db })
                        .contains(&(ops[2].immediate().get_value() as u32)))
            {
                return false;
            }
            match kind {
                93 => ops.len() == 2 && dl == 1 && sl == 1 && db != sb,
                104 if (dl, db, sl, sb) == (1, 32, 1, 64) => ops.len() == 2,
                94 | 95 => {
                    ops.len() == 2
                        && db == sb * 2
                        && dl * db == 128
                        && sl == dl * if kind == 95 { 2 } else { 1 }
                }
                100 | 101 | 104 | 105 => {
                    ops.len() == 2
                        && sb == db * 2
                        && sl * sb == 128
                        && dl == sl * if matches!(kind, 101 | 105) { 2 } else { 1 }
                        && (!matches!(kind, 104 | 105) || sb == 64)
                }
                135..=141 => ops.len() == 2 && (dl, db) == (sl, sb),
                _ => dl == sl && (dl == 1 || db == sb),
            }
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    fn aarch64_fp_conversion_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let ops = live.edit(|i| i.operands().to_vec())?;
        let source = self.input_live(live, &mut ops[1].clone())?;
        let dst = &ops[0];
        let integer_shape = |op: &OperandWrapper| shape(op).unwrap_or((1, op.bit_size()));
        let (lanes, bits) = integer_shape(dst);
        let (source_lanes, source_bits) = integer_shape(&ops[1]);
        let fpcr_reg = self.register("fpcr")?;
        let fpcr = self.input_live(live, &mut OperandWrapper::from_register(&fpcr_reg))?;
        let tainted = self.state()?.taint.is_tainted(&ops[1])
            || self.state()?.taint.is_register_tainted(&fpcr_reg);
        let upper = matches!(kind, 101 | 105);
        let old = if upper {
            Some(self.input_live(live, &mut dst.clone())?)
        } else {
            None
        };
        let fbits = if ops.len() == 3 {
            let _ = self.input_live(live, &mut ops[2].clone())?;
            ops[2].immediate().get_value() as u32
        } else {
            0
        };
        let mut output = Vec::new();
        let mut exceptions = self.fp_constant(0, 32)?;
        let count = if matches!(kind, 100 | 101 | 104 | 105) {
            source_lanes
        } else {
            lanes
        };
        for lane in 0..count {
            let lane = if kind == 95 { lane + lanes } else { lane };
            let value = self.fp_lane(&source, lane, source_bits)?;
            let result = match kind {
                93..=95 | 100 | 101 | 104 | 105 => {
                    let control = if matches!(kind, 100 | 101 | 104 | 105) {
                        let control = AstContext::binary(
                            &self.ast,
                            BinaryOp::And,
                            &fpcr,
                            &self.fp_constant(!(3u64 << 22), fpcr.bitvector_size())?,
                        )?;
                        if matches!(kind, 104 | 105) {
                            AstContext::binary(
                                &self.ast,
                                BinaryOp::Or,
                                &control,
                                &self.fp_constant(3u64 << 22, fpcr.bitvector_size())?,
                            )?
                        } else {
                            control
                        }
                    } else {
                        fpcr.clone()
                    };
                    self.fp_convert_rounding(
                        &value,
                        format(source_bits)?,
                        format(bits)?,
                        &control,
                        matches!(kind, 104 | 105),
                    )?
                }
                266 | 400 => {
                    self.fp_from_integer(&value, kind == 266, format(bits)?, fbits, &fpcr)?
                }
                135..=141 => {
                    if matches!(kind, 136 | 140) {
                        let mode = AstContext::extract(&self.ast, 23, 22, &fpcr)?;
                        let mut result = self.fp_round_to_integral(
                            &value,
                            format(bits)?,
                            0,
                            kind == 140,
                            &fpcr,
                        )?;
                        for rounding in 1..4 {
                            let alternative = self.fp_round_to_integral(
                                &value,
                                format(bits)?,
                                rounding,
                                kind == 140,
                                &fpcr,
                            )?;
                            let selected = AstContext::equal(
                                &self.ast,
                                &mode,
                                &self.fp_constant(rounding as u64, 2)?,
                            )?;
                            result.value = AstContext::ite(
                                &self.ast,
                                &selected,
                                &alternative.value,
                                &result.value,
                            )?;
                            result.exceptions = AstContext::ite(
                                &self.ast,
                                &selected,
                                &alternative.exceptions,
                                &result.exceptions,
                            )?;
                        }
                        result
                    } else {
                        let mode = match kind {
                            135 => 4,
                            137 => 2,
                            138 => 0,
                            139 => 1,
                            _ => 3,
                        };
                        self.fp_round_to_integral(&value, format(bits)?, mode, false, &fpcr)?
                    }
                }
                _ => {
                    let rounding = match kind {
                        91 | 92 => 4,
                        96 | 97 => 2,
                        98 | 99 => 0,
                        102 | 103 => 1,
                        _ => 3,
                    };
                    self.fp_to_integer(
                        &value,
                        format(source_bits)?,
                        matches!(kind, 91 | 96 | 98 | 102 | 106),
                        bits,
                        fbits,
                        rounding,
                        &fpcr,
                    )?
                }
            };
            output.push(result.value);
            exceptions =
                AstContext::binary(&self.ast, BinaryOp::Or, &exceptions, &result.exceptions)?;
        }
        let mut value = self.fp_pack(output)?;
        if let Some(old) = old {
            value = AstContext::concat(
                &self.ast,
                &value,
                &AstContext::extract(&self.ast, 63, 0, &old)?,
            )?;
        }
        let tainted = tainted || (upper && self.state()?.taint.is_tainted(dst));
        if lanes == 1 && shape(dst).is_some() {
            self.fp_publish_merging_live(live, dst, &value, dst, &fpcr, tainted)?;
        } else {
            self.fp_publish(live, dst, &value, tainted)?;
        }
        self.fp_exceptions_live(live, &exceptions, tainted)
    }

    fn fp_constant(&self, value: u64, bits: u32) -> Result<NodeHandle, String> {
        AstContext::bitvector(&self.ast, value.into(), bits)
    }

    fn fp_resize_zero(&self, value: &NodeHandle, bits: u32) -> Result<NodeHandle, String> {
        if value.bitvector_size() < bits {
            AstContext::zx(&self.ast, bits - value.bitvector_size(), value)
        } else {
            Ok(value.clone())
        }
    }

    fn fp_lane(&self, value: &NodeHandle, lane: u32, bits: u32) -> Result<NodeHandle, String> {
        let lane = if value.bitvector_size() == bits {
            0
        } else {
            lane
        };
        AstContext::extract(&self.ast, (lane + 1) * bits - 1, lane * bits, value)
    }

    fn fp_pack(&self, mut lanes: Vec<NodeHandle>) -> Result<NodeHandle, String> {
        lanes.reverse();
        AstContext::concat_many(&self.ast, &lanes)
    }

    fn fp_sign(&self, value: &NodeHandle, absolute: bool) -> Result<NodeHandle, String> {
        let bits = value.bitvector_size();
        let mask = if absolute {
            (1u64 << (bits - 1)) - 1
        } else {
            1u64 << (bits - 1)
        };
        AstContext::binary(
            &self.ast,
            if absolute {
                BinaryOp::And
            } else {
                BinaryOp::Xor
            },
            value,
            &self.fp_constant(mask, bits)?,
        )
    }

    /// Apply FPAbs/FPNeg while preserving NaN encodings when FPCR.AH is set.
    pub(super) fn fp_sign_controlled(
        &self,
        value: &NodeHandle,
        absolute: bool,
        fpcr: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        let preserve = AstContext::land(
            &self.ast,
            &self.fp_is_nan(value)?,
            &AstContext::equal(
                &self.ast,
                &AstContext::extract(&self.ast, 1, 1, fpcr)?,
                &self.fp_constant(1, 1)?,
            )?,
        )?;
        AstContext::ite(&self.ast, &preserve, value, &self.fp_sign(value, absolute)?)
    }

    fn fp_is_nan(&self, value: &NodeHandle) -> Result<NodeHandle, String> {
        let bits = value.bitvector_size();
        let infinity = ((1u64 << (bits - fraction(bits) - 1)) - 1) << fraction(bits);
        AstContext::bvugt(
            &self.ast,
            &self.fp_sign(value, true)?,
            &self.fp_constant(infinity, bits)?,
        )
    }

    fn fp_publish(
        &mut self,
        live: &mut LiveInstruction<'_>,
        dst: &OperandWrapper,
        value: &NodeHandle,
        tainted: bool,
    ) -> Result<(), String> {
        let parent = self.parent_register(dst.register())?;
        // Callers supply a full merged value when the instruction observes NEP.
        let value = AstContext::zx(
            &self.ast,
            parent
                .get_bit_size()
                .checked_sub(value.bitvector_size())
                .ok_or(OPERANDS)?,
            value,
        )?;
        let expression = self.create_register_expression_live(
            live,
            &value,
            &parent,
            "Floating-point operation".into(),
        )?;
        expression.set_tainted(self.set_register_taint(&parent, tainted)?);
        Ok(())
    }

    pub(super) fn fp_exceptions_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        exceptions: &NodeHandle,
        tainted: bool,
    ) -> Result<(), String> {
        let fpsr = self.register("fpsr")?;
        let previous = self.input_live(live, &mut OperandWrapper::from_register(&fpsr))?;
        let flags = AstContext::zx(&self.ast, fpsr.get_bit_size() - 32, exceptions)?;
        let value = AstContext::binary(&self.ast, BinaryOp::Or, &previous, &flags)?;
        let old_taint = self.state()?.taint.is_register_tainted(&fpsr);
        let expression = self.create_register_expression_live(
            live,
            &value,
            &fpsr,
            "Floating-point cumulative exceptions".into(),
        )?;
        expression.set_tainted(self.set_register_taint(&fpsr, old_taint || tainted)?);
        Ok(())
    }
}
