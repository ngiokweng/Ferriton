//! Advanced SIMD structure transfers following Arm's LD/ST1..4 element ordering.

use super::*;

/// Select every Advanced SIMD structure, lane and replicate transfer.
pub(super) fn handles(_live: &mut LiveInstruction<'_>, kind: u32) -> Result<bool, String> {
    Ok(matches!(kind, 151..=158 | 344..=347))
}

struct StructureShape {
    registers: usize,
    lanes: u32,
    bytes: u32,
    lane: Option<u32>,
    replicate: bool,
    sequential: bool,
    store: bool,
}

fn shape(ops: &[OperandWrapper], kind: u32) -> Option<StructureShape> {
    let registers = ops.iter().position(|o| o.kind() == OperandType::Memory)?;
    let expected = match kind {
        151 | 344 => None,
        152 => Some(1),
        153 | 154 | 345 => Some(2),
        155 | 156 | 346 => Some(3),
        157 | 158 | 347 => Some(4),
        _ => return None,
    };
    if !(1..=4).contains(&registers)
        || expected.is_some_and(|count| count != registers)
        || !(ops.len() == registers + 1 || ops.len() == registers + 2)
    {
        return None;
    }
    let first = ops.first()?;
    if first.kind() != OperandType::Register {
        return None;
    }
    let properties = first.register().properties();
    let vas = properties.get_vas_type();
    let index = properties.get_vector_index();
    let lane = (index != -1).then_some(index as u32);
    let replicate = matches!(kind, 152 | 153 | 155 | 158);
    if replicate && lane.is_some() {
        return None;
    }
    let (lanes, bytes) = if let Some(index) = lane {
        let bytes = match vas {
            4 => 1,
            8 => 2,
            11 => 4,
            13 => 8,
            _ => return None,
        };
        if index >= 16 / bytes || (kind == 151 && registers != 1) {
            return None;
        }
        (1, bytes)
    } else {
        match vas {
            1 => (16, 1),
            2 => (8, 1),
            5 => (8, 2),
            6 => (4, 2),
            9 => (4, 4),
            10 => (2, 4),
            12 => (2, 8),
            13 => (1, 8),
            _ => return None,
        }
    };
    if lane.is_none() && !replicate && !matches!(kind, 151 | 344) && lanes == 1 && bytes == 8 {
        return None;
    }
    if ops[..registers].iter().any(|operand| {
        operand.kind() != OperandType::Register
            || operand.bit_size() != 128
            || operand.register().properties().get_vas_type() != vas
            || operand.register().properties().get_vector_index() != index
            || !matches!(
                operand.register().get_name().as_bytes().first(),
                Some(b'v' | b'q')
            )
    }) {
        return None;
    }
    if ops.len() == registers + 2 {
        let offset = &ops[registers + 1];
        if !((offset.kind() == OperandType::Register && offset.bit_size() == 64)
            || offset.kind() == OperandType::Immediate)
        {
            return None;
        }
    }
    Some(StructureShape {
        registers,
        lanes,
        bytes,
        lane,
        replicate,
        sequential: matches!(kind, 151 | 344),
        store: matches!(kind, 344..=347),
    })
}

