//! Scalable integer execution with symbolic predicate lanes at the configured SVE length.

use super::*;
use std::collections::HashMap;

#[path = "execution_aarch64_sve_memory.rs"]
mod memory;
#[path = "execution_aarch64_sve_memory_struct.rs"]
mod memory_struct;
#[path = "execution_aarch64_sve_predicate.rs"]
mod predicate;

#[path = "execution_aarch64_sve_address.rs"]
mod address;
#[path = "execution_aarch64_sve_algorithms.rs"]
mod algorithms;
#[path = "execution_aarch64_sve_complex.rs"]
mod complex;
#[path = "execution_aarch64_sve_count.rs"]
mod count;
#[path = "execution_aarch64_sve_crypto.rs"]
mod crypto;
#[path = "execution_aarch64_sve_data.rs"]
mod data;
#[path = "execution_aarch64_sve_dot.rs"]
mod dot;
#[path = "execution_aarch64_sve_fp.rs"]
mod fp;
#[path = "execution_aarch64_sve_fp_approx.rs"]
mod fp_approx;
#[path = "execution_aarch64_sve_fp_move.rs"]
mod fp_move;
#[path = "execution_aarch64_sve_integer2.rs"]
mod integer2;
#[path = "execution_aarch64_sve_integer_data.rs"]
mod integer_data;
#[path = "execution_aarch64_sve_predicate_data.rs"]
mod predicate_data;
#[path = "execution_aarch64_sve_widen.rs"]
mod widen;

#[derive(Clone)]
struct Sve {
    name: String,
    args: Vec<String>,
    bits: u32,
    word: u32,
}

fn split_arguments(text: &str) -> Vec<String> {
    let mut nesting = 0;
    let mut start = 0;
    let mut result = Vec::new();
    for (index, byte) in text.bytes().enumerate() {
        match byte {
            b'[' | b'{' => nesting += 1,
            b']' | b'}' => nesting -= 1,
            b',' if nesting == 0 => {
                result.push(text[start..index].trim().to_string());
                start = index + 1;
            }
            _ => {}
        }
    }
    if !text[start..].trim().is_empty() {
        result.push(text[start..].trim().to_string());
    }
    result
}

fn register_name(text: &str) -> Option<&str> {
    let text = text.trim().trim_start_matches('{').trim();
    let end = text.find(['.', '/', '[', '}', ',']).unwrap_or(text.len());
    let name = &text[..end];
    if matches!(name, "sp" | "xzr" | "wzr" | "ffr")
        || name
            .as_bytes()
            .first()
            .is_some_and(|b| b"zpxwbdhsqv".contains(b))
            && name
                .get(1..)
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    {
        Some(name)
    } else {
        None
    }
}

fn immediate(text: &str) -> Option<i128> {
    let text = text.trim().strip_prefix('#').unwrap_or(text.trim());
    let text = text.split_whitespace().next()?;
    let (negative, magnitude) = text.strip_prefix('-').map_or((false, text), |s| (true, s));
    let value = if let Some(hex) = magnitude.strip_prefix("0x") {
        i128::from_str_radix(hex, 16).ok()?
    } else {
        magnitude.parse().ok()?
    };
    Some(if negative {
        -value
    } else if value > i64::MAX as i128 && value <= u64::MAX as i128 {
        value as u64 as i64 as i128
    } else {
        value
    })
}

fn element_bits(text: &str) -> Option<u32> {
    text.as_bytes().windows(2).find_map(|part| {
        if part[0] == b'.' {
            match part[1] {
                b'b' => Some(8),
                b'h' => Some(16),
                b's' => Some(32),
                b'd' => Some(64),
                b'q' => Some(128),
                _ => None,
            }
        } else {
            None
        }
    })
}

