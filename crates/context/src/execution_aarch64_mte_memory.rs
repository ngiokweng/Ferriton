//! Allocation-tag transfers over independent symbolic granules in flat EL1 memory.

use super::*;

#[path = "execution_aarch64_mte_group.rs"]
mod group;

pub(super) fn supports(name: &str) -> bool {
    matches!(
        name,
        "ldg" | "stg" | "st2g" | "stzg" | "stz2g" | "stgp" | "ldgm" | "stgm" | "stzgm" | "dc"
    )
}

impl ArmContext {
    /// Validate tag-transfer addressing, scalar sources and signed scaled offsets.
    pub(super) fn validate_aarch64_tag_memory_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        name: &str,
    ) -> Result<(), String> {
        if name == "dc" {
            let valid = live.edit(|i| {
                let ops = i.operands();
                ops.len() == 2
                    && ops[0].kind() == OperandType::Immediate
                    && matches!(ops[0].immediate().get_value(), 198 | 199 | 206)
                    && ops[1].kind() == OperandType::Register
                    && ops[1].bit_size() == 64
                    && ops[1].register().get_name().starts_with('x')
                    && ops[1].register().properties().get_vas_type() == 0
                    && ops[1].register().properties().get_vector_index() == -1
                    && !i.is_write_back()
            })?;
            return if valid { Ok(()) } else { Err(OPERANDS.into()) };
        }
        let pair = name == "stgp";
        let group = matches!(name, "ldgm" | "stgm" | "stzgm");
        let memory_index = if pair { 2 } else { 1 };
        let valid = live.edit(|i| {
            let ops = i.operands();
            let scalar = |op: &OperandWrapper, allow_sp| {
                op.kind() == OperandType::Register
                    && op.bit_size() == 64
                    && (op.register().get_name().starts_with('x')
                        || (allow_sp && op.register().get_name() == "sp"))
                    && op.register().properties().get_vas_type() == 0
                    && op.register().properties().get_vector_index() == -1
            };
            if !matches!(ops.len(), n if n == memory_index + 1 || n == memory_index + 2)
                || !scalar(&ops[0], name != "ldg" && !pair && !group)
                || (name != "ldg" && !pair && !group && ops[0].register().get_name() == "xzr")
                || (pair && !scalar(&ops[1], false))
                || ops[memory_index].kind() != OperandType::Memory
            {
                return false;
            }
            let memory = ops[memory_index].memory();
            if group
                && (ops.len() != 2 || i.is_write_back() || memory.displacement().get_value() != 0)
            {
                return false;
            }
            let base = memory.base().get_name();
            let limit = if pair { 1024 } else { 4096 };
            let valid_offset = |offset: u64| {
                offset.is_multiple_of(16) && (-limit..=limit - 16).contains(&(offset as i64))
            };
            memory.base().get_bit_size() == 64
                && (base == "sp" || (base.starts_with('x') && base != "xzr"))
                && memory.index().get_id().0 == 0
                && valid_offset(memory.displacement().get_value())
                && if ops.len() == memory_index + 2 {
                    name != "ldg"
                        && i.is_write_back()
                        && memory.displacement().get_value() == 0
                        && ops[memory_index + 1].kind() == OperandType::Immediate
                        && valid_offset(ops[memory_index + 1].immediate().get_value())
                } else {
                    name != "ldg" || !i.is_write_back()
                }
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    pub(in crate::execution) fn mte_constant(
        &self,
        value: u64,
        bits: u32,
    ) -> Result<NodeHandle, String> {
        AstContext::bitvector(&self.ast, value.into(), bits)
    }

    pub(in crate::execution) fn mte_flat_address(
        &self,
        address: &NodeHandle,
        tcr: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        if self.aarch64_memory_model == Aarch64MemoryModel::Flat {
            return Ok(address.clone());
        }
        let upper = AstContext::equal(
            &self.ast,
            &AstContext::extract(&self.ast, 55, 55, address)?,
            &self.mte_constant(1, 1)?,
        )?;
        let tbi = AstContext::ite(
            &self.ast,
            &upper,
            &AstContext::extract(&self.ast, 38, 38, tcr)?,
            &AstContext::extract(&self.ast, 37, 37, tcr)?,
        )?;
        let enabled = AstContext::equal(&self.ast, &tbi, &self.mte_constant(1, 1)?)?;
        let untagged = AstContext::sx(
            &self.ast,
            8,
            &AstContext::extract(&self.ast, 55, 0, address)?,
        )?;
        AstContext::ite(&self.ast, &enabled, &untagged, address)
    }

    pub(in crate::execution) fn mte_store_tag_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        address: &NodeHandle,
        tag: &NodeHandle,
        enabled: &NodeHandle,
        tainted: bool,
    ) -> Result<(), String> {
        if !enabled.is_symbolized() && enabled.evaluate() == BigUint::default() {
            return Ok(());
        }
        let (array, taint) = self.aarch64_tag_arrays()?;
        let index = AstContext::binary(
            &self.ast,
            BinaryOp::And,
            address,
            &self.mte_constant(!15, 64)?,
        )?;
        let old = AstContext::select_node(&self.ast, &array, &index)?;
        let byte = AstContext::ite(
            &self.ast,
            enabled,
            &AstContext::zx(&self.ast, 4, tag)?,
            &old,
        )?;
        let new_array = AstContext::store_node(&self.ast, &array, &index, &byte)?;
        let old_taint = AstContext::select_node(&self.ast, &taint, &index)?;
        let taint_value = AstContext::ite(
            &self.ast,
            enabled,
            &self.mte_constant(u64::from(tainted), 8)?,
            &old_taint,
        )?;
        let new_taint = AstContext::store_node(&self.ast, &taint, &index, &taint_value)?;
        if enabled.evaluate() != BigUint::default() {
            let at = index.evaluate().iter_u64_digits().next().unwrap_or(0);
            let tag = byte.evaluate().iter_u32_digits().next().unwrap_or(0) as u8;
            if let Cpu::Aarch64(cpu) = &mut self.state_mut()?.cpu {
                cpu.set_allocation_tag(at, tag)?;
            }
        }
        let tags = &mut self.state_mut()?.aarch64_tags;
        tags.values = Some(new_array.clone());
        tags.taint = Some(new_taint);
        let expression = self.create_volatile_expression_live_bytes(
            live,
            Some(&new_array),
            b"Allocation tag store".to_vec(),
        )?;
        expression.set_tainted(tainted);
        Ok(())
    }

    /// Execute tag loads/stores and optional data writes before base writeback.
    pub(super) fn aarch64_tag_memory_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        name: &str,
    ) -> Result<(), String> {
        let bits = self.aarch64_control_bits()?;
        if matches!(name, "ldgm" | "stgm" | "stzgm" | "dc") {
            return self.aarch64_tag_group_live(live, name);
        }
        let pair = name == "stgp";
        let memory_index = if pair { 2 } else { 1 };
        let encoded = Self::operand_live(live, memory_index)?;
        let base = encoded.memory().base().clone();
        let base_node = self.input_live(live, &mut OperandWrapper::from_register(&base))?;
        let base_tainted = self.state()?.taint.is_register_tainted(&base);
        let control_register = self.register("sctlr_el1")?;
        let control =
            self.input_live(live, &mut OperandWrapper::from_register(&control_register))?;
        let control_tainted = self.state()?.taint.is_register_tainted(&control_register);
        let postindex = live.edit(|i| i.operands().len() == memory_index + 2)?;
        let offset = if postindex {
            self.input_at(live, memory_index + 1)?
        } else {
            self.mte_constant(encoded.memory().displacement().get_value(), 64)?
        };
        let offset = AstContext::zx(&self.ast, 64 - offset.bitvector_size(), &offset)?;
        let next = AstContext::binary(&self.ast, BinaryOp::Add, &base_node, &offset)?;
        let address = if postindex {
            base_node.clone()
        } else {
            next.clone()
        };
        let mut aligned_access = AstContext::equal(
            &self.ast,
            &self.mte_constant(0, 1)?,
            &self.mte_constant(0, 1)?,
        )?;
        if name != "ldg" {
            aligned_access = AstContext::equal(
                &self.ast,
                &AstContext::extract(&self.ast, 3, 0, &address)?,
                &self.mte_constant(0, 4)?,
            )?;
        }
        if base.get_name() == "sp" {
            let check_sp = AstContext::equal(
                &self.ast,
                &AstContext::extract(
                    &self.ast,
                    bits.stack_alignment,
                    bits.stack_alignment,
                    &control,
                )?,
                &self.mte_constant(1, 1)?,
            )?;
            let aligned_sp = AstContext::equal(
                &self.ast,
                &AstContext::extract(&self.ast, 3, 0, &base_node)?,
                &self.mte_constant(0, 4)?,
            )?;
            aligned_access = AstContext::land(
                &self.ast,
                &aligned_access,
                &AstContext::lor(
                    &self.ast,
                    &AstContext::lnot(&self.ast, &check_sp)?,
                    &aligned_sp,
                )?,
            )?;
        }
        let aligned = aligned_access.evaluate() != BigUint::default();
        if aligned_access.is_symbolized() {
            let condition = if aligned {
                aligned_access
            } else {
                AstContext::lnot(&self.ast, &aligned_access)?
            };
            self.push_path_constraint(&condition, "MTE access alignment".into())?;
        }
        if !aligned {
            self.state_mut()?.aarch64_fault = ExecutionFault::AlignmentFault;
            return Ok(());
        }
        let source = self.input_at(live, 0)?;
        let source_tainted = self
            .state()?
            .taint
            .is_tainted(&Self::operand_live(live, 0)?);
        let second = if pair {
            Some(self.input_at(live, 1)?)
        } else {
            None
        };
        let second_tainted = pair
            && self
                .state()?
                .taint
                .is_tainted(&Self::operand_live(live, 1)?);
        let enabled = AstContext::equal(
            &self.ast,
            &AstContext::extract(&self.ast, bits.tag_access, bits.tag_access, &control)?,
            &self.mte_constant(1, 1)?,
        )?;
        let tcr_register = self.register("tcr_el1")?;
        let tcr = self.input_live(live, &mut OperandWrapper::from_register(&tcr_register))?;
        let tcr_tainted = self.state()?.taint.is_register_tainted(&tcr_register);
        let flat = self.mte_flat_address(&address, &tcr)?;
        let aligned = AstContext::binary(
            &self.ast,
            BinaryOp::And,
            &flat,
            &self.mte_constant(!15, 64)?,
        )?;
        let address_tainted = base_tainted | tcr_tainted;
        if name == "ldg" {
            let (tag, tag_tainted) =
                if !enabled.is_symbolized() && enabled.evaluate() == BigUint::default() {
                    (self.mte_constant(0, 4)?, false)
                } else {
                    let (array, taint) = self.aarch64_tag_arrays()?;
                    let value = AstContext::select_node(&self.ast, &array, &aligned)?;
                    let tainted = AstContext::select_node(&self.ast, &taint, &aligned)?.evaluate()
                        != BigUint::default();
                    let tag = AstContext::extract(&self.ast, 3, 0, &value)?;
                    (
                        AstContext::ite(&self.ast, &enabled, &tag, &self.mte_constant(0, 4)?)?,
                        tainted | address_tainted,
                    )
                };
            let result = AstContext::concat_many(
                &self.ast,
                &[
                    AstContext::extract(&self.ast, 63, 60, &source)?,
                    tag,
                    AstContext::extract(&self.ast, 55, 0, &source)?,
                ],
            )?;
            let dst = Self::operand_live(live, 0)?;
            let expression = self.expression_live(live, &result, &dst, "Load allocation tag")?;
            expression.set_tainted(
                self.state_mut()?
                    .taint
                    .set_taint(&dst, source_tainted | control_tainted | tag_tainted),
            );
            return Ok(());
        }
        if matches!(name, "stzg" | "stz2g" | "stgp") {
            let bytes = if name == "stz2g" { 32 } else { 16 };
            let data = if let Some(second) = &second {
                let little = AstContext::concat(&self.ast, second, &source)?;
                let reverse = |value: &NodeHandle| -> Result<NodeHandle, String> {
                    let bytes = (0..8)
                        .map(|byte| AstContext::extract(&self.ast, byte * 8 + 7, byte * 8, value))
                        .collect::<Result<Vec<_>, _>>()?;
                    AstContext::concat_many(&self.ast, &bytes)
                };
                let big = AstContext::concat(&self.ast, &reverse(second)?, &reverse(&source)?)?;
                let big_endian = AstContext::equal(
                    &self.ast,
                    &AstContext::extract(&self.ast, bits.endian, bits.endian, &control)?,
                    &self.mte_constant(1, 1)?,
                )?;
                AstContext::ite(&self.ast, &big_endian, &big, &little)?
            } else {
                self.mte_constant(0, bytes * 8)?
            };
            let concrete = flat.evaluate().iter_u64_digits().next().unwrap_or(0);
            let mut access = MemoryAccess::new(concrete, bytes)?;
            *access.displacement_mut() = Immediate::new(concrete, 8)?;
            access.set_lea(Some(&flat));
            let expression =
                self.create_memory_expression_live(live, &data, &access, "MTE data store".into())?;
            let tainted =
                address_tainted | (pair && (source_tainted | second_tainted | control_tainted));
            expression.set_tainted(
                self.state_mut()?
                    .taint
                    .set_taint(&OperandWrapper::from_memory(&access), tainted),
            );
            if pair {
                for (offset, input_tainted) in [(0, source_tainted), (8, second_tainted)] {
                    let memory = MemoryAccess::new(concrete.wrapping_add(offset), 8)?;
                    self.state_mut()?.taint.set_taint(
                        &OperandWrapper::from_memory(&memory),
                        address_tainted | control_tainted | input_tainted,
                    );
                }
            }
        }
        let tag_source = if pair { &address } else { &source };
        let tag = AstContext::extract(&self.ast, 59, 56, tag_source)?;
        let tag_tainted =
            address_tainted | control_tainted | if pair { base_tainted } else { source_tainted };
        self.mte_store_tag_live(live, &flat, &tag, &enabled, tag_tainted)?;
        if matches!(name, "st2g" | "stz2g") {
            let second_address =
                AstContext::binary(&self.ast, BinaryOp::Add, &flat, &self.mte_constant(16, 64)?)?;
            self.mte_store_tag_live(live, &second_address, &tag, &enabled, tag_tainted)?;
        }
        if live.edit(|i| i.is_write_back())? {
            let expression = self.create_register_expression_live(
                live,
                &next,
                &base,
                "MTE base writeback".into(),
            )?;
            expression.set_tainted(self.set_register_taint(&base, base_tainted)?);
        }
        Ok(())
    }
}
