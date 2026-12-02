//! Architected QARMA5 authentication codes represented as symbolic bitvectors.

use super::*;

const ROUND_CONSTANTS: [u64; 5] = [
    0,
    0x1319_8a2e_0370_7344,
    0xa409_3822_299f_31d0,
    0x082e_fa98_ec4e_6c89,
    0x4528_21e6_38d0_1377,
];
const SHUFFLE: [u32; 16] = [13, 6, 11, 0, 7, 12, 1, 10, 8, 3, 14, 5, 2, 9, 4, 15];
const INVERSE_SHUFFLE: [u32; 16] = [3, 6, 12, 9, 14, 11, 1, 4, 8, 13, 7, 2, 5, 0, 10, 15];
const TWEAK_SHUFFLE: [u32; 16] = [4, 5, 6, 7, 11, 2, 3, 8, 12, 13, 14, 15, 0, 1, 10, 9];
const INVERSE_TWEAK: [u32; 16] = [12, 13, 5, 6, 0, 1, 2, 3, 7, 15, 14, 4, 8, 9, 10, 11];

/// Identify base signing, authentication and stripping instruction identities.
pub(super) fn supports(kind: u32) -> bool {
    matches!(kind, 218..=232 | 450..=452 | 0x1_0020..=0x1_002d | 0x1_022f..=0x1_0230)
}

fn name(kind: u32) -> &'static str {
    match kind {
        218 => "pacda",
        219 => "pacdb",
        220 => "pacdza",
        221 => "pacdzb",
        223 => "pacia",
        224 => "pacia1716",
        225 => "paciasp",
        226 => "paciaz",
        227 => "pacib",
        228 => "pacib1716",
        229 => "pacibsp",
        230 => "pacibz",
        231 => "paciza",
        232 => "pacizb",
        450 => "xpacd",
        451 => "xpaci",
        452 => "xpaclri",
        0x1_0020 => "autda",
        0x1_0021 => "autdb",
        0x1_0022 => "autdza",
        0x1_0023 => "autdzb",
        0x1_0024 => "autia",
        0x1_0025 => "autia1716",
        0x1_0026 => "autiasp",
        0x1_0027 => "autiaz",
        0x1_0028 => "autib",
        0x1_0029 => "autib1716",
        0x1_002a => "autibsp",
        0x1_002b => "autibz",
        0x1_002c => "autiza",
        0x1_002d => "autizb",
        0x1_022f => "ldraa",
        0x1_0230 => "ldrab",
        _ => "",
    }
}

