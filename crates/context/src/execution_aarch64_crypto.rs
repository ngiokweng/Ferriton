//! CRC, AES and polynomial operations represented entirely by symbolic bitvectors.

use super::*;

/// Return whether `kind` has a cryptographic bitvector handler in this module.
pub(super) fn supports(kind: u32) -> bool {
    matches!(kind, 10..=13 | 51..=58 | 233..=235 | 268..=277)
}

fn crc_width(kind: u32) -> u32 {
    match kind {
        51 | 52 => 8,
        53 | 56 => 16,
        54 | 57 => 32,
        _ => 64,
    }
}

impl ArmContext {
    /// Validate scalar widths and vector arrangements before changing instruction state.
    pub(super) fn validate_aarch64_crypto_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let valid = live.edit(|instruction| {
            let ops = instruction.operands();
            let scalar = |index: usize, width: u32| {
                ops.get(index).is_some_and(|op| {
                    op.kind() == OperandType::Register
                        && op.bit_size() == width
                        && matches!(
                            op.register().get_name().as_bytes().first(),
                            Some(b'w' | b'x')
                        )
                        && op.register().properties().get_vas_type() == 0
                        && op.register().properties().get_vector_index() == -1
                })
            };
            if matches!(kind, 51..=58) {
                return ops.len() == 3
                    && scalar(0, 32)
                    && scalar(1, 32)
                    && scalar(2, if crc_width(kind) == 64 { 64 } else { 32 });
            }
            if matches!(kind, 268..=277) {
                let scalar_fp = |index: usize| {
                    ops.get(index).is_some_and(|op| {
                        op.kind() == OperandType::Register
                            && op.bit_size() == 32
                            && op.register().get_name().starts_with('s')
                            && op.register().properties().get_vas_type() == 0
                            && op.register().properties().get_vector_index() == -1
                    })
                };
                let vector = |index: usize| {
                    ops.get(index).is_some_and(|op| {
                        op.kind() == OperandType::Register
                            && op.bit_size() == 128
                            && matches!(
                                op.register().get_name().as_bytes().first(),
                                Some(b'v' | b'q')
                            )
                            && matches!(op.register().properties().get_vas_type(), 0 | 9)
                            && op.register().properties().get_vector_index() == -1
                    })
                };
                return match kind {
                    269 => ops.len() == 2 && scalar_fp(0) && scalar_fp(1),
                    268 | 270 | 271 => ops.len() == 3 && vector(0) && scalar_fp(1) && vector(2),
                    273 | 276 => ops.len() == 2 && vector(0) && vector(1),
                    _ => ops.len() == 3 && vector(0) && vector(1) && vector(2),
                };
            }
            if ops.len() != if matches!(kind, 10..=13) { 2 } else { 3 }
                || ops.iter().any(|op| {
                    op.kind() != OperandType::Register
                        || op.bit_size() != 128
                        || !matches!(
                            op.register().get_name().as_bytes().first(),
                            Some(b'v' | b'q')
                        )
                        || op.register().properties().get_vector_index() != -1
                })
            {
                return false;
            }
            let vas = |index: usize| ops[index].register().properties().get_vas_type();
            match kind {
                10..=13 => (0..2).all(|index| matches!(vas(index), 0 | 1)),
                235 => matches!(vas(0), 1 | 2) && vas(1) == vas(0) && vas(2) == vas(0),
                233 | 234 => {
                    let high = kind == 233;
                    ((vas(0) == 5 && vas(1) == if high { 1 } else { 2 })
                        || (vas(0) == 14 && vas(1) == if high { 12 } else { 13 }))
                        && vas(2) == vas(1)
                }
                _ => false,
            }
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    /// Execute a validated crypto instruction and publish its symbolic result and taint.
    pub(super) fn aarch64_crypto_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        if matches!(kind, 51..=58) {
            return self.aarch64_crc_live(live, kind);
        }
        if matches!(kind, 268..=277) {
            return self.aarch64_sha_live(live, kind);
        }
        let dst = Self::operand_live(live, 0)?;
        let node = if matches!(kind, 10 | 11) {
            // Arm AES round instructions apply the key before SubBytes and ShiftRows.
            let state = self.input_at(live, 0)?;
            let key = self.input_at(live, 1)?;
            self.crypto_aes_round(kind, &state, &key)?
        } else if matches!(kind, 12 | 13) {
            let state = self.input_at(live, 1)?;
            self.crypto_aes_mix(kind, &state)?
        } else {
            self.aarch64_polynomial_node(live, kind)?
        };
        let count = if matches!(kind, 10..=13) { 2 } else { 3 };
        let first = if matches!(kind, 10 | 11) { 0 } else { 1 };
        let mut tainted = false;
        for index in first..count {
            tainted |= self
                .state()?
                .taint
                .is_tainted(&Self::operand_live(live, index)?);
        }
        let comment = match kind {
            10 => "AESD operation",
            11 => "AESE operation",
            12 => "AESIMC operation",
            13 => "AESMC operation",
            233 => "PMULL2 operation",
            234 => "PMULL operation",
            _ => "PMUL operation",
        };
        let expression = self.expression_live(live, &node, &dst, comment)?;
        expression.set_tainted(self.state_mut()?.taint.set_taint(&dst, tainted));
        Ok(())
    }

    /// Transform one AES block, applying the round key before substitution and row permutation.
    pub(super) fn crypto_aes_round(
        &self,
        kind: u32,
        state: &NodeHandle,
        key: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        let state = AstContext::binary(&self.ast, BinaryOp::Xor, state, key)?;
        let mut bytes = Vec::with_capacity(16);
        for index in 0..16 {
            let row = index % 4;
            let column = index / 4;
            let source_column = if kind == 11 {
                (column + row) % 4
            } else {
                (column + 4 - row) % 4
            };
            let source = self.crypto_byte(&state, source_column * 4 + row)?;
            bytes.push(self.crypto_sbox(&source, kind == 10)?);
        }
        self.crypto_pack(bytes)
    }

    /// Apply the forward or inverse AES column transformation to one block.
    pub(super) fn crypto_aes_mix(
        &self,
        kind: u32,
        state: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        let mut bytes = Vec::with_capacity(16);
        let coefficients: [u8; 4] = if kind == 12 {
            [14, 11, 13, 9]
        } else {
            [2, 3, 1, 1]
        };
        for column in 0..4 {
            for row in 0..4 {
                let mut value = self.crypto_constant(0, 8)?;
                for (offset, coefficient) in coefficients.iter().enumerate() {
                    let source = self.crypto_byte(state, column * 4 + (row + offset as u32) % 4)?;
                    let product = self.crypto_gf_constant(&source, *coefficient)?;
                    value = AstContext::binary(&self.ast, BinaryOp::Xor, &value, &product)?;
                }
                bytes.push(value);
            }
        }
        self.crypto_pack(bytes)
    }

    fn aarch64_crc_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let dst = Self::operand_live(live, 0)?;
        let mut crc = self.input_at(live, 1)?;
        let data = self.input_at(live, 2)?;
        let polynomial = self.crypto_constant(
            if matches!(kind, 52..=55) {
                0x82f63b78
            } else {
                0xedb88320
            },
            32,
        )?;
        let one = self.crypto_constant(1, 32)?;
        for bit in 0..crc_width(kind) {
            // Reflected division consumes the least significant data bit first.
            let feedback = AstContext::binary(
                &self.ast,
                BinaryOp::Xor,
                &AstContext::extract(&self.ast, 0, 0, &crc)?,
                &AstContext::extract(&self.ast, bit, bit, &data)?,
            )?;
            let mask = AstContext::unary(
                &self.ast,
                UnaryOp::Neg,
                &AstContext::zx(&self.ast, 31, &feedback)?,
            )?;
            crc = AstContext::binary(
                &self.ast,
                BinaryOp::Xor,
                &AstContext::binary(&self.ast, BinaryOp::Lshr, &crc, &one)?,
                &AstContext::binary(&self.ast, BinaryOp::And, &mask, &polynomial)?,
            )?;
        }
        let tainted = self
            .state()?
            .taint
            .is_tainted(&Self::operand_live(live, 1)?)
            | self
                .state()?
                .taint
                .is_tainted(&Self::operand_live(live, 2)?);
        let expression = self.expression_live(live, &crc, &dst, "CRC32 operation")?;
        expression.set_tainted(self.state_mut()?.taint.set_taint(&dst, tainted));
        Ok(())
    }