impl Sve {
    fn read(live: &mut LiveInstruction<'_>) -> Result<Self, String> {
        live.edit(|i| {
            let text = i.disassembly();
            let (name, rest) = text.split_once(' ').unwrap_or((text, ""));
            let bits = element_bits(rest).unwrap_or_else(|| match name.as_bytes().last() {
                Some(b'b') => 8,
                Some(b'h') => 16,
                Some(b'w') => 32,
                _ => 64,
            });
            let bytes = i.opcode_buffer();
            let word = if bytes.len() >= 4 {
                u32::from_le_bytes(bytes[..4].try_into().unwrap())
            } else {
                0
            };
            Self {
                name: name.to_string(),
                args: split_arguments(rest),
                bits,
                word,
            }
        })
    }

    fn arg(&self, index: usize) -> Result<&str, String> {
        self.args
            .get(index)
            .map(String::as_str)
            .ok_or_else(|| OPERANDS.into())
    }
    fn reg(&self, index: usize) -> Result<&str, String> {
        register_name(self.arg(index)?).ok_or_else(|| OPERANDS.into())
    }
    fn predicated(&self) -> bool {
        self.args
            .get(1)
            .is_some_and(|s| register_name(s).is_some_and(|n| n.starts_with('p')))
    }
    fn zeroing(&self) -> bool {
        self.args.iter().any(|s| s.contains("/z"))
    }
}

/// Select scalable register forms and scalar instructions that explicitly depend on VL.
pub(super) fn handles(live: &mut LiveInstruction<'_>, _kind: u32) -> Result<bool, String> {
    let spec = Sve::read(live)?;
    Ok(spec.args.iter().any(|arg| {
        arg.split(|c: char| !c.is_ascii_alphanumeric()).any(|word| {
            (word.starts_with('z') || word.starts_with('p'))
                && word
                    .get(1..)
                    .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        })
    }) || count::supports(&spec.name)
        || matches!(
            spec.name.as_str(),
            "setffr"
                | "rdffr"
                | "rdffrs"
                | "wrffr"
                | "addvl"
                | "addpl"
                | "rdvl"
                | "cntb"
                | "cnth"
                | "cntw"
                | "cntd"
                | "incb"
                | "inch"
                | "incw"
                | "incd"
                | "decb"
                | "dech"
                | "decw"
                | "decd"
        ))
}

struct Inputs {
    values: HashMap<String, NodeHandle>,
    tainted: bool,
}

impl Inputs {
    fn new() -> Self {
        Self {
            values: HashMap::new(),
            tainted: false,
        }
    }
    fn read(
        &mut self,
        context: &mut ArmContext,
        live: &mut LiveInstruction<'_>,
        name: &str,
    ) -> Result<NodeHandle, String> {
        if let Some(node) = self.values.get(name) {
            return Ok(node.clone());
        }
        if name == "fpcr" {
            let (node, tainted) = context.aarch64_configuration_live(live, name)?;
            self.tainted |= tainted;
            self.values.insert(name.to_string(), node.clone());
            return Ok(node);
        }
        let register = context.register(name)?;
        let mut operand = OperandWrapper::from_register(&register);
        let node = context.input_live(live, &mut operand)?;
        self.tainted |= context.state()?.taint.is_register_tainted(&register);
        self.values.insert(name.to_string(), node.clone());
        Ok(node)
    }
    fn scalar(
        &mut self,
        context: &mut ArmContext,
        live: &mut LiveInstruction<'_>,
        text: &str,
        bits: u32,
    ) -> Result<NodeHandle, String> {
        let node = if let Some(name) = register_name(text) {
            self.read(context, live, name)?
        } else {
            return context.sve_constant(immediate(text).ok_or(OPERANDS)?, bits);
        };
        if let Some(index) = text.find('[') {
            let lane: u32 = text[index + 1..]
                .trim_end_matches(']')
                .parse()
                .map_err(|_| OPERANDS)?;
            let width = element_bits(text).unwrap_or(bits);
            return context.sve_lane(&node, lane, width);
        }
        context.sve_resize(&node, bits, false)
    }
}

