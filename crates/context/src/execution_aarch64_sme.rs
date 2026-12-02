//! SME operations share symbolic accumulator byte rows across every tile and slice.

use super::*;
use std::collections::HashMap;

#[path = "execution_aarch64_sme_fp.rs"]
mod fp;

struct Sme {
    name: String,
    args: Vec<String>,
    word: u32,
}

fn arguments(text: &str) -> Vec<String> {
    let mut depth = 0;
    let mut start = 0;
    let mut args = Vec::new();
    for (at, byte) in text.bytes().enumerate() {
        match byte {
            b'[' | b'{' => depth += 1,
            b']' | b'}' => depth -= 1,
            b',' if depth == 0 => {
                args.push(text[start..at].trim().to_owned());
                start = at + 1;
            }
            _ => {}
        }
    }
    if !text[start..].trim().is_empty() {
        args.push(text[start..].trim().to_owned());
    }
    args
}

fn number(text: &str) -> Option<i64> {
    let text = text.trim().trim_start_matches('#');
    let (negative, text) = text.strip_prefix('-').map_or((false, text), |s| (true, s));
    let value = if let Some(hex) = text.strip_prefix("0x") {
        i64::from_str_radix(hex, 16).ok()?
    } else {
        text.parse().ok()?
    };
    Some(if negative { -value } else { value })
}

fn register_name(text: &str) -> &str {
    text.trim()
        .trim_start_matches('{')
        .trim()
        .split(['.', '/', '[', '}', ','])
        .next()
        .unwrap_or("")
}

fn element_bits(text: &str) -> Option<u32> {
    text.split_once('.')
        .and_then(|(_, suffix)| match suffix.as_bytes().first()? {
            b'b' => Some(8),
            b'h' => Some(16),
            b's' => Some(32),
            b'd' => Some(64),
            b'q' => Some(128),
            _ => None,
        })
}

impl Sme {
    fn read(live: &mut LiveInstruction<'_>) -> Result<Self, String> {
        live.edit(|i| {
            let (name, rest) = i
                .disassembly()
                .split_once(' ')
                .unwrap_or((i.disassembly(), ""));
            Self {
                name: name.to_owned(),
                args: arguments(rest),
                word: u32::from_le_bytes(i.opcode_buffer()[..4].try_into().unwrap()),
            }
        })
    }
    fn arg(&self, index: usize) -> Result<&str, String> {
        self.args
            .get(index)
            .map(String::as_str)
            .ok_or_else(|| OPERANDS.into())
    }
    fn reg(&self, index: usize) -> Result<&str, String> {
        Ok(register_name(self.arg(index)?))
    }
}

/// Select SME forms before scalable vector forms, which also mention Z and P registers.
pub(super) fn handles(live: &mut LiveInstruction<'_>, _kind: u32) -> Result<bool, String> {
    let spec = Sme::read(live)?;
    Ok(matches!(
        spec.name.as_str(),
        "smstart"
            | "smstop"
            | "zero"
            | "smopa"
            | "smops"
            | "umopa"
            | "umops"
            | "sumopa"
            | "sumops"
            | "usmopa"
            | "usmops"
            | "fmopa"
            | "fmops"
            | "bfmopa"
            | "bfmops"
    ) || spec
        .args
        .iter()
        .any(|arg| arg.contains("za") || arg.eq_ignore_ascii_case("svcr")))
}

#[derive(Default)]
struct Inputs {
    values: HashMap<String, NodeHandle>,
    tainted: bool,
}

impl Inputs {
    fn read(
        &mut self,
        ctx: &mut ArmContext,
        live: &mut LiveInstruction<'_>,
        name: &str,
    ) -> Result<NodeHandle, String> {
        if let Some(value) = self.values.get(name) {
            return Ok(value.clone());
        }
        if name == "fpcr" {
            let (node, tainted) = ctx.aarch64_configuration_live(live, name)?;
            self.tainted |= tainted;
            self.values.insert(name.to_owned(), node.clone());
            return Ok(node);
        }
        let register = ctx.register(name)?;
        let node = ctx.input_live(live, &mut OperandWrapper::from_register(&register))?;
        self.tainted |= ctx.state()?.taint.is_register_tainted(&register);
        self.values.insert(name.to_owned(), node.clone());
        Ok(node)
    }
}

