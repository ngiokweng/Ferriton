//! Live instruction and block execution through the shared symbolic/taint engines.

use super::*;
use ferriton_numeric_core::{BinaryOp, UnaryOp};

#[path = "execution_controlflow.rs"]
mod controlflow;

#[path = "execution_arm32.rs"]
mod arm32;

#[path = "execution_bitops.rs"]
mod bitops;

#[path = "execution_arithmetic.rs"]
mod arithmetic;

#[path = "execution_select.rs"]
mod select;

#[path = "execution_comparison.rs"]
mod comparison;

#[path = "execution_fields.rs"]
mod fields;

#[path = "execution_aarch64_data_memory.rs"]
mod data_memory;
#[path = "execution_memory.rs"]
mod memory;

#[path = "execution_system.rs"]
mod system;

#[path = "execution_simd.rs"]
mod simd;

#[path = "execution_simd_data.rs"]
mod simd_data;

#[path = "execution_simd_memory.rs"]
mod simd_memory;

#[path = "execution_simd_integer.rs"]
mod simd_integer;

#[path = "execution_simd_saturating.rs"]
mod simd_saturating;

#[path = "execution_simd_shift.rs"]
mod simd_shift;

#[path = "execution_aarch64_crypto.rs"]
mod crypto;

#[path = "execution_aarch64_crypto_ext.rs"]
mod crypto_ext;

#[path = "execution_aarch64_atomic.rs"]
mod atomic;

#[path = "execution_simd_bits.rs"]
mod simd_bits;

#[path = "execution_simd_immediate.rs"]
mod simd_immediate;

#[path = "execution_aarch64_fp_arithmetic.rs"]
mod fp_arithmetic;

#[path = "execution_aarch64_fp.rs"]
mod fp;

#[path = "execution_aarch64_sve.rs"]
mod sve;

#[path = "execution_aarch64_sme.rs"]
mod sme;

#[path = "execution_aarch64_flags.rs"]
mod flags;

#[path = "execution_aarch64_dot.rs"]
mod dot;

#[path = "execution_aarch64_complex.rs"]
mod complex;

#[path = "execution_aarch64_fp_long.rs"]
mod fp_long;
#[path = "execution_aarch64_ls64.rs"]
mod ls64;
#[path = "execution_aarch64_mops.rs"]
mod mops;
#[path = "execution_aarch64_vector_memory.rs"]
mod vector_memory;

/// Native faults for the currently supported execution domain.
pub type ExecutionFault = NopFault;

const OPERANDS: &str = "Context::build_semantics(): Unsupported or malformed integer operands.";
const BLOCK_BRANCH: &str =
    "IrBuilder::buildSemantics(): Do not add instructions in a block after a branch instruction.";

impl LiveInstruction<'_> {
    pub(super) fn edit_expression<T>(
        &mut self,
        operation: impl FnOnce(&mut Instruction) -> T,
    ) -> Result<T, String> {
        self.edit(operation)
            .map_err(|_| "Instruction is already borrowed during expression creation.".into())
    }
}

impl ArmContext {
    /// Decode live `instruction`, execute supported semantics and return its native fault.
    /// Errors retain completed decode, symbolic, concrete and callback changes.
    pub fn processing(
        &mut self,
        instruction: &InstructionHandle,
    ) -> Result<ExecutionFault, String> {
        let mut live = LiveInstruction::Shared(instruction);
        self.disassemble_live(LiveInstruction::Shared(instruction))?;
        self.build_execution_live(&mut live)
    }

    /// Execute prepared `instruction` without decoding, returning a fault or partial-state error.
    /// Supported ARM32/Thumb and AArch64 forms are documented in the capability checkpoints.
    pub fn build_semantics(
        &mut self,
        instruction: &InstructionHandle,
    ) -> Result<ExecutionFault, String> {
        self.build_execution_live(&mut LiveInstruction::Shared(instruction))
    }

    /// Decode all of `block` at `address` before executing it in stored order.
    /// Return the first fault/error, preserving the live block and completed state.
    pub fn processing_block(
        &mut self,
        block: &mut BasicBlock,
        address: u64,
    ) -> Result<ExecutionFault, String> {
        self.disassemble_block(block, address)?;
        self.build_semantics_block(block)
    }

