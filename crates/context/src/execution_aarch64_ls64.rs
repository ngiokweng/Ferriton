//! LS64 snapshots, alignment and byte ordering in the flat EL1 memory domain.

use super::*;

fn mnemonic(kind: u32) -> Option<&'static str> {
    kind.checked_sub(0x10000)
        .and_then(ferriton_aarch64_core::aarch64_instruction_by_capstone_id)
        .map(|i| i.mnemonic)
}

/// Recognize all LS64 transfers, including peripheral status responses.
pub(super) fn supports(kind: u32) -> bool {
    matches!(
        mnemonic(kind),
        Some("ld64b" | "st64b" | "st64bv" | "st64bv0")
    )
}

fn first_register(live: &mut LiveInstruction<'_>, index: usize) -> Result<u32, String> {
    let first = ArmContext::operand_live(live, index)?;
    first
        .register()
        .get_name()
        .strip_prefix('x')
        .and_then(|n| n.parse().ok())
        .ok_or_else(|| OPERANDS.into())
}

impl ArmContext {
    /// Validate the even eight-register group and scalar base before changing effects.
    pub(super) fn validate_aarch64_ls64_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let status = matches!(mnemonic(kind), Some("st64bv" | "st64bv0"));
        let transfer = usize::from(status);
        let first = first_register(live, transfer)?;
        let valid = live.edit(|i| {
            let ops = i.operands();
            ops.len() == 2 + transfer
                && (!status
                    || (ops[0].kind() == OperandType::Register
                        && ops[0].bit_size() == 64
                        && ops[0].register().get_name().starts_with('x')))
                && ops[transfer].kind() == OperandType::Register
                && ops[transfer].bit_size() == 64
                && first < 24
                && first.is_multiple_of(2)
                && ops[transfer + 1].kind() == OperandType::Memory
                && ops[transfer + 1].memory().base().get_bit_size() == 64
                && ops[transfer + 1].memory().index().get_id().0 == 0
                && ops[transfer + 1].memory().displacement().get_value() == 0
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    /// Snapshot one 512-bit access before publishing individual register or byte taint owners.
    pub(super) fn aarch64_ls64_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let status = matches!(mnemonic(kind), Some("st64bv" | "st64bv0"));
        let transfer = usize::from(status);
        let first = first_register(live, transfer)?;
        live.edit(|i| {
            i.operands_mut()[transfer + 1]
                .memory_mut()
                .range_mut()
                .set_bits(511, 0)
        })??;
        let encoded = Self::operand_live(live, transfer + 1)?;
        let base = encoded.memory().base().clone();
        let pointer = self.input_live(live, &mut OperandWrapper::from_register(&base))?;
        let aligned = AstContext::equal(
            &self.ast,
            &AstContext::extract(&self.ast, 5, 0, &pointer)?,
            &self.mte_constant(0, 6)?,
        )?;
        if !self.aarch64_memory_path(&aligned, "LS64 64-byte alignment")? {
            self.state_mut()?.aarch64_fault = ExecutionFault::AlignmentFault;
            return Ok(());
        }
        let control = self.register("sctlr_el1")?;
        let control_node = self.input_live(live, &mut OperandWrapper::from_register(&control))?;
        let big_endian = AstContext::equal(
            &self.ast,
            &AstContext::extract(&self.ast, 25, 25, &control_node)?,
            &self.mte_constant(1, 1)?,
        )?;
        let tcr = self.register("tcr_el1")?;
        let tcr_node = self.input_live(live, &mut OperandWrapper::from_register(&tcr))?;
        let flat = self.mte_flat_address(&pointer, &tcr_node)?;
        let address_tainted = self.state()?.taint.is_register_tainted(&base)
            | self.state()?.taint.is_register_tainted(&tcr);
        let control_tainted = self.state()?.taint.is_register_tainted(&control);
        let mut access =
            MemoryAccess::new(flat.evaluate().iter_u64_digits().next().unwrap_or(0), 64)?;
        *access.displacement_mut() = Immediate::new(access.address(), 8)?;
        access.set_lea(Some(&flat));
        let mut memory = OperandWrapper::from_memory(&access);
        if mnemonic(kind) == Some("ld64b") {
            let source = self.input_synthetic_memory_live(live, memory.memory_mut())?;
            let address = memory.memory().address();
            let mut taints = Vec::new();
            for i in 0..8 {
                taints.push(
                    address_tainted | control_tainted
                        || self
                            .state()?
                            .taint
                            .is_memory_range_tainted(address.wrapping_add(i * 8), 8),
                );
            }
            for i in 0..8 {
                let destination = self.register(&format!("x{}", first + i))?;
                let node = AstContext::extract(&self.ast, i * 64 + 63, i * 64, &source)?;
                let node = self.ls64_byte_order(&node, &big_endian)?;
                let expression = self.create_register_expression_live(
                    live,
                    &node,
                    &destination,
                    "LS64 load".into(),
                )?;
                expression.set_tainted(self.set_register_taint(&destination, taints[i as usize])?);
            }
        } else {
            let mut parts = Vec::new();
            let mut taints = [false; 64];
            for i in 0..8 {
                let register = self.register(&format!("x{}", first + i))?;
                let mut node =
                    self.input_live(live, &mut OperandWrapper::from_register(&register))?;
                let source_taint = self.state()?.taint.is_register_tainted(&register);
                let accdata_taint = if i == 0 && mnemonic(kind) == Some("st64bv0") {
                    let register = self.register("accdata_el1")?;
                    let accdata =
                        self.input_live(live, &mut OperandWrapper::from_register(&register))?;
                    node = AstContext::concat_many(
                        &self.ast,
                        &[
                            AstContext::extract(&self.ast, 63, 32, &node)?,
                            AstContext::extract(&self.ast, 31, 0, &accdata)?,
                        ],
                    )?;
                    Some(self.state()?.taint.is_register_tainted(&register))
                } else {
                    None
                };
                parts.push(self.ls64_byte_order(&node, &big_endian)?);
                for byte in 0..8 {
                    let data_taint = if let Some(accdata_taint) = accdata_taint {
                        if big_endian.is_symbolized() {
                            source_taint | accdata_taint
                        } else if (byte < 4) != (big_endian.evaluate() != BigUint::default()) {
                            accdata_taint
                        } else {
                            source_taint
                        }
                    } else {
                        source_taint
                    };
                    taints[(i * 8 + byte) as usize] = data_taint | control_tainted;
                }
            }
            parts.reverse();
            let node = AstContext::concat_many(&self.ast, &parts)?;
            // No peripheral call or returned status is visible on a Data Abort.
            self.check_aarch64_memory_access(memory.memory(), true)?;
            let response = if status {
                Some(self.aarch64_ls64_response(&Aarch64Ls64Request {
                    memory: memory.memory().clone(),
                    data: node.clone(),
                    data_taint: taints,
                    address_tainted,
                    accdata: mnemonic(kind) == Some("st64bv0"),
                })?)
            } else {
                None
            };
            let stored = response.as_ref().map_or(&node, |r| &r.memory);
            let output_taints = response.as_ref().map_or(taints, |r| r.memory_taint);
            let expression = self.create_memory_expression_unchecked_live(
                live,
                stored,
                memory.memory(),
                "LS64 store".into(),
            )?;
            for (byte, &taint) in output_taints.iter().enumerate() {
                self.set_memory_taint(
                    &MemoryAccess::new(memory.memory().address().wrapping_add(byte as u64), 1)?,
                    taint | address_tainted,
                )?;
            }
            expression.set_tainted(address_tainted || output_taints.iter().any(|v| *v));
            if let Some(response) = response {
                let destination = Self::operand_live(live, 0)?;
                if destination.register().get_name() != "xzr" {
                    let expression = self.create_register_expression_live(
                        live,
                        &response.status,
                        destination.register(),
                        "LS64 device status".into(),
                    )?;
                    expression.set_tainted(
                        self.set_register_taint(destination.register(), response.status_tainted)?,
                    );
                }
            }
        }
        Ok(())
    }

    fn ls64_byte_order(
        &self,
        word: &NodeHandle,
        big_endian: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        let bytes = (0..8)
            .map(|i| AstContext::extract(&self.ast, i * 8 + 7, i * 8, word))
            .collect::<Result<Vec<_>, _>>()?;
        let reverse = AstContext::concat_many(&self.ast, &bytes)?;
        AstContext::ite(&self.ast, big_endian, &reverse, word)
    }
}
