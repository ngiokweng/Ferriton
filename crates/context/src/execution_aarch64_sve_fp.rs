//! Predicated scalable floating-point arithmetic with masked exception accumulation.

use super::*;
use crate::execution::fp_arithmetic::{FpBinaryOp, FpFormat, FpResult};

/// Recognize implemented SVE floating arithmetic, conversion and reduction families.
pub(super) fn supports(name: &str) -> bool {
    conversion(name)
        || matches!(
            name,
            "fadd"
                | "faddp"
                | "fmaxp"
                | "fminp"
                | "fmaxnmp"
                | "fminnmp"
                | "flogb"
                | "fsub"
                | "fsubr"
                | "fmul"
                | "fmulx"
                | "fdiv"
                | "fdivr"
                | "fmla"
                | "fmls"
                | "fmad"
                | "fmsb"
                | "fnmla"
                | "fnmls"
                | "fnmad"
                | "fnmsb"
                | "fabs"
                | "fneg"
                | "fsqrt"
                | "fabd"
                | "fmax"
                | "fmin"
                | "fmaxnm"
                | "fminnm"
                | "frecpe"
                | "frsqrte"
                | "frecps"
                | "frsqrts"
                | "fcmeq"
                | "fcmne"
                | "fcmge"
                | "fcmgt"
                | "fcmle"
                | "fcmlt"
                | "fcmuo"
                | "facge"
                | "facgt"
                | "frinta"
                | "frinti"
                | "frintm"
                | "frintn"
                | "frintp"
                | "frintx"
                | "frintz"
                | "faddv"
                | "fadda"
                | "fmaxv"
                | "fminv"
                | "fmaxnmv"
                | "fminnmv"
        )
}

fn conversion(name: &str) -> bool {
    matches!(
        name,
        "fcvt"
            | "fcvtx"
            | "fcvtxnt"
            | "fcvtzs"
            | "fcvtzu"
            | "scvtf"
            | "ucvtf"
            | "fcvtnt"
            | "fcvtlt"
            | "bfcvt"
            | "bfcvtnt"
    )
}

fn pairwise(name: &str) -> bool {
    matches!(name, "faddp" | "fmaxp" | "fminp" | "fmaxnmp" | "fminnmp")
}

/// Check pairwise, logarithm and odd-conversion arrangements before publishing effects.
pub(super) fn validate(spec: &Sve) -> Result<(), String> {
    let name = spec.name.as_str();
    if !pairwise(name) && !matches!(name, "flogb" | "fcvtx" | "fcvtxnt") {
        return Ok(());
    }
    let count = if pairwise(name) { 4 } else { 3 };
    if spec.args.len() != count
        || !spec.predicated()
        || !matches!(spec.bits, 16 | 32 | 64)
        || !spec.reg(0)?.starts_with('z')
        || !spec.reg(2)?.starts_with('z')
        || spec.arg(0)?.contains('[')
        || spec.arg(2)?.contains('[')
        || !spec.arg(1)?.ends_with("/m")
    {
        return Err(OPERANDS.into());
    }
    if matches!(name, "fcvtx" | "fcvtxnt") {
        if spec.bits != 32 || element_bits(spec.arg(2)?) != Some(64) {
            return Err(OPERANDS.into());
        }
    } else if element_bits(spec.arg(2)?) != Some(spec.bits) {
        return Err(OPERANDS.into());
    }
    if pairwise(name)
        && (spec.reg(0)? != spec.reg(2)?
            || !spec.reg(3)?.starts_with('z')
            || spec.arg(3)?.contains('[')
            || element_bits(spec.arg(3)?) != Some(spec.bits))
    {
        return Err(OPERANDS.into());
    }
    Ok(())
}

fn format(bits: u32) -> Result<FpFormat, String> {
    match bits {
        16 => Ok(FpFormat::Half),
        32 => Ok(FpFormat::Single),
        64 => Ok(FpFormat::Double),
        _ => Err(OPERANDS.into()),
    }
}