struct Slice {
    tile: u32,
    bits: u32,
    vertical: bool,
    index: String,
    offset: u32,
}

fn slice(text: &str) -> Result<Slice, String> {
    let text = text
        .trim()
        .trim_start_matches('{')
        .trim_end_matches('}')
        .trim();
    let (tile, rest) = text
        .strip_prefix("za")
        .and_then(|s| s.split_once('.'))
        .ok_or(OPERANDS)?;
    let vertical = tile.ends_with('v');
    let tile = tile
        .trim_end_matches(['v', 'h'])
        .parse()
        .map_err(|_| OPERANDS)?;
    let bits = element_bits(text).ok_or(OPERANDS)?;
    let (_, index) = rest.split_once('[').ok_or(OPERANDS)?;
    let args = arguments(index.trim_end_matches(']'));
    Ok(Slice {
        tile,
        bits,
        vertical,
        index: args.first().ok_or(OPERANDS)?.clone(),
        offset: args.get(1).and_then(|s| number(s)).unwrap_or(0) as u32,
    })
}

impl ArmContext {
    /// Check SME operation families and architectural slice widths before side effects.
    pub(super) fn validate_aarch64_sme_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        _kind: u32,
    ) -> Result<(), String> {
        let spec = Sme::read(live)?;
        let valid = match spec.name.as_str() {
            "smstart" | "smstop" => spec.args.len() <= 1,
            "mrs" | "msr" => {
                spec.args.len() == 2 && spec.args.iter().any(|s| s.eq_ignore_ascii_case("svcr"))
            }
            "zero" => spec.args.len() == 1,
            "addha" | "addva" => {
                spec.args.len() == 4 && matches!(element_bits(spec.arg(0)?), Some(32 | 64))
            }
            "mov" | "mova" | "ld1b" | "ld1h" | "ld1w" | "ld1d" | "ld1q" | "st1b" | "st1h"
            | "st1w" | "st1d" | "st1q" => {
                if spec.args.len() != 3 {
                    false
                } else {
                    let arg = spec
                        .args
                        .iter()
                        .find(|s| s.contains("za"))
                        .ok_or(OPERANDS)?;
                    let slice = slice(arg)?;
                    matches!(slice.bits, 8 | 16 | 32 | 64 | 128)
                        && slice.tile < slice.bits / 8
                        && self.register(&slice.index).is_ok()
                }
            }
            "smopa" | "smops" | "umopa" | "umops" | "sumopa" | "sumops" | "usmopa" | "usmops"
            | "fmopa" | "fmops" | "bfmopa" | "bfmops" => {
                spec.args.len() == 5 && matches!(element_bits(spec.arg(0)?), Some(32 | 64))
            }
            _ => false,
        };
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    /// Execute SME mode control, tile slices, memory access, and integer/FP outer products.
    pub(super) fn aarch64_sme_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        self.validate_aarch64_sme_operands(live, kind)?;
        let spec = Sme::read(live)?;
        let mut inputs = Inputs::default();
        match spec.name.as_str() {
            "smstart" | "smstop" | "mrs" | "msr" => self.sme_control(live, &spec, &mut inputs),
            "zero" => {
                // The eight encoded mask bits each identify interleaved ZA byte
                // rows; the disassembler can spell their union as wider tiles.
                let svl = self.sme_vector_length()?;
                let zero = self.sme_constant(0, svl)?;
                for row in 0..svl / 8 {
                    if spec.word & (1 << (row % 8)) != 0 {
                        self.sme_publish(live, &format!("za_row{row}"), &zero, false)?;
                    }
                }
                Ok(())
            }
            "mov" | "mova" => self.sme_move(live, &spec, &mut inputs),
            "addha" | "addva" => self.sme_add_vector(live, &spec, &mut inputs),
            name if name.starts_with("ld") || name.starts_with("st") => {
                self.sme_memory(live, &spec, &mut inputs)
            }
            _ => self.sme_outer_product(live, &spec, &mut inputs),
        }
    }

    fn sme_constant(&self, value: u64, bits: u32) -> Result<NodeHandle, String> {
        AstContext::bitvector(&self.ast, value.into(), bits)
    }
    fn sme_binary(
        &self,
        op: BinaryOp,
        a: &NodeHandle,
        b: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        AstContext::binary(&self.ast, op, a, b)
    }
    fn sme_resize(&self, node: &NodeHandle, bits: u32, signed: bool) -> Result<NodeHandle, String> {
        if node.bitvector_size() > bits {
            AstContext::extract(&self.ast, bits - 1, 0, node)
        } else if signed {
            AstContext::sx(&self.ast, bits - node.bitvector_size(), node)
        } else {
            AstContext::zx(&self.ast, bits - node.bitvector_size(), node)
        }
    }
    fn sme_lane(&self, node: &NodeHandle, lane: u32, bits: u32) -> Result<NodeHandle, String> {
        AstContext::extract(&self.ast, (lane + 1) * bits - 1, lane * bits, node)
    }
    fn sme_active(&self, pred: &NodeHandle, lane: u32, bits: u32) -> Result<NodeHandle, String> {
        AstContext::equal(
            &self.ast,
            &self.sme_lane(pred, lane * (bits / 8), 1)?,
            &self.sme_constant(1, 1)?,
        )
    }
    fn sme_pack(&self, lanes: &[NodeHandle]) -> Result<NodeHandle, String> {
        AstContext::concat_many(&self.ast, &lanes.iter().rev().cloned().collect::<Vec<_>>())
    }
    fn sme_publish(
        &mut self,
        live: &mut LiveInstruction<'_>,
        name: &str,
        value: &NodeHandle,
        tainted: bool,
    ) -> Result<(), String> {
        let register = self.register(name)?;
        let expression =
            self.create_register_expression_live(live, value, &register, "SME operation".into())?;
        expression.set_tainted(self.set_register_taint(&register, tainted)?);
        Ok(())
    }

    fn sme_control(
        &mut self,
        live: &mut LiveInstruction<'_>,
        spec: &Sme,
        inputs: &mut Inputs,
    ) -> Result<(), String> {
        if spec.name == "mrs" {
            let value = inputs.read(self, live, "svcr")?;
            return self.sme_publish(live, spec.reg(0)?, &value, inputs.tainted);
        }
        let old = inputs.read(self, live, "svcr")?;
        let value = if spec.name == "msr" {
            inputs.read(self, live, spec.reg(1)?)?
        } else {
            let mask = match spec.args.first().map(String::as_str) {
                Some("sm") => 1,
                Some("za") => 2,
                _ => 3,
            };
            self.sme_binary(
                if spec.name == "smstart" {
                    BinaryOp::Or
                } else {
                    BinaryOp::And
                },
                &old,
                &self.sme_constant(if spec.name == "smstart" { mask } else { !mask }, 64)?,
            )?
        };
        let value = self.sme_binary(BinaryOp::And, &value, &self.sme_constant(3, 64)?)?;
        let mut transitions = [false; 2];
        for bit in 0..2 {
            let next_bit = AstContext::extract(&self.ast, bit, bit, &value)?;
            let changed = AstContext::distinct(
                &self.ast,
                &AstContext::extract(&self.ast, bit, bit, &old)?,
                &next_bit,
            )?;
            let selected = changed.evaluate() != BigUint::default();
            transitions[bit as usize] = selected;
            // SM changes the register widths. Keep the selected transition in
            // the path rather than silently fixing a symbolic mode on the host.
            if changed.is_symbolized() || next_bit.is_symbolized() {
                let condition = if selected {
                    changed
                } else {
                    AstContext::lnot(&self.ast, &changed)?
                };
                let next_mode = AstContext::equal(
                    &self.ast,
                    &next_bit,
                    &AstContext::bitvector(&self.ast, next_bit.evaluate(), 1)?,
                )?;
                let condition = AstContext::land(&self.ast, &condition, &next_mode)?;
                self.push_path_constraint(
                    &condition,
                    format!("SME {} transition", if bit == 0 { "SM" } else { "ZA" }),
                )?;
            }
        }
        self.sme_publish(live, "svcr", &value, inputs.tainted)?;
        if transitions[0] {
            for index in 0..32 {
                let name = format!("z{index}");
                let bits = self.register(&name)?.get_bit_size();
                self.sme_publish(live, &name, &self.sme_constant(0, bits)?, false)?;
            }
            for index in 0..16 {
                let name = format!("p{index}");
                let bits = self.register(&name)?.get_bit_size();
                self.sme_publish(live, &name, &self.sme_constant(0, bits)?, false)?;
            }
            let bits = self.register("ffr")?.get_bit_size();
            self.sme_publish(live, "ffr", &self.sme_constant(0, bits)?, false)?;
            let bits = self.register("fpsr")?.get_bit_size();
            self.sme_publish(live, "fpsr", &self.sme_constant(0x0800009f, bits)?, false)?;
        }
        if transitions[1] {
            let enable = (&value.evaluate() & BigUint::from(2u32)) != BigUint::default();
            let bits = self.sme_vector_length()?;
            for row in 0..bits / 8 {
                let reset = if enable {
                    self.sme_constant(0, bits)?
                } else {
                    // Disabling ZA makes its old contents architecturally
                    // arbitrary; fresh inputs retain every permitted result.
                    let variable = self.new_symbolic_variable(bits, "Disabled ZA state".into())?;
                    AstContext::variable(&self.ast, variable)?
                };
                self.sme_publish(live, &format!("za_row{row}"), &reset, false)?;
            }
        }
        Ok(())
    }

    fn sme_slice_index(
        &mut self,
        live: &mut LiveInstruction<'_>,
        slice: &Slice,
        inputs: &mut Inputs,
        svl: u32,
    ) -> Result<NodeHandle, String> {
        let index = inputs.read(self, live, &slice.index)?;
        let index = self.sme_binary(
            BinaryOp::Add,
            &index,
            &self.sme_constant(u64::from(slice.offset), index.bitvector_size())?,
        )?;
        self.sme_binary(
            BinaryOp::Urem,
            &index,
            &self.sme_constant(u64::from(svl / slice.bits), index.bitvector_size())?,
        )
    }

    fn sme_add_vector(
        &mut self,
        live: &mut LiveInstruction<'_>,
        spec: &Sme,
        inputs: &mut Inputs,
    ) -> Result<(), String> {
        let bits = element_bits(spec.arg(0)?).ok_or(OPERANDS)?;
        let tile: u32 = spec
            .reg(0)?
            .trim_start_matches("za")
            .parse()
            .map_err(|_| OPERANDS)?;
        if tile >= bits / 8 {
            return Err(OPERANDS.into());
        }
        let dim = self.sme_vector_length()? / bits;
        let rows = inputs.read(self, live, spec.reg(1)?)?;
        let cols = inputs.read(self, live, spec.reg(2)?)?;
        let source = inputs.read(self, live, spec.reg(3)?)?;
        let mut output = Vec::new();
        for row in 0..dim {
            let name = format!("za_row{}", tile + row * (bits / 8));
            let old = inputs.read(self, live, &name)?;
            let mut lanes = Vec::new();
            for col in 0..dim {
                let active = AstContext::land(
                    &self.ast,
                    &self.sme_active(&rows, row, bits)?,
                    &self.sme_active(&cols, col, bits)?,
                )?;
                let element =
                    self.sme_lane(&source, if spec.name == "addha" { col } else { row }, bits)?;
                let previous = self.sme_lane(&old, col, bits)?;
                let sum = self.sme_binary(BinaryOp::Add, &previous, &element)?;
                lanes.push(AstContext::ite(&self.ast, &active, &sum, &previous)?);
            }
            output.push((name, self.sme_pack(&lanes)?));
        }
        for (name, node) in output {
            self.sme_publish(live, &name, &node, inputs.tainted)?;
        }
        Ok(())
    }

    fn sme_select_lane(
        &self,
        row: &NodeHandle,
        index: &NodeHandle,
        bits: u32,
    ) -> Result<NodeHandle, String> {
        let shift = self.sme_binary(
            BinaryOp::Mul,
            &self.sme_resize(index, row.bitvector_size(), false)?,
            &self.sme_constant(u64::from(bits), row.bitvector_size())?,
        )?;
        self.sme_resize(&self.sme_binary(BinaryOp::Lshr, row, &shift)?, bits, false)
    }

    fn sme_slice_read(
        &mut self,
        live: &mut LiveInstruction<'_>,
        slice: &Slice,
        index: &NodeHandle,
        inputs: &mut Inputs,
        svl: u32,
    ) -> Result<NodeHandle, String> {
        let mut lanes = Vec::new();
        let mut result = self.sme_constant(0, svl)?;
        for row in 0..svl / slice.bits {
            let source = inputs.read(
                self,
                live,
                &format!("za_row{}", slice.tile + row * (slice.bits / 8)),
            )?;
            if slice.vertical {
                lanes.push(self.sme_select_lane(&source, index, slice.bits)?);
            } else {
                let equal = AstContext::equal(
                    &self.ast,
                    index,
                    &self.sme_constant(u64::from(row), index.bitvector_size())?,
                )?;
                result = AstContext::ite(&self.ast, &equal, &source, &result)?;
            }
        }
        if slice.vertical {
            self.sme_pack(&lanes)
        } else {
            Ok(result)
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn sme_slice_write(
        &mut self,
        live: &mut LiveInstruction<'_>,
        slice: &Slice,
        index: &NodeHandle,
        value: &NodeHandle,
        inputs: &mut Inputs,
        svl: u32,
        tainted: bool,
    ) -> Result<(), String> {
        let mut outputs = Vec::new();
        for row in 0..svl / slice.bits {
            let name = format!("za_row{}", slice.tile + row * (slice.bits / 8));
            let old = inputs.read(self, live, &name)?;
            let result = if slice.vertical {
                let mut lanes = Vec::new();
                for column in 0..svl / slice.bits {
                    let equal = AstContext::equal(
                        &self.ast,
                        index,
                        &self.sme_constant(u64::from(column), index.bitvector_size())?,
                    )?;
                    lanes.push(AstContext::ite(
                        &self.ast,
                        &equal,
                        &self.sme_lane(value, row, slice.bits)?,
                        &self.sme_lane(&old, column, slice.bits)?,
                    )?);
                }
                self.sme_pack(&lanes)?
            } else {
                let equal = AstContext::equal(
                    &self.ast,
                    index,
                    &self.sme_constant(u64::from(row), index.bitvector_size())?,
                )?;
                AstContext::ite(&self.ast, &equal, value, &old)?
            };
            outputs.push((name, result));
        }
        for (name, value) in outputs {
            self.sme_publish(live, &name, &value, tainted || inputs.tainted)?;
        }
        Ok(())
    }

    fn sme_move(
        &mut self,
        live: &mut LiveInstruction<'_>,
        spec: &Sme,
        inputs: &mut Inputs,
    ) -> Result<(), String> {
        let svl = self.sme_vector_length()?;
        let into_za = spec.arg(0)?.contains("za");
        let slice = slice(spec.arg(if into_za { 0 } else { 2 })?)?;
        let index = self.sme_slice_index(live, &slice, inputs, svl)?;
        let predicate = inputs.read(self, live, spec.reg(1)?)?;
        let old = if into_za {
            self.sme_slice_read(live, &slice, &index, inputs, svl)?
        } else {
            inputs.read(self, live, spec.reg(0)?)?
        };
        let source = if into_za {
            inputs.read(self, live, spec.reg(2)?)?
        } else {
            self.sme_slice_read(live, &slice, &index, inputs, svl)?
        };
        let mut lanes = Vec::new();
        for lane in 0..svl / slice.bits {
            lanes.push(AstContext::ite(
                &self.ast,
                &self.sme_active(&predicate, lane, slice.bits)?,
                &self.sme_lane(&source, lane, slice.bits)?,
                &self.sme_lane(&old, lane, slice.bits)?,
            )?);
        }
        let value = self.sme_pack(&lanes)?;
        if into_za {
            self.sme_slice_write(live, &slice, &index, &value, inputs, svl, inputs.tainted)
        } else {
            self.sme_publish(live, spec.reg(0)?, &value, inputs.tainted)
        }
    }

    fn sme_memory(
        &mut self,
        live: &mut LiveInstruction<'_>,
        spec: &Sme,
        inputs: &mut Inputs,
    ) -> Result<(), String> {
        let svl = self.sme_vector_length()?;
        let slice = slice(spec.arg(0)?)?;
        let index = self.sme_slice_index(live, &slice, inputs, svl)?;
        let predicate = inputs.read(self, live, spec.reg(1)?)?;
        let address_args = arguments(spec.arg(2)?.trim_start_matches('[').trim_end_matches(']'));
        let base = inputs.read(self, live, address_args.first().ok_or(OPERANDS)?)?;
        let controls = self.aarch64_vector_memory_controls(live)?;
        if !self.aarch64_vector_sp_aligned(
            &controls,
            address_args.first().ok_or(OPERANDS)?,
            &base,
        )? {
            return Ok(());
        }
        let mut address = self.sme_resize(&base, 64, false)?;
        if let Some(offset) = address_args.get(1) {
            let offset = if let Some(value) = number(offset) {
                self.sme_constant(value as u64, 64)?
            } else {
                let value = inputs.read(self, live, offset)?;
                let shift = address_args
                    .get(2)
                    .and_then(|s| s.split_once('#'))
                    .and_then(|(_, s)| number(s))
                    .unwrap_or(0);
                self.sme_binary(
                    BinaryOp::Shl,
                    &self.sme_resize(&value, 64, false)?,
                    &self.sme_constant(shift as u64, 64)?,
                )?
            };
            address = self.sme_binary(BinaryOp::Add, &address, &offset)?;
        }
        let loading = spec.name.starts_with("ld");
        let source = if loading {
            None
        } else {
            Some(self.sme_slice_read(live, &slice, &index, inputs, svl)?)
        };
        let mut lanes = Vec::new();
        let memory_taint = controls.address_tainted | (slice.bits > 8 && controls.endian_tainted);
        let mut tainted = inputs.tainted | memory_taint;
        for lane in 0..svl / slice.bits {
            let active = self.sme_active(&predicate, lane, slice.bits)?;
            if !active.is_symbolized() && active.evaluate() == BigUint::from(0u32) {
                if loading {
                    lanes.push(self.sme_constant(0, slice.bits)?);
                }
                continue;
            }
            let at = self.sme_binary(
                BinaryOp::Add,
                &address,
                &self.sme_constant(u64::from(lane * (slice.bits / 8)), 64)?,
            )?;
            let at = self.mte_flat_address(&at, &controls.tcr)?;
            let mut access = MemoryAccess::new(
                at.evaluate().iter_u64_digits().next().unwrap_or(0),
                slice.bits / 8,
            )?;
            // Callback refresh must reconstruct the lane's concrete address.
            *access.displacement_mut() = Immediate::new(access.address(), 8)?;
            access.set_lea(Some(&at));
            let origin = if loading {
                Some(self.prepare_instruction_memory_ast(&mut access)?)
            } else {
                None
            };
            let (alignment_fault, _) = self.aarch64_vector_alignment_fault(&controls, &access)?;
            self.check_aarch64_vector_alignment(&alignment_fault, &active)?;
            if !self.check_aarch64_predicated_memory_access(&access, &active, !loading)? {
                if loading {
                    lanes.push(self.sme_constant(0, slice.bits)?);
                }
                continue;
            }
            if loading {
                let value =
                    self.input_prepared_memory_live(live, &access, origin.ok_or(OPERANDS)?)?;
                let value = self.aarch64_vector_memory_order(&controls, &value)?;
                tainted |= self.state()?.taint.is_memory_tainted(&access);
                lanes.push(AstContext::ite(
                    &self.ast,
                    &active,
                    &value,
                    &self.sme_constant(0, slice.bits)?,
                )?);
            } else {
                let value = self.sme_lane(source.as_ref().ok_or(OPERANDS)?, lane, slice.bits)?;
                let value = self.aarch64_vector_memory_order(&controls, &value)?;
                let mut store_taint = inputs.tainted | memory_taint;
                let value = if active.is_symbolized() {
                    let old = self.aarch64_preserved_memory_ast(&access)?;
                    store_taint |= self.state()?.taint.is_memory_tainted(&access);
                    AstContext::ite(&self.ast, &active, &value, &old)?
                } else {
                    value
                };
                let expression = self.create_memory_expression_unchecked_live(
                    live,
                    &value,
                    &access,
                    "SME slice store".into(),
                )?;
                expression.set_tainted(self.set_memory_taint(&access, store_taint)?);
            }
        }
        if loading {
            self.sme_slice_write(
                live,
                &slice,
                &index,
                &self.sme_pack(&lanes)?,
                inputs,
                svl,
                tainted,
            )?;
        }
        Ok(())
    }

    fn sme_outer_product(
        &mut self,
        live: &mut LiveInstruction<'_>,
        spec: &Sme,
        inputs: &mut Inputs,
    ) -> Result<(), String> {
        if spec.name.starts_with('f') || spec.name.starts_with("bf") {
            return self.sme_fp_outer_product(live, spec, inputs);
        }
        let svl = self.sme_vector_length()?;
        let bits = element_bits(spec.arg(0)?).ok_or(OPERANDS)?;
        let tile: u32 = spec
            .reg(0)?
            .strip_prefix("za")
            .ok_or(OPERANDS)?
            .parse()
            .map_err(|_| OPERANDS)?;
        let input_bits = element_bits(spec.arg(3)?).ok_or(OPERANDS)?;
        let group = bits / input_bits;
        let a = inputs.read(self, live, spec.reg(3)?)?;
        let b = inputs.read(self, live, spec.reg(4)?)?;
        let p = inputs.read(self, live, spec.reg(1)?)?;
        let q = inputs.read(self, live, spec.reg(2)?)?;
        let mut outputs = Vec::new();
        for row in 0..svl / bits {
            let name = format!("za_row{}", tile + row * (bits / 8));
            let old = inputs.read(self, live, &name)?;
            let mut lanes = Vec::new();
            for column in 0..svl / bits {
                let mut result = self.sme_lane(&old, column, bits)?;
                for k in 0..group {
                    let left = self.sme_lane(&a, row * group + k, input_bits)?;
                    let right = self.sme_lane(&b, column * group + k, input_bits)?;
                    let active = self.sme_binary(
                        BinaryOp::And,
                        &self.sme_resize(
                            &self.sme_active(&p, row * group + k, input_bits)?,
                            1,
                            false,
                        )?,
                        &self.sme_resize(
                            &self.sme_active(&q, column * group + k, input_bits)?,
                            1,
                            false,
                        )?,
                    )?;
                    let active = AstContext::equal(&self.ast, &active, &self.sme_constant(1, 1)?)?;
                    let next = {
                        let left_signed =
                            matches!(spec.name.as_str(), "smopa" | "smops" | "sumopa" | "sumops");
                        let right_signed =
                            matches!(spec.name.as_str(), "smopa" | "smops" | "usmopa" | "usmops");
                        let product = self.sme_binary(
                            BinaryOp::Mul,
                            &self.sme_resize(&left, bits, left_signed)?,
                            &self.sme_resize(&right, bits, right_signed)?,
                        )?;
                        self.sme_binary(
                            if spec.name.ends_with('s') {
                                BinaryOp::Sub
                            } else {
                                BinaryOp::Add
                            },
                            &result,
                            &product,
                        )?
                    };
                    result = AstContext::ite(&self.ast, &active, &next, &result)?;
                }
                lanes.push(result);
            }
            outputs.push((name, self.sme_pack(&lanes)?));
        }
        for (name, value) in outputs {
            self.sme_publish(live, &name, &value, inputs.tainted)?;
        }
        Ok(())
    }
}