    fn crypto_constant(&self, value: u32, width: u32) -> Result<NodeHandle, String> {
        AstContext::bitvector(&self.ast, value.into(), width)
    }

    fn crypto_word(&self, node: &NodeHandle, index: u32) -> Result<NodeHandle, String> {
        AstContext::extract(&self.ast, index * 32 + 31, index * 32, node)
    }

    fn crypto_pack_words(&self, mut words: Vec<NodeHandle>) -> Result<NodeHandle, String> {
        words.reverse();
        AstContext::concat_many(&self.ast, &words)
    }

    fn crypto_rotate_word(&self, value: &NodeHandle, bits: u32) -> Result<NodeHandle, String> {
        AstContext::binary(
            &self.ast,
            BinaryOp::Or,
            &AstContext::binary(
                &self.ast,
                BinaryOp::Lshr,
                value,
                &self.crypto_constant(bits, 32)?,
            )?,
            &AstContext::binary(
                &self.ast,
                BinaryOp::Shl,
                value,
                &self.crypto_constant(32 - bits, 32)?,
            )?,
        )
    }

    fn crypto_xor_many(&self, values: &[NodeHandle]) -> Result<NodeHandle, String> {
        let mut result = values.first().ok_or(OPERANDS)?.clone();
        for value in &values[1..] {
            result = AstContext::binary(&self.ast, BinaryOp::Xor, &result, value)?;
        }
        Ok(result)
    }