fn integer_name(name: &str) -> bool {
    matches!(
        name,
        "add"
            | "sub"
            | "subr"
            | "mul"
            | "sdiv"
            | "udiv"
            | "sdivr"
            | "udivr"
            | "and"
            | "orr"
            | "eor"
            | "bic"
            | "orn"
            | "eon"
            | "eor3"
            | "bcax"
            | "bsl"
            | "bsl1n"
            | "bsl2n"
            | "nbsl"
            | "smax"
            | "smin"
            | "umax"
            | "umin"
            | "lsl"
            | "lsr"
            | "asr"
            | "lslr"
            | "lsrr"
            | "asrr"
            | "abs"
            | "neg"
            | "not"
            | "clz"
            | "cls"
            | "cnt"
            | "rbit"
            | "revb"
            | "revh"
            | "revw"
            | "mov"
            | "movprfx"
            | "dup"
            | "cpy"
            | "index"
            | "sel"
            | "mla"
            | "mls"
            | "mad"
            | "msb"
            | "sabd"
            | "uabd"
            | "sqadd"
            | "sqsub"
            | "uqadd"
            | "uqsub"
            | "saddv"
            | "uaddv"
            | "smaxv"
            | "sminv"
            | "umaxv"
            | "uminv"
            | "andv"
            | "orv"
            | "eorv"
    )
}

