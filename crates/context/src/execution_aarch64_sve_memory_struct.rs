//! Interleaved SVE structures and predicated 128/256-bit block replication.

use super::*;

/// Recognize structure transfers and replicate-block load mnemonics.
pub(super) fn supports(name: &str) -> bool {
    let bytes = name.as_bytes();
    bytes.len() == 4
        && matches!(&bytes[..2], b"ld" | b"st")
        && matches!(bytes[2], b'2'..=b'4')
        && b"bhwd".contains(&bytes[3])
        || matches!(
            name,
            "ld1rqb" | "ld1rqh" | "ld1rqw" | "ld1rqd" | "ld1rob" | "ld1roh" | "ld1row" | "ld1rod"
        )
}

fn block_bits(spec: &Sve, vl: u32) -> u32 {
    if spec.name.starts_with("ld1rq") {
        128
    } else if spec.name.starts_with("ld1ro") {
        256
    } else {
        vl
    }
}

fn registers(spec: &Sve) -> Result<Vec<String>, String> {
    let count = if spec.name.starts_with("ld1r") {
        1
    } else {
        (spec.name.as_bytes()[2] - b'0') as usize
    };
    let text = spec
        .arg(0)?
        .strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))
        .ok_or(OPERANDS)?
        .trim();
    let first = register_name(text).ok_or(OPERANDS)?;
    let number: u32 = first
        .strip_prefix('z')
        .ok_or(OPERANDS)?
        .parse()
        .map_err(|_| OPERANDS)?;
    let names = (0..count)
        .map(|r| format!("z{}", (number + r as u32) % 32))
        .collect::<Vec<_>>();
    let elements = split_arguments(text);
    if let Some((start, end)) = text.split_once('-') {
        if elements.len() != 1
            || register_name(start) != names.first().map(String::as_str)
            || register_name(end) != names.last().map(String::as_str)
            || element_bits(start) != Some(spec.bits)
            || element_bits(end) != Some(spec.bits)
        {
            return Err(OPERANDS.into());
        }
    } else if elements.len() != count
        || elements.iter().zip(&names).any(|(arg, name)| {
            register_name(arg) != Some(name.as_str())
                || element_bits(arg) != Some(spec.bits)
                || arg.contains('[')
        })
    {
        return Err(OPERANDS.into());
    }
    Ok(names)
}

fn address_arguments(spec: &Sve) -> Result<Vec<String>, String> {
    let address = spec
        .arg(2)?
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .ok_or(OPERANDS)?;
    Ok(split_arguments(address))
}

/// Validate lists, memory element widths, predicates and scalar addressing forms.
pub(super) fn validate(spec: &Sve, vl: u32) -> Result<(), String> {
    if spec.args.len() != 3
        || !spec.predicated()
        || !matches!(spec.bits, 8 | 16 | 32 | 64)
        || block_bits(spec, vl) > vl
        || (spec.name.starts_with("ld") && !spec.arg(1)?.ends_with("/z"))
        || (spec.name.starts_with("st") && spec.arg(1)?.contains('/'))
    {
        return Err(OPERANDS.into());
    }
    let memory_bits = match spec.name.as_bytes().last() {
        Some(b'b') => 8,
        Some(b'h') => 16,
        Some(b'w') => 32,
        _ => 64,
    };
    if spec.bits != memory_bits {
        return Err(OPERANDS.into());
    }
    registers(spec)?;
    let args = address_arguments(spec)?;
    let base = args
        .first()
        .and_then(|s| register_name(s))
        .ok_or(OPERANDS)?;
    if !(base == "sp" || base.starts_with('x') && base != "xzr") || args.len() > 3 {
        return Err(OPERANDS.into());
    }
    if let Some(offset) = args.get(1) {
        if let Some(name) = register_name(offset) {
            if !name.starts_with('x') {
                return Err(OPERANDS.into());
            }
            if let Some(shift) = args.get(2) {
                let shift = shift
                    .strip_prefix("lsl ")
                    .and_then(immediate)
                    .ok_or(OPERANDS)?;
                if shift != i128::from((spec.bits / 8).ilog2()) {
                    return Err(OPERANDS.into());
                }
            } else if spec.bits != 8 {
                return Err(OPERANDS.into());
            }
        } else {
            immediate(offset).ok_or(OPERANDS)?;
            let replicate = spec.name.starts_with("ld1r");
            if replicate && args.len() != 2
                || !replicate && args.get(2).map(String::as_str) != Some("mul vl")
            {
                return Err(OPERANDS.into());
            }
        }
    }
    Ok(())
}