    /// Execute prepared `block` in place; even an empty block checks IR configuration.
    /// A successful control-flow instruction cannot precede another stored instruction.
    pub fn build_semantics_block(
        &mut self,
        block: &mut BasicBlock,
    ) -> Result<ExecutionFault, String> {
        self.state.as_ref().ok_or(NO_IR)?;
        let count = block.size();
        for (index, value) in block.instructions_mut().iter_mut().enumerate() {
            let fault = self.build_execution_live(&mut LiveInstruction::Exclusive(value))?;
            if fault != ExecutionFault::NoFault {
                return Ok(fault);
            }
            if index + 1 < count && value.is_control_flow() {
                return Err(BLOCK_BRANCH.into());
            }
        }
        Ok(ExecutionFault::NoFault)
    }

    fn build_execution_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
    ) -> Result<ExecutionFault, String> {
        let arch = self.state.as_ref().ok_or(NO_IR)?.cpu.architecture();
        let kind = live.edit(|i| i.instruction_type())?;
        let nop = if arch == Architecture::Aarch64 {
            458
        } else {
            42
        };
        let vector = arch == Architecture::Aarch64 && simd::handles(live, kind)?;
        let structure = arch == Architecture::Aarch64 && simd_memory::handles(live, kind)?;
        let vector_bits = arch == Architecture::Aarch64 && simd_bits::handles(live, kind)?;
        let vector_immediate =
            arch == Architecture::Aarch64 && simd_immediate::handles(live, kind)?;
        let vector_sve = arch == Architecture::Aarch64 && sve::handles(live, kind)?;
        let vector_sme = arch == Architecture::Aarch64 && sme::handles(live, kind)?;
        // Capstone decodes UDF, while native ARM dispatch reports FAULT_UD after common IR.
        let undefined_arm = arch == Architecture::Arm32 && kind == 232;
        if arch == Architecture::Arm32 && !arm32::supports(kind) {
            return self.undefined_execution_live(live);
        }
        if arch == Architecture::Arm32 && kind != 0 && kind != nop && !undefined_arm {
            self.validate_arm32_operands(live, kind)?;
            self.pre_execution_ir(live)?;
            self.arm32_execution(live, kind)?;
            self.post_execution_ir(live)?;
            return Ok(ExecutionFault::NoFault);
        }
        if kind != 0 && kind != nop && !undefined_arm {
            if arch != Architecture::Aarch64
                || !(vector
                    || vector_sve
                    || vector_sme
                    || structure
                    || vector_bits
                    || vector_immediate
                    || fp::supports(kind)
                    || flags::supports(kind)
                    || dot::name(kind).is_some()
                    || complex::name(kind).is_some()
                    || fp_long::name(kind).is_some()
                    || simd_data::supports(kind)
                    || simd_integer::supports(kind)
                    || simd_saturating::supports(kind)
                    || simd_shift::supports(kind)
                    || crypto::supports(kind)
                    || crypto_ext::supports(kind)
                    || atomic::supports(kind)
                    || ls64::supports(kind)
                    || mops::supports(kind)
                    || bitops::supports(kind)
                    || arithmetic::supports(kind)
                    || select::supports(kind)
                    || comparison::supports(kind)
                    || fields::supports(kind)
                    || memory::supports(kind)
                    || system::supports(kind)
                    || matches!(
                        kind,
                        6 | 16
                            | 21
                            | 22
                            | 27
                            | 34
                            | 35
                            | 50
                            | 179
                            | 206
                            | 207
                            | 208
                            | 214
                            | 241
                            | 361
                            | 375
                            | 381
                            | 383
                            | 471
                            | 473
                            | 482
                            | 490
                    ))
            {
                return self.undefined_execution_live(live);
            }
            if vector_sme {
                self.validate_aarch64_sme_operands(live, kind)?;
            } else if vector_sve {
                self.validate_aarch64_sve_operands(live, kind)?;
            } else if flags::supports(kind) {
                self.validate_aarch64_flags_operands(live, kind)?;
            } else if fp_long::name(kind).is_some() {
                self.validate_aarch64_fp_long_operands(live, kind)?;
            } else if complex::name(kind).is_some() {
                self.validate_aarch64_complex_operands(live, kind)?;
            } else if dot::name(kind).is_some() {
                self.validate_aarch64_dot_operands(live, kind)?;
            } else if fp::supports(kind) {
                self.validate_aarch64_fp_operands(live, kind)?;
            } else if vector_immediate {
                self.validate_simd_immediate_operands(live)?;
            } else if vector_bits {
                self.validate_simd_bits_operands(live, kind)?;
            } else if structure {
                self.validate_structure_memory_operands(live, kind)?;
            } else if simd_data::supports(kind) {
                self.validate_simd_data_operands(live, kind)?;
            } else if simd_integer::supports(kind) {
                self.validate_simd_integer_operands(live, kind)?;
            } else if simd_saturating::supports(kind) {
                self.validate_simd_saturating_operands(live, kind)?;
            } else if simd_shift::supports(kind) {
                self.validate_simd_shift_operands(live, kind)?;
            } else if crypto_ext::supports(kind) {
                self.validate_aarch64_crypto_ext_operands(live, kind)?;
            } else if crypto::supports(kind) {
                self.validate_aarch64_crypto_operands(live, kind)?;
            } else if atomic::supports(kind) {
                self.validate_aarch64_atomic_operands(live, kind)?;
            } else if ls64::supports(kind) {
                self.validate_aarch64_ls64_operands(live, kind)?;
            } else if mops::supports(kind) {
                self.validate_aarch64_mops_operands(live)?;
            } else if vector {
                self.validate_simd_operands(live, kind)?;
            } else if bitops::supports(kind) {
                self.validate_bitops_operands(live, kind)?;
            } else if arithmetic::supports(kind) {
                self.validate_arithmetic_operands(live, kind)?;
            } else if select::supports(kind) {
                self.validate_select_operands(live, kind)?;
            } else if comparison::supports(kind) {
                self.validate_comparison_operands(live)?;
            } else if fields::supports(kind) {
                self.validate_field_operands(live, kind)?;
            } else if memory::supports(kind) {
                self.validate_memory_operands(live, kind)?;
            } else if system::supports(kind) {
                self.validate_system_operands(live, kind)?;
            } else {
                self.validate_integer_operands(live, kind)?;
            }
        }
        if vector_sve || vector_sme {
            // Predicated vector addresses are constructed per active lane by SVE.
            self.pre_ir_init_live(live)?;
        } else {
            self.pre_execution_ir(live)?;
        }
        // The native ISA owns this latch; a nested callback execution can replace it.
        // Pre-IR callbacks run before the outer instruction resets the latch.
        self.state_mut()?.aarch64_fault = ExecutionFault::NoFault;
        self.state_mut()?.aarch64_data_abort = None;
        if kind == 0 || undefined_arm {
            self.state_mut()?.aarch64_fault = ExecutionFault::UndefinedInstruction;
            self.post_execution_ir(live)?;
            return Ok(ExecutionFault::UndefinedInstruction);
        }
        if kind == nop {
            self.execution_pc(live)?;
            self.post_execution_ir(live)?;
            return Ok(ExecutionFault::NoFault);
        }
        let mut advance = true;
        let executed = (|| -> Result<(), String> {
            if vector_sme {
                self.aarch64_sme_live(live, kind)?;
            } else if vector_sve {
                self.aarch64_sve_live(live, kind)?;
            } else if flags::supports(kind) {
                self.aarch64_flags_live(live, kind)?;
            } else if fp_long::name(kind).is_some() {
                self.aarch64_fp_long_live(live, kind)?;
            } else if complex::name(kind).is_some() {
                self.aarch64_complex_live(live, kind)?;
            } else if dot::name(kind).is_some() {
                self.aarch64_dot_live(live, kind)?;
            } else if fp::supports(kind) {
                self.aarch64_fp_live(live, kind)?;
            } else if vector_immediate {
                self.simd_immediate_live(live, kind)?;
            } else if vector_bits {
                self.simd_bits_live(live, kind)?;
            } else if structure {
                self.structure_memory_live(live, kind)?;
            } else if simd_data::supports(kind) {
                self.simd_data_live(live, kind)?;
            } else if simd_integer::supports(kind) {
                self.simd_integer_live(live, kind)?;
            } else if simd_saturating::supports(kind) {
                self.simd_saturating_live(live, kind)?;
            } else if simd_shift::supports(kind) {
                self.simd_shift_live(live, kind)?;
            } else if crypto_ext::supports(kind) {
                self.aarch64_crypto_ext_live(live, kind)?;
            } else if crypto::supports(kind) {
                self.aarch64_crypto_live(live, kind)?;
            } else if atomic::supports(kind) {
                self.aarch64_atomic_live(live, kind)?;
            } else if ls64::supports(kind) {
                self.aarch64_ls64_live(live, kind)?;
            } else if mops::supports(kind) {
                self.aarch64_mops_live(live, kind)?;
            } else if vector {
                advance = self.simd_live(live, kind)?;
            } else if kind != nop {
                match kind {
                    kind if bitops::supports(kind) => self.bitops_live(live, kind)?,
                    kind if arithmetic::supports(kind) => {
                        self.extended_arithmetic_live(live, kind)?
                    }
                    kind if select::supports(kind) => self.select_live(live, kind)?,
                    kind if comparison::supports(kind) => self.comparison_live(live, kind)?,
                    kind if fields::supports(kind) => self.fields_live(live, kind)?,
                    kind if memory::supports(kind) => self.memory_live(live, kind)?,
                    kind if system::supports(kind) => self.system_live(live, kind)?,
                    6 | 375 | 471 | 482 | 214 | 490 => self.arithmetic_live(live, kind)?,
                    16 | 21 | 22 | 27 | 34 | 35 | 241 | 381 | 383 => {
                        self.controlflow_live(live, kind)?;
                    }
                    473 => self.test_live(live)?,
                    _ => self.move_live(live, kind)?,
                }
            }
            Ok(())
        })();
        if let Err(error) = executed {
            if error != crate::aarch64_memory_faults::DATA_ABORT_UNWIND
                && error != crate::aarch64_memory_faults::ALIGNMENT_FAULT_UNWIND
            {
                return Err(error);
            }
            advance = false;
        }
        if advance
            && !matches!(
                self.state()?.aarch64_fault,
                ExecutionFault::AlignmentFault
                    | ExecutionFault::MopsException
                    | ExecutionFault::UndefinedInstruction
                    | ExecutionFault::DataAbort
            )
            && !matches!(kind, 16 | 21 | 22 | 27 | 34 | 35 | 241 | 381 | 383)
            && !system::branches(kind)
        {
            self.execution_pc(live)?;
        }
        let fault = self.state()?.aarch64_fault;
        self.post_execution_ir(live)?;
        Ok(fault)
    }

    fn undefined_execution_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
    ) -> Result<ExecutionFault, String> {
        // Native dispatch faults after LEA initialization and stale-effect cleanup.
        // Unsupported decoded instructions must not look like a missing Rust handler.
        self.pre_execution_ir(live)?;
        self.state_mut()?.aarch64_fault = ExecutionFault::UndefinedInstruction;
        self.post_execution_ir(live)?;
        Ok(ExecutionFault::UndefinedInstruction)
    }

    fn validate_integer_operands(
        &self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let valid = live.edit(|i| {
            let ops = i.operands();
            if ops.iter().any(|o| {
                o.bit_size() == 0
                    || o.bit_size() > 64
                    || (o.kind() == OperandType::Register && {
                        let name = o.register().get_name();
                        !(name.starts_with('x')
                            || name.starts_with('w')
                            || name == "sp"
                            || name == "wsp")
                    })
            }) {
                return false;
            }
            let reg = |n: usize| {
                ops.get(n)
                    .is_some_and(|o| o.kind() == OperandType::Register)
            };
            let imm = |n: usize| {
                ops.get(n)
                    .is_some_and(|o| o.kind() == OperandType::Immediate)
            };
            let mem = |n: usize| ops.get(n).is_some_and(|o| o.kind() == OperandType::Memory);
            match kind {
                6 | 375 => ops.len() == 3 && reg(0) && reg(1) && (reg(2) || imm(2)),
                471 | 482 => ops.len() == 2 && reg(0) && (reg(1) || imm(1)),
                16 | 21 => ops.len() == 1 && imm(0),
                22 | 27 => ops.len() == 1 && reg(0) && ops[0].bit_size() == 64,
                241 => ops.is_empty() || (ops.len() == 1 && reg(0) && ops[0].bit_size() == 64),
                34 | 35 => ops.len() == 2 && reg(0) && imm(1),
                381 | 383 => {
                    ops.len() == 3
                        && reg(0)
                        && imm(1)
                        && imm(2)
                        && ops[1].immediate().get_value() < u64::from(ops[0].bit_size())
                }
                473 => ops.len() == 2 && reg(0) && (reg(1) || imm(1)),
                214 | 490 => ops.len() == 2 && reg(0) && reg(1),
                179 => {
                    (ops.len() == 2 || (ops.len() == 3 && imm(2))) && reg(0) && (mem(1) || imm(1))
                }
                361 => (ops.len() == 2 || (ops.len() == 3 && imm(2))) && reg(0) && mem(1),
                50 => ops.len() == 2 && reg(0) && (reg(1) || imm(1)),
                _ => ops.len() == 2 && reg(0) && imm(1),
            }
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    pub(super) fn pre_execution_ir(
        &mut self,
        live: &mut LiveInstruction<'_>,
    ) -> Result<(), String> {
        let count = live.edit(|i| i.operands().len())?;
        for index in 0..count {
            let memory = live.edit(|i| {
                i.operands().get(index).and_then(|operand| {
                    (operand.kind() == OperandType::Memory).then(|| operand.memory().clone())
                })
            })?;
            if let Some(mut memory) = memory {
                self.init_lea_ast_engine(&mut memory, true)?;
                live.edit(|i| {
                    let operand = i.operands_mut().get_mut(index).ok_or(NOP_BORROW)?;
                    operand.memory_mut().set_lea(memory.lea().as_ref());
                    operand.memory_mut().set_address(memory.address());
                    Ok::<_, String>(())
                })??;
            }
        }
        self.pre_ir_init_live(live)
    }

    pub(super) fn pre_ir_init_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
    ) -> Result<(), String> {
        let zero = live.edit(|i| {
            i.expressions_mut().clear();
            clear_instruction_effects(i);
            i.address() == 0
        })?;
        if zero {
            let pc = self.register("pc")?;
            let address = self.read_register(&pc, true)?;
            live.edit(|i| i.set_address(address.iter_u64_digits().next().unwrap_or(0)))?;
        }
        Ok(())
    }

    pub(super) fn post_execution_ir(
        &mut self,
        live: &mut LiveInstruction<'_>,
    ) -> Result<(), String> {
        live.edit(|value| {
            value.recompute_taint();
            let symbolized = self.is_mode_enabled(Mode::OnlyOnSymbolized);
            if symbolized || (self.is_mode_enabled(Mode::OnlyOnTainted) && !value.is_tainted()) {
                for operand in value.operands_mut() {
                    if operand.kind() == OperandType::Memory {
                        let memory = operand.memory_mut();
                        if !symbolized || memory.lea().is_some_and(|node| !node.is_symbolized()) {
                            memory.set_lea(None);
                        }
                    }
                }
                if symbolized {
                    let keep =
                        |node: Option<&NodeHandle>| node.is_some_and(NodeHandle::is_symbolized);
                    value.loads_mut().retain_nodes(keep);
                    value.stores_mut().retain_nodes(keep);
                    value.reads_mut().retain_nodes(keep);
                    value.writes_mut().retain_nodes(keep);
                    value.immediates_mut().retain_nodes(keep);
                } else {
                    clear_instruction_effects(value);
                }
                for expression in value.expressions() {
                    if !symbolized || !expression.is_symbolized() {
                        self.remove_symbolic_expression(expression)?;
                    }
                }
                value
                    .expressions_mut()
                    .retain(|e| symbolized && e.is_symbolized());
            }
            Ok::<_, String>(())
        })??;
        self.ast.borrow_mut().garbage();
        Ok(())
    }

    pub(super) fn execution_pc(&mut self, live: &mut LiveInstruction<'_>) -> Result<(), String> {
        let pc = self.register("pc")?;
        let next = live.edit(|i| i.next_address())?;
        let node = AstContext::bitvector(&self.ast, next.into(), pc.get_bit_size())?;
        let expression =
            self.create_register_expression_live(live, &node, &pc, "Program Counter".into())?;
        expression.set_tainted(self.set_register_taint(&pc, false)?);
        Ok(())
    }

    fn operand_live(
        live: &mut LiveInstruction<'_>,
        index: usize,
    ) -> Result<OperandWrapper, String> {
        live.edit(|i| {
            i.operands()
                .get(index)
                .cloned()
                .ok_or_else(|| OPERANDS.to_string())
        })?
    }

    fn input_at(
        &mut self,
        live: &mut LiveInstruction<'_>,
        index: usize,
    ) -> Result<NodeHandle, String> {
        let mut operand = Self::operand_live(live, index)?;
        let result = self.input_live(live, &mut operand);
        // Memory callbacks may publish an address/LEA before a later input read fails.
        if operand.kind() == OperandType::Memory {
            live.edit(|i| {
                let slot = i.operands_mut().get_mut(index).ok_or(OPERANDS)?;
                *slot = operand;
                Ok::<_, String>(())
            })??;
        }
        result
    }

    /// Read an implicit configuration dependency, returning its AST and taint.
    /// Flat defaults never observe callbacks, symbolic state or live register taint.
    fn aarch64_configuration_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        name: &str,
    ) -> Result<(NodeHandle, bool), String> {
        let register = self.register(name)?;
        if self.aarch64_memory_model == Aarch64MemoryModel::Flat {
            // Size registers reset to BS=4; zero would be an invalid block size here.
            let value = if matches!(name, "dczid_el0" | "gmid_el1") {
                4u64
            } else {
                0
            };
            return Ok((
                AstContext::bitvector(&self.ast, value.into(), register.get_bit_size())?,
                false,
            ));
        }
        let node = self.input_live(live, &mut OperandWrapper::from_register(&register))?;
        Ok((node, self.state()?.taint.is_register_tainted(&register)))
    }

    fn input_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        operand: &mut OperandWrapper,
    ) -> Result<NodeHandle, String> {
        if operand.kind() == OperandType::Memory {
            let origin = self.prepare_memory_ast(operand.memory_mut())?;
            self.check_aarch64_memory_access(operand.memory(), false)?;
            return self.input_prepared_memory_live(live, operand.memory(), origin);
        }
        let node = self.operand_ast(operand)?;
        self.record_input_live(live, operand, node)
    }

    fn input_synthetic_memory_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        memory: &mut MemoryAccess,
    ) -> Result<NodeHandle, String> {
        let origin = self.prepare_instruction_memory_ast(memory)?;
        self.check_aarch64_memory_access(memory, false)?;
        self.input_prepared_memory_live(live, memory, origin)
    }

    // Preparing the operand runs callbacks exactly once before the fault test.
    // First/non-faulting loads can then suppress a hardware response without
    // suppressing an API error or reading bytes from the inaccessible location.
    fn input_prepared_memory_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        memory: &MemoryAccess,
        origin: (u64, u32),
    ) -> Result<NodeHandle, String> {
        let node = self.prepared_memory_ast(memory, origin)?;
        self.record_input_live(live, &OperandWrapper::from_memory(memory), node)
    }

    fn record_input_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        operand: &OperandWrapper,
        node: NodeHandle,
    ) -> Result<NodeHandle, String> {
        match operand.kind() {
            OperandType::Register => {
                live.edit(|i| i.reads_mut().insert(operand.register(), Some(&node)))?
            }
            OperandType::Immediate => {
                live.edit(|i| i.immediates_mut().insert(operand.immediate(), Some(&node)))?
            }
            OperandType::Memory => {
                let memory = operand.memory();
                live.edit(|i| i.loads_mut().insert(memory, Some(&node)))?;
                for register in [memory.segment(), memory.base(), memory.index()] {
                    if self.state()?.cpu.get_register(register.get_id()).is_ok() {
                        let input = self.register_ast(register)?;
                        live.edit(|i| i.reads_mut().insert(register, Some(&input)))?;
                    }
                }
            }
        }
        Ok(node)
    }

    fn expression_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        node: &NodeHandle,
        dst: &OperandWrapper,
        comment: &str,
    ) -> Result<ExpressionHandle, String> {
        match dst.kind() {
            OperandType::Register => {
                self.create_register_expression_live(live, node, dst.register(), comment.into())
            }
            OperandType::Memory => {
                self.create_memory_expression_live(live, node, dst.memory(), comment.into())
            }
            OperandType::Immediate => {
                Err("SymbolicEngine::createSymbolicExpression(): Invalid operand.".into())
            }
        }
    }

    fn transfer_taint(
        &mut self,
        dst: &OperandWrapper,
        src: &OperandWrapper,
        union: bool,
    ) -> Result<bool, String> {
        let state = self.state_mut()?;
        if union {
            state.taint.taint_union(&state.symbolic, dst, src)
        } else {
            state.taint.taint_assignment(&state.symbolic, dst, src)
        }
    }

    fn move_live(&mut self, live: &mut LiveInstruction<'_>, kind: u32) -> Result<(), String> {
        let dst = Self::operand_live(live, 0)?;
        let properties = dst.register().properties();
        let insert =
            kind == 50 && properties.get_vector_index() != -1 && properties.get_vas_size() != 0;
        let old = if kind == 206 {
            Some(self.input_at(live, 0)?)
        } else {
            None
        };
        let mut src_node = self.input_at(live, 1)?;
        let src = Self::operand_live(live, 1)?;
        if insert {
            // Read the parent after the source so overlapping lanes and callback effects
            // retain the native read order and dependencies on every untouched element.
            let parent = self.parent_register(dst.register())?;
            let previous = self.register_ast(&parent)?;
            live.edit(|i| i.reads_mut().insert(&parent, Some(&previous)))?;
            let size = properties.get_vas_size().wrapping_mul(8);
            let low = (properties.get_vector_index() as u32).wrapping_mul(size);
            let high = low.wrapping_add(size).wrapping_sub(1);
            src_node = AstContext::extract(&self.ast, size.wrapping_sub(1), 0, &src_node)?;
            if low != 0 {
                let tail = AstContext::extract(&self.ast, low.wrapping_sub(1), 0, &previous)?;
                src_node = AstContext::concat_many(&self.ast, &[src_node, tail])?;
            }
            if high.wrapping_add(1) < parent.get_bit_size() {
                let head = AstContext::extract(
                    &self.ast,
                    parent.get_bit_size() - 1,
                    high.wrapping_add(1),
                    &previous,
                )?;
                src_node = AstContext::concat_many(&self.ast, &[head, src_node])?;
            }
        }
        let (node, comment) = match kind {
            206 => {
                let old = old.as_ref().ok_or(OPERANDS)?;
                let pos = src.immediate().properties().get_shift_immediate();
                let high = dst.bit_size() - 1;
                let mut parts = Vec::new();
                match pos {
                    0 => {
                        parts.push(AstContext::extract(&self.ast, high, 16, old)?);
                        parts.push(AstContext::extract(&self.ast, 15, 0, &src_node)?);
                    }
                    16 => {
                        if dst.bit_size() == 64 {
                            parts.push(AstContext::extract(&self.ast, high, 32, old)?);
                        }
                        parts.push(AstContext::extract(&self.ast, 31, 16, &src_node)?);
                        parts.push(AstContext::extract(&self.ast, 15, 0, old)?);
                    }
                    32 => {
                        parts.push(AstContext::extract(&self.ast, high, 48, old)?);
                        parts.push(AstContext::extract(&self.ast, 47, 32, &src_node)?);
                        parts.push(AstContext::extract(&self.ast, 31, 0, old)?);
                    }
                    48 => {
                        parts.push(AstContext::extract(&self.ast, 63, 48, &src_node)?);
                        parts.push(AstContext::extract(&self.ast, 47, 0, old)?);
                    }
                    _ => {
                        return Err(
                            "AArch64Semantics::movk_s(): Invalid pos (hw field) encoding.".into(),
                        );
                    }
                }
                (
                    AstContext::concat_many(&self.ast, &parts)?,
                    "MOVK operation",
                )
            }
            207 => (
                AstContext::unary(&self.ast, UnaryOp::Not, &src_node)?,
                "MOVN operation",
            ),
            208 => (src_node, "MOVZ operation"),
            _ => {
                let node = if src_node.bitvector_size() > dst.bit_size() {
                    AstContext::extract(&self.ast, dst.bit_size() - 1, 0, &src_node)?
                } else {
                    src_node
                };
                (node, "MOV operation")
            }
        };
        let expression = self.expression_live(live, &node, &dst, comment)?;
        expression.set_tainted(self.transfer_taint(&dst, &src, kind == 206 || insert)?);
        Ok(())
    }

    fn arithmetic_live(&mut self, live: &mut LiveInstruction<'_>, kind: u32) -> Result<(), String> {
        let compare = matches!(kind, 471 | 482);
        let negate = matches!(kind, 214 | 490);
        let sub = matches!(kind, 375 | 482 | 214 | 490);
        let dst = Self::operand_live(live, 0)?;
        let (a, b, first, second) = if negate {
            let zero = AstContext::bitvector(&self.ast, 0u32.into(), dst.bit_size())?;
            (
                zero,
                self.input_at(live, 1)?,
                None,
                Self::operand_live(live, 1)?,
            )
        } else {
            let index = usize::from(!compare);
            let a = self.input_at(live, index)?;
            let b = self.input_at(live, index + 1)?;
            (
                a,
                b,
                Some(Self::operand_live(live, index)?),
                Self::operand_live(live, index + 1)?,
            )
        };
        let node = AstContext::binary(
            &self.ast,
            if sub { BinaryOp::Sub } else { BinaryOp::Add },
            &a,
            &b,
        )?;
        let comment = match kind {
            471 => "CMN operation",
            482 => "CMP operation",
            214 | 490 => "NEG(S) operation",
            375 => "SUB(S) operation",
            _ => "ADD(S) operation",
        };
        let expression = if compare {
            self.create_volatile_expression_live(live, Some(&node), comment.into())?
        } else {
            self.expression_live(live, &node, &dst, comment)?
        };
        if compare {
            expression.set_tainted(
                self.state()?.taint.is_tainted(&dst) || self.state()?.taint.is_tainted(&second),
            );
        } else if negate {
            expression.set_tainted(self.transfer_taint(&dst, &second, false)?);
        } else {
            let taint = self
                .state()?
                .taint
                .is_tainted(first.as_ref().ok_or(OPERANDS)?)
                || self.state()?.taint.is_tainted(&second);
            expression.set_tainted(self.state_mut()?.taint.set_taint(&dst, taint));
        }
        if compare || live.edit(|i| i.is_update_flag())? {
            self.arithmetic_flags(live, &expression, &dst, &a, &b, sub)?;
        }
        Ok(())
    }

    fn arithmetic_flags(
        &mut self,
        live: &mut LiveInstruction<'_>,
        parent: &ExpressionHandle,
        dst: &OperandWrapper,
        a: &NodeHandle,
        b: &NodeHandle,
        sub: bool,
    ) -> Result<(), String> {
        let width = dst.bit_size();
        let result = || {
            AstContext::extract(
                &self.ast,
                dst.high(),
                dst.low(),
                &AstContext::reference(&self.ast, parent.clone())?,
            )
        };
        let binary = |op, a: &NodeHandle, b: &NodeHandle| AstContext::binary(&self.ast, op, a, b);
        let msb = |n: &NodeHandle| AstContext::extract(&self.ast, width - 1, width - 1, n);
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
        self.flag_live(live, parent, "c", "Carry flag", &carry)?;
        let negative = AstContext::extract(
            &self.ast,
            dst.high(),
            dst.high(),
            &AstContext::reference(&self.ast, parent.clone())?,
        )?;
        self.flag_live(live, parent, "n", "Negative flag", &negative)?;
        // Rebuild each flag from the live parent after preceding callbacks complete.
        let r = AstContext::extract(
            &self.ast,
            dst.high(),
            dst.low(),
            &AstContext::reference(&self.ast, parent.clone())?,
        )?;
        let sign_b = if sub {
            b.clone()
        } else {
            AstContext::unary(&self.ast, UnaryOp::Not, b)?
        };
        let left = AstContext::binary(&self.ast, BinaryOp::Xor, a, &sign_b)?;
        let right = AstContext::binary(&self.ast, BinaryOp::Xor, a, &r)?;
        let overflow = AstContext::extract(
            &self.ast,
            width - 1,
            width - 1,
            &AstContext::binary(&self.ast, BinaryOp::And, &left, &right)?,
        )?;
        self.flag_live(live, parent, "v", "Overflow flag", &overflow)?;
        let r = AstContext::extract(
            &self.ast,
            dst.high(),
            dst.low(),
            &AstContext::reference(&self.ast, parent.clone())?,
        )?;
        let zero = AstContext::ite(
            &self.ast,
            &AstContext::equal(
                &self.ast,
                &r,
                &AstContext::bitvector(&self.ast, 0u32.into(), width)?,
            )?,
            &AstContext::bitvector(&self.ast, 1u32.into(), 1)?,
            &AstContext::bitvector(&self.ast, 0u32.into(), 1)?,
        )?;
        self.flag_live(live, parent, "z", "Zero flag", &zero)
    }

    fn flag_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        parent: &ExpressionHandle,
        name: &str,
        comment: &str,
        node: &NodeHandle,
    ) -> Result<(), String> {
        let register = self.register(name)?;
        let expression =
            self.create_register_expression_live(live, node, &register, comment.into())?;
        expression.set_tainted(self.set_register_taint(&register, parent.is_tainted())?);
        Ok(())
    }
}

impl CallbackContext<'_> {
    /// Decode and execute live `instruction` using this callback's actual Context.
    pub fn processing(
        &mut self,
        instruction: &InstructionHandle,
    ) -> Result<ExecutionFault, String> {
        self.owner.processing(instruction)
    }
    /// Execute prepared `instruction`, retaining the owner's partial effects on error.
    pub fn build_semantics(
        &mut self,
        instruction: &InstructionHandle,
    ) -> Result<ExecutionFault, String> {
        self.owner.build_semantics(instruction)
    }
    /// Decode all of live `block` at `address`, then execute it on the actual owner.
    pub fn processing_block(
        &mut self,
        block: &mut BasicBlock,
        address: u64,
    ) -> Result<ExecutionFault, String> {
        self.owner.processing_block(block, address)
    }
    /// Execute prepared `block` in place with the owner's native fault/error ordering.
    pub fn build_semantics_block(
        &mut self,
        block: &mut BasicBlock,
    ) -> Result<ExecutionFault, String> {
        self.owner.build_semantics_block(block)
    }
}
