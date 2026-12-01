//! Scalable predicated memory operations.

use super::*;

pub(super) fn supports(name: &str) -> bool {
    matches!(
        name,
        "ld1b"
            | "ld1h"
            | "ld1w"
            | "ld1d"
            | "ld1sb"
            | "ld1sh"
            | "ld1sw"
            | "ld1rb"
            | "ld1rh"
            | "ld1rw"
            | "ld1rd"
            | "ld1rsb"
            | "ld1rsh"
            | "ld1rsw"
            | "ldnt1b"
            | "ldnt1h"
            | "ldnt1w"
            | "ldnt1d"
            | "ldnt1sb"
            | "ldnt1sh"
            | "ldnt1sw"
            | "ldff1b"
            | "ldff1h"
            | "ldff1w"
            | "ldff1d"
            | "ldff1sb"
            | "ldff1sh"
            | "ldff1sw"
            | "ldnf1b"
            | "ldnf1h"
            | "ldnf1w"
            | "ldnf1d"
            | "ldnf1sb"
            | "ldnf1sh"
            | "ldnf1sw"
            | "st1b"
            | "st1h"
            | "st1w"
            | "st1d"
            | "stnt1b"
            | "stnt1h"
            | "stnt1w"
            | "stnt1d"
            | "ldr"
            | "str"
    )
}

struct FfrLoad {
    original: NodeHandle,
    seen: NodeHandle,
    faulted: NodeHandle,
    unknown: NodeHandle,
    parts: Vec<NodeHandle>,
    tainted: bool,
}