impl ArmContext {
    /// Validate scalable register availability and the implemented operand family.
    pub(super) fn validate_aarch64_sve_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        _kind: u32,
    ) -> Result<(), String> {
        let spec = Sve::read(live)?;
        if !(integer_name(&spec.name)
            || crypto::supports(&spec.name)
            || predicate_data::supports(&spec)
            || data::supports(&spec.name)
            || dot::supports(&spec.name)
            || complex::supports(&spec.name)
            || count::supports(&spec.name)
            || address::supports(&spec.name)
            || integer2::supports(&spec.name)
            || integer_data::supports(&spec.name)
            || algorithms::supports(&spec.name)
            || widen::supports(&spec.name)
            || fp::supports(&spec.name)
            || fp_approx::supports(&spec.name)
            || fp_move::supports(&spec.name)
            || predicate::supports(&spec.name)
            || memory::supports(&spec.name)
            || memory_struct::supports(&spec.name))
        {
            return Err(format!(
                "AArch64 SVE semantics are not implemented for {}.",
                spec.name
            ));
        }
        let vl = self.register("z0")?.get_bit_size();
        if !(128..=2048).contains(&vl)
            || vl % 128 != 0
            || !(matches!(spec.bits, 8 | 16 | 32 | 64)
                || spec.bits == 128 && matches!(spec.name.as_str(), "revd" | "pmullb" | "pmullt"))
        {
            return Err(OPERANDS.into());
        }
        for arg in &spec.args {
            if let Some(name) = register_name(arg) {
                self.register(name)?;
            }
        }
        if dot::supports(&spec.name) {
            dot::validate(&spec)?;
        }
        if complex::supports(&spec.name) {
            complex::validate(&spec, vl)?;
        }
        if fp_approx::supports(&spec.name) {
            fp_approx::validate(&spec)?;
        }
        if fp::supports(&spec.name) {
            fp::validate(&spec)?;
        }
        if fp_move::supports(&spec.name) {
            fp_move::validate(&spec)?;
        }
        if integer_data::supports(&spec.name) {
            integer_data::validate(&spec)?;
        }
        if memory_struct::supports(&spec.name) {
            memory_struct::validate(&spec, vl)?;
        }
        if count::supports(&spec.name) {
            count::validate(&spec)?;
        }
        if address::supports(&spec.name) {
            address::validate(&spec)?;
        }
        Ok(())
    }

    /// Execute scalable integer, predicate and memory operations with symbolic masks.
    pub(super) fn aarch64_sve_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        self.validate_aarch64_sve_operands(live, kind)?;
        let spec = Sve::read(live)?;
        let vl = self.register("z0")?.get_bit_size();
        let mut inputs = Inputs::new();
        if count::supports(&spec.name) {
            self.sve_count_live(live, &spec, vl, &mut inputs)
        } else if address::supports(&spec.name) {
            self.sve_address_live(live, &spec, vl, &mut inputs)
        } else if crypto::supports(&spec.name) {
            self.sve_crypto_live(live, &spec, vl, &mut inputs)
        } else if predicate_data::supports(&spec) {
            self.sve_predicate_data_live(live, &spec, vl, &mut inputs)
        } else if algorithms::supports(&spec.name) {
            self.sve_algorithms_live(live, &spec, vl, &mut inputs)
        } else if integer_data::supports(&spec.name) {
            self.sve_integer_data_live(live, &spec, vl, &mut inputs)
        } else if integer2::supports(&spec.name) {
            self.sve_integer2_live(live, &spec, vl, &mut inputs)
        } else if complex::supports(&spec.name) {
            self.sve_complex_live(live, &spec, vl, &mut inputs)
        } else if dot::supports(&spec.name) {
            self.sve_dot_live(live, &spec, vl, &mut inputs)
        } else if data::supports(&spec.name) {
            self.sve_data_live(live, &spec, vl, &mut inputs)
        } else if widen::supports(&spec.name) {
            self.sve_widen_live(live, &spec, vl, &mut inputs)
        } else if fp_move::supports(&spec.name) {
            self.sve_fp_move_live(live, &spec, vl, &mut inputs)
        } else if fp_approx::supports(&spec.name) {
            self.sve_fp_approx_live(live, &spec, vl, &mut inputs)
        } else if fp::supports(&spec.name) {
            self.sve_fp_live(live, &spec, vl, &mut inputs)
        } else if predicate::supports(&spec.name) {
            self.sve_predicate_live(live, &spec, vl, &mut inputs)
        } else if memory_struct::supports(&spec.name) {
            self.sve_memory_struct_live(live, &spec, vl, &mut inputs)
        } else if memory::supports(&spec.name) {
            self.sve_memory_live(live, &spec, vl, &mut inputs)
        } else {
            self.sve_integer_live(live, &spec, vl, &mut inputs)
        }
    }

    fn sve_constant(&self, value: i128, bits: u32) -> Result<NodeHandle, String> {
        let modulus = BigUint::from(1u32) << bits;
        let value = if value < 0 {
            (&modulus - (BigUint::from(value.unsigned_abs()) % &modulus)) % &modulus
        } else {
            BigUint::from(value as u128) % &modulus
        };
        AstContext::bitvector(&self.ast, value, bits)
    }

    fn sve_resize(&self, node: &NodeHandle, bits: u32, sign: bool) -> Result<NodeHandle, String> {
        if bits < node.bitvector_size() {
            AstContext::extract(&self.ast, bits - 1, 0, node)
        } else if sign {
            AstContext::sx(&self.ast, bits - node.bitvector_size(), node)
        } else {
            AstContext::zx(&self.ast, bits - node.bitvector_size(), node)
        }
    }

    fn sve_lane(&self, node: &NodeHandle, lane: u32, bits: u32) -> Result<NodeHandle, String> {
        let low = lane.checked_mul(bits).ok_or(OPERANDS)?;
        AstContext::extract(
            &self.ast,
            low.checked_add(bits)
                .and_then(|n| n.checked_sub(1))
                .ok_or(OPERANDS)?,
            low,
            node,
        )
    }

    fn sve_active(
        &self,
        predicate: &NodeHandle,
        lane: u32,
        bits: u32,
    ) -> Result<NodeHandle, String> {
        let bit = self.sve_lane(predicate, lane * (bits / 8), 1)?;
        AstContext::equal(&self.ast, &bit, &self.sve_constant(1, 1)?)
    }

    fn sve_publish(
        &mut self,
        live: &mut LiveInstruction<'_>,
        name: &str,
        node: &NodeHandle,
        tainted: bool,
    ) -> Result<(), String> {
        let mut destination = self.register(name)?;
        let mut node = self.sve_resize(node, destination.get_bit_size(), false)?;
        if name.len() > 1
            && matches!(
                name.as_bytes().first(),
                Some(b'b' | b'h' | b's' | b'd' | b'q' | b'v')
            )
        {
            destination = self.parent_register(&destination)?;
            node = self.sve_resize(&node, destination.get_bit_size(), false)?;
        }
        let expression = self.create_register_expression_live(
            live,
            &node,
            &destination,
            "SVE operation".into(),
        )?;
        expression.set_tainted(self.set_register_taint(&destination, tainted)?);
        Ok(())
    }

    fn sve_integer_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        spec: &Sve,
        vl: u32,
        inputs: &mut Inputs,
    ) -> Result<(), String> {
        let dst = spec.reg(0)?;
        let bits = spec.bits;
        let lanes = vl / bits;
        let predicate = if spec.predicated() {
            Some(inputs.read(self, live, spec.reg(1)?)?)
        } else {
            None
        };
        let first = if predicate.is_some() { 2 } else { 1 };
        let old = if predicate.is_some() && !spec.zeroing()
            || matches!(
                spec.name.as_str(),
                "mla" | "mls" | "mad" | "msb" | "bsl" | "bsl1n" | "bsl2n" | "nbsl"
            ) {
            Some(inputs.read(self, live, dst)?)
        } else {
            None
        };
        let reduction =
            spec.name.ends_with('v') && !matches!(spec.name.as_str(), "mov" | "sdiv" | "udiv");
        let broadcast = matches!(spec.name.as_str(), "mov" | "dup" | "cpy" | "movprfx");
        let mut sources = Vec::new();
        for arg in spec.args.iter().skip(first) {
            if arg.starts_with("lsl") {
                continue;
            }
            let node = if let Some(name) = register_name(arg) {
                if name.starts_with('z') && !arg.contains('[') {
                    inputs.read(self, live, name)?
                } else {
                    inputs.scalar(self, live, arg, bits)?
                }
            } else {
                let mut value = immediate(arg).ok_or(OPERANDS)?;
                if broadcast && (0..=255).contains(&value) && spec.word & 0x1f000000 == 0x05000000 {
                    value = value as u8 as i8 as i128;
                }
                self.sve_constant(value, bits)?
            };
            sources.push(node);
        }
        if let Some(shift_arg) = spec.args.iter().find(|s| s.starts_with("lsl")) {
            let shift = shift_arg
                .split_whitespace()
                .nth(1)
                .and_then(immediate)
                .ok_or(OPERANDS)?;
            let last = sources.last_mut().ok_or(OPERANDS)?;
            *last = AstContext::binary(
                &self.ast,
                BinaryOp::Shl,
                last,
                &self.sve_constant(shift, last.bitvector_size())?,
            )?;
        }
        if sources.is_empty() {
            return Err(OPERANDS.into());
        }
        if reduction {
            let width = if matches!(spec.name.as_str(), "saddv" | "uaddv") {
                64
            } else {
                bits
            };
            let mut accumulator = self.sve_constant(
                if spec.name == "andv" {
                    -1
                } else if matches!(spec.name.as_str(), "sminv" | "uminv") {
                    (1i128 << (bits - u32::from(spec.name.starts_with('s')))) - 1
                } else if spec.name == "smaxv" {
                    -(1i128 << (bits - 1))
                } else {
                    0
                },
                width,
            )?;
            for lane in 0..lanes {
                let element = self.sve_resize(
                    &self.sve_lane(&sources[0], lane, bits)?,
                    width,
                    spec.name.starts_with('s'),
                )?;
                let next =
                    self.sve_binary(spec.name.trim_end_matches('v'), &accumulator, &element)?;
                accumulator = if let Some(predicate) = &predicate {
                    AstContext::ite(
                        &self.ast,
                        &self.sve_active(predicate, lane, bits)?,
                        &next,
                        &accumulator,
                    )?
                } else {
                    next
                };
            }
            return self.sve_publish(live, dst, &accumulator, inputs.tainted);
        }
        let mut parts = Vec::new();
        for lane in (0..lanes).rev() {
            let mut elements = Vec::new();
            for source in &sources {
                elements.push(if source.bitvector_size() == vl {
                    self.sve_lane(source, lane, bits)?
                } else {
                    self.sve_resize(source, bits, false)?
                });
            }
            let first_node = elements.first().ok_or(OPERANDS)?;
            let mut result = if broadcast {
                first_node.clone()
            } else if spec.name == "index" {
                let step = elements.get(1).ok_or(OPERANDS)?;
                AstContext::binary(
                    &self.ast,
                    BinaryOp::Add,
                    first_node,
                    &AstContext::binary(
                        &self.ast,
                        BinaryOp::Mul,
                        step,
                        &self.sve_constant(lane.into(), bits)?,
                    )?,
                )?
            } else if matches!(
                spec.name.as_str(),
                "abs" | "neg" | "not" | "clz" | "cls" | "cnt" | "rbit" | "revb" | "revh" | "revw"
            ) {
                self.sve_unary(&spec.name, first_node)?
            } else if spec.name == "sel" {
                AstContext::ite(
                    &self.ast,
                    &self.sve_active(predicate.as_ref().ok_or(OPERANDS)?, lane, bits)?,
                    first_node,
                    elements.get(1).ok_or(OPERANDS)?,
                )?
            } else if matches!(spec.name.as_str(), "mla" | "mls" | "mad" | "msb") {
                let previous = self.sve_lane(old.as_ref().ok_or(OPERANDS)?, lane, bits)?;
                let second = elements.get(1).ok_or(OPERANDS)?;
                let (a, b, c) = if matches!(spec.name.as_str(), "mad" | "msb") {
                    (&previous, first_node, second)
                } else {
                    (first_node, second, &previous)
                };
                let product = AstContext::binary(&self.ast, BinaryOp::Mul, a, b)?;
                AstContext::binary(
                    &self.ast,
                    if matches!(spec.name.as_str(), "mls" | "msb") {
                        BinaryOp::Sub
                    } else {
                        BinaryOp::Add
                    },
                    c,
                    &product,
                )?
            } else {
                self.sve_binary(&spec.name, first_node, elements.get(1).ok_or(OPERANDS)?)?
            };
            if spec.name == "eor3" {
                result = AstContext::binary(
                    &self.ast,
                    BinaryOp::Xor,
                    &result,
                    elements.get(2).ok_or(OPERANDS)?,
                )?;
            }
            if let Some(predicate) = &predicate
                && spec.name != "sel"
            {
                let inactive = if spec.zeroing() {
                    self.sve_constant(0, bits)?
                } else {
                    self.sve_lane(old.as_ref().ok_or(OPERANDS)?, lane, bits)?
                };
                result = AstContext::ite(
                    &self.ast,
                    &self.sve_active(predicate, lane, bits)?,
                    &result,
                    &inactive,
                )?;
            }
            parts.push(result);
        }
        self.sve_publish(
            live,
            dst,
            &AstContext::concat_many(&self.ast, &parts)?,
            inputs.tainted,
        )
    }

    fn sve_binary(&self, name: &str, a: &NodeHandle, b: &NodeHandle) -> Result<NodeHandle, String> {
        let bits = a.bitvector_size();
        if matches!(name, "smax" | "smin" | "umax" | "umin") {
            let greater = if name.starts_with('s') {
                AstContext::bvsgt(&self.ast, a, b)?
            } else {
                AstContext::bvugt(&self.ast, a, b)?
            };
            return AstContext::ite(
                &self.ast,
                &greater,
                if name.ends_with("max") { a } else { b },
                if name.ends_with("max") { b } else { a },
            );
        }
        if matches!(
            name,
            "sqadd" | "sqsub" | "uqadd" | "uqsub" | "sabd" | "uabd"
        ) {
            let signed = name.starts_with('s');
            let a = self.sve_resize(a, bits + 1, signed)?;
            let b = self.sve_resize(b, bits + 1, signed)?;
            let sub = name.ends_with("sub") || name.ends_with("abd");
            let mut exact = AstContext::binary(
                &self.ast,
                if sub { BinaryOp::Sub } else { BinaryOp::Add },
                &a,
                &b,
            )?;
            if name.ends_with("abd") {
                exact = self.sve_unary("abs", &exact)?;
                return self.sve_resize(&exact, bits, false);
            }
            return Ok(self.saturate_node(&exact, bits, signed)?.0);
        }
        let complement = matches!(name, "bic" | "orn" | "eon");
        let b = if complement {
            AstContext::unary(&self.ast, UnaryOp::Not, b)?
        } else {
            b.clone()
        };
        let reversed = matches!(name, "subr" | "sdivr" | "udivr" | "lslr" | "lsrr" | "asrr");
        let (a, b) = if reversed { (&b, a) } else { (a, &b) };
        let operation = match name {
            "add" | "sadd" | "uadd" => BinaryOp::Add,
            "sub" | "subr" => BinaryOp::Sub,
            "mul" => BinaryOp::Mul,
            "and" | "bic" => BinaryOp::And,
            "orr" | "orn" | "or" => BinaryOp::Or,
            "eor" | "eon" | "eor3" => BinaryOp::Xor,
            "lsl" | "lslr" => BinaryOp::Shl,
            "lsr" | "lsrr" => BinaryOp::Lshr,
            "asr" | "asrr" => BinaryOp::Ashr,
            "sdiv" | "sdivr" => BinaryOp::Sdiv,
            "udiv" | "udivr" => BinaryOp::Udiv,
            _ => return Err(OPERANDS.into()),
        };
        if matches!(operation, BinaryOp::Sdiv | BinaryOp::Udiv) {
            let zero = self.sve_constant(0, bits)?;
            return AstContext::ite(
                &self.ast,
                &AstContext::equal(&self.ast, b, &zero)?,
                &zero,
                &AstContext::binary(&self.ast, operation, a, b)?,
            );
        }
        AstContext::binary(&self.ast, operation, a, b)
    }

    fn sve_unary(&self, name: &str, input: &NodeHandle) -> Result<NodeHandle, String> {
        let bits = input.bitvector_size();
        match name {
            "neg" => AstContext::unary(&self.ast, UnaryOp::Neg, input),
            "not" => AstContext::unary(&self.ast, UnaryOp::Not, input),
            "abs" => AstContext::ite(
                &self.ast,
                &AstContext::bvslt(&self.ast, input, &self.sve_constant(0, bits)?)?,
                &AstContext::unary(&self.ast, UnaryOp::Neg, input)?,
                input,
            ),
            "clz" | "cls" => {
                let sign = if name == "cls" {
                    self.sve_lane(input, bits - 1, 1)?
                } else {
                    self.sve_constant(0, 1)?
                };
                let count = bits - u32::from(name == "cls");
                let mut result = self.sve_constant(count.into(), bits)?;
                for bit in 0..count {
                    result = AstContext::ite(
                        &self.ast,
                        &AstContext::distinct(&self.ast, &self.sve_lane(input, bit, 1)?, &sign)?,
                        &self.sve_constant((count - 1 - bit).into(), bits)?,
                        &result,
                    )?;
                }
                Ok(result)
            }
            "cnt" => {
                let mut result = self.sve_constant(0, bits)?;
                for bit in 0..bits {
                    result = AstContext::binary(
                        &self.ast,
                        BinaryOp::Add,
                        &result,
                        &self.sve_resize(&self.sve_lane(input, bit, 1)?, bits, false)?,
                    )?;
                }
                Ok(result)
            }
            _ => {
                let unit = match name {
                    "rbit" => 1,
                    "revb" => 8,
                    "revh" => 16,
                    "revw" => 32,
                    _ => return Err(OPERANDS.into()),
                };
                if unit > bits {
                    return Err(OPERANDS.into());
                }
                let mut parts = Vec::new();
                for index in 0..bits / unit {
                    parts.push(self.sve_lane(input, index, unit)?);
                }
                AstContext::concat_many(&self.ast, &parts)
            }
        }
    }
}