impl ArmContext {
    pub(super) fn sve_fp_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        spec: &Sve,
        vl: u32,
        inputs: &mut Inputs,
    ) -> Result<(), String> {
        if conversion(&spec.name) {
            return self.sve_fp_conversion_live(live, spec, vl, inputs);
        }
        let bits = spec.bits;
        let fmt = format(bits)?;
        let fpcr = inputs.read(self, live, "fpcr")?;
        let dst = spec.reg(0)?;
        let predicated = spec.predicated();
        let mask = if predicated {
            Some(inputs.read(self, live, spec.reg(1)?)?)
        } else {
            None
        };
        let old = if predicated && !spec.zeroing()
            || matches!(
                spec.name.as_str(),
                "fmla" | "fmls" | "fnmla" | "fnmls" | "fmad" | "fmsb" | "fnmad" | "fnmsb"
            ) {
            Some(inputs.read(self, live, dst)?)
        } else {
            None
        };
        let reduction = matches!(
            spec.name.as_str(),
            "faddv" | "fadda" | "fmaxv" | "fminv" | "fmaxnmv" | "fminnmv"
        );
        let compare = dst.starts_with('p');
        let first = if predicated { 2 } else { 1 };
        let mut sources = Vec::new();
        for arg in spec.args.iter().skip(first) {
            sources.push(if let Some(name) = register_name(arg) {
                inputs.read(self, live, name)?
            } else {
                let value = arg
                    .trim_start_matches('#')
                    .parse::<f64>()
                    .map_err(|_| OPERANDS)?;
                let encoding = match bits {
                    32 => (value as f32).to_bits() as u64,
                    64 => value.to_bits(),
                    16 => match value {
                        0.0 => 0,
                        0.5 => 0x3800,
                        1.0 => 0x3c00,
                        2.0 => 0x4000,
                        _ => return Err(OPERANDS.into()),
                    },
                    _ => return Err(OPERANDS.into()),
                };
                AstContext::bitvector(&self.ast, encoding.into(), bits)?
            });
        }
        let mut exceptions = self.sve_constant(0, 32)?;
        let mut output = Vec::new();
        let source = sources.first().ok_or(OPERANDS)?;
        let count = vl / bits;
        if reduction {
            let source = if spec.name == "fadda" {
                sources.last().ok_or(OPERANDS)?
            } else {
                source
            };
            let mut level = Vec::new();
            for lane in 0..count {
                let active = self.sve_active(mask.as_ref().ok_or(OPERANDS)?, lane, bits)?;
                let value = self.sve_lane(source, lane, bits)?;
                let neutral = if matches!(spec.name.as_str(), "faddv" | "fadda") {
                    0
                } else {
                    let infinity = match bits {
                        16 => 0x7c00u64,
                        32 => 0x7f800000,
                        _ => 0x7ff0000000000000,
                    };
                    if spec.name.starts_with("fmax") {
                        infinity | (1u64 << (bits - 1))
                    } else {
                        infinity
                    }
                };
                level.push(AstContext::ite(
                    &self.ast,
                    &active,
                    &value,
                    &AstContext::bitvector(&self.ast, neutral.into(), bits)?,
                )?);
            }
            if spec.name == "fadda" {
                let mut accumulator = sources.first().ok_or(OPERANDS)?.clone();
                for (lane, value) in level.into_iter().enumerate() {
                    let active =
                        self.sve_active(mask.as_ref().ok_or(OPERANDS)?, lane as u32, bits)?;
                    let r = self.fp_binary(FpBinaryOp::Add, &accumulator, &value, fmt, &fpcr)?;
                    accumulator = AstContext::ite(&self.ast, &active, &r.value, &accumulator)?;
                    let flags = AstContext::ite(
                        &self.ast,
                        &active,
                        &r.exceptions,
                        &self.sve_constant(0, 32)?,
                    )?;
                    exceptions = AstContext::binary(&self.ast, BinaryOp::Or, &exceptions, &flags)?;
                }
                output.push(accumulator);
            } else {
                while level.len() > 1 {
                    let mut next = Vec::new();
                    for pair in level.as_chunks::<2>().0 {
                        let r = if spec.name == "faddv" {
                            self.fp_binary(FpBinaryOp::Add, &pair[0], &pair[1], fmt, &fpcr)?
                        } else {
                            self.fp_minmax(
                                &pair[0],
                                &pair[1],
                                &fpcr,
                                spec.name.starts_with("fmax"),
                                spec.name.contains("nm"),
                            )?
                        };
                        next.push(r.value);
                        exceptions = AstContext::binary(
                            &self.ast,
                            BinaryOp::Or,
                            &exceptions,
                            &r.exceptions,
                        )?;
                    }
                    if let Some(last) = level.as_chunks::<2>().1.first() {
                        next.push(last.clone());
                    }
                    level = next;
                }
                output = level;
            }
        } else {
            for lane in 0..count {
                let paired = pairwise(&spec.name);
                let a_source = if paired && lane % 2 == 1 {
                    sources.get(1).ok_or(OPERANDS)?
                } else {
                    source
                };
                let a = self.sve_fp_source_lane(
                    a_source,
                    spec.arg(first)?,
                    if paired { lane & !1 } else { lane },
                    bits,
                )?;
                let b = if paired {
                    self.sve_lane(a_source, (lane & !1) + 1, bits)?
                } else if let Some(b) = sources.get(1) {
                    self.sve_fp_source_lane(b, spec.arg(first + 1)?, lane, bits)?
                } else {
                    self.sve_constant(0, bits)?
                };
                let previous = if let Some(old) = &old {
                    if compare {
                        self.sve_constant(0, bits)?
                    } else {
                        self.sve_lane(old, lane, bits)?
                    }
                } else {
                    self.sve_constant(0, bits)?
                };
                let mut result = if spec.name == "flogb" {
                    self.fp_logb(&a, fmt, &fpcr)?
                } else if matches!(spec.name.as_str(), "fabs" | "fneg") {
                    FpResult {
                        value: self.fp_sign_controlled(&a, spec.name == "fabs", &fpcr)?,
                        exceptions: self.sve_constant(0, 32)?,
                    }
                } else if compare {
                    let (a, b) = if matches!(spec.name.as_str(), "facge" | "facgt") {
                        let mask = AstContext::bitvector(
                            &self.ast,
                            (BigUint::from(1u8) << (bits - 1)) - 1u8,
                            bits,
                        )?;
                        (
                            AstContext::binary(&self.ast, BinaryOp::And, &a, &mask)?,
                            AstContext::binary(&self.ast, BinaryOp::And, &b, &mask)?,
                        )
                    } else {
                        (a, b)
                    };
                    let (eq, lt, unordered, flags) = self.fp_relation(
                        &a,
                        &b,
                        &fpcr,
                        !matches!(spec.name.as_str(), "fcmeq" | "fcmne" | "fcmuo"),
                    )?;
                    let test = match spec.name.as_str() {
                        "fcmeq" => eq,
                        "fcmne" => AstContext::lnot(&self.ast, &eq)?,
                        "fcmlt" => lt,
                        "fcmle" => AstContext::lor(&self.ast, &lt, &eq)?,
                        "fcmuo" => unordered,
                        _ => AstContext::lnot(
                            &self.ast,
                            &AstContext::lor(
                                &self.ast,
                                &unordered,
                                &if matches!(spec.name.as_str(), "fcmge" | "facge") {
                                    lt
                                } else {
                                    AstContext::lor(&self.ast, &lt, &eq)?
                                },
                            )?,
                        )?,
                    };
                    FpResult {
                        value: AstContext::ite(
                            &self.ast,
                            &test,
                            &self.sve_constant(1, 1)?,
                            &self.sve_constant(0, 1)?,
                        )?,
                        exceptions: flags,
                    }
                } else if spec.name.starts_with("frint") {
                    let exact = spec.name == "frintx";
                    let mode = match spec.name.as_str() {
                        "frinta" => 4,
                        "frintm" => 2,
                        "frintp" => 1,
                        "frintz" => 3,
                        _ => 0,
                    };
                    let mut r = self.fp_round_to_integral(&a, fmt, mode, exact, &fpcr)?;
                    if matches!(spec.name.as_str(), "frinti" | "frintx") {
                        let mode = AstContext::extract(&self.ast, 23, 22, &fpcr)?;
                        for m in 1..4 {
                            let alt = self.fp_round_to_integral(&a, fmt, m, exact, &fpcr)?;
                            let choose = AstContext::equal(
                                &self.ast,
                                &mode,
                                &self.sve_constant(m.into(), 2)?,
                            )?;
                            r.value = AstContext::ite(&self.ast, &choose, &alt.value, &r.value)?;
                            r.exceptions = AstContext::ite(
                                &self.ast,
                                &choose,
                                &alt.exceptions,
                                &r.exceptions,
                            )?;
                        }
                    }
                    r
                } else if matches!(
                    spec.name.as_str(),
                    "fmad" | "fmsb" | "fnmad" | "fnmsb" | "fnmla" | "fnmls"
                ) {
                    let destructive = spec.name.ends_with("mad") || spec.name.ends_with("msb");
                    let left = if destructive { &previous } else { &a };
                    let right = if destructive { &a } else { &b };
                    let addend = if destructive { &b } else { &previous };
                    let negated = |n: &NodeHandle| {
                        AstContext::binary(
                            &self.ast,
                            BinaryOp::Xor,
                            n,
                            &AstContext::bitvector(
                                &self.ast,
                                BigUint::from(1u8) << (bits - 1),
                                bits,
                            )?,
                        )
                    };
                    let minus_product = matches!(spec.name.as_str(), "fmsb" | "fnmad" | "fnmla");
                    let minus_addend = spec.name.starts_with("fn");
                    self.fp_fma(
                        &if minus_product {
                            negated(left)?
                        } else {
                            left.clone()
                        },
                        right,
                        &if minus_addend {
                            negated(addend)?
                        } else {
                            addend.clone()
                        },
                        fmt,
                        &fpcr,
                    )?
                } else {
                    let op = match spec.name.as_str() {
                        "fsubr" => 145,
                        "fdivr" => 108,
                        _ => {
                            ferriton_aarch64_core::aarch64_instruction_by_name(&spec.name)
                                .ok_or(OPERANDS)?
                                .id
                        }
                    };
                    let (a, b) = if matches!(spec.name.as_str(), "fsubr" | "fdivr") {
                        (&b, &a)
                    } else {
                        (&a, &b)
                    };
                    self.fp_lane_operation(op, a, b, Some(&previous), &fpcr)?
                };
                if let Some(mask) = &mask {
                    let active = self.sve_active(mask, lane, bits)?;
                    result.exceptions = AstContext::ite(
                        &self.ast,
                        &active,
                        &result.exceptions,
                        &self.sve_constant(0, 32)?,
                    )?;
                    let inactive = if compare {
                        self.sve_constant(0, 1)?
                    } else if spec.zeroing() {
                        self.sve_constant(0, bits)?
                    } else {
                        previous
                    };
                    result.value = AstContext::ite(&self.ast, &active, &result.value, &inactive)?;
                }
                if compare {
                    output.push(result.value);
                    for _ in 1..bits / 8 {
                        output.push(self.sve_constant(0, 1)?);
                    }
                } else {
                    output.push(result.value);
                }
                exceptions =
                    AstContext::binary(&self.ast, BinaryOp::Or, &exceptions, &result.exceptions)?;
            }
        }
        let result =
            AstContext::concat_many(&self.ast, &output.iter().rev().cloned().collect::<Vec<_>>())?;
        let register = self.register(dst)?;
        let parent = self.parent_register(&register)?;
        let value = self.sve_resize(&result, parent.get_bit_size(), false)?;
        let expression = self.create_register_expression_live(
            live,
            &value,
            &parent,
            "Scalable floating-point operation".into(),
        )?;
        expression.set_tainted(self.set_register_taint(&parent, inputs.tainted)?);
        self.fp_exceptions_live(live, &exceptions, inputs.tainted)
    }

    fn sve_fp_source_lane(
        &self,
        node: &NodeHandle,
        text: &str,
        lane: u32,
        bits: u32,
    ) -> Result<NodeHandle, String> {
        if node.bitvector_size() == bits {
            return Ok(node.clone());
        }
        let index = if let Some((_, suffix)) = text.split_once('[') {
            let index: u32 = suffix.trim_end_matches(']').parse().map_err(|_| OPERANDS)?;
            (lane * bits / 128) * (128 / bits) + index
        } else {
            lane
        };
        self.sve_lane(node, index, bits)
    }

    fn sve_fp_conversion_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        spec: &Sve,
        vl: u32,
        inputs: &mut Inputs,
    ) -> Result<(), String> {
        let dst = spec.reg(0)?;
        let dst_bits = element_bits(spec.arg(0)?).ok_or(OPERANDS)?;
        let src_bits = element_bits(spec.arg(2)?).ok_or(OPERANDS)?;
        let width = dst_bits.max(src_bits);
        let old = inputs.read(self, live, dst)?;
        let source = inputs.read(self, live, spec.reg(2)?)?;
        let predicate = inputs.read(self, live, spec.reg(1)?)?;
        let fpcr = inputs.read(self, live, "fpcr")?;
        let name = spec.name.as_str();
        let top = matches!(name, "fcvtnt" | "bfcvtnt" | "fcvtxnt");
        let bf = name.starts_with("bfcvt");
        let integer = matches!(name, "scvtf" | "ucvtf");
        let fixed = matches!(name, "fcvtzs" | "fcvtzu");
        let control = if !bf && !integer && !fixed {
            AstContext::binary(
                &self.ast,
                BinaryOp::And,
                &fpcr,
                &self.sve_constant(!(1i128 << 26), 64)?,
            )?
        } else {
            fpcr
        };
        let mut exceptions = self.sve_constant(0, 32)?;
        let mut parts = Vec::new();
        for lane in 0..vl / width {
            let container = self.sve_lane(&source, lane, width)?;
            let input = if name == "fcvtlt" {
                AstContext::extract(&self.ast, width - 1, src_bits, &container)?
            } else {
                self.sve_resize(&container, src_bits, false)?
            };
            let result = if integer {
                self.fp_from_integer(&input, name == "scvtf", format(dst_bits)?, 0, &control)?
            } else if fixed {
                self.fp_to_integer(
                    &input,
                    format(src_bits)?,
                    name == "fcvtzs",
                    dst_bits,
                    0,
                    3,
                    &control,
                )?
            } else if bf {
                self.fp_bfloat_convert(&input, &control)?
            } else {
                self.fp_convert_rounding(
                    &input,
                    format(src_bits)?,
                    format(dst_bits)?,
                    &control,
                    matches!(name, "fcvtx" | "fcvtxnt"),
                )?
            };
            let previous = self.sve_lane(&old, lane, width)?;
            let value = if top {
                AstContext::concat(
                    &self.ast,
                    &result.value,
                    &self.sve_resize(&previous, dst_bits, false)?,
                )?
            } else {
                self.sve_resize(&result.value, width, name == "fcvtzs")?
            };
            let inactive = if !spec.zeroing() {
                previous.clone()
            } else if top {
                self.sve_resize(&self.sve_resize(&previous, dst_bits, false)?, width, false)?
            } else {
                self.sve_constant(0, width)?
            };
            let active = self.sve_active(&predicate, lane, width)?;
            parts.push(AstContext::ite(&self.ast, &active, &value, &inactive)?);
            let flags = AstContext::ite(
                &self.ast,
                &active,
                &result.exceptions,
                &self.sve_constant(0, 32)?,
            )?;
            exceptions = AstContext::binary(&self.ast, BinaryOp::Or, &exceptions, &flags)?;
        }
        parts.reverse();
        self.sve_publish(
            live,
            dst,
            &AstContext::concat_many(&self.ast, &parts)?,
            inputs.tainted,
        )?;
        self.fp_exceptions_live(live, &exceptions, inputs.tainted)
    }
}
