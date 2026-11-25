//! Conditional comparisons preserve one incoming-condition snapshot across flag writes.

use super::*;

/// Return whether native `kind` belongs to scalar conditional comparison.
pub(super) fn supports(kind: u32) -> bool {
    matches!(kind, 36 | 37)
}

impl ArmContext {
    /// Reject unsupported prepared operand shapes before common IR changes.
    pub(super) fn validate_comparison_operands(
        &self,
        live: &mut LiveInstruction<'_>,
    ) -> Result<(), String> {
        let valid = live.edit(|i| {
            let ops = i.operands();
            let Some(first) = ops.first() else {
                return false;
            };
            let width = first.bit_size();
            let scalar = |op: &OperandWrapper| {
                let register = op.register();
                op.kind() == OperandType::Register
                    && op.bit_size() == width
                    && (register.get_name().starts_with('x')
                        || register.get_name().starts_with('w'))
                    && register.properties().get_vas_type() == 0
                    && register.properties().get_vector_index() == -1
            };
            ops.len() == 3
                && matches!(width, 32 | 64)
                && scalar(first)
                && (scalar(&ops[1])
                    || (ops[1].kind() == OperandType::Immediate
                        && ops[1].bit_size() == width
                        && ops[1].immediate().get_value() < 32))
                && ops[2].kind() == OperandType::Immediate
                && ops[2].bit_size() == width
                && ops[2].immediate().get_value() < 16
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    /// Publish a volatile comparison and C/N/V/Z; shared dispatch advances PC.
    pub(super) fn comparison_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let dst = Self::operand_live(live, 0)?;
        let a = self.input_at(live, 0)?;
        let b = self.input_at(live, 1)?;
        let nzcv = self.input_at(live, 2)?;
        let sub = kind == 37;
        let node = AstContext::binary(
            &self.ast,
            if sub { BinaryOp::Sub } else { BinaryOp::Add },
            &a,
            &b,
        )?;
        let parent = self.create_volatile_expression_live(
            live,
            Some(&node),
            if sub {
                "CCMP temporary operation"
            } else {
                "CCMN temporary operation"
            }
            .into(),
        )?;
        let first = Self::operand_live(live, 0)?;
        let second = Self::operand_live(live, 1)?;
        parent.set_tainted(
            self.state()?.taint.is_tainted(&first) | self.state()?.taint.is_tainted(&second),
        );
        let yes = AstContext::bitvector(&self.ast, 1u32.into(), 1)?;
        // The native condition is a one-bit ITE, even inside the later flag ITEs.
        let condition = if let Some(predicate) = self.condition_predicate_live(live)? {
            AstContext::ite(
                &self.ast,
                &predicate,
                &yes,
                &AstContext::bitvector(&self.ast, 0u32.into(), 1)?,
            )?
        } else {
            yes
        };
        self.comparison_flags(live, &parent, &dst, (&a, &b), sub, (&condition, &nzcv))
    }

    fn comparison_flags(
        &mut self,
        live: &mut LiveInstruction<'_>,
        parent: &ExpressionHandle,
        dst: &OperandWrapper,
        inputs: (&NodeHandle, &NodeHandle),
        sub: bool,
        selection: (&NodeHandle, &NodeHandle),
    ) -> Result<(), String> {
        let (a, b) = inputs;
        let width = dst.bit_size();
        let ast = self.ast.clone();
        let result = || {
            AstContext::extract(
                &ast,
                dst.high(),
                dst.low(),
                &AstContext::reference(&ast, parent.clone())?,
            )
        };
        let binary = |op, a: &NodeHandle, b: &NodeHandle| AstContext::binary(&ast, op, a, b);
        let msb = |n: &NodeHandle| AstContext::extract(&ast, width - 1, width - 1, n);
        let carry = if sub {
            binary(
                BinaryOp::Xor,
                &msb(&binary(
                    BinaryOp::Xor,
                    &binary(BinaryOp::Xor, a, &binary(BinaryOp::Xor, b, &result()?)?)?,
                    &binary(
                        BinaryOp::And,
                        &binary(BinaryOp::Xor, a, &result()?)?,
                        &binary(BinaryOp::Xor, a, b)?,
                    )?,
                )?)?,
                &AstContext::bitvector(&self.ast, 1u32.into(), 1)?,
            )?
        } else {
            msb(&binary(
                BinaryOp::Xor,
                &binary(BinaryOp::And, a, b)?,
                &binary(
                    BinaryOp::And,
                    &binary(BinaryOp::Xor, &binary(BinaryOp::Xor, a, b)?, &result()?)?,
                    &binary(BinaryOp::Xor, a, b)?,
                )?,
            )?)?
        };
        self.comparison_flag_live(live, parent, ("c", "Carry flag", 1), &carry, selection)?;
        // Rebuild references after each publication so callback edits stay visible.
        let negative = AstContext::extract(
            &self.ast,
            dst.high(),
            dst.high(),
            &AstContext::reference(&self.ast, parent.clone())?,
        )?;
        self.comparison_flag_live(
            live,
            parent,
            ("n", "Negative flag", 3),
            &negative,
            selection,
        )?;
        let sign_b = if sub {
            b.clone()
        } else {
            AstContext::unary(&self.ast, UnaryOp::Not, b)?
        };
        let overflow = msb(&binary(
            BinaryOp::And,
            &binary(BinaryOp::Xor, a, &sign_b)?,
            &binary(BinaryOp::Xor, a, &result()?)?,
        )?)?;
        self.comparison_flag_live(
            live,
            parent,
            ("v", "Overflow flag", 0),
            &overflow,
            selection,
        )?;
        let zero = AstContext::ite(
            &self.ast,
            &AstContext::equal(
                &self.ast,
                &result()?,
                &AstContext::bitvector(&self.ast, 0u32.into(), width)?,
            )?,
            &AstContext::bitvector(&self.ast, 1u32.into(), 1)?,
            &AstContext::bitvector(&self.ast, 0u32.into(), 1)?,
        )?;
        self.comparison_flag_live(live, parent, ("z", "Zero flag", 2), &zero, selection)
    }

    fn comparison_flag_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        parent: &ExpressionHandle,
        flag: (&str, &str, u32),
        computed: &NodeHandle,
        selection: (&NodeHandle, &NodeHandle),
    ) -> Result<(), String> {
        let (name, comment, bit) = flag;
        let (condition, nzcv) = selection;
        let node = AstContext::ite(
            &self.ast,
            &AstContext::equal(
                &self.ast,
                condition,
                &AstContext::bitvector(&self.ast, 1u32.into(), 1)?,
            )?,
            computed,
            &AstContext::extract(&self.ast, bit, bit, nzcv)?,
        )?;
        self.flag_live(live, parent, name, comment, &node)
    }
}