fn operand_count(kind: u32) -> usize {
    match kind {
        222 => 3,
        218 | 219 | 223 | 227 | 0x1_0020 | 0x1_0021 | 0x1_0024 | 0x1_0028 => 2,
        220 | 221 | 231 | 232 | 450 | 451 | 0x1_0022 | 0x1_0023 | 0x1_002c | 0x1_002d => 1,
        _ => 0,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Operation {
    Sign,
    Authenticate,
    Strip,
}

struct PauthValue {
    node: NodeHandle,
    tainted: bool,
}

struct Layout {
    extension_mask: NodeHandle,
    pac_mask: NodeHandle,
    selector: NodeHandle,
    tagged: NodeHandle,
}

struct Qarma<'a> {
    ast: &'a ContextHandle,
}

impl Qarma<'_> {
    fn binary(&self, op: BinaryOp, a: &NodeHandle, b: &NodeHandle) -> Result<NodeHandle, String> {
        AstContext::binary(self.ast, op, a, b)
    }

    fn bit(&self, value: &NodeHandle, index: u32) -> Result<NodeHandle, String> {
        AstContext::equal(
            self.ast,
            &AstContext::extract(self.ast, index, index, value)?,
            &self.constant(1, 1)?,
        )
    }

    fn replace(
        &self,
        value: &NodeHandle,
        mask: &NodeHandle,
        replacement: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        self.binary(
            BinaryOp::Or,
            &self.binary(
                BinaryOp::And,
                value,
                &AstContext::unary(self.ast, UnaryOp::Not, mask)?,
            )?,
            &self.binary(BinaryOp::And, replacement, mask)?,
        )
    }

    fn layout(
        &self,
        pointer: &NodeHandle,
        tcr: &NodeHandle,
        data: bool,
        signing: bool,
    ) -> Result<Layout, String> {
        let upper = self.bit(pointer, 55)?;
        let mut low_tbi = self.bit(tcr, 37)?;
        let mut high_tbi = self.bit(tcr, 38)?;
        if !data {
            low_tbi = AstContext::land(
                self.ast,
                &low_tbi,
                &AstContext::lnot(self.ast, &self.bit(tcr, 51)?)?,
            )?;
            high_tbi = AstContext::land(
                self.ast,
                &high_tbi,
                &AstContext::lnot(self.ast, &self.bit(tcr, 52)?)?,
            )?;
        }
        let tagged = AstContext::ite(self.ast, &upper, &high_tbi, &low_tbi)?;
        // Signing uses bit 55 when either range permits tags, even if the
        // particular pointer selects the other range. Authentication always uses 55.
        let selector = if signing {
            AstContext::ite(
                self.ast,
                &AstContext::lor(self.ast, &low_tbi, &high_tbi)?,
                &AstContext::extract(self.ast, 55, 55, pointer)?,
                &AstContext::extract(self.ast, 63, 63, pointer)?,
            )?
        } else {
            AstContext::extract(self.ast, 55, 55, pointer)?
        };
        let selected_upper = AstContext::equal(self.ast, &selector, &self.constant(1, 1)?)?;
        let txsz = AstContext::ite(
            self.ast,
            &selected_upper,
            &AstContext::extract(self.ast, 21, 16, tcr)?,
            &AstContext::extract(self.ast, 5, 0, tcr)?,
        )?;
        // The base PAuth implementation has no LVA or TTST: choose the Arm
        // FORCE constraint for invalid TxSZ and retain the clamp symbolically.
        let txsz = AstContext::ite(
            self.ast,
            &AstContext::bvult(self.ast, &txsz, &self.constant(16, 6)?)?,
            &self.constant(16, 6)?,
            &txsz,
        )?;
        let txsz = AstContext::ite(
            self.ast,
            &AstContext::bvugt(self.ast, &txsz, &self.constant(39, 6)?)?,
            &self.constant(39, 6)?,
            &txsz,
        )?;
        let bottom = self.binary(
            BinaryOp::Sub,
            &self.constant(64, 64)?,
            &AstContext::zx(self.ast, 58, &txsz)?,
        )?;
        let extension_mask = self.binary(
            BinaryOp::And,
            &self.binary(BinaryOp::Shl, &self.constant(u64::MAX, 64)?, &bottom)?,
            &AstContext::ite(
                self.ast,
                &tagged,
                &self.constant(0x00ff_ffff_ffff_ffff, 64)?,
                &self.constant(u64::MAX, 64)?,
            )?,
        )?;
        let pac_mask = self.binary(
            BinaryOp::And,
            &extension_mask,
            &self.constant(!(1u64 << 55), 64)?,
        )?;
        Ok(Layout {
            extension_mask,
            pac_mask,
            selector,
            tagged,
        })
    }

    fn original(&self, pointer: &NodeHandle, layout: &Layout) -> Result<NodeHandle, String> {
        self.replace(
            pointer,
            &layout.extension_mask,
            &AstContext::sx(self.ast, 63, &layout.selector)?,
        )
    }

    fn insert(
        &self,
        pointer: &NodeHandle,
        pac: &NodeHandle,
        layout: &Layout,
    ) -> Result<NodeHandle, String> {
        let extension = self.binary(BinaryOp::And, pointer, &layout.extension_mask)?;
        let canonical = AstContext::lor(
            self.ast,
            &AstContext::equal(self.ast, &extension, &self.constant(0, 64)?)?,
            &AstContext::equal(self.ast, &extension, &layout.extension_mask)?,
        )?;
        let corruption = AstContext::ite(
            self.ast,
            &layout.tagged,
            &self.constant(1u64 << 54, 64)?,
            &self.constant(1u64 << 62, 64)?,
        )?;
        let pac = self.xor(&[
            pac.clone(),
            AstContext::ite(self.ast, &canonical, &self.constant(0, 64)?, &corruption)?,
        ])?;
        let pac = self.replace(
            &pac,
            &self.constant(1u64 << 55, 64)?,
            &self.binary(
                BinaryOp::Shl,
                &AstContext::zx(self.ast, 63, &layout.selector)?,
                &self.constant(55, 64)?,
            )?,
        )?;
        self.replace(pointer, &layout.extension_mask, &pac)
    }

    fn authenticate(
        &self,
        pointer: &NodeHandle,
        original: &NodeHandle,
        pac: &NodeHandle,
        layout: &Layout,
        key_b: bool,
    ) -> Result<NodeHandle, String> {
        let matches = AstContext::equal(
            self.ast,
            &self.binary(BinaryOp::And, pointer, &layout.pac_mask)?,
            &self.binary(BinaryOp::And, pac, &layout.pac_mask)?,
        )?;
        let mask = AstContext::ite(
            self.ast,
            &layout.tagged,
            &self.constant(3u64 << 53, 64)?,
            &self.constant(3u64 << 61, 64)?,
        )?;
        let error = if key_b { 2u64 } else { 1u64 };
        let code = AstContext::ite(
            self.ast,
            &layout.tagged,
            &self.constant(error << 53, 64)?,
            &self.constant(error << 61, 64)?,
        )?;
        AstContext::ite(
            self.ast,
            &matches,
            original,
            &self.replace(original, &mask, &code)?,
        )
    }

    fn constant(&self, value: u64, bits: u32) -> Result<NodeHandle, String> {
        AstContext::bitvector(self.ast, value.into(), bits)
    }

    fn cell(&self, value: &NodeHandle, index: u32) -> Result<NodeHandle, String> {
        AstContext::extract(self.ast, 4 * index + 3, 4 * index, value)
    }

    fn xor(&self, values: &[NodeHandle]) -> Result<NodeHandle, String> {
        let mut result = values.first().ok_or(OPERANDS)?.clone();
        for value in &values[1..] {
            result = AstContext::binary(self.ast, BinaryOp::Xor, &result, value)?;
        }
        Ok(result)
    }

    fn pack(&self, mut cells: Vec<NodeHandle>) -> Result<NodeHandle, String> {
        cells.reverse();
        AstContext::concat_many(self.ast, &cells)
    }

    fn shuffle(&self, value: &NodeHandle, inverse: bool) -> Result<NodeHandle, String> {
        let permutation = if inverse { INVERSE_SHUFFLE } else { SHUFFLE };
        self.pack(
            permutation
                .iter()
                .map(|&index| self.cell(value, index))
                .collect::<Result<_, _>>()?,
        )
    }

    fn substitute(&self, value: &NodeHandle, inverse: bool) -> Result<NodeHandle, String> {
        // A constant table shifted by a symbolic nibble preserves the S-box's
        // complete input dependency without enumerating concrete input values.
        let table = self.constant(
            if inverse {
                0x37c4_0f62_91ba_8de5
            } else {
                0xa12d_5473_e90c_f86b
            },
            64,
        )?;
        let mut cells = Vec::with_capacity(16);
        for index in 0..16 {
            let shift = AstContext::concat(
                self.ast,
                &AstContext::zx(self.ast, 58, &self.cell(value, index)?)?,
                &self.constant(0, 2)?,
            )?;
            let selected = AstContext::binary(self.ast, BinaryOp::Lshr, &table, &shift)?;
            cells.push(AstContext::extract(self.ast, 3, 0, &selected)?);
        }
        self.pack(cells)
    }

    fn multiply(&self, value: &NodeHandle) -> Result<NodeHandle, String> {
        let mut cells = (0..16)
            .map(|index| self.cell(value, index))
            .collect::<Result<Vec<_>, _>>()?;
        for column in 0..4 {
            let [a, b, c, d] = [
                self.cell(value, column)?,
                self.cell(value, column + 4)?,
                self.cell(value, column + 8)?,
                self.cell(value, column + 12)?,
            ];
            let rot = |value: &NodeHandle, n| AstContext::bvrol(self.ast, value, n);
            cells[column as usize] = self.xor(&[rot(&d, 1)?, rot(&c, 2)?, rot(&b, 1)?])?;
            cells[column as usize + 4] = self.xor(&[rot(&d, 2)?, rot(&c, 1)?, rot(&a, 1)?])?;
            cells[column as usize + 8] = self.xor(&[rot(&d, 1)?, rot(&b, 1)?, rot(&a, 2)?])?;
            cells[column as usize + 12] = self.xor(&[rot(&c, 1)?, rot(&b, 2)?, rot(&a, 1)?])?;
        }
        self.pack(cells)
    }

    fn tweak(&self, value: &NodeHandle, inverse: bool) -> Result<NodeHandle, String> {
        let permutation = if inverse {
            INVERSE_TWEAK
        } else {
            TWEAK_SHUFFLE
        };
        let mut cells = Vec::with_capacity(16);
        for (index, source) in permutation.into_iter().enumerate() {
            let cell = self.cell(value, source)?;
            let rotate = if inverse {
                matches!(index, 0 | 6 | 8 | 9 | 10 | 11 | 15)
            } else {
                matches!(index, 2 | 4 | 7 | 11 | 12 | 14 | 15)
            };
            cells.push(if !rotate {
                cell
            } else if inverse {
                AstContext::concat(
                    self.ast,
                    &AstContext::extract(self.ast, 2, 0, &cell)?,
                    &self.xor(&[
                        AstContext::extract(self.ast, 0, 0, &cell)?,
                        AstContext::extract(self.ast, 3, 3, &cell)?,
                    ])?,
                )?
            } else {
                AstContext::concat(
                    self.ast,
                    &self.xor(&[
                        AstContext::extract(self.ast, 0, 0, &cell)?,
                        AstContext::extract(self.ast, 1, 1, &cell)?,
                    ])?,
                    &AstContext::extract(self.ast, 3, 1, &cell)?,
                )?
            });
        }
        self.pack(cells)
    }

    fn compute(
        &self,
        data: &NodeHandle,
        modifier: &NodeHandle,
        high_key: &NodeHandle,
        low_key: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        let modified_key = self.xor(&[
            AstContext::bvror(self.ast, high_key, 1)?,
            AstContext::zx(
                self.ast,
                63,
                &AstContext::extract(self.ast, 63, 63, high_key)?,
            )?,
        ])?;
        let mut tweak = modifier.clone();
        let mut state = self.xor(&[data.clone(), high_key.clone()])?;
        // Arm omits diffusion in the first forward and last inverse round.
        for (round, constant) in ROUND_CONSTANTS.into_iter().enumerate() {
            state = self.xor(&[
                state,
                low_key.clone(),
                tweak.clone(),
                self.constant(constant, 64)?,
            ])?;
            if round != 0 {
                state = self.multiply(&self.shuffle(&state, false)?)?;
            }
            state = self.substitute(&state, false)?;
            tweak = self.tweak(&tweak, false)?;
        }
        state = self.xor(&[state, modified_key.clone(), tweak.clone()])?;
        state = self.substitute(&self.multiply(&self.shuffle(&state, false)?)?, false)?;
        state = self.multiply(&self.shuffle(&state, false)?)?;
        state = self.xor(&[state, low_key.clone()])?;
        state = self.substitute(&self.shuffle(&state, true)?, true)?;
        state = self.shuffle(&self.multiply(&state)?, true)?;
        state = self.xor(&[state, high_key.clone(), tweak.clone()])?;
        for (round, constant) in ROUND_CONSTANTS.into_iter().rev().enumerate() {
            state = self.substitute(&state, true)?;
            if round != 4 {
                state = self.shuffle(&self.multiply(&state)?, true)?;
            }
            tweak = self.tweak(&tweak, true)?;
            state = self.xor(&[
                state,
                low_key.clone(),
                tweak.clone(),
                self.constant(constant, 64)?,
                self.constant(0xc0ac_29b7_c97c_50dd, 64)?,
            ])?;
        }
        self.xor(&[state, modified_key])
    }
}