    fn crypto_add_many(&self, values: &[NodeHandle]) -> Result<NodeHandle, String> {
        let mut result = values.first().ok_or(OPERANDS)?.clone();
        for value in &values[1..] {
            result = AstContext::binary(&self.ast, BinaryOp::Add, &result, value)?;
        }
        Ok(result)
    }

    fn crypto_choose(
        &self,
        a: &NodeHandle,
        b: &NodeHandle,
        c: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        self.crypto_xor_many(&[
            AstContext::binary(&self.ast, BinaryOp::And, a, b)?,
            AstContext::binary(
                &self.ast,
                BinaryOp::And,
                &AstContext::unary(&self.ast, UnaryOp::Not, a)?,
                c,
            )?,
        ])
    }

    fn crypto_majority(
        &self,
        a: &NodeHandle,
        b: &NodeHandle,
        c: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        self.crypto_xor_many(&[
            AstContext::binary(&self.ast, BinaryOp::And, a, b)?,
            AstContext::binary(&self.ast, BinaryOp::And, a, c)?,
            AstContext::binary(&self.ast, BinaryOp::And, b, c)?,
        ])
    }

    fn crypto_sha_sigma(
        &self,
        value: &NodeHandle,
        rotations: [u32; 3],
        shift: bool,
    ) -> Result<NodeHandle, String> {
        self.crypto_xor_many(&[
            self.crypto_rotate_word(value, rotations[0])?,
            self.crypto_rotate_word(value, rotations[1])?,
            if shift {
                AstContext::binary(
                    &self.ast,
                    BinaryOp::Lshr,
                    value,
                    &self.crypto_constant(rotations[2], 32)?,
                )?
            } else {
                self.crypto_rotate_word(value, rotations[2])?
            },
        ])
    }

