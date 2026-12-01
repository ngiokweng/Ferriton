//! AArch64 LSE atomics in the context's sequential memory model.
//!
//! Acquire/release variants share values in this single-threaded model. Conditional
//! exchanges retain an ITE in memory so changing a symbolic comparison can change
//! whether the replacement value is stored.

use super::*;
use ferriton_aarch64_core::aarch64_instruction_by_capstone_id;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Operation {
    Cas,
    CasPair,
    Swap,
    Add,
    Clear,
    Xor,
    Set,
    SignedMax,
    SignedMin,
    UnsignedMax,
    UnsignedMin,
}

#[derive(Clone, Copy)]
struct Atomic {
    operation: Operation,
    name: &'static str,
    bytes: Option<u32>,
    store_alias: bool,
}

fn specification(kind: u32) -> Option<Atomic> {
    let raw = kind.checked_sub(0x10000)?;
    let name = aarch64_instruction_by_capstone_id(raw)?.mnemonic;
    let (operation, prefix) = if name.starts_with("casp") {
        (Operation::CasPair, "casp")
    } else if name.starts_with("cas") {
        (Operation::Cas, "cas")
    } else if name.starts_with("swp") {
        (Operation::Swap, "swp")
    } else {
        let (base, store) = name
            .strip_prefix("ld")
            .map(|s| (s, false))
            .or_else(|| name.strip_prefix("st").map(|s| (s, true)))?;
        let operation = if base.starts_with("add") {
            Operation::Add
        } else if base.starts_with("clr") {
            Operation::Clear
        } else if base.starts_with("eor") {
            Operation::Xor
        } else if base.starts_with("set") {
            Operation::Set
        } else if base.starts_with("smax") {
            Operation::SignedMax
        } else if base.starts_with("smin") {
            Operation::SignedMin
        } else if base.starts_with("umax") {
            Operation::UnsignedMax
        } else if base.starts_with("umin") {
            Operation::UnsignedMin
        } else {
            return None;
        };
        return Some(Atomic {
            operation,
            name,
            bytes: access_size(name),
            store_alias: store,
        });
    };
    let suffix = name.strip_prefix(prefix)?;
    let suffix = suffix.strip_suffix(['b', 'h']).unwrap_or(suffix);
    if !matches!(suffix, "" | "a" | "al" | "l") {
        return None;
    }
    Some(Atomic {
        operation,
        name,
        bytes: access_size(name),
        store_alias: false,
    })
}

fn access_size(name: &str) -> Option<u32> {
    if name.ends_with('b') {
        Some(1)
    } else if name.ends_with('h') {
        Some(2)
    } else {
        None
    }
}

/// Whether `kind` is one of the decoder's supported LSE atomic identities.
pub(super) fn supports(kind: u32) -> bool {
    specification(kind).is_some()
}