impl ArmContext {
    /// Transfer active structures or load one masked block and replicate complete blocks.
    pub(super) fn sve_memory_struct_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        spec: &Sve,
        vl: u32,
        inputs: &mut Inputs,
    ) -> Result<(), String> {
        validate(spec, vl)?;
        let names = registers(spec)?;
        let count = names.len() as u32;
        let loading = spec.name.starts_with("ld");
        let bits = spec.bits;
        let bytes = bits / 8;
        let predicate = inputs.read(self, live, spec.reg(1)?)?;
        let args = address_arguments(spec)?;
        let base = inputs.read(self, live, register_name(&args[0]).ok_or(OPERANDS)?)?;
        let controls = self.aarch64_vector_memory_controls(live)?;
        if !self.aarch64_vector_sp_aligned(
            &controls,
            register_name(&args[0]).ok_or(OPERANDS)?,
            &base,
        )? {
            return Ok(());
        }
        let mut base = self.sve_resize(&base, 64, false)?;
        if let Some(offset) = args.get(1) {
            let delta = if let Some(name) = register_name(offset) {
                let node = inputs.read(self, live, name)?;
                AstContext::binary(
                    &self.ast,
                    BinaryOp::Shl,
                    &node,
                    &self.sve_constant(bytes.ilog2().into(), 64)?,
                )?
            } else {
                let offset = immediate(offset).ok_or(OPERANDS)?;
                // Capstone prints the structure count in its MUL VL immediate already.
                self.sve_constant(
                    offset
                        * if spec.name.starts_with("ld1r") {
                            1
                        } else {
                            i128::from(vl / 8)
                        },
                    64,
                )?
            };
            base = AstContext::binary(&self.ast, BinaryOp::Add, &base, &delta)?;
        }
        let common_taint =
            inputs.tainted | controls.address_tainted | (bits > 8 && controls.endian_tainted);
        let mut sources = Vec::new();
        let mut taints = vec![common_taint; names.len()];
        if !loading {
            for (r, name) in names.iter().enumerate() {
                sources.push(inputs.read(self, live, name)?);
                taints[r] |= self
                    .state()?
                    .taint
                    .is_register_tainted(&self.register(name)?);
            }
        }
        let block = block_bits(spec, vl);
        let mut output = vec![Vec::new(); names.len()];
        for lane in 0..block / bits {
            let active = self.sve_active(&predicate, lane, bits)?;
            if !active.is_symbolized() && active.evaluate() == BigUint::from(0u32) {
                if loading {
                    for parts in &mut output {
                        parts.push(self.sve_constant(0, bits)?);
                    }
                }
                continue;
            }
            for r in 0..count {
                let address = AstContext::binary(
                    &self.ast,
                    BinaryOp::Add,
                    &base,
                    &self.sve_constant(i128::from((lane * count + r) * bytes), 64)?,
                )?;
                let address = self.mte_flat_address(&address, &controls.tcr)?;
                let concrete = address.evaluate().iter_u64_digits().next().unwrap_or(0);
                let mut access = MemoryAccess::new(concrete, bytes)?;
                *access.displacement_mut() = Immediate::new(concrete, 8)?;
                access.set_lea(Some(&address));
                let origin = if loading {
                    Some(self.prepare_instruction_memory_ast(&mut access)?)
                } else {
                    None
                };
                let (alignment_fault, _) =
                    self.aarch64_vector_alignment_fault(&controls, &access)?;
                self.check_aarch64_vector_alignment(&alignment_fault, &active)?;
                if !self.check_aarch64_predicated_memory_access(&access, &active, !loading)? {
                    if loading {
                        output[r as usize].push(self.sve_constant(0, bits)?);
                    }
                    continue;
                }
                if loading {
                    let node =
                        self.input_prepared_memory_live(live, &access, origin.ok_or(OPERANDS)?)?;
                    let node = self.aarch64_vector_memory_order(&controls, &node)?;
                    taints[r as usize] |= self.state()?.taint.is_memory_tainted(&access);
                    output[r as usize].push(AstContext::ite(
                        &self.ast,
                        &active,
                        &node,
                        &self.sve_constant(0, bits)?,
                    )?);
                } else {
                    let element = self.sve_lane(&sources[r as usize], lane, bits)?;
                    let element = self.aarch64_vector_memory_order(&controls, &element)?;
                    let mut tainted = taints[r as usize];
                    let node = if active.is_symbolized() {
                        let old = self.aarch64_preserved_memory_ast(&access)?;
                        tainted |= self.state()?.taint.is_memory_tainted(&access);
                        AstContext::ite(&self.ast, &active, &element, &old)?
                    } else {
                        element
                    };
                    let expression = self.create_memory_expression_unchecked_live(
                        live,
                        &node,
                        &access,
                        "SVE structure store".into(),
                    )?;
                    expression.set_tainted(self.set_memory_taint(&access, tainted)?);
                }
            }
        }
        if loading {
            for (r, parts) in output.iter_mut().enumerate() {
                parts.reverse();
                let block_node = AstContext::concat_many(&self.ast, parts)?;
                let value =
                    AstContext::concat_many(&self.ast, &vec![block_node; (vl / block) as usize])?;
                // LD1RO pads the final incomplete 256-bit block with zeros, including VL384.
                let value = self.sve_resize(&value, vl, false)?;
                self.sve_publish(live, &names[r], &value, taints[r])?;
            }
        }
        Ok(())
    }
}
