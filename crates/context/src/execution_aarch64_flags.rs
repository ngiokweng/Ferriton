//! FlagM, FlagM2 and tagged-pointer arithmetic expressed through symbolic inputs.

use super::*;

#[path = "execution_aarch64_mte.rs"]
mod mte;
#[path = "execution_aarch64_mte_memory.rs"]
mod mte_memory;

fn name(kind: u32) -> Option<&'static str> {
    ferriton_aarch64_core::aarch64_instructions()
        .iter()
        .find(|i| i.id == kind)
        .map(|i| i.mnemonic)
}

/// Identify flag manipulation and pointer difference instructions.
pub(super) fn supports(kind: u32) -> bool {
    matches!(
        name(kind),
        Some(
            "cfinv"
                | "axflag"
                | "xaflag"
                | "rmif"
                | "setf8"
                | "setf16"
                | "gmi"
                | "subp"
                | "subps"
                | "addg"
                | "subg"
                | "irg"
                | "ldg"
                | "stg"
                | "st2g"
                | "stzg"
                | "stz2g"
                | "stgp"
                | "ldgm"
                | "stgm"
                | "stzgm"
                | "dc"
        )
    )
}

impl ArmContext {
    /// Check scalar widths and immediates before changing instruction effects.
    pub(super) fn validate_aarch64_flags_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        if mte_memory::supports(name(kind).unwrap_or("")) {
            return self.validate_aarch64_tag_memory_operands(live, name(kind).unwrap_or(""));
        }
        let valid = live.edit(|i| {
            let ops = i.operands();
            let reg = |index: usize, bits| {
                ops.get(index).is_some_and(|o| {
                    o.kind() == OperandType::Register
                        && o.bit_size() == bits
                        && o.register().properties().get_vas_type() == 0
                })
            };
            match name(kind) {
                Some("irg") => {
                    matches!(ops.len(), 2 | 3)
                        && reg(0, 64)
                        && reg(1, 64)
                        && ops[..2].iter().all(|o| {
                            let name = o.register().get_name();
                            name == "sp" || (name.starts_with('x') && name != "xzr")
                        })
                        && (ops.len() == 2 || (reg(2, 64) && ops[2].register().get_name() != "sp"))
                }
                Some("addg" | "subg") => {
                    ops.len() == 4
                        && reg(0, 64)
                        && reg(1, 64)
                        && ops[..2].iter().all(|o| {
                            let name = o.register().get_name();
                            name == "sp" || (name.starts_with('x') && name != "xzr")
                        })
                        && ops[2..].iter().all(|o| o.kind() == OperandType::Immediate)
                        && ops[2].immediate().get_value() <= 1008
                        && ops[2].immediate().get_value().is_multiple_of(16)
                        && ops[3].immediate().get_value() < 16
                }
                Some("cfinv" | "axflag" | "xaflag") => ops.is_empty(),
                Some("setf8" | "setf16") => ops.len() == 1 && reg(0, 32),
                Some("rmif") => {
                    ops.len() == 3
                        && reg(0, 64)
                        && ops[1..].iter().all(|o| o.kind() == OperandType::Immediate)
                        && ops[1].immediate().get_value() < 64
                        && ops[2].immediate().get_value() < 16
                }
                _ => ops.len() == 3 && (0..3).all(|n| reg(n, 64)),
            }
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    /// Publish flags from one input snapshot so overlapping flag writes cannot alter later inputs.
    pub(super) fn aarch64_flags_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        self.validate_aarch64_flags_operands(live, kind)?;
        let mnemonic = name(kind).ok_or(OPERANDS)?;
        if mte_memory::supports(mnemonic) {
            return self.aarch64_tag_memory_live(live, mnemonic);
        }
        if mnemonic == "irg" {
            return self.aarch64_insert_random_tag_live(live);
        }
        if matches!(mnemonic, "addg" | "subg") {
            return self.aarch64_tag_arithmetic_live(live, mnemonic == "subg");
        }
        let ast = self.ast.clone();
        let binary = |op, a: &NodeHandle, b: &NodeHandle| AstContext::binary(&ast, op, a, b);
        let not = |a: &NodeHandle| AstContext::unary(&ast, UnaryOp::Not, a);
        let constant = |value: u64, bits| AstContext::bitvector(&ast, value.into(), bits);
        let mut values = Vec::new();
        let mut tainted = false;
        if matches!(mnemonic, "cfinv" | "axflag" | "xaflag") {
            let mut read = |name: &str| -> Result<NodeHandle, String> {
                let reg = self.register(name)?;
                tainted |= self.state()?.taint.is_register_tainted(&reg);
                self.input_live(live, &mut OperandWrapper::from_register(&reg))
            };
            if mnemonic == "cfinv" {
                values.push(("c", not(&read("c")?)?));
            } else {
                let c = read("c")?;
                let z = read("z")?;
                if mnemonic == "axflag" {
                    let v = read("v")?;
                    values = vec![
                        ("n", constant(0, 1)?),
                        ("z", binary(BinaryOp::Or, &z, &v)?),
                        ("c", binary(BinaryOp::And, &c, &not(&v)?)?),
                        ("v", constant(0, 1)?),
                    ];
                } else {
                    values = vec![
                        ("n", binary(BinaryOp::And, &not(&c)?, &not(&z)?)?),
                        ("z", binary(BinaryOp::And, &z, &c)?),
                        ("c", binary(BinaryOp::Or, &c, &z)?),
                        ("v", binary(BinaryOp::And, &not(&c)?, &z)?),
                    ];
                }
            }
        } else if matches!(mnemonic, "rmif" | "setf8" | "setf16") {
            let ops = live.edit(|i| i.operands().to_vec())?;
            let input = self.input_live(live, &mut ops[0].clone())?;
            tainted = self.state()?.taint.is_tainted(&ops[0]);
            if mnemonic == "rmif" {
                self.input_live(live, &mut ops[1].clone())?;
                self.input_live(live, &mut ops[2].clone())?;
                let rotated =
                    AstContext::bvror(&ast, &input, ops[1].immediate().get_value() as u32)?;
                let mask = ops[2].immediate().get_value();
                for (flag, bit) in [("n", 3), ("z", 2), ("c", 1), ("v", 0)] {
                    if mask & (1 << bit) != 0 {
                        values.push((flag, AstContext::extract(&ast, bit, bit, &rotated)?));
                    }
                }
            } else {
                let bits = if mnemonic == "setf8" { 8 } else { 16 };
                let sign = AstContext::extract(&ast, bits - 1, bits - 1, &input)?;
                let zero = AstContext::ite(
                    &ast,
                    &AstContext::equal(
                        &ast,
                        &AstContext::extract(&ast, bits - 1, 0, &input)?,
                        &constant(0, bits)?,
                    )?,
                    &constant(1, 1)?,
                    &constant(0, 1)?,
                )?;
                let overflow = binary(
                    BinaryOp::Xor,
                    &sign,
                    &AstContext::extract(&ast, bits, bits, &input)?,
                )?;
                values = vec![("n", sign), ("z", zero), ("v", overflow)];
            }
        } else {
            let ops = live.edit(|i| i.operands().to_vec())?;
            let a = self.input_live(live, &mut ops[1].clone())?;
            let b = self.input_live(live, &mut ops[2].clone())?;
            tainted =
                self.state()?.taint.is_tainted(&ops[1]) || self.state()?.taint.is_tainted(&ops[2]);
            let result = if mnemonic == "gmi" {
                let tag = AstContext::zx(&ast, 60, &AstContext::extract(&ast, 59, 56, &a)?)?;
                binary(
                    BinaryOp::Or,
                    &b,
                    &binary(BinaryOp::Shl, &constant(1, 64)?, &tag)?,
                )?
            } else {
                let a = AstContext::sx(&ast, 8, &AstContext::extract(&ast, 55, 0, &a)?)?;
                let b = AstContext::sx(&ast, 8, &AstContext::extract(&ast, 55, 0, &b)?)?;
                let result = binary(BinaryOp::Sub, &a, &b)?;
                if mnemonic == "subps" {
                    let negative = AstContext::extract(&ast, 63, 63, &result)?;
                    let zero = AstContext::ite(
                        &ast,
                        &AstContext::equal(&ast, &result, &constant(0, 64)?)?,
                        &constant(1, 1)?,
                        &constant(0, 1)?,
                    )?;
                    let carry = AstContext::ite(
                        &ast,
                        &AstContext::bvuge(&ast, &a, &b)?,
                        &constant(1, 1)?,
                        &constant(0, 1)?,
                    )?;
                    let overflow = AstContext::extract(
                        &ast,
                        63,
                        63,
                        &binary(
                            BinaryOp::And,
                            &binary(BinaryOp::Xor, &a, &b)?,
                            &binary(BinaryOp::Xor, &a, &result)?,
                        )?,
                    )?;
                    values = vec![("n", negative), ("z", zero), ("c", carry), ("v", overflow)];
                }
                result
            };
            let expression =
                self.expression_live(live, &result, &ops[0], "Tagged pointer operation")?;
            expression.set_tainted(self.set_register_taint(ops[0].register(), tainted)?);
        }
        for (name, value) in values {
            let reg = self.register(name)?;
            let expression = self.create_register_expression_live(
                live,
                &value,
                &reg,
                "Flag manipulation".into(),
            )?;
            expression.set_tainted(self.set_register_taint(&reg, tainted)?);
        }
        Ok(())
    }
}