impl ArmContext {
    /// Validate scalar LSE operands before common execution clears instruction effects.
    pub(super) fn validate_aarch64_atomic_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let spec = specification(kind).ok_or(OPERANDS)?;
        let valid = live.edit(|instruction| {
            let ops = instruction.operands();
            let count = if spec.operation == Operation::CasPair {
                5
            } else if spec.store_alias {
                2
            } else {
                3
            };
            if ops.len() != count || ops[count - 1].kind() != OperandType::Memory {
                return false;
            }
            let width = ops[0].bit_size();
            matches!(width, 32 | 64)
                && (spec.bytes.is_none() || width == 32)
                && ops[..count - 1].iter().all(|op| {
                    let register = op.register();
                    op.kind() == OperandType::Register
                        && op.bit_size() == width
                        && (register.get_name().starts_with('w')
                            || register.get_name().starts_with('x'))
                        && register.properties().get_vas_type() == 0
                        && register.properties().get_vector_index() == -1
                })
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    /// Apply one atomic read/modify/write, then publish the old value to result registers.
    pub(super) fn aarch64_atomic_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let spec = specification(kind).ok_or(OPERANDS)?;
        let pair = spec.operation == Operation::CasPair;
        let memory_index = if pair {
            4
        } else if spec.store_alias {
            1
        } else {
            2
        };
        let element_bits = spec
            .bytes
            .map(|bytes| bytes * 8)
            .unwrap_or(Self::operand_live(live, 0)?.bit_size());
        let width = element_bits * if pair { 2 } else { 1 };
        live.edit(|instruction| {
            instruction
                .operands_mut()
                .get_mut(memory_index)
                .ok_or(OPERANDS)?
                .memory_mut()
                .range_mut()
                .set_bits(width - 1, 0)
        })??;

        let source_count = if pair {
            4
        } else if spec.operation == Operation::Cas {
            2
        } else {
            1
        };
        let mut inputs = Vec::with_capacity(source_count);
        let mut taints = Vec::with_capacity(source_count);
        for index in 0..source_count {
            let node = self.input_at(live, index)?;
            inputs.push(AstContext::extract(&self.ast, element_bits - 1, 0, &node)?);
            let source = Self::operand_live(live, index)?;
            taints.push(source.register().is_mutable() && self.state()?.taint.is_tainted(&source));
        }
        let controls = self.aarch64_vector_memory_controls(live)?;
        let memory = Self::operand_live(live, memory_index)?;
        self.aarch64_data_sp_alignment(live, &controls, memory.memory())?;
        let (original, _, tag_tainted) = self.input_aarch64_data_memory_at(
            live,
            memory_index,
            &controls,
            element_bits / 8,
            data_memory::Access::Atomic,
        )?;
        let original = self.aarch64_data_order(&controls, &original, element_bits)?;
        let memory = Self::operand_live(live, memory_index)?;
        let control_taint =
            self.aarch64_data_control_taint(&controls, element_bits / 8) | tag_tainted;
        let memory_tainted = self.state()?.taint.is_tainted(&memory) | control_taint;
        let replacement = match spec.operation {
            Operation::Cas | Operation::CasPair => {
                let (expected, desired) = if pair {
                    (
                        AstContext::concat_many(
                            &self.ast,
                            &[inputs[1].clone(), inputs[0].clone()],
                        )?,
                        AstContext::concat_many(
                            &self.ast,
                            &[inputs[3].clone(), inputs[2].clone()],
                        )?,
                    )
                } else {
                    (inputs[0].clone(), inputs[1].clone())
                };
                AstContext::ite(
                    &self.ast,
                    &AstContext::equal(&self.ast, &original, &expected)?,
                    &desired,
                    &original,
                )?
            }
            Operation::Swap => inputs[0].clone(),
            Operation::Add => AstContext::binary(&self.ast, BinaryOp::Add, &original, &inputs[0])?,
            Operation::Clear => AstContext::binary(
                &self.ast,
                BinaryOp::And,
                &original,
                &AstContext::unary(&self.ast, UnaryOp::Not, &inputs[0])?,
            )?,
            Operation::Xor => AstContext::binary(&self.ast, BinaryOp::Xor, &original, &inputs[0])?,
            Operation::Set => AstContext::binary(&self.ast, BinaryOp::Or, &original, &inputs[0])?,
            Operation::SignedMax
            | Operation::SignedMin
            | Operation::UnsignedMax
            | Operation::UnsignedMin => {
                let greater =
                    if matches!(spec.operation, Operation::SignedMax | Operation::SignedMin) {
                        AstContext::bvsgt(&self.ast, &original, &inputs[0])?
                    } else {
                        AstContext::bvugt(&self.ast, &original, &inputs[0])?
                    };
                let maximum = matches!(
                    spec.operation,
                    Operation::SignedMax | Operation::UnsignedMax
                );
                AstContext::ite(
                    &self.ast,
                    &greater,
                    if maximum { &original } else { &inputs[0] },
                    if maximum { &inputs[0] } else { &original },
                )?
            }
        };
        let tainted = taints.into_iter().any(|tainted| tainted)
            || (spec.operation != Operation::Swap && memory_tainted)
            || control_taint;
        let replacement = self.aarch64_data_order(&controls, &replacement, element_bits)?;
        let name = spec.name.to_ascii_uppercase();
        let expression = self.expression_live(
            live,
            &replacement,
            &memory,
            &format!("{name} operation - atomic STORE"),
        )?;
        expression.set_tainted(self.state_mut()?.taint.set_taint(&memory, tainted));

        // Every source and address is captured before writes, including when the
        // destination aliases a source or the address register.
        if !spec.store_alias {
            let first_destination = if matches!(spec.operation, Operation::Cas | Operation::CasPair)
            {
                0
            } else {
                1
            };
            for index in 0..if pair { 2 } else { 1 } {
                let destination = Self::operand_live(live, first_destination + index)?;
                if !destination.register().is_mutable() {
                    continue;
                }
                let slice = AstContext::extract(
                    &self.ast,
                    (index as u32 + 1) * element_bits - 1,
                    index as u32 * element_bits,
                    &original,
                )?;
                let node = AstContext::zx(
                    &self.ast,
                    destination
                        .bit_size()
                        .checked_sub(element_bits)
                        .ok_or(OPERANDS)?,
                    &slice,
                )?;
                let expression = self.expression_live(
                    live,
                    &node,
                    &destination,
                    &format!("{name} operation - original memory value"),
                )?;
                expression
                    .set_tainted(self.set_register_taint(destination.register(), memory_tainted)?);
            }
        }
        Ok(())
    }
}
