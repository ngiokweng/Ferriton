//! SHA512, SHA3, SM3 and SM4 transformations over symbolic bitvectors.

use super::*;

fn name(kind: u32) -> Option<&'static str> {
    ferriton_aarch64_core::aarch64_instructions()
        .iter()
        .find(|i| i.id == kind)
        .map(|i| i.mnemonic)
}

/// Identify Advanced SIMD cryptographic extension instructions.
pub(super) fn supports(kind: u32) -> bool {
    matches!(
        name(kind),
        Some(
            "sha512h"
                | "sha512h2"
                | "sha512su0"
                | "sha512su1"
                | "eor3"
                | "bcax"
                | "rax1"
                | "xar"
                | "sm3ss1"
                | "sm3tt1a"
                | "sm3tt1b"
                | "sm3tt2a"
                | "sm3tt2b"
                | "sm3partw1"
                | "sm3partw2"
                | "sm4e"
                | "sm4ekey"
        )
    )
}

impl ArmContext {
    /// Check vector and indexed operand shapes before publishing effects.
    pub(super) fn validate_aarch64_crypto_ext_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let mnemonic = name(kind).ok_or(OPERANDS)?;
        let valid = live.edit(|i| {
            let ops = i.operands();
            let count = match mnemonic {
                "eor3" | "bcax" | "sm3ss1" | "xar" => 4,
                "sha512su0" | "sm4e" => 2,
                _ => 3,
            };
            if ops.len() != count {
                return false;
            }
            for (index, op) in ops.iter().enumerate() {
                if mnemonic == "xar" && index == 3 {
                    if op.kind() != OperandType::Immediate || op.immediate().get_value() >= 64 {
                        return false;
                    }
                    continue;
                }
                if op.kind() != OperandType::Register
                    || op.bit_size() != 128
                    || !matches!(
                        op.register().get_name().as_bytes().first(),
                        Some(b'q' | b'v')
                    )
                {
                    return false;
                }
                let p = op.register().properties();
                if p.get_shift_type() != 0 || p.get_extend_type() != 0 {
                    return false;
                }
                if mnemonic.starts_with("sm3tt") && index == 2 {
                    if !(0..4).contains(&p.get_vector_index()) || p.get_vas_size() != 4 {
                        return false;
                    }
                } else if p.get_vector_index() != -1 {
                    return false;
                }
            }
            true
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    /// Apply the architectural crypto transformation without concretizing input nodes.
    pub(super) fn aarch64_crypto_ext_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        self.validate_aarch64_crypto_ext_operands(live, kind)?;
        let mnemonic = name(kind).ok_or(OPERANDS)?;
        let ops = live.edit(|i| i.operands().to_vec())?;
        let destructive = mnemonic.starts_with("sha512")
            || mnemonic.starts_with("sm3tt")
            || mnemonic.starts_with("sm3part")
            || mnemonic == "sm4e";
        let mut tainted = false;
        let mut nodes = Vec::new();
        for (index, op) in ops.iter().enumerate() {
            if index != 0 || destructive {
                let mut op = op.clone();
                nodes.push(Some(self.input_live(live, &mut op)?));
                tainted |= self.state()?.taint.is_tainted(&op);
            } else {
                nodes.push(None);
            }
        }
        let n = nodes[1].as_ref().ok_or(OPERANDS)?;
        let m = nodes.get(2).and_then(Option::as_ref);
        let d = nodes[0].as_ref();
        let binary = |op, a: &NodeHandle, b: &NodeHandle| AstContext::binary(&self.ast, op, a, b);
        let xor = |a: &NodeHandle, b: &NodeHandle| binary(BinaryOp::Xor, a, b);
        let add = |a: &NodeHandle, b: &NodeHandle| binary(BinaryOp::Add, a, b);
        let and = |a: &NodeHandle, b: &NodeHandle| binary(BinaryOp::And, a, b);
        let not = |a: &NodeHandle| AstContext::unary(&self.ast, UnaryOp::Not, a);
        let lane = |a: &NodeHandle, i: u32, bits: u32| {
            AstContext::extract(&self.ast, (i + 1) * bits - 1, i * bits, a)
        };
        let rol = |a: &NodeHandle, n| AstContext::bvrol(&self.ast, a, n);
        let ror = |a: &NodeHandle, n| AstContext::bvror(&self.ast, a, n);
        let pack = |mut parts: Vec<NodeHandle>| {
            parts.reverse();
            AstContext::concat_many(&self.ast, &parts)
        };
        let result = match mnemonic {
            "eor3" | "bcax" => {
                let m = m.ok_or(OPERANDS)?;
                let a = nodes[3].as_ref().ok_or(OPERANDS)?;
                if mnemonic == "eor3" {
                    xor(&xor(n, m)?, a)?
                } else {
                    xor(n, &and(m, &not(a)?)?)?
                }
            }
            "rax1" | "xar" => {
                let m = m.ok_or(OPERANDS)?;
                let mut result = Vec::new();
                let shift = if mnemonic == "xar" {
                    ops[3].immediate().get_value() as u32
                } else {
                    1
                };
                for i in 0..2 {
                    let a = lane(n, i, 64)?;
                    let b = lane(m, i, 64)?;
                    result.push(if mnemonic == "xar" {
                        ror(&xor(&a, &b)?, shift)?
                    } else {
                        xor(&a, &rol(&b, 1)?)?
                    });
                }
                pack(result)?
            }
            "sha512su0" => {
                let d = d.ok_or(OPERANDS)?;
                let mut result = Vec::new();
                for i in 0..2 {
                    let a = if i == 0 {
                        lane(d, 1, 64)?
                    } else {
                        lane(n, 0, 64)?
                    };
                    let shift = AstContext::bitvector(&self.ast, 7u32.into(), 64)?;
                    let sigma = xor(
                        &xor(&ror(&a, 1)?, &ror(&a, 8)?)?,
                        &binary(BinaryOp::Lshr, &a, &shift)?,
                    )?;
                    result.push(add(&lane(d, i, 64)?, &sigma)?);
                }
                pack(result)?
            }
            "sha512su1" => {
                let d = d.ok_or(OPERANDS)?;
                let m = m.ok_or(OPERANDS)?;
                let mut result = Vec::new();
                for i in 0..2 {
                    let a = lane(n, i, 64)?;
                    let shift = AstContext::bitvector(&self.ast, 6u32.into(), 64)?;
                    let sigma = xor(
                        &xor(&ror(&a, 19)?, &ror(&a, 61)?)?,
                        &binary(BinaryOp::Lshr, &a, &shift)?,
                    )?;
                    result.push(add(&add(&lane(d, i, 64)?, &sigma)?, &lane(m, i, 64)?)?);
                }
                pack(result)?
            }
            "sha512h" | "sha512h2" => {
                let d = d.ok_or(OPERANDS)?;
                let m = m.ok_or(OPERANDS)?;
                let lo = lane(m, 0, 64)?;
                let hi = lane(m, 1, 64)?;
                let (high, low) = if mnemonic == "sha512h" {
                    let sigma =
                        |a: &NodeHandle| xor(&xor(&ror(a, 14)?, &ror(a, 18)?)?, &ror(a, 41)?);
                    let choose = |a: &NodeHandle, b: &NodeHandle, c: &NodeHandle| {
                        xor(&and(a, b)?, &and(&not(a)?, c)?)
                    };
                    let high = add(
                        &add(
                            &choose(&hi, &lane(n, 0, 64)?, &lane(n, 1, 64)?)?,
                            &sigma(&hi)?,
                        )?,
                        &lane(d, 1, 64)?,
                    )?;
                    let tmp = add(&high, &lo)?;
                    let low = add(
                        &add(&choose(&tmp, &hi, &lane(n, 0, 64)?)?, &sigma(&tmp)?)?,
                        &lane(d, 0, 64)?,
                    )?;
                    (high, low)
                } else {
                    let sigma =
                        |a: &NodeHandle| xor(&xor(&ror(a, 28)?, &ror(a, 34)?)?, &ror(a, 39)?);
                    let majority = |a: &NodeHandle, b: &NodeHandle, c: &NodeHandle| {
                        xor(&xor(&and(a, b)?, &and(a, c)?)?, &and(b, c)?)
                    };
                    let high = add(
                        &add(&majority(&lane(n, 0, 64)?, &hi, &lo)?, &sigma(&lo)?)?,
                        &lane(d, 1, 64)?,
                    )?;
                    let low = add(
                        &add(&majority(&high, &lo, &hi)?, &sigma(&high)?)?,
                        &lane(d, 0, 64)?,
                    )?;
                    (high, low)
                };
                pack(vec![low, high])?
            }
            "sm3ss1" => {
                let a = nodes[3].as_ref().ok_or(OPERANDS)?;
                let value = rol(
                    &add(
                        &add(
                            &rol(&lane(n, 3, 32)?, 12)?,
                            &lane(m.ok_or(OPERANDS)?, 3, 32)?,
                        )?,
                        &lane(a, 3, 32)?,
                    )?,
                    7,
                )?;
                AstContext::concat(
                    &self.ast,
                    &value,
                    &AstContext::bitvector(&self.ast, 0u32.into(), 96)?,
                )?
            }
            "sm3tt1a" | "sm3tt1b" | "sm3tt2a" | "sm3tt2b" => {
                let d = d.ok_or(OPERANDS)?;
                let a = lane(d, 3, 32)?;
                let b = lane(d, 2, 32)?;
                let c = lane(d, 1, 32)?;
                let part1 = mnemonic.starts_with("sm3tt1");
                let mix = if mnemonic.ends_with('a') {
                    xor(&xor(&a, &b)?, &c)?
                } else if part1 {
                    binary(
                        BinaryOp::Or,
                        &binary(BinaryOp::Or, &and(&a, &b)?, &and(&a, &c)?)?,
                        &and(&b, &c)?,
                    )?
                } else {
                    binary(BinaryOp::Or, &and(&a, &b)?, &and(&not(&a)?, &c)?)?
                };
                let ss = lane(n, 3, 32)?;
                let ss = if part1 { xor(&ss, &rol(&a, 12)?)? } else { ss };
                let t = add(
                    &add(&add(&mix, &lane(d, 0, 32)?)?, &ss)?,
                    m.ok_or(OPERANDS)?,
                )?;
                let t = if part1 {
                    t
                } else {
                    xor(&xor(&t, &rol(&t, 9)?)?, &rol(&t, 17)?)?
                };
                pack(vec![c, rol(&b, if part1 { 9 } else { 19 })?, a, t])?
            }
            "sm3partw1" => {
                let d = d.ok_or(OPERANDS)?;
                let m = m.ok_or(OPERANDS)?;
                let mut result: Vec<NodeHandle> = Vec::new();
                for i in 0..4 {
                    let tail = if i < 3 {
                        lane(m, i + 1, 32)?
                    } else {
                        result[0].clone()
                    };
                    let a = xor(&xor(&lane(d, i, 32)?, &lane(n, i, 32)?)?, &rol(&tail, 15)?)?;
                    result.push(xor(&xor(&a, &rol(&a, 15)?)?, &rol(&a, 23)?)?);
                }
                pack(result)?
            }
            "sm3partw2" => {
                let d = d.ok_or(OPERANDS)?;
                let m = m.ok_or(OPERANDS)?;
                let mut result = Vec::new();
                let mut first = None;
                for i in 0..4 {
                    let tmp = xor(&lane(n, i, 32)?, &rol(&lane(m, i, 32)?, 7)?)?;
                    if i == 0 {
                        first = Some(rol(&tmp, 15)?);
                    }
                    let mut value = xor(&lane(d, i, 32)?, &tmp)?;
                    if i == 3 {
                        let tmp = first.as_ref().ok_or(OPERANDS)?;
                        value = xor(&value, &xor(&xor(tmp, &rol(tmp, 15)?)?, &rol(tmp, 23)?)?)?;
                    }
                    result.push(value);
                }
                pack(result)?
            }
            "sm4e" | "sm4ekey" => {
                let state = if mnemonic == "sm4e" {
                    d.ok_or(OPERANDS)?
                } else {
                    n
                };
                let keys = if mnemonic == "sm4e" {
                    n
                } else {
                    m.ok_or(OPERANDS)?
                };
                self.crypto_sm4_rounds(state, keys, mnemonic == "sm4e")?
            }
            _ => return Err(OPERANDS.into()),
        };
        let parent = self.parent_register(ops[0].register())?;
        let result = AstContext::zx(&self.ast, parent.get_bit_size() - 128, &result)?;
        let expression = self.create_register_expression_live(
            live,
            &result,
            &parent,
            "Cryptographic extension".into(),
        )?;
        expression.set_tainted(self.set_register_taint(&parent, tainted)?);
        Ok(())
    }

    /// Execute four SM4 encryption or key-schedule rounds over one 128-bit block.
    pub(super) fn crypto_sm4_rounds(
        &self,
        state: &NodeHandle,
        keys: &NodeHandle,
        encryption: bool,
    ) -> Result<NodeHandle, String> {
        let xor =
            |a: &NodeHandle, b: &NodeHandle| AstContext::binary(&self.ast, BinaryOp::Xor, a, b);
        let lane = |a: &NodeHandle, i: u32| AstContext::extract(&self.ast, i * 32 + 31, i * 32, a);
        let mut words = (0..4)
            .map(|i| lane(state, i))
            .collect::<Result<Vec<_>, _>>()?;
        for i in 0..4 {
            let a = xor(
                &xor(&xor(&words[1], &words[2])?, &words[3])?,
                &lane(keys, i)?,
            )?;
            let a = self.sm4_substitute(&a)?;
            let mut transformed = a.clone();
            for shift in if encryption {
                &[2, 10, 18, 24][..]
            } else {
                &[13, 23][..]
            } {
                transformed = xor(&transformed, &AstContext::bvrol(&self.ast, &a, *shift)?)?;
            }
            let next = xor(&words[0], &transformed)?;
            words.remove(0);
            words.push(next);
        }
        words.reverse();
        AstContext::concat_many(&self.ast, &words)
    }

    fn sm4_substitute(&self, input: &NodeHandle) -> Result<NodeHandle, String> {
        const TABLE: [u8; 256] = [
            0xd6, 0x90, 0xe9, 0xfe, 0xcc, 0xe1, 0x3d, 0xb7, 0x16, 0xb6, 0x14, 0xc2, 0x28, 0xfb,
            0x2c, 0x05, 0x2b, 0x67, 0x9a, 0x76, 0x2a, 0xbe, 0x04, 0xc3, 0xaa, 0x44, 0x13, 0x26,
            0x49, 0x86, 0x06, 0x99, 0x9c, 0x42, 0x50, 0xf4, 0x91, 0xef, 0x98, 0x7a, 0x33, 0x54,
            0x0b, 0x43, 0xed, 0xcf, 0xac, 0x62, 0xe4, 0xb3, 0x1c, 0xa9, 0xc9, 0x08, 0xe8, 0x95,
            0x80, 0xdf, 0x94, 0xfa, 0x75, 0x8f, 0x3f, 0xa6, 0x47, 0x07, 0xa7, 0xfc, 0xf3, 0x73,
            0x17, 0xba, 0x83, 0x59, 0x3c, 0x19, 0xe6, 0x85, 0x4f, 0xa8, 0x68, 0x6b, 0x81, 0xb2,
            0x71, 0x64, 0xda, 0x8b, 0xf8, 0xeb, 0x0f, 0x4b, 0x70, 0x56, 0x9d, 0x35, 0x1e, 0x24,
            0x0e, 0x5e, 0x63, 0x58, 0xd1, 0xa2, 0x25, 0x22, 0x7c, 0x3b, 0x01, 0x21, 0x78, 0x87,
            0xd4, 0x00, 0x46, 0x57, 0x9f, 0xd3, 0x27, 0x52, 0x4c, 0x36, 0x02, 0xe7, 0xa0, 0xc4,
            0xc8, 0x9e, 0xea, 0xbf, 0x8a, 0xd2, 0x40, 0xc7, 0x38, 0xb5, 0xa3, 0xf7, 0xf2, 0xce,
            0xf9, 0x61, 0x15, 0xa1, 0xe0, 0xae, 0x5d, 0xa4, 0x9b, 0x34, 0x1a, 0x55, 0xad, 0x93,
            0x32, 0x30, 0xf5, 0x8c, 0xb1, 0xe3, 0x1d, 0xf6, 0xe2, 0x2e, 0x82, 0x66, 0xca, 0x60,
            0xc0, 0x29, 0x23, 0xab, 0x0d, 0x53, 0x4e, 0x6f, 0xd5, 0xdb, 0x37, 0x45, 0xde, 0xfd,
            0x8e, 0x2f, 0x03, 0xff, 0x6a, 0x72, 0x6d, 0x6c, 0x5b, 0x51, 0x8d, 0x1b, 0xaf, 0x92,
            0xbb, 0xdd, 0xbc, 0x7f, 0x11, 0xd9, 0x5c, 0x41, 0x1f, 0x10, 0x5a, 0xd8, 0x0a, 0xc1,
            0x31, 0x88, 0xa5, 0xcd, 0x7b, 0xbd, 0x2d, 0x74, 0xd0, 0x12, 0xb8, 0xe5, 0xb4, 0xb0,
            0x89, 0x69, 0x97, 0x4a, 0x0c, 0x96, 0x77, 0x7e, 0x65, 0xb9, 0xf1, 0x09, 0xc5, 0x6e,
            0xc6, 0x84, 0x18, 0xf0, 0x7d, 0xec, 0x3a, 0xdc, 0x4d, 0x20, 0x79, 0xee, 0x5f, 0x3e,
            0xd7, 0xcb, 0x39, 0x48,
        ];
        let mut bytes = Vec::new();
        for byte in 0..4 {
            let index = AstContext::extract(&self.ast, byte * 8 + 7, byte * 8, input)?;
            let mut level = TABLE
                .iter()
                .map(|v| AstContext::bitvector(&self.ast, (*v).into(), 8))
                .collect::<Result<Vec<_>, _>>()?;
            // Shannon expansion keeps every symbolic S-box input in the expression.
            for bit in 0..8 {
                let select = AstContext::equal(
                    &self.ast,
                    &AstContext::extract(&self.ast, bit, bit, &index)?,
                    &AstContext::bitvector(&self.ast, 1u32.into(), 1)?,
                )?;
                level = level
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|p| AstContext::ite(&self.ast, &select, &p[1], &p[0]))
                    .collect::<Result<Vec<_>, _>>()?;
            }
            bytes.push(level.remove(0));
        }
        bytes.reverse();
        AstContext::concat_many(&self.ast, &bytes)
    }
}