impl ArmContext {
    /// Validate the explicit GPR shape of PAuth encodings before publishing effects.
    pub(super) fn validate_aarch64_pauth_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        if matches!(kind, 0x1_022f..=0x1_0230) {
            let valid = live.edit(|i| {
                let ops = i.operands();
                ops.len() == 2
                    && ops[0].kind() == OperandType::Register
                    && ops[0].bit_size() == 64
                    && ops[0].register().get_name().starts_with('x')
                    && ops[0].register().properties().get_vas_type() == 0
                    && ops[0].register().properties().get_vector_index() == -1
                    && ops[1].kind() == OperandType::Memory
                    && ops[1].memory().base().get_bit_size() == 64
                    && {
                        let base = ops[1].memory().base().get_name();
                        base == "sp" || (base.starts_with('x') && base != "xzr")
                    }
                    && ops[1].memory().index().get_id().0 == 0
                    && (-4096..=4088).contains(&(ops[1].memory().displacement().get_value() as i64))
                    && ops[1].memory().displacement().get_value().is_multiple_of(8)
            })?;
            return if valid { Ok(()) } else { Err(OPERANDS.into()) };
        }
        let valid = live.edit(|i| {
            i.operands().len() == operand_count(kind)
                && i.operands().iter().enumerate().all(|(index, op)| {
                    op.kind() == OperandType::Register
                        && op.bit_size() == 64
                        && (op.register().get_name().starts_with('x')
                            || (index > 0 && op.register().get_name() == "sp"))
                        && op.register().properties().get_vas_type() == 0
                        && op.register().properties().get_vector_index() == -1
                })
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    fn pauth_read_name(
        &mut self,
        live: &mut LiveInstruction<'_>,
        name: &str,
    ) -> Result<PauthValue, String> {
        if name.ends_with("_el1") {
            let (node, tainted) = self.aarch64_configuration_live(live, name)?;
            return Ok(PauthValue { node, tainted });
        }
        let register = self.register(name)?;
        let node = self.input_live(live, &mut OperandWrapper::from_register(&register))?;
        Ok(PauthValue {
            node,
            tainted: self.state()?.taint.is_register_tainted(&register),
        })
    }

    fn pauth_read_operand(
        &mut self,
        live: &mut LiveInstruction<'_>,
        index: usize,
    ) -> Result<PauthValue, String> {
        let node = self.input_at(live, index)?;
        Ok(PauthValue {
            node,
            tainted: self
                .state()?
                .taint
                .is_tainted(&Self::operand_live(live, index)?),
        })
    }

    fn pauth_zero(&self) -> Result<PauthValue, String> {
        Ok(PauthValue {
            node: AstContext::bitvector(&self.ast, 0u32.into(), 64)?,
            tainted: false,
        })
    }

    fn pauth_transform_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        pointer: PauthValue,
        modifier: PauthValue,
        operation: Operation,
        data: bool,
        key_b: bool,
    ) -> Result<PauthValue, String> {
        let enabled = if operation != Operation::Strip {
            let mode = self.pauth_read_name(live, "sctlr_el1")?;
            let bit = match (data, key_b) {
                (false, false) => 31,
                (false, true) => 30,
                (true, false) => 27,
                (true, true) => 13,
            };
            let enabled = Qarma { ast: &self.ast }.bit(&mode.node, bit)?;
            if !enabled.is_symbolized() && enabled.evaluate() == BigUint::default() {
                return Ok(PauthValue {
                    node: pointer.node,
                    tainted: pointer.tainted | mode.tainted,
                });
            }
            Some(PauthValue {
                node: enabled,
                tainted: mode.tainted,
            })
        } else {
            None
        };
        let tcr = self.pauth_read_name(live, "tcr_el1")?;
        let mut tainted = pointer.tainted | tcr.tainted;
        let builder = Qarma { ast: &self.ast };
        let layout =
            builder.layout(&pointer.node, &tcr.node, data, operation == Operation::Sign)?;
        let original = builder.original(&pointer.node, &layout)?;
        if operation == Operation::Strip {
            return Ok(PauthValue {
                node: original,
                tainted,
            });
        }
        let prefix = match (data, key_b) {
            (false, false) => "apia",
            (false, true) => "apib",
            (true, false) => "apda",
            (true, true) => "apdb",
        };
        let high = self.pauth_read_name(live, &format!("{prefix}keyhi_el1"))?;
        let low = self.pauth_read_name(live, &format!("{prefix}keylo_el1"))?;
        let builder = Qarma { ast: &self.ast };
        let pac = builder.compute(&original, &modifier.node, &high.node, &low.node)?;
        let transformed = if operation == Operation::Sign {
            builder.insert(&pointer.node, &pac, &layout)?
        } else {
            builder.authenticate(&pointer.node, &original, &pac, &layout, key_b)?
        };
        let enabled = enabled.ok_or(OPERANDS)?;
        tainted |= modifier.tainted | high.tainted | low.tainted | enabled.tainted;
        Ok(PauthValue {
            node: AstContext::ite(&self.ast, &enabled.node, &transformed, &pointer.node)?,
            tainted,
        })
    }

    /// Execute base PAuth signing, authentication and stripping in the EL1&0 regime.
    pub(super) fn aarch64_pauth_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        if matches!(kind, 0x1_022f..=0x1_0230) {
            return self.aarch64_pauth_load_live(live, kind == 0x1_0230);
        }
        if kind == 222 {
            return self.aarch64_pacga_live(live);
        }
        let name = name(kind);
        let dst = if name.ends_with("1716") {
            self.register("x17")?
        } else if operand_count(kind) == 0 {
            self.register("x30")?
        } else {
            Self::operand_live(live, 0)?.register().clone()
        };
        let pointer = self.pauth_read_name(live, &dst.get_name())?;
        let modifier = if name.ends_with("1716") {
            self.pauth_read_name(live, "x16")?
        } else if name.ends_with("sp") {
            self.pauth_read_name(live, "sp")?
        } else if operand_count(kind) == 2 {
            self.pauth_read_operand(live, 1)?
        } else {
            self.pauth_zero()?
        };
        let operation = if name.starts_with("aut") {
            Operation::Authenticate
        } else if name.starts_with("xpac") {
            Operation::Strip
        } else {
            Operation::Sign
        };
        let result = self.pauth_transform_live(
            live,
            pointer,
            modifier,
            operation,
            name == "xpacd" || matches!(name.as_bytes().get(3), Some(b'd')),
            name.contains('b'),
        )?;
        let expression = self.create_register_expression_live(
            live,
            &result.node,
            &dst,
            format!("{name} QARMA5 operation"),
        )?;
        expression.set_tainted(self.set_register_taint(&dst, result.tainted)?);
        Ok(())
    }

