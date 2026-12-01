//! Tagged pointer arithmetic and exclusion-mask selection for the EL1 MTE domain.

use super::*;

struct TagBuilder<'a> {
    ast: &'a ContextHandle,
}

impl TagBuilder<'_> {
    fn constant(&self, value: u64, bits: u32) -> Result<NodeHandle, String> {
        AstContext::bitvector(self.ast, value.into(), bits)
    }

    fn binary(&self, op: BinaryOp, a: &NodeHandle, b: &NodeHandle) -> Result<NodeHandle, String> {
        AstContext::binary(self.ast, op, a, b)
    }

    fn allowed(&self, exclude: &NodeHandle, tag: &NodeHandle) -> Result<NodeHandle, String> {
        let shifted = self.binary(BinaryOp::Lshr, exclude, &AstContext::zx(self.ast, 12, tag)?)?;
        AstContext::binary(
            self.ast,
            BinaryOp::Xor,
            &AstContext::extract(self.ast, 0, 0, &shifted)?,
            &self.constant(1, 1)?,
        )
    }

    fn random_offset(&self, seed: &NodeHandle) -> Result<(NodeHandle, NodeHandle), String> {
        let mut seed = seed.clone();
        let mut offset = self.constant(0, 4)?;
        // Arm consumes four successive LFSR feedback bits, least significant first.
        // Keep both the feedback and the advancing seed symbolic.
        for bit in 0..4 {
            let mut feedback = AstContext::extract(self.ast, 5, 5, &seed)?;
            for tap in [3, 2, 0] {
                feedback = self.binary(
                    BinaryOp::Xor,
                    &feedback,
                    &AstContext::extract(self.ast, tap, tap, &seed)?,
                )?;
            }
            seed = AstContext::concat_many(
                self.ast,
                &[
                    feedback.clone(),
                    AstContext::extract(self.ast, 15, 1, &seed)?,
                ],
            )?;
            offset = self.binary(
                BinaryOp::Or,
                &offset,
                &self.binary(
                    BinaryOp::Shl,
                    &AstContext::zx(self.ast, 3, &feedback)?,
                    &self.constant(bit, 4)?,
                )?,
            )?;
        }
        Ok((seed, offset))
    }

    fn choose(
        &self,
        start: &NodeHandle,
        offset: &NodeHandle,
        exclude: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        let mut count = self.constant(0, 5)?;
        for bit in 0..16 {
            let allowed = self.binary(
                BinaryOp::Xor,
                &AstContext::extract(self.ast, bit, bit, exclude)?,
                &self.constant(1, 1)?,
            )?;
            count = self.binary(
                BinaryOp::Add,
                &count,
                &AstContext::zx(self.ast, 4, &allowed)?,
            )?;
        }
        let none = AstContext::equal(self.ast, &count, &self.constant(0, 5)?)?;
        let divisor = AstContext::ite(self.ast, &none, &self.constant(1, 5)?, &count)?;
        // Rank the allowed tags in one circular traversal. Modulo the number
        // of allowed tags accounts for repeated wraps without unrolling 16
        // nested searches for a sparse, symbolic exclusion mask.
        let zero_offset = AstContext::equal(self.ast, offset, &self.constant(0, 4)?)?;
        let rank = AstContext::ite(
            self.ast,
            &zero_offset,
            &self.constant(1, 5)?,
            &self.binary(
                BinaryOp::Add,
                &self.binary(
                    BinaryOp::Urem,
                    &self.binary(
                        BinaryOp::Sub,
                        &AstContext::zx(self.ast, 1, offset)?,
                        &self.constant(1, 5)?,
                    )?,
                    &divisor,
                )?,
                &self.constant(1, 5)?,
            )?,
        )?;
        let mut seen = self.constant(0, 5)?;
        let mut result = self.constant(0, 4)?;
        for step in 1..=16 {
            let candidate = self.binary(BinaryOp::Add, start, &self.constant(step % 16, 4)?)?;
            let allowed = self.allowed(exclude, &candidate)?;
            seen = self.binary(
                BinaryOp::Add,
                &seen,
                &AstContext::zx(self.ast, 4, &allowed)?,
            )?;
            let selected = AstContext::land(
                self.ast,
                &AstContext::equal(self.ast, &allowed, &self.constant(1, 1)?)?,
                &AstContext::equal(self.ast, &rank, &seen)?,
            )?;
            result = AstContext::ite(self.ast, &selected, &candidate, &result)?;
        }
        result = AstContext::ite(
            self.ast,
            &AstContext::land(
                self.ast,
                &zero_offset,
                &AstContext::equal(
                    self.ast,
                    &self.allowed(exclude, start)?,
                    &self.constant(1, 1)?,
                )?,
            )?,
            start,
            &result,
        )?;
        AstContext::ite(self.ast, &none, &self.constant(0, 4)?, &result)
    }
}