impl ArmContext {
    /// Validate prepared structure operands before clearing instruction effects.
    pub(super) fn validate_structure_memory_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        if live.edit(|i| shape(i.operands(), kind).is_some())? {
            Ok(())
        } else {
            Err(OPERANDS.into())
        }
    }

    /// Transfer full structures, replicated elements or selected lanes, then write back.
    pub(super) fn structure_memory_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let shape = live.edit(|i| shape(i.operands(), kind).ok_or(OPERANDS))??;
        let memory = Self::operand_live(live, shape.registers)?.memory().clone();
        let name = match kind {
            151 => "LD1",
            152 => "LD1R",
            153 => "LD2R",
            154 => "LD2",
            155 => "LD3R",
            156 => "LD3",
            157 => "LD4",
            158 => "LD4R",
            344 => "ST1",
            345 => "ST2",
            346 => "ST3",
            _ => "ST4",
        };
        let bits = shape.bytes * 8;
        let tagchecked = Self::aarch64_data_tagchecked(live, shape.registers)?;
        let controls = self.aarch64_vector_memory_controls(live)?;
        self.aarch64_data_sp_alignment(live, &controls, &memory)?;
        let logical = memory.lea().unwrap_or(AstContext::bitvector(
            &self.ast,
            memory.address().into(),
            64,
        )?);
        let pointer_taint = self.is_mode_enabled(Mode::TaintThroughPointers)
            && [memory.base(), memory.index(), memory.segment()]
                .iter()
                .any(|register| {
                    self.state
                        .as_ref()
                        .is_some_and(|s| s.taint.is_register_tainted(register))
                });
        let tag_pointer_taint = tagchecked
            && controls.tag_check.evaluate() != BigUint::default()
            && [memory.base(), memory.index()].iter().any(|register| {
                self.state
                    .as_ref()
                    .is_some_and(|s| s.taint.is_register_tainted(register))
            });
        let control_taint = self.aarch64_data_control_taint(&controls, shape.bytes)
            | pointer_taint
            | tag_pointer_taint;
        if shape.store {
            // Snapshot every source before the first store callback can change a register.
            let mut sources = Vec::with_capacity(shape.registers);
            let mut taints = Vec::with_capacity(shape.registers);
            for index in 0..shape.registers {
                sources.push(self.input_at(live, index)?);
                taints.push(
                    self.state()?
                        .taint
                        .is_tainted(&Self::operand_live(live, index)?),
                );
            }
            for position in 0..shape.registers * shape.lanes as usize {
                let (register, lane) = if shape.sequential {
                    (
                        position / shape.lanes as usize,
                        position % shape.lanes as usize,
                    )
                } else {
                    (position % shape.registers, position / shape.registers)
                };
                let low = lane as u32 * bits;
                let node = AstContext::extract(&self.ast, low + bits - 1, low, &sources[register])?;
                let node = self.aarch64_vector_memory_order(&controls, &node)?;
                let (mut access, _) = self.aarch64_structure_access(
                    &controls,
                    &logical,
                    position as u32,
                    shape.bytes,
                )?;
                let element_logical = self.aarch64_data_address(&controls, &mut access)?;
                self.aarch64_data_alignment(&controls, &access, shape.bytes)?;
                let tag_tainted = self.aarch64_data_tag_check(
                    &controls,
                    &element_logical,
                    &access,
                    true,
                    tagchecked,
                )?;
                let dst = OperandWrapper::from_memory(&access);
                let expression = self.expression_live(
                    live,
                    &node,
                    &dst,
                    &format!("{name} operation - STORE access"),
                )?;
                expression.set_tainted(
                    self.set_memory_taint(&access, taints[register] | control_taint | tag_tainted)?,
                );
            }
        } else {
            let iterations = if shape.replicate { 1 } else { shape.lanes };
            let mut elements = vec![Vec::new(); shape.registers];
            let mut taints = vec![control_taint; shape.registers];
            for position in 0..shape.registers * iterations as usize {
                let register = if shape.sequential {
                    position / iterations as usize
                } else {
                    position % shape.registers
                };
                let (mut access, _) = self.aarch64_structure_access(
                    &controls,
                    &logical,
                    position as u32,
                    shape.bytes,
                )?;
                let origin = self.prepare_instruction_memory_ast(&mut access)?;
                // A callback can replace the synthetic address with a new logical LEA.
                let element_logical = self.aarch64_data_address(&controls, &mut access)?;
                self.aarch64_data_alignment(&controls, &access, shape.bytes)?;
                taints[register] |= self.aarch64_data_tag_check(
                    &controls,
                    &element_logical,
                    &access,
                    false,
                    tagchecked,
                )?;
                self.check_aarch64_memory_access(&access, false)?;
                let node = self.input_prepared_memory_live(live, &access, origin)?;
                elements[register].push(self.aarch64_vector_memory_order(&controls, &node)?);
                taints[register] |= self.state()?.taint.is_memory_tainted(&access);
            }
            for index in 0..shape.registers {
                let destination = Self::operand_live(live, index)?;
                let node = if let Some(lane) = shape.lane {
                    // Single-lane loads preserve all other 128-bit parent elements.
                    let parent = self.parent_register(destination.register())?;
                    let mut old = OperandWrapper::from_register(&parent);
                    let old = self.input_live(live, &mut old)?;
                    taints[index] |= self.state()?.taint.is_register_tainted(&parent);
                    let low = lane * bits;
                    let mut parts = Vec::new();
                    if low + bits < 128 {
                        parts.push(AstContext::extract(&self.ast, 127, low + bits, &old)?);
                    }
                    parts.push(elements[index][0].clone());
                    if low != 0 {
                        parts.push(AstContext::extract(&self.ast, low - 1, 0, &old)?);
                    }
                    AstContext::concat_many(&self.ast, &parts)?
                } else {
                    let mut parts = if shape.replicate {
                        vec![elements[index][0].clone(); shape.lanes as usize]
                    } else {
                        elements[index].clone()
                    };
                    parts.reverse();
                    let node = AstContext::concat_many(&self.ast, &parts)?;
                    AstContext::zx(&self.ast, 128 - shape.lanes * bits, &node)?
                };
                let expression = self.expression_live(
                    live,
                    &node,
                    &destination,
                    &format!("{name} operation - LOAD access"),
                )?;
                expression
                    .set_tainted(self.set_register_taint(destination.register(), taints[index])?);
            }
        }
        let explicit = live.edit(|i| i.operands().len() == shape.registers + 2)?;
        if explicit || live.edit(|i| i.is_write_back())? {
            let base = memory.base();
            let mut source = OperandWrapper::from_register(base);
            let old = self.input_live(live, &mut source)?;
            let offset = if explicit {
                let node = self.input_at(live, shape.registers + 1)?;
                AstContext::zx(
                    &self.ast,
                    64u32.checked_sub(node.bitvector_size()).ok_or(OPERANDS)?,
                    &node,
                )?
            } else {
                let stride = shape.registers as u32
                    * shape.bytes
                    * if shape.replicate { 1 } else { shape.lanes };
                AstContext::bitvector(&self.ast, stride.into(), 64)?
            };
            let node = AstContext::binary(&self.ast, BinaryOp::Add, &old, &offset)?;
            let expression = self.create_register_expression_live(
                live,
                &node,
                base,
                format!("{name} operation - Post Index"),
            )?;
            expression.set_tainted(
                self.state()?.taint.is_register_tainted(base)
                    | (explicit
                        && self
                            .state()?
                            .taint
                            .is_tainted(&Self::operand_live(live, shape.registers + 1)?)),
            );
        }
        Ok(())
    }

    fn aarch64_structure_access(
        &self,
        controls: &vector_memory::Controls,
        base: &NodeHandle,
        position: u32,
        bytes: u32,
    ) -> Result<(MemoryAccess, NodeHandle), String> {
        let logical = AstContext::binary(
            &self.ast,
            BinaryOp::Add,
            base,
            &AstContext::bitvector(&self.ast, (position * bytes).into(), 64)?,
        )?;
        let address = self.mte_flat_address(&logical, &controls.tcr)?;
        let concrete = address.evaluate().iter_u64_digits().next().unwrap_or(0);
        let mut access = MemoryAccess::new(concrete, bytes)?;
        *access.displacement_mut() = Immediate::new(concrete, 8)?;
        access.set_lea(Some(&logical));
        Ok((access, logical))
    }
}