    fn aarch64_pauth_load_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        key_b: bool,
    ) -> Result<(), String> {
        let dst = Self::operand_live(live, 0)?;
        let encoded = Self::operand_live(live, 1)?;
        let tagchecked = Self::aarch64_data_tagchecked(live, 1)?;
        let base = encoded.memory().base().clone();
        let controls = self.aarch64_vector_memory_controls(live)?;
        self.aarch64_data_sp_alignment(live, &controls, encoded.memory())?;
        let pointer = self.pauth_read_name(live, &base.get_name())?;
        let modifier = self.pauth_zero()?;
        let pointer = self.pauth_transform_live(
            live,
            pointer,
            modifier,
            Operation::Authenticate,
            true,
            key_b,
        )?;
        // Authentication precedes the signed scaled displacement. Writeback uses
        // this same authenticated snapshot, even if the load overwrites its base.
        let offset = AstContext::bitvector(
            &self.ast,
            encoded.memory().displacement().get_value().into(),
            64,
        )?;
        let address = AstContext::binary(&self.ast, BinaryOp::Add, &pointer.node, &offset)?;
        let flat_address = self.mte_flat_address(&address, &controls.tcr)?;
        let concrete_address = flat_address
            .evaluate()
            .iter_u64_digits()
            .next()
            .unwrap_or(0);
        let mut access = MemoryAccess::new(concrete_address, 8)?;
        // Present the resolved address to callbacks before installing the custom
        // authentication AST, which ordinary base/index LEA refresh cannot rebuild.
        self.dispatch_memory_read(&mut access, true)?;
        if access.lea().is_none() {
            let effective = if access.address() == concrete_address {
                address.clone()
            } else {
                AstContext::bitvector(&self.ast, access.address().into(), 64)?
            };
            access.set_lea(Some(&effective));
        }
        let logical = self.aarch64_data_address(&controls, &mut access)?;
        self.aarch64_data_alignment(&controls, &access, 8)?;
        let tag_tainted =
            self.aarch64_data_tag_check(&controls, &logical, &access, false, tagchecked)?;
        self.check_aarch64_memory_access(&access, false)?;
        let concrete = self.cpu()?.read_memory(&access)?;
        *access.base_mut() = base.clone();
        *access.displacement_mut() = encoded.memory().displacement().clone();
        let value = {
            let state = self.state_mut()?;
            state.symbolic.memory_ast_from_value(
                &state.cpu,
                concrete_address,
                8,
                &access,
                concrete,
            )?
        };
        live.edit(|i| {
            i.loads_mut().insert(&access, Some(&value));
            i.operands_mut()[1] = OperandWrapper::from_memory(&access);
        })?;
        let value = self.aarch64_vector_memory_order(&controls, &value)?;
        let memory_tainted = self
            .state()?
            .taint
            .is_memory_range_tainted(access.address(), 8);
        let tainted = memory_tainted
            | pointer.tainted
            | self.aarch64_data_control_taint(&controls, 8)
            | tag_tainted;
        let expression = self.expression_live(live, &value, &dst, "Authenticated pointer load")?;
        expression.set_tainted(self.state_mut()?.taint.set_taint(&dst, tainted));
        // Arm permits WBSUPPRESS for WBOVERLAPLD. Select that constraint so a
        // base/destination overlap retains the loaded value deterministically.
        if live.edit(|i| i.is_write_back())? && dst.register().get_id() != base.get_id() {
            let expression = self.create_register_expression_live(
                live,
                &address,
                &base,
                "Authenticated load writeback".into(),
            )?;
            expression.set_tainted(self.set_register_taint(&base, pointer.tainted)?);
        }
        Ok(())
    }

    /// Authenticate a branch target before the link register can overwrite a modifier.
    pub(in crate::execution) fn pauth_branch_target_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        pointer: &NodeHandle,
        tainted: bool,
        kind: u32,
    ) -> Result<(NodeHandle, bool), String> {
        let modifier = if matches!(kind, 23 | 25 | 28 | 30) {
            self.pauth_read_operand(live, 1)?
        } else if matches!(kind, 0x1_02de | 0x1_02df) {
            self.pauth_read_name(live, "sp")?
        } else {
            self.pauth_zero()?
        };
        let result = self.pauth_transform_live(
            live,
            PauthValue {
                node: pointer.clone(),
                tainted,
            },
            modifier,
            Operation::Authenticate,
            false,
            matches!(kind, 25 | 26 | 30 | 31 | 0x1_02df),
        )?;
        Ok((result.node, result.tainted))
    }

    /// Execute PACGA using the architected QARMA5 implementation and APGA key state.
    pub(super) fn aarch64_pacga_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
    ) -> Result<(), String> {
        let dst = Self::operand_live(live, 0)?;
        let data = self.input_at(live, 1)?;
        let modifier = self.input_at(live, 2)?;
        let mut tainted = self
            .state()?
            .taint
            .is_tainted(&Self::operand_live(live, 1)?)
            | self
                .state()?
                .taint
                .is_tainted(&Self::operand_live(live, 2)?);
        let mut keys = Vec::with_capacity(2);
        for name in ["apgakeyhi_el1", "apgakeylo_el1"] {
            let (node, key_tainted) = self.aarch64_configuration_live(live, name)?;
            keys.push(node);
            tainted |= key_tainted;
        }
        let builder = Qarma { ast: &self.ast };
        let pac = builder.compute(&data, &modifier, &keys[0], &keys[1])?;
        let result = AstContext::concat(
            &self.ast,
            &AstContext::extract(&self.ast, 63, 32, &pac)?,
            &builder.constant(0, 32)?,
        )?;
        let expression = self.expression_live(live, &result, &dst, "PACGA QARMA5 operation")?;
        expression.set_tainted(self.state_mut()?.taint.set_taint(&dst, tainted));
        Ok(())
    }
}