    fn aarch64_sha_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let dst = Self::operand_live(live, 0)?;
        let old = if kind == 269 {
            None
        } else {
            Some(self.input_at(live, 0)?)
        };
        let a = self.input_at(live, 1)?;
        let b = if matches!(kind, 269 | 273 | 276) {
            None
        } else {
            Some(self.input_at(live, 2)?)
        };
        let node = if kind == 269 {
            self.crypto_rotate_word(&a, 2)?
        } else {
            let old = old.as_ref().ok_or(OPERANDS)?;
            let mut words = (0..4)
                .map(|index| self.crypto_word(old, index))
                .collect::<Result<Vec<_>, _>>()?;
            match kind {
                268 | 270 | 271 => {
                    let schedule = b.as_ref().ok_or(OPERANDS)?;
                    let mut e = a.clone();
                    for round in 0..4 {
                        let function = match kind {
                            268 => self.crypto_choose(&words[1], &words[2], &words[3])?,
                            270 => self.crypto_majority(&words[1], &words[2], &words[3])?,
                            _ => self.crypto_xor_many(&words[1..])?,
                        };
                        let next = self.crypto_add_many(&[
                            e,
                            self.crypto_rotate_word(&words[0], 27)?,
                            function,
                            self.crypto_word(schedule, round)?,
                        ])?;
                        e = words[3].clone();
                        words = vec![
                            next,
                            words[0].clone(),
                            self.crypto_rotate_word(&words[1], 2)?,
                            words[2].clone(),
                        ];
                    }
                }
                272 => {
                    let b = b.as_ref().ok_or(OPERANDS)?;
                    let shuffle = [
                        words[2].clone(),
                        words[3].clone(),
                        self.crypto_word(&a, 0)?,
                        self.crypto_word(&a, 1)?,
                    ];
                    for index in 0..4 {
                        words[index] = self.crypto_xor_many(&[
                            words[index].clone(),
                            shuffle[index].clone(),
                            self.crypto_word(b, index as u32)?,
                        ])?;
                    }
                }
                273 => {
                    let mut temp = Vec::with_capacity(4);
                    for (index, word) in words.iter().enumerate() {
                        temp.push(self.crypto_xor_many(&[
                            word.clone(),
                            if index == 3 {
                                self.crypto_constant(0, 32)?
                            } else {
                                self.crypto_word(&a, index as u32 + 1)?
                            },
                        ])?);
                    }
                    for index in 0..4 {
                        words[index] = self.crypto_rotate_word(&temp[index], 31)?;
                    }
                    words[3] = self.crypto_xor_many(&[
                        words[3].clone(),
                        self.crypto_rotate_word(&temp[0], 30)?,
                    ])?;
                }
                274 | 275 => {
                    let (x, y) = if kind == 275 { (old, &a) } else { (&a, old) };
                    let mut x = (0..4)
                        .map(|index| self.crypto_word(x, index))
                        .collect::<Result<Vec<_>, _>>()?;
                    let mut y = (0..4)
                        .map(|index| self.crypto_word(y, index))
                        .collect::<Result<Vec<_>, _>>()?;
                    let schedule = b.as_ref().ok_or(OPERANDS)?;
                    for round in 0..4 {
                        let t = self.crypto_add_many(&[
                            y[3].clone(),
                            self.crypto_sha_sigma(&y[0], [6, 11, 25], false)?,
                            self.crypto_choose(&y[0], &y[1], &y[2])?,
                            self.crypto_word(schedule, round)?,
                        ])?;
                        let next_x = self.crypto_add_many(&[
                            t.clone(),
                            self.crypto_sha_sigma(&x[0], [2, 13, 22], false)?,
                            self.crypto_majority(&x[0], &x[1], &x[2])?,
                        ])?;
                        let next_y = self.crypto_add_many(&[t, x[3].clone()])?;
                        x = vec![next_x, x[0].clone(), x[1].clone(), x[2].clone()];
                        y = vec![next_y, y[0].clone(), y[1].clone(), y[2].clone()];
                    }
                    words = if kind == 275 { x } else { y };
                }
                276 => {
                    let shuffle = [
                        words[1].clone(),
                        words[2].clone(),
                        words[3].clone(),
                        self.crypto_word(&a, 0)?,
                    ];
                    for index in 0..4 {
                        words[index] = self.crypto_add_many(&[
                            words[index].clone(),
                            self.crypto_sha_sigma(&shuffle[index], [7, 18, 3], true)?,
                        ])?;
                    }
                }
                _ => {
                    let b = b.as_ref().ok_or(OPERANDS)?;
                    let shuffle = [
                        self.crypto_word(&a, 1)?,
                        self.crypto_word(&a, 2)?,
                        self.crypto_word(&a, 3)?,
                        self.crypto_word(b, 0)?,
                    ];
                    for index in 0..4 {
                        // The upper two schedule words depend on the newly produced lower pair.
                        let sigma_input = if index < 2 {
                            self.crypto_word(b, index as u32 + 2)?
                        } else {
                            words[index - 2].clone()
                        };
                        words[index] = self.crypto_add_many(&[
                            words[index].clone(),
                            shuffle[index].clone(),
                            self.crypto_sha_sigma(&sigma_input, [17, 19, 10], true)?,
                        ])?;
                    }
                }
            }
            self.crypto_pack_words(words)?
        };
        let mut tainted = false;
        for index in if kind == 269 { 1 } else { 0 }..if b.is_some() { 3 } else { 2 } {
            tainted |= self
                .state()?
                .taint
                .is_tainted(&Self::operand_live(live, index)?);
        }
        let expression = self.expression_live(live, &node, &dst, "SHA operation")?;
        expression.set_tainted(self.state_mut()?.taint.set_taint(&dst, tainted));
        Ok(())
    }

    fn crypto_byte(&self, node: &NodeHandle, index: u32) -> Result<NodeHandle, String> {
        AstContext::extract(&self.ast, index * 8 + 7, index * 8, node)
    }

    fn crypto_pack(&self, mut bytes: Vec<NodeHandle>) -> Result<NodeHandle, String> {
        bytes.reverse();
        AstContext::concat_many(&self.ast, &bytes)
    }

    fn crypto_xtime(&self, value: &NodeHandle) -> Result<NodeHandle, String> {
        let high = AstContext::extract(&self.ast, 7, 7, value)?;
        let mask = AstContext::unary(
            &self.ast,
            UnaryOp::Neg,
            &AstContext::zx(&self.ast, 7, &high)?,
        )?;
        AstContext::binary(
            &self.ast,
            BinaryOp::Xor,
            &AstContext::binary(
                &self.ast,
                BinaryOp::Shl,
                value,
                &self.crypto_constant(1, 8)?,
            )?,
            &AstContext::binary(
                &self.ast,
                BinaryOp::And,
                &mask,
                &self.crypto_constant(0x1b, 8)?,
            )?,
        )
    }

    fn crypto_gf_constant(
        &self,
        value: &NodeHandle,
        mut coefficient: u8,
    ) -> Result<NodeHandle, String> {
        let mut result = self.crypto_constant(0, 8)?;
        let mut term = value.clone();
        while coefficient != 0 {
            if coefficient & 1 != 0 {
                result = AstContext::binary(&self.ast, BinaryOp::Xor, &result, &term)?;
            }
            coefficient >>= 1;
            if coefficient != 0 {
                term = self.crypto_xtime(&term)?;
            }
        }
        Ok(result)
    }

    fn crypto_gf_product(
        &self,
        left: &NodeHandle,
        right: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        let mut result = self.crypto_constant(0, 8)?;
        let mut term = left.clone();
        for bit in 0..8 {
            let selected = AstContext::extract(&self.ast, bit, bit, right)?;
            let mask = AstContext::unary(
                &self.ast,
                UnaryOp::Neg,
                &AstContext::zx(&self.ast, 7, &selected)?,
            )?;
            result = AstContext::binary(
                &self.ast,
                BinaryOp::Xor,
                &result,
                &AstContext::binary(&self.ast, BinaryOp::And, &term, &mask)?,
            )?;
            if bit != 7 {
                term = self.crypto_xtime(&term)?;
            }
        }
        Ok(result)
    }

    fn crypto_inverse(&self, value: &NodeHandle) -> Result<NodeHandle, String> {
        // a^254 is the GF(2^8) inverse for nonzero a, and also maps zero to zero.
        let mut power = self.crypto_gf_product(value, value)?;
        let mut result = power.clone();
        for _ in 0..6 {
            power = self.crypto_gf_product(&power, &power)?;
            result = self.crypto_gf_product(&result, &power)?;
        }
        Ok(result)
    }

    fn crypto_rotate_byte(&self, value: &NodeHandle, bits: u32) -> Result<NodeHandle, String> {
        AstContext::binary(
            &self.ast,
            BinaryOp::Or,
            &AstContext::binary(
                &self.ast,
                BinaryOp::Shl,
                value,
                &self.crypto_constant(bits, 8)?,
            )?,
            &AstContext::binary(
                &self.ast,
                BinaryOp::Lshr,
                value,
                &self.crypto_constant(8 - bits, 8)?,
            )?,
        )
    }

    fn crypto_sbox(&self, value: &NodeHandle, inverse: bool) -> Result<NodeHandle, String> {
        if inverse {
            let mut affine = self.crypto_constant(5, 8)?;
            for rotation in [1, 3, 6] {
                affine = AstContext::binary(
                    &self.ast,
                    BinaryOp::Xor,
                    &affine,
                    &self.crypto_rotate_byte(value, rotation)?,
                )?;
            }
            self.crypto_inverse(&affine)
        } else {
            let inverse = self.crypto_inverse(value)?;
            let mut affine = AstContext::binary(
                &self.ast,
                BinaryOp::Xor,
                &inverse,
                &self.crypto_constant(0x63, 8)?,
            )?;
            for rotation in 1..=4 {
                affine = AstContext::binary(
                    &self.ast,
                    BinaryOp::Xor,
                    &affine,
                    &self.crypto_rotate_byte(&inverse, rotation)?,
                )?;
            }
            Ok(affine)
        }
    }

    fn aarch64_polynomial_node(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<NodeHandle, String> {
        let dst = Self::operand_live(live, 0)?;
        let a = self.input_at(live, 1)?;
        let b = self.input_at(live, 2)?;
        let wide = kind != 235;
        let bits = if dst.register().properties().get_vas_type() == 14 {
            64
        } else {
            8
        };
        let lanes = if bits == 64 {
            1
        } else if wide || dst.register().properties().get_vas_type() == 2 {
            8
        } else {
            16
        };
        let result_bits = if wide { bits * 2 } else { bits };
        let start = if kind == 233 { 64 } else { 0 };
        let mut parts = Vec::with_capacity(lanes as usize);
        for lane in (0..lanes).rev() {
            let low = start + lane * bits;
            let left = AstContext::extract(&self.ast, low + bits - 1, low, &a)?;
            let right = AstContext::extract(&self.ast, low + bits - 1, low, &b)?;
            let left = AstContext::zx(&self.ast, result_bits - bits, &left)?;
            let mut product = self.crypto_constant(0, result_bits)?;
            for bit in 0..bits {
                let selected = AstContext::extract(&self.ast, bit, bit, &right)?;
                let mask = AstContext::unary(
                    &self.ast,
                    UnaryOp::Neg,
                    &AstContext::zx(&self.ast, result_bits - 1, &selected)?,
                )?;
                let shifted = AstContext::binary(
                    &self.ast,
                    BinaryOp::Shl,
                    &left,
                    &self.crypto_constant(bit, result_bits)?,
                )?;
                product = AstContext::binary(
                    &self.ast,
                    BinaryOp::Xor,
                    &product,
                    &AstContext::binary(&self.ast, BinaryOp::And, &mask, &shifted)?,
                )?;
            }
            parts.push(product);
        }
        let node = AstContext::concat_many(&self.ast, &parts)?;
        AstContext::zx(&self.ast, 128 - lanes * result_bits, &node)
    }
}
