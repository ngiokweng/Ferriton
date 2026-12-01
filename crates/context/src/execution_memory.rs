//! AArch64 memory families share writeback while retaining each native handler's staging.

use super::*;

#[path = "execution_memory_load.rs"]
mod load;
#[path = "execution_memory_store.rs"]
mod store;

/// Return whether `kind` has a native non-structure memory handler.
pub(super) fn supports(kind: u32) -> bool {
    matches!(canonical(kind), 159..=199 | 348..=372)
}

fn canonical(kind: u32) -> u32 {
    let name = kind
        .checked_sub(0x10000)
        .and_then(ferriton_aarch64_core::aarch64_instruction_by_capstone_id)
        .map(|i| i.mnemonic);
    match name {
        // Limited ordering has the same values in the context's sequential memory model.
        Some("ldlar") => 161,
        Some("ldlarb") => 159,
        Some("ldlarh") => 160,
        Some("stllr") => 350,
        Some("stllrb") => 348,
        Some("stllrh") => 349,
        _ => kind,
    }
}

fn mnemonic(kind: u32) -> &'static str {
    match kind {
        159 => "LDARB",
        160 => "LDARH",
        161 => "LDAR",
        162 => "LDAPR",
        163 => "LDAPRB",
        164 => "LDAPRH",
        165 => "LDAPUR",
        166 => "LDAPURB",
        167 => "LDAPURH",
        168 => "LDAPURSB",
        169 => "LDAPURSH",
        170 => "LDAPURSW",
        171 => "LDAXP",
        172 => "LDAXRB",
        173 => "LDAXRH",
        174 => "LDAXR",
        175 => "LDNP",
        176 => "LDP",
        177 => "LDPSW",
        178 => "LDRB",
        179 => "LDR",
        180 => "LDRH",
        181 => "LDRSB",
        182 => "LDRSH",
        183 => "LDRSW",
        184 => "LDTRB",
        185 => "LDTRH",
        186 => "LDTRSB",
        187 => "LDTRSH",
        188 => "LDTRSW",
        189 => "LDTR",
        190 => "LDURB",
        191 => "LDUR",
        192 => "LDURH",
        193 => "LDURSB",
        194 => "LDURSH",
        195 => "LDURSW",
        196 => "LDXP",
        197 => "LDXRB",
        198 => "LDXRH",
        199 => "LDXR",
        348 => "STLRB",
        349 => "STLRH",
        350 => "STLR",
        351 => "STLURB",
        352 => "STLURH",
        353 => "STLUR",
        354 => "STLXP",
        355 => "STLXRB",
        356 => "STLXRH",
        357 => "STLXR",
        358 => "STNP",
        359 => "STP",
        360 => "STRB",
        361 => "STR",
        362 => "STRH",
        363 => "STTRB",
        364 => "STTRH",
        365 => "STTR",
        366 => "STURB",
        367 => "STUR",
        368 => "STURH",
        369 => "STXP",
        370 => "STXRB",
        371 => "STXRH",
        372 => "STXR",
        _ => "",
    }
}

impl ArmContext {
    /// Reject unsupported prepared shapes before clearing previous instruction effects.
    pub(super) fn validate_memory_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let kind = canonical(kind);
        let valid = live.edit(|i| {
            let ops = i.operands();
            let reg = |n: usize| {
                ops.get(n).is_some_and(|op| {
                    if op.kind() != OperandType::Register {
                        return false;
                    }
                    let r = op.register();
                    let name = r.get_name();
                    let scalar = matches!(op.bit_size(), 32 | 64)
                        && (name.starts_with('x') || name.starts_with('w'));
                    let vector = matches!(kind, 175 | 176 | 179 | 191 | 358 | 359 | 361 | 367)
                        && matches!(
                            name.as_bytes().first(),
                            Some(b'b' | b'h' | b's' | b'd' | b'q')
                        )
                        && matches!(op.bit_size(), 8 | 16 | 32 | 64 | 128);
                    (scalar || vector)
                        && r.properties().get_vas_type() == 0
                        && r.properties().get_vector_index() == -1
                })
            };
            let pair = matches!(kind, 171 | 175..=177 | 196 | 354 | 358 | 359 | 369);
            let exclusive = matches!(kind, 354..=357 | 369..=372);
            let first = usize::from(exclusive);
            let memory = first + if pair { 2 } else { 1 };
            if !reg(first)
                || (pair && (!reg(first + 1) || ops[first].bit_size() != ops[first + 1].bit_size()))
            {
                return false;
            }
            if exclusive && (!reg(0) || ops[0].bit_size() != 32) {
                return false;
            }
            let literal = matches!(kind, 179 | 183) && ops.len() == 2;
            if !ops.get(memory).is_some_and(|op| {
                (op.kind() == OperandType::Memory
                    && matches!(op.bit_size(), 8 | 16 | 32 | 64 | 128 | 256))
                    || (literal && op.kind() == OperandType::Immediate)
            }) {
                return false;
            }
            if ops.len() == memory + 1 {
                return true;
            }
            matches!(kind, 176..=183 | 359..=362)
                && ops.len() == memory + 2
                && ops[memory + 1].kind() == OperandType::Immediate
                && ops[memory + 1].bit_size() <= 64
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    /// Execute one supported memory instruction; shared execution publishes its final PC.
    pub(super) fn memory_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let kind = canonical(kind);
        if kind < 348 {
            self.memory_load_live(live, kind)
        } else {
            self.memory_store_live(live, kind)
        }
    }

    /// Publish base writeback after completed access/taint, using the native live base read.
    fn memory_writeback_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        memory_index: usize,
        post_index: usize,
        name: &str,
        logical: Option<&NodeHandle>,
    ) -> Result<(), String> {
        let memory = Self::operand_live(live, memory_index)?;
        let base = memory.memory().base().clone();
        let node = if live.edit(|i| i.operands().len() == post_index + 1)? {
            let mut operand = OperandWrapper::from_register(&base);
            let base_node = self.input_live(live, &mut operand)?;
            let immediate = Self::operand_live(live, post_index)?;
            let immediate_node = self.input_at(live, post_index)?;
            let extra = base
                .get_bit_size()
                .checked_sub(immediate.bit_size())
                .ok_or(OPERANDS)?;
            Some(AstContext::binary(
                &self.ast,
                BinaryOp::Add,
                &base_node,
                &AstContext::sx(&self.ast, extra, &immediate_node)?,
            )?)
        } else if live.edit(|i| i.is_write_back())? {
            logical.cloned().or_else(|| memory.memory().lea())
        } else {
            None
        };
        if let Some(node) = node {
            let expression = self.create_register_expression_live(
                live,
                &node,
                &base,
                format!("{name} operation - Base register computation"),
            )?;
            expression.set_tainted(self.state()?.taint.is_register_tainted(&base));
        }
        Ok(())
    }
}