impl ArmContext {
    pub(super) fn sve_memory_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        spec: &Sve,
        vl: u32,
        inputs: &mut Inputs,
    ) -> Result<(), String> {
        let loading = spec.name.starts_with("ld");
        let unpredicated = matches!(spec.name.as_str(), "ldr" | "str");
        let dst = spec.reg(0)?;
        let bits = if unpredicated { 8 } else { spec.bits };
        let register_bits = self.register(dst)?.get_bit_size();
        let lanes = if unpredicated {
            register_bits / 8
        } else {
            vl / bits
        };
        let memory_bits = if unpredicated {
            8
        } else {
            match spec.name.as_bytes().last() {
                Some(b'b') => 8,
                Some(b'h') => 16,
                Some(b'w') => 32,
                _ => 64,
            }
        };
        let bytes = memory_bits / 8;
        let mask = if unpredicated {
            None
        } else {
            Some(inputs.read(self, live, spec.reg(1)?)?)
        };
        let source = if loading {
            None
        } else {
            Some(inputs.read(self, live, dst)?)
        };
        let address = spec.args.last().ok_or(OPERANDS)?;
        if !address.starts_with('[') || !address.ends_with(']') {
            return Err(OPERANDS.into());
        }
        let address_args = split_arguments(&address[1..address.len() - 1]);
        let base_name = register_name(address_args.first().ok_or(OPERANDS)?).ok_or(OPERANDS)?;
        let base = inputs.read(self, live, base_name)?;
        let controls = self.aarch64_vector_memory_controls(live)?;
        if !self.aarch64_vector_sp_aligned(&controls, base_name, &base)? {
            return Ok(());
        }
        let index = if let Some(text) = address_args.get(1) {
            if let Some(name) = register_name(text) {
                Some(inputs.read(self, live, name)?)
            } else {
                None
            }
        } else {
            None
        };
        let shift = address_args
            .iter()
            .find_map(|s| s.split_once('#').and_then(|(_, n)| immediate(n)))
            .filter(|_| index.is_some())
            .unwrap_or(0) as u32;
        let immediate_offset = address_args.get(1).and_then(|s| immediate(s)).unwrap_or(0);
        let mul_vl = address.contains("mul vl");
        let stride = if unpredicated {
            register_bits / 8
        } else {
            lanes * bytes
        };
        let offset = if mul_vl {
            immediate_offset * i128::from(stride)
        } else {
            immediate_offset
        };
        let replicate = spec.name.starts_with("ld1r");
        let first_fault = spec.name.starts_with("ldff1");
        let non_fault = spec.name.starts_with("ldnf1");
        let mut ffr = if first_fault || non_fault {
            let original = inputs.read(self, live, "ffr")?;
            let no = AstContext::distinct(
                &self.ast,
                &self.sve_constant(0, 1)?,
                &self.sve_constant(0, 1)?,
            )?;
            Some(FfrLoad {
                original,
                seen: no.clone(),
                faulted: no.clone(),
                unknown: no,
                parts: Vec::new(),
                tainted: inputs.tainted | controls.address_tainted,
            })
        } else {
            None
        };
        let mut replicated: Option<NodeHandle> = None;
        let mut parts = Vec::new();
        let control_taint = controls.address_tainted | (memory_bits > 8 && controls.endian_tainted);
        let mut output_taint = inputs.tainted | control_taint;
        for lane in 0..lanes {
            let active = if let Some(mask) = &mask {
                self.sve_active(mask, lane, bits)?
            } else {
                AstContext::equal(
                    &self.ast,
                    &self.sve_constant(1, 1)?,
                    &self.sve_constant(1, 1)?,
                )?
            };
            if !active.is_symbolized() && active.evaluate() == BigUint::from(0u32) {
                if loading {
                    let zero = self.sve_constant(0, bits)?;
                    parts.push(if let Some(state) = &mut ffr {
                        let no = AstContext::distinct(&self.ast, &zero, &zero)?;
                        self.sve_ffr_load_lane(state, lane, bits, &active, &no, &zero)?
                    } else {
                        zero
                    });
                }
                continue;
            }
            let base = if base_name.starts_with('z') {
                self.sve_resize(&self.sve_lane(&base, lane, bits)?, 64, false)?
            } else {
                self.sve_resize(&base, 64, false)?
            };
            let mut address = AstContext::binary(
                &self.ast,
                BinaryOp::Add,
                &base,
                &self.sve_constant(offset, 64)?,
            )?;
            if let Some(index) = &index {
                let index_bits = address_args.get(1).and_then(|s| element_bits(s)).unwrap_or(
                    if address_args.iter().any(|s| s.contains("xtw")) {
                        32
                    } else {
                        64
                    },
                );
                let element = if index.bitvector_size() == vl {
                    self.sve_lane(index, lane, index_bits)?
                } else {
                    index.clone()
                };
                let element = if address_args.iter().any(|s| s.contains("xtw")) {
                    self.sve_resize(&element, 32, false)?
                } else {
                    element
                };
                let element = self.sve_resize(
                    &element,
                    64,
                    address_args.iter().any(|s| s.contains("sxtw")),
                )?;
                let scaled = AstContext::binary(
                    &self.ast,
                    BinaryOp::Shl,
                    &element,
                    &self.sve_constant(shift.into(), 64)?,
                )?;
                address = AstContext::binary(&self.ast, BinaryOp::Add, &address, &scaled)?;
            }
            if !replicate
                && !base_name.starts_with('z')
                && !address_args.get(1).is_some_and(|s| s.starts_with('z'))
            {
                address = AstContext::binary(
                    &self.ast,
                    BinaryOp::Add,
                    &address,
                    &self.sve_constant(i128::from(lane * bytes), 64)?,
                )?;
            }
            let address = self.mte_flat_address(&address, &controls.tcr)?;
            let concrete = address.evaluate().iter_u64_digits().next().unwrap_or(0);
            let mut access = MemoryAccess::new(concrete, bytes)?;
            // Callback refresh reconstructs an address from operand metadata.
            *access.displacement_mut() = Immediate::new(concrete, 8)?;
            access.set_lea(Some(&address));
            let origin = if loading && replicated.is_none() {
                Some(self.prepare_instruction_memory_ast(&mut access)?)
            } else {
                None
            };
            let (alignment_fault, alignment_taint) =
                self.aarch64_vector_alignment_fault(&controls, &access)?;
            let suppressed = if let Some(state) = &mut ffr {
                state.tainted |= alignment_taint;
                let data_fault = self.aarch64_memory_fault_predicate(&access, false)?;
                let fault = AstContext::lor(&self.ast, &alignment_fault, &data_fault)?;
                let fault = AstContext::land(&self.ast, &active, &fault)?;
                if first_fault {
                    let first = AstContext::lnot(&self.ast, &state.seen)?;
                    let first_active = AstContext::land(&self.ast, &first, &active)?;
                    self.check_aarch64_vector_alignment(&alignment_fault, &first_active)?;
                    let raised = AstContext::land(&self.ast, &first, &fault)?;
                    if self.aarch64_memory_path(&raised, "SVE first active data access")? {
                        self.raise_aarch64_data_abort(&access, false)?;
                    }
                }
                Some(fault)
            } else {
                if replicated.is_none() {
                    self.check_aarch64_vector_alignment(&alignment_fault, &active)?;
                }
                if replicated.is_none()
                    && !self.check_aarch64_predicated_memory_access(&access, &active, !loading)?
                {
                    if loading {
                        parts.push(self.sve_constant(0, bits)?);
                    }
                    continue;
                }
                None
            };
            output_taint |= alignment_taint;
            if loading {
                let node = if let Some(node) = &replicated {
                    node.clone()
                } else if suppressed
                    .as_ref()
                    .is_some_and(|f| f.evaluate() != BigUint::default())
                {
                    let fault = suppressed.as_ref().ok_or(OPERANDS)?;
                    self.aarch64_memory_path(fault, "SVE suppressed data access")?;
                    if fault.is_symbolized() {
                        // Keep the non-faulting branch available for symbolic controls
                        // without issuing a load effect for the suppressed access.
                        let node = self.aarch64_preserved_memory_ast(&access)?;
                        output_taint |= self.state()?.taint.is_memory_tainted(&access);
                        self.aarch64_vector_memory_order(&controls, &node)?
                    } else {
                        self.sve_constant(0, memory_bits)?
                    }
                } else {
                    let node =
                        self.input_prepared_memory_live(live, &access, origin.ok_or(OPERANDS)?)?;
                    let node = self.aarch64_vector_memory_order(&controls, &node)?;
                    output_taint |= self.state()?.taint.is_memory_tainted(&access);
                    if replicate {
                        replicated = Some(node.clone());
                    }
                    node
                };
                let element = self.sve_resize(
                    &node,
                    bits,
                    spec.name.starts_with("ld1s")
                        || spec.name.starts_with("ld1rs")
                        || spec.name.starts_with("ldnt1s")
                        || spec.name.starts_with("ldff1s")
                        || spec.name.starts_with("ldnf1s"),
                )?;
                let element =
                    AstContext::ite(&self.ast, &active, &element, &self.sve_constant(0, bits)?)?;
                parts.push(if let Some(state) = &mut ffr {
                    self.sve_ffr_load_lane(
                        state,
                        lane,
                        bits,
                        &active,
                        suppressed.as_ref().ok_or(OPERANDS)?,
                        &element,
                    )?
                } else {
                    element
                });
            } else {
                let element = self.sve_resize(
                    &self.sve_lane(source.as_ref().ok_or(OPERANDS)?, lane, bits)?,
                    memory_bits,
                    false,
                )?;
                let element = self.aarch64_vector_memory_order(&controls, &element)?;
                let mut tainted = inputs.tainted | control_taint;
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
                    "SVE predicated store".into(),
                )?;
                expression.set_tainted(self.set_memory_taint(&access, tainted)?);
            }
        }
        if loading {
            parts.reverse();
            self.sve_publish(
                live,
                dst,
                &AstContext::concat_many(&self.ast, &parts)?,
                output_taint,
            )?;
            if let Some(mut state) = ffr {
                state.parts.reverse();
                self.sve_publish(
                    live,
                    "ffr",
                    &AstContext::concat_many(&self.ast, &state.parts)?,
                    state.tainted,
                )?;
            }
        }
        Ok(())
    }

    fn sve_ffr_load_lane(
        &self,
        state: &mut FfrLoad,
        lane: u32,
        bits: u32,
        active: &NodeHandle,
        fault: &NodeHandle,
        value: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        state.seen = AstContext::lor(&self.ast, &state.seen, active)?;
        state.faulted = AstContext::lor(&self.ast, &state.faulted, fault)?;
        let psize = bits / 8;
        let old = self.sve_lane(&state.original, lane, psize)?;
        let new = AstContext::ite(
            &self.ast,
            &state.faulted,
            &self.sve_constant(0, psize)?,
            &old,
        )?;
        let unknown = AstContext::equal(
            &self.ast,
            &AstContext::extract(&self.ast, 0, 0, &new)?,
            &self.sve_constant(0, 1)?,
        )?;
        state.unknown = AstContext::lor(&self.ast, &state.unknown, &unknown)?;
        state.parts.push(new);
        // Arm permits zeroing once an FFR element is false. Selecting that
        // constraint gives deterministic data without hiding its symbolic guard.
        AstContext::ite(
            &self.ast,
            &state.unknown,
            &self.sve_constant(0, bits)?,
            value,
        )
    }
}