impl ArmContext {
    /// Insert an allowed tag, advancing RGSR or consuming an independent random input.
    pub(super) fn aarch64_insert_random_tag_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
    ) -> Result<(), String> {
        let bits = self.aarch64_control_bits()?;
        let dst = Self::operand_live(live, 0)?;
        let pointer = self.input_at(live, 1)?;
        let pointer_tainted = self
            .state()?
            .taint
            .is_tainted(&Self::operand_live(live, 1)?);
        let ast = self.ast.clone();
        let builder = TagBuilder { ast: &ast };
        let (explicit_exclude, explicit_tainted) = if live.edit(|i| i.operands().len())? == 3 {
            let value = self.input_at(live, 2)?;
            (
                AstContext::extract(&ast, 15, 0, &value)?,
                self.state()?
                    .taint
                    .is_tainted(&Self::operand_live(live, 2)?),
            )
        } else {
            (builder.constant(0, 16)?, false)
        };
        let control_register = self.register("sctlr_el1")?;
        let control =
            self.input_live(live, &mut OperandWrapper::from_register(&control_register))?;
        let control_tainted = self.state()?.taint.is_register_tainted(&control_register);
        let enabled = AstContext::equal(
            &ast,
            &AstContext::extract(&ast, bits.tag_access, bits.tag_access, &control)?,
            &builder.constant(1, 1)?,
        )?;
        let mut tag_tainted = control_tainted;
        let tag = if !enabled.is_symbolized() && enabled.evaluate() == BigUint::default() {
            builder.constant(0, 4)?
        } else {
            let gcr_register = self.register("gcr_el1")?;
            let gcr = self.input_live(live, &mut OperandWrapper::from_register(&gcr_register))?;
            let gcr_tainted = self.state()?.taint.is_register_tainted(&gcr_register);
            let exclude = builder.binary(
                BinaryOp::Or,
                &AstContext::extract(&ast, 15, 0, &gcr)?,
                &explicit_exclude,
            )?;
            let random_mode = AstContext::equal(
                &ast,
                &AstContext::extract(&ast, 16, 16, &gcr)?,
                &builder.constant(1, 1)?,
            )?;
            tag_tainted |= gcr_tainted | explicit_tainted;
            let deterministic = if random_mode.is_symbolized()
                || random_mode.evaluate() == BigUint::default()
            {
                let rgsr_register = self.register("rgsr_el1")?;
                let rgsr =
                    self.input_live(live, &mut OperandWrapper::from_register(&rgsr_register))?;
                let old_tainted = self.state()?.taint.is_register_tainted(&rgsr_register);
                let (seed, offset) =
                    builder.random_offset(&AstContext::extract(&ast, 23, 8, &rgsr)?)?;
                let selected =
                    builder.choose(&AstContext::extract(&ast, 3, 0, &rgsr)?, &offset, &exclude)?;
                let advanced = AstContext::concat_many(
                    &ast,
                    &[
                        builder.constant(0, 40)?,
                        seed,
                        builder.constant(0, 4)?,
                        selected.clone(),
                    ],
                )?;
                let update =
                    AstContext::land(&ast, &enabled, &AstContext::lnot(&ast, &random_mode)?)?;
                let next = AstContext::ite(&ast, &update, &advanced, &rgsr)?;
                let expression = self.create_register_expression_live(
                    live,
                    &next,
                    &rgsr_register,
                    "MTE random-tag state".into(),
                )?;
                expression.set_tainted(self.set_register_taint(
                    &rgsr_register,
                    old_tainted | control_tainted | gcr_tainted | explicit_tainted,
                )?);
                tag_tainted |= old_tainted;
                selected
            } else {
                builder.constant(0, 4)?
            };
            let random = if (random_mode.is_symbolized()
                || random_mode.evaluate() != BigUint::default())
                && (exclude.is_symbolized() || exclude.evaluate() != BigUint::from(u16::MAX))
            {
                // RRND's generator is implementation defined. A fresh free input
                // retains every allowed outcome without inventing a host RNG state.
                let variable = self.new_symbolic_variable(4, "MTE IRG entropy".into())?;
                let entropy = AstContext::variable(&ast, variable)?;
                builder.choose(&entropy, &builder.constant(0, 4)?, &exclude)?
            } else {
                builder.constant(0, 4)?
            };
            let selected = AstContext::ite(&ast, &random_mode, &random, &deterministic)?;
            AstContext::ite(&ast, &enabled, &selected, &builder.constant(0, 4)?)?
        };
        let result = AstContext::concat_many(
            &ast,
            &[
                AstContext::extract(&ast, 63, 60, &pointer)?,
                tag,
                AstContext::extract(&ast, 55, 0, &pointer)?,
            ],
        )?;
        let expression =
            self.expression_live(live, &result, &dst, "Insert random allocation tag")?;
        expression.set_tainted(
            self.state_mut()?
                .taint
                .set_taint(&dst, pointer_tainted | tag_tainted),
        );
        Ok(())
    }

    /// Execute ADDG/SUBG with symbolic GCR exclusions and the EL1 allocation-tag enable.
    pub(super) fn aarch64_tag_arithmetic_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        subtract: bool,
    ) -> Result<(), String> {
        let bits = self.aarch64_control_bits()?;
        let dst = Self::operand_live(live, 0)?;
        let pointer = self.input_at(live, 1)?;
        let offset = self.input_at(live, 2)?;
        self.input_at(live, 3)?;
        let tag_offset = Self::operand_live(live, 3)?.immediate().get_value();
        let control_register = self.register("sctlr_el1")?;
        let control =
            self.input_live(live, &mut OperandWrapper::from_register(&control_register))?;
        let exclude_register = self.register("gcr_el1")?;
        let exclude =
            self.input_live(live, &mut OperandWrapper::from_register(&exclude_register))?;
        let builder = TagBuilder { ast: &self.ast };
        let enabled = AstContext::equal(
            &self.ast,
            &AstContext::extract(&self.ast, bits.tag_access, bits.tag_access, &control)?,
            &builder.constant(1, 1)?,
        )?;
        let tag = if !enabled.is_symbolized() && enabled.evaluate() == BigUint::default() {
            builder.constant(0, 4)?
        } else {
            let chosen = builder.choose(
                &AstContext::extract(&self.ast, 59, 56, &pointer)?,
                &builder.constant(tag_offset, 4)?,
                &AstContext::extract(&self.ast, 15, 0, &exclude)?,
            )?;
            AstContext::ite(&self.ast, &enabled, &chosen, &builder.constant(0, 4)?)?
        };
        let offset = AstContext::zx(&self.ast, 64 - offset.bitvector_size(), &offset)?;
        let address = builder.binary(
            if subtract {
                BinaryOp::Sub
            } else {
                BinaryOp::Add
            },
            &pointer,
            &offset,
        )?;
        let result = AstContext::concat_many(
            &self.ast,
            &[
                AstContext::extract(&self.ast, 63, 60, &address)?,
                tag,
                AstContext::extract(&self.ast, 55, 0, &address)?,
            ],
        )?;
        let tainted = self
            .state()?
            .taint
            .is_tainted(&Self::operand_live(live, 1)?)
            | self.state()?.taint.is_register_tainted(&control_register)
            | ((enabled.is_symbolized() || enabled.evaluate() != BigUint::default())
                && self.state()?.taint.is_register_tainted(&exclude_register));
        let expression = self.expression_live(live, &result, &dst, "Tagged pointer arithmetic")?;
        expression.set_tainted(self.state_mut()?.taint.set_taint(&dst, tainted));
        Ok(())
    }
}
