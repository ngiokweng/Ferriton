//! ARM Context lifecycle, concrete access and direct solver-free AST simplification.
#![forbid(unsafe_code)]

mod aarch64_memory_model;
mod architecture_info;
mod concolic;
mod concrete_state;
mod cpu;
mod dot;
mod execution;
mod explicit_callbacks;
mod ir_builder;
mod llvm;
mod simplification;
mod solver;
mod sparse_memory;
mod symbolic_assignment;
mod synthesis;
mod taint;

pub mod stubs;

pub use aarch64_memory_model::Aarch64MemoryModel;
pub use execution::ExecutionFault;
pub use ir_builder::IrBuilder;
pub use synthesis::{SynthesisResult, Synthesizer};

use std::{cell::RefCell, rc::Rc};

use cpu::Cpu;
use ferriton_architecture_values_core::{
    DecodedOperandValue, Immediate, InstructionUpdate, MemoryState, Register, RegisterSource,
    RegisterState,
};
use ferriton_ast_foundation_core::{
    AstContext, BasicBlock, ContextHandle, ExpressionHandle, Instruction, LeaRegisterValidity,
    MemoryAccess, NodeHandle, NodeType, OperandType, OperandWrapper, SymbolicRegistry, TaintEngine,
    VariableHandle, simplify_ast_with,
};
use ferriton_modes_core::{Mode, Modes};
pub use ferriton_solver_core::{
    Model, SolverEngine, SolverInterface, SolverKind, SolverModel, SolverStatus,
};
use num_bigint::BigUint;

const UNCONFIGURED: &str = "Context::checkArchitecture(): You must define an architecture.";
const NO_SYMBOLIC: &str = "Context::checkSymbolic(): Symbolic engine is undefined, you should define an architecture first.";

/// Shared instruction storage for callback inspection and nested expression creation.
/// Release borrowed guards before invoking Context methods that publish instruction state.
pub type InstructionHandle = Rc<RefCell<Instruction>>;

/// Native fault values returned by the supported instruction execution APIs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum NopFault {
    NoFault = 0,
    Breakpoint = 2,
    UndefinedInstruction = 3,
    /// An executed access violated an architectural alignment requirement.
    AlignmentFault = 4,
    MopsException = 5,
    /// An instruction's data access received a synchronous abort response.
    DataAbort = 6,
}

const NOP_BORROW: &str = "Instruction is already borrowed during NOP semantics.";
const NO_IR: &str =
    "Context::checkIrBuilder(): IR builder is undefined, you should define an architecture first.";
const NON_NOP: &str =
    "Context::build_nop_semantics(): Instruction type is outside the NOP migration unit.";

enum LiveInstruction<'a> {
    Exclusive(&'a mut Instruction),
    Shared(&'a InstructionHandle),
}

impl LiveInstruction<'_> {
    fn edit<T>(&mut self, operation: impl FnOnce(&mut Instruction) -> T) -> Result<T, String> {
        match self {
            Self::Exclusive(instruction) => Ok(operation(instruction)),
            Self::Shared(instruction) => {
                let mut value = instruction.try_borrow_mut().map_err(|_| NOP_BORROW)?;
                Ok(operation(&mut value))
            }
        }
    }
}

fn clear_instruction_effects(instruction: &mut Instruction) {
    instruction.loads_mut().clear();
    instruction.stores_mut().clear();
    instruction.reads_mut().clear();
    instruction.writes_mut().clear();
    instruction.immediates_mut().clear();
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Architecture {
    Aarch64 = 1,
    Arm32 = 2,
}

/// Caller-chosen identity within a callback kind. Registering an identity again
/// appends a separate entry. Removal always removes its earliest entry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CallbackId(pub u64);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CallbackKind {
    MemoryRead,
    RegisterRead,
    MemoryWrite,
    RegisterWrite,
    SymbolicSimplification,
}

type MemoryRead = dyn Fn(&mut CallbackContext<'_>, &mut MemoryAccess) -> Result<(), String>;
type RegisterRead = dyn Fn(&mut CallbackContext<'_>, &Register) -> Result<(), String>;
type MemoryWrite = dyn Fn(&mut CallbackContext<'_>, &MemoryAccess, &BigUint) -> Result<(), String>;
type RegisterWrite = dyn Fn(&mut CallbackContext<'_>, &Register, &BigUint) -> Result<(), String>;
type SymbolicSimplification =
    dyn Fn(&mut CallbackContext<'_>, Option<&NodeHandle>) -> Result<Option<NodeHandle>, String>;
type Entries<F> = Vec<(CallbackId, Rc<F>)>;

#[derive(Default)]
struct Callbacks {
    memory_read: Entries<MemoryRead>,
    register_read: Entries<RegisterRead>,
    memory_write: Entries<MemoryWrite>,
    register_write: Entries<RegisterWrite>,
    symbolic_simplification: Entries<SymbolicSimplification>,
    aarch64_ls64: Option<Rc<aarch64_ls64::Device>>,
}

impl Callbacks {
    fn is_defined(&self) -> bool {
        !self.memory_read.is_empty()
            || !self.register_read.is_empty()
            || !self.memory_write.is_empty()
            || !self.register_write.is_empty()
            || !self.symbolic_simplification.is_empty()
            || self.aarch64_ls64.is_some()
    }
}

fn remove<F: ?Sized>(entries: &mut Entries<F>, id: CallbackId) -> Result<(), String> {
    let index = entries
        .iter()
        .position(|entry| entry.0 == id)
        .ok_or("Unable to find callback for removal")?;
    entries.remove(index);
    Ok(())
}

fn next_callback<F: ?Sized>(entries: &Entries<F>, index: usize, current: &Rc<F>) -> Option<usize> {
    // Native list erasure preserves every other iterator. The Rc identifies
    // this registration even if removal shifted it or public IDs are equal.
    if entries
        .get(index)
        .is_some_and(|entry| Rc::ptr_eq(&entry.1, current))
    {
        return Some(index + 1);
    }
    // An erased active anchor has no ordinary-return native counterpart;
    // Rust safely finishes that traversal after callback/LEA success.
    entries
        .iter()
        .position(|entry| Rc::ptr_eq(&entry.1, current))
        .map(|position| position + 1)
}

fn apply_instruction_update(
    instruction: &mut Instruction,
    update: InstructionUpdate,
) -> Result<(), String> {
    match update {
        InstructionUpdate::Header(header) => {
            if let Some(opcode) = header.opcode {
                instruction.set_opcode(&opcode)?;
            }
            instruction.set_size(header.size);
            instruction.set_instruction_type(header.instruction_type);
            instruction.set_disassembly(header.disassembly);
            instruction.set_condition(header.condition);
            instruction.set_write_back(header.write_back);
            instruction.set_update_flag(header.update_flags);
            instruction.set_architecture(header.architecture);
            if let Some(thumb) = header.thumb {
                instruction.set_thumb(thumb);
            }
        }
        InstructionUpdate::Condition(value) => instruction.set_condition(value),
        InstructionUpdate::UpdateFlags(value) => instruction.set_update_flag(value),
        InstructionUpdate::Operand(value) => {
            let operand = match *value {
                DecodedOperandValue::Register(value) => OperandWrapper::from_register(&value),
                DecodedOperandValue::Immediate(value) => OperandWrapper::from_immediate(&value),
                DecodedOperandValue::Memory(value) => {
                    let mut memory = MemoryAccess::default();
                    memory.range_mut().set_bits(value.bits - 1, 0)?;
                    memory.set_pc_relative(value.pc_relative);
                    *memory.base_mut() = value.base;
                    *memory.index_mut() = value.index;
                    *memory.segment_mut() = value.segment;
                    *memory.displacement_mut() = value.displacement;
                    *memory.scale_mut() = value.scale;
                    OperandWrapper::from_memory(&memory)
                }
            };
            instruction.operands_mut().push(operand);
        }
        InstructionUpdate::DuplicateFirstOperand => {
            if let Some(first) = instruction.operands().first().cloned() {
                instruction.operands_mut().insert(0, first);
            }
        }
        InstructionUpdate::Branch => instruction.set_branch(true),
        InstructionUpdate::ControlFlow => instruction.set_control_flow(true),
    }
    Ok(())
}

mod aarch64_ls64;
pub use aarch64_ls64::{Aarch64Ls64Request, Aarch64Ls64Response};
mod aarch64_memory_faults;
pub use aarch64_memory_faults::{Aarch64DataAbort, Aarch64MemoryFaultAccess};
mod aarch64_tags;
mod engine_lifecycle;

struct Configured {
    cpu: Cpu,
    symbolic: SymbolicRegistry,
    taint: TaintEngine,
    solver: SolverEngine,
    dot: RefCell<ferriton_ast_foundation_core::DotLifter>,
    aarch64_fault: NopFault,
    aarch64_tags: aarch64_tags::TagMemory,
    aarch64_data_abort: Option<Aarch64DataAbort>,
}

/// Owns the active CPU and the symbolic, taint, mode and callback state.
pub struct ArmContext {
    state: Option<Configured>,
    detached_cpu: Option<Cpu>,
    retired_engines: Vec<(SymbolicRegistry, TaintEngine, SolverEngine)>,
    modes: Rc<RefCell<Modes>>,
    ast: ContextHandle,
    callbacks: Callbacks,
    suppressed: [bool; 4],
    concrete_callback_owner: Option<Rc<RefCell<ArmContext>>>,
    active_register_reads: Vec<Option<Cpu>>,
    aarch64_memory_faults: Vec<aarch64_memory_faults::FaultRange>,
    aarch64_ls64_active: bool,
    aarch64_memory_model: Aarch64MemoryModel,
}

impl Default for ArmContext {
    fn default() -> Self {
        Self::new()
    }
}

impl ArmContext {
    /// Export `expression` and its complete SSA slice as Python source.
    /// Optionally append instruction disassembly; return native text or a lifter error.
    pub fn lift_to_python(
        &self,
        expression: Option<&ExpressionHandle>,
        instruction_comments: bool,
    ) -> Result<String, String> {
        self.check_lifting()?;
        ferriton_ast_foundation_core::lift_to_python(&self.ast, expression, instruction_comments)
    }

    /// Export `expression` and dependencies as SMT-LIB, optionally asserting root conjuncts.
    /// Return native text or an error; query generation does not invoke a solver.
    pub fn lift_to_smt(
        &self,
        expression: Option<&ExpressionHandle>,
        assertions: bool,
        instruction_comments: bool,
    ) -> Result<String, String> {
        self.check_lifting()?;
        ferriton_ast_foundation_core::lift_to_smt(
            &self.ast,
            expression,
            assertions,
            instruction_comments,
        )
    }

    fn check_lifting(&self) -> Result<(), String> {
        self.state.as_ref().map(|_| ()).ok_or_else(||
            "Context::checkLifting(): Lifting engine is undefined, you should define an architecture first.".into())
    }

    /// Decode the live `instruction`, then execute NOP or native invalid type 0.
    /// Return its fault or decoder/callback error, retaining completed mutations.
    /// Other decoded types return the explicit migration-unit error before IR mutations.
    /// Borrow conflicts return `Instruction is already borrowed during NOP semantics.`
    pub fn process_nop(&mut self, instruction: &InstructionHandle) -> Result<NopFault, String> {
        self.disassemble_live(LiveInstruction::Shared(instruction))?;
        self.build_nop_semantics(instruction)
    }

    /// Build real NOP/invalid-type IR from prepared `instruction` without decoding.
    /// Return the native fault or an error with completed Context/instruction effects retained.
    /// Non-NOP types are rejected before LEA/clearing; handle conflicts use the NOP borrow error.
    pub fn build_nop_semantics(
        &mut self,
        instruction: &InstructionHandle,
    ) -> Result<NopFault, String> {
        let arch = self.state.as_ref().ok_or(NO_IR)?.cpu.architecture();
        let mut live = LiveInstruction::Shared(instruction);
        let kind = live.edit(|value| value.instruction_type())?;
        let nop = match arch {
            Architecture::Arm32 => 42,
            Architecture::Aarch64 => 458,
        };
        if kind != 0 && kind != nop {
            return Err(NON_NOP.into());
        }
        self.pre_execution_ir(&mut live)?;
        if arch == Architecture::Aarch64 {
            self.state_mut()?.aarch64_fault = NopFault::NoFault;
            self.state_mut()?.aarch64_data_abort = None;
        }
        let fault = if kind == 0 {
            if arch == Architecture::Aarch64 {
                self.state_mut()?.aarch64_fault = NopFault::UndefinedInstruction;
            }
            NopFault::UndefinedInstruction
        } else {
            self.execution_pc(&mut live)?;
            if arch == Architecture::Aarch64 {
                self.state()?.aarch64_fault
            } else {
                NopFault::NoFault
            }
        };
        self.post_execution_ir(&mut live)?;
        Ok(fault)
    }

    /// Decode concrete `address`, passing each appended copy to the live vector `filter`.
    /// True stops; edits do not change the already advanced cursor. Errors discard the block
    /// while retaining Context/filter mutations. Architecture errors precede a null filter.
    /// Both copy stages reset Thumb false; top-level reservation failures return
    /// `Context::disassemble_with_filter(): Unable to reserve instruction capacity.`
    pub fn disassemble_with_filter<F>(
        &mut self,
        mut address: u64,
        filter: Option<&mut F>,
    ) -> Result<BasicBlock, String>
    where
        F: FnMut(&mut CallbackContext<'_>, &mut Vec<Instruction>) -> Result<bool, String> + ?Sized,
    {
        self.cpu()?;
        let filter = filter.ok_or("Architecture::disassembly(): Incorrect filterCallback.")?;
        let capacity_error = || {
            "Context::disassemble_with_filter(): Unable to reserve instruction capacity."
                .to_string()
        };
        let mut values = Vec::new();
        while self.cpu()?.is_concrete_memory_defined(address, 1) {
            let mut opcode = [0; 16];
            for (offset, byte) in opcode.iter_mut().enumerate() {
                *byte = u8::try_from(
                    self.read_concretization_byte(address.wrapping_add(offset as u64))?,
                )
                .map_err(|error| error.to_string())?;
            }
            let mut instruction = Instruction::at(address, &opcode)?;
            self.disassemble(&mut instruction)?;
            values.try_reserve(1).map_err(|_| capacity_error())?;
            values.push(instruction.clone());
            // Filter edits target the copy, never the temporary that advances the cursor.
            address = address.wrapping_add(u64::from(instruction.size()));
            if filter(&mut CallbackContext { owner: self }, &mut values)? {
                break;
            }
        }
        let mut block = BasicBlock::new();
        let result = block.instructions_mut();
        result
            .try_reserve_exact(values.len())
            .map_err(|_| capacity_error())?;
        // Native BasicBlock(vector) copies again, including after explicit filter Thumb writes.
        result.extend(values.iter().cloned());
        Ok(block)
    }

    /// Decode concrete `address` into a block, including the first control-flow instruction.
    /// Stop at an undefined start byte; errors discard the block but retain Context mutations.
    /// Returned copies have Thumb false. Fallible growth after decoding returns
    /// `Context::disassemble_until_control_flow(): Unable to reserve instruction capacity.`
    pub fn disassemble_until_control_flow(
        &mut self,
        mut address: u64,
    ) -> Result<BasicBlock, String> {
        self.cpu()?;
        let mut block = BasicBlock::new();
        while self.cpu()?.is_concrete_memory_defined(address, 1) {
            let mut opcode = [0; 16];
            for (offset, byte) in opcode.iter_mut().enumerate() {
                *byte = u8::try_from(
                    self.read_concretization_byte(address.wrapping_add(offset as u64))?,
                )
                .map_err(|error| error.to_string())?;
            }
            let mut instruction = Instruction::at(address, &opcode)?;
            self.disassemble(&mut instruction)?;
            let instructions = block.instructions_mut();
            instructions.try_reserve(1).map_err(|_| {
                "Context::disassemble_until_control_flow(): Unable to reserve instruction capacity."
                    .to_string()
            })?;
            // BasicBlock::add would rebase labels from the preceding PC-fallback address.
            let copy = instruction.clone();
            let stop = copy.is_control_flow();
            instructions.push(copy);
            address = address.wrapping_add(u64::from(instruction.size()));
            if stop {
                break;
            }
        }
        Ok(block)
    }

    /// Decode live `block` instructions starting at `address`; zero uses each CPU's PC fallback.
    /// Advance the caller cursor by decoded sizes, wrapping u64, independently of fallback labels.
    /// Return the first error while retaining earlier writes, the failing cursor and CPU state.
    pub fn disassemble_block(
        &mut self,
        block: &mut BasicBlock,
        mut address: u64,
    ) -> Result<(), String> {
        self.cpu()?;
        for instruction in block.instructions_mut() {
            instruction.set_address(address);
            self.disassemble(instruction)?;
            // PC fallback labels do not replace the native block loop's local cursor.
            address = address.wrapping_add(u64::from(instruction.size()));
        }
        Ok(())
    }

    /// Decode at most `count` consecutive instructions from concrete `address`.
    /// Stop at an undefined start byte; errors discard the vector but retain Context mutations.
    /// Copied Thumb is false under the shared Instruction clone policy. Capacity failures return
    /// `Context::disassemble_memory(): Unable to reserve instruction capacity.` before any reads.
    pub fn disassemble_memory(
        &mut self,
        mut address: u64,
        count: usize,
    ) -> Result<Vec<Instruction>, String> {
        self.cpu()?;
        let mut result = Vec::new();
        result.try_reserve_exact(count).map_err(|_| {
            "Context::disassemble_memory(): Unable to reserve instruction capacity.".to_string()
        })?;
        for _ in 0..count {
            if !self.cpu()?.is_concrete_memory_defined(address, 1) {
                break;
            }
            let mut opcode = [0; 16];
            for (offset, byte) in opcode.iter_mut().enumerate() {
                // The native address overload ignores callback edits to its temporary descriptor.
                *byte = u8::try_from(
                    self.read_concretization_byte(address.wrapping_add(offset as u64))?,
                )
                .map_err(|error| error.to_string())?;
            }
            let mut instruction = Instruction::at(address, &opcode)?;
            self.disassemble(&mut instruction)?;
            // Native advances its memory cursor independently of zero-address PC fallback.
            address = address.wrapping_add(u64::from(instruction.size()));
            result.push(instruction.clone());
        }
        Ok(result)
    }

    /// Decode `instruction` in place with this CPU, preserving writes made before errors.
    /// Return native architecture/decoder/callback errors; reject sizes beyond its 16-byte buffer.
    pub fn disassemble(&mut self, instruction: &mut Instruction) -> Result<(), String> {
        self.disassemble_live(LiveInstruction::Exclusive(instruction))
    }

    fn disassemble_live(&mut self, mut instruction: LiveInstruction<'_>) -> Result<(), String> {
        self.cpu()?;
        let size = instruction.edit(|value| value.size() as usize)?;
        if size > 16 {
            return Err(
                "Instruction::disassemble(): Opcode size exceeds the 16-byte buffer.".into(),
            );
        }
        if size == 0 {
            let name = if self.architecture() == Some(Architecture::Aarch64) {
                "AArch64Cpu"
            } else {
                "Arm32Cpu"
            };
            return Err(format!(
                "{name}::disassembly(): Opcode and opcodeSize must be definied."
            ));
        }
        // Native selects its ARM/Thumb handle before the PC read can mutate live mode.
        let selected_thumb = self.is_thumb();
        let zero_address = instruction.edit(|value| {
            value.operands_mut().clear();
            value.address() == 0
        })?;
        if zero_address {
            let pc = self.register("pc")?;
            let value = self.read_register(&pc, true)?;
            instruction.edit(|instruction| {
                instruction.set_address(value.iter_u64_digits().next().unwrap_or(0))
            })?;
        }
        let (code, address) =
            instruction.edit(|value| (*value.opcode_buffer(), value.address()))?;
        self.cpu_mut()?
            .disassemble_updates(&code[..size], address, selected_thumb, |update| {
                instruction.edit(|value| apply_instruction_update(value, update))?
            })
    }

    pub fn new() -> Self {
        let modes = AstContext::default_modes();
        Self {
            state: None,
            detached_cpu: None,
            retired_engines: Vec::new(),
            ast: AstContext::shared(modes.clone()),
            modes,
            callbacks: Callbacks::default(),
            suppressed: [false; 4],
            concrete_callback_owner: None,
            active_register_reads: Vec::new(),
            aarch64_memory_faults: Vec::new(),
            aarch64_ls64_active: false,
            aarch64_memory_model: Aarch64MemoryModel::default(),
        }
    }

    pub fn architecture(&self) -> Option<Architecture> {
        self.cpu().ok().map(Cpu::architecture)
    }

    pub fn set_architecture(&mut self, arch: Architecture) {
        self.aarch64_memory_faults.clear();
        self.replace_engines(Cpu::new(arch));
        self.concrete_callback_owner = None;
    }

    /// Select using the pinned Triton architecture discriminant.
    pub fn set_architecture_id(&mut self, id: u32) -> Result<(), String> {
        let arch = match id {
            1 => Architecture::Aarch64,
            2 => Architecture::Arm32,
            _ => return Err("Architecture::setArchitecture(): Architecture not supported.".into()),
        };
        self.set_architecture(arch);
        Ok(())
    }

    /// Zero physical registers and memory while retaining engines, callbacks and suppression.
    /// Return unit on success, or the architecture error when this Context is unconfigured.
    pub fn clear_architecture(&mut self) -> Result<(), String> {
        self.cpu_mut()?.clear();
        Ok(())
    }

    pub fn reset(&mut self) {
        if self.architecture().is_some() {
            self.remove_engines();
            if let Some(mut cpu) = self.detached_cpu.take() {
                cpu.clear();
                self.install_engines(cpu);
            }
            self.clear_callbacks();
            self.aarch64_memory_faults.clear();
            self.modes.borrow_mut().clear_modes();
            self.aarch64_memory_model = Aarch64MemoryModel::default();
        }
    }

    fn replace_engines(&mut self, cpu: Cpu) {
        let previous = self
            .active_register_reads
            .iter()
            .any(Option::is_none)
            .then(|| self.cpu().ok().map(Cpu::concrete_snapshot))
            .flatten();
        if let Some(previous) = previous {
            for read in &mut self.active_register_reads {
                if read.is_none() {
                    *read = Some(previous.concrete_snapshot());
                }
            }
        }
        self.detached_cpu = None;
        self.ast = AstContext::shared(self.modes.clone());
        self.install_engines(cpu);
    }

    fn install_engines(&mut self, cpu: Cpu) {
        let symbolic = SymbolicRegistry::new(self.modes.clone(), self.ast.clone());
        let mut taint = TaintEngine::new(&symbolic);
        taint.configure_register_aliases(&cpu);
        self.state = Some(Configured {
            cpu,
            symbolic,
            taint,
            solver: SolverEngine::new(),
            dot: RefCell::new(ferriton_ast_foundation_core::DotLifter::new()),
            aarch64_fault: NopFault::NoFault,
            aarch64_tags: aarch64_tags::TagMemory::default(),
            aarch64_data_abort: None,
        });
    }

    fn state(&self) -> Result<&Configured, String> {
        self.state
            .as_ref()
            .ok_or_else(|| self.missing_state().into())
    }

    fn state_mut(&mut self) -> Result<&mut Configured, String> {
        let error = self.missing_state();
        self.state.as_mut().ok_or_else(|| error.into())
    }

    pub fn ast_context(&self) -> ContextHandle {
        self.ast.clone()
    }

    pub fn set_mode(&mut self, mode: Mode, enabled: bool) {
        self.modes.borrow_mut().set_mode(mode, enabled);
    }

    /// Clear all shared mode flags, including the constructor's PC tracking default.
    pub fn clear_modes(&mut self) {
        self.modes.borrow_mut().clear_modes();
    }

    pub fn is_mode_enabled(&self, mode: Mode) -> bool {
        self.modes.borrow().is_mode_enabled(mode)
    }

    /// Return the current ARM32 Thumb flag, or false for AArch64/unconfigured state.
    pub fn is_thumb(&self) -> bool {
        self.cpu().is_ok_and(Cpu::is_thumb)
    }

    /// Set ARM32's Thumb flag without writing the PC; ignore other/unconfigured targets.
    pub fn set_thumb(&mut self, thumb: bool) {
        if let Ok(cpu) = self.cpu_mut() {
            cpu.set_thumb(thumb);
        }
    }

    /// Return the selected CPU's general-register width, or zero before selection.
    pub fn gpr_bit_size(&self) -> Result<u32, String> {
        Ok(self.cpu().map_or(0, Cpu::gpr_bit_size))
    }

    /// Resolve `name` through the selected CPU, returning its native lookup or guard error.
    pub fn register(&self, name: &str) -> Result<Register, String> {
        self.cpu()
            .map_err(|_| "Architecture::getRegister(): You must define an architecture.")?
            .register(name)
    }

    pub fn on_memory_read(
        &mut self,
        id: CallbackId,
        callback: impl Fn(&mut CallbackContext<'_>, &MemoryAccess) -> Result<(), String> + 'static,
    ) {
        self.callbacks
            .memory_read
            .push((id, Rc::new(move |owner, memory| callback(owner, memory))));
    }

    /// Append a read callback that can update the live operand before LEA refresh and reading.
    /// Existing immutable callbacks share the same ordered list and suppression state.
    pub fn on_memory_read_mut(
        &mut self,
        id: CallbackId,
        callback: impl Fn(&mut CallbackContext<'_>, &mut MemoryAccess) -> Result<(), String> + 'static,
    ) {
        self.callbacks.memory_read.push((id, Rc::new(callback)));
    }

    pub fn on_register_read(
        &mut self,
        id: CallbackId,
        callback: impl Fn(&mut CallbackContext<'_>, &Register) -> Result<(), String> + 'static,
    ) {
        self.callbacks.register_read.push((id, Rc::new(callback)));
    }

    pub fn on_memory_write(
        &mut self,
        id: CallbackId,
        callback: impl Fn(&mut CallbackContext<'_>, &MemoryAccess, &BigUint) -> Result<(), String>
        + 'static,
    ) {
        self.callbacks.memory_write.push((id, Rc::new(callback)));
    }

    pub fn on_register_write(
        &mut self,
        id: CallbackId,
        callback: impl Fn(&mut CallbackContext<'_>, &Register, &BigUint) -> Result<(), String> + 'static,
    ) {
        self.callbacks.register_write.push((id, Rc::new(callback)));
    }

    /// Append `callback` under `id`; each returned owner feeds the next symbolic callback.
    /// A null return is an error after that callback. Expression allocation stays callback-free.
    pub fn on_symbolic_simplification(
        &mut self,
        id: CallbackId,
        callback: impl Fn(
            &mut CallbackContext<'_>,
            Option<&NodeHandle>,
        ) -> Result<Option<NodeHandle>, String>
        + 'static,
    ) {
        self.callbacks
            .symbolic_simplification
            .push((id, Rc::new(callback)));
    }

    /// Simplify a nonnull `root` using this Context's symbolic callback chain.
    /// Missing symbolic state precedes null validation; earlier graph changes survive errors.
    /// This direct entry point does not enable callbacks during expression construction.
    pub fn simplify(&mut self, root: Option<&NodeHandle>) -> Result<NodeHandle, String> {
        if self.state.is_none() {
            return Err(NO_SYMBOLIC.into());
        }
        let defined = !self.callbacks.symbolic_simplification.is_empty();
        simplify_ast_with(root, defined, |node| {
            self.process_ast_callbacks(CallbackKind::SymbolicSimplification, Some(node))?
                .ok_or_else(|| "Callbacks::processCallbacks(SYMBOLIC_SIMPLIFICATION): You cannot return a nullptr node.".into())
        })
    }

    /// Create and publish a volatile expression after symbolic callbacks succeed.
    ///
    /// Extension auxiliaries publish first. The outer ID is reserved before
    /// callback dispatch and remains consumed if a callback returns an error.
    pub fn new_expression(
        &mut self,
        root: Option<&NodeHandle>,
        comment: String,
    ) -> Result<ExpressionHandle, String> {
        self.new_expression_with_callbacks(root, 2, comment)
    }

    /// Publish a volatile expression with arbitrary-byte metadata after symbolic callbacks.
    /// Optimization auxiliaries retain native prefix bytes and allocation/failure order.
    pub fn new_expression_bytes(
        &mut self,
        root: Option<&NodeHandle>,
        comment: Vec<u8>,
    ) -> Result<ExpressionHandle, String> {
        self.new_expression_with_callbacks_bytes(root, 2, comment)
    }

    fn new_expression_with_callbacks(
        &mut self,
        root: Option<&NodeHandle>,
        kind: u32,
        comment: String,
    ) -> Result<ExpressionHandle, String> {
        self.new_expression_with_callbacks_bytes(root, kind, comment.into_bytes())
    }

    fn new_expression_with_callbacks_bytes(
        &mut self,
        root: Option<&NodeHandle>,
        kind: u32,
        comment: Vec<u8>,
    ) -> Result<ExpressionHandle, String> {
        self.state.as_ref().ok_or(NO_SYMBOLIC)?;
        let mut current = root.cloned();
        if self.is_mode_enabled(Mode::AstOptimizations) {
            if current.is_none() {
                return Err("Null root with AST optimizations enabled".into());
            }
            let node = current
                .as_ref()
                .ok_or("Null root with AST optimizations enabled")?;
            if matches!(node.node_type(), NodeType::Sx | NodeType::Zx) {
                let child = node
                    .children()
                    .get(1)
                    .cloned()
                    .flatten()
                    .ok_or("Missing value child in AST extension")?;
                if !matches!(child.node_type(), NodeType::Reference | NodeType::Variable) {
                    let mut inner_comment = b"Extended part - ".to_vec();
                    inner_comment.extend_from_slice(&comment);
                    let inner =
                        self.new_expression_with_callbacks_bytes(Some(&child), 2, inner_comment)?;
                    let reference = AstContext::reference(&self.ast, inner)?;
                    node.set_child(1, Some(&reference))?;
                    current = Some(node.clone());
                }
            }
        }

        let pending = self
            .state_mut()?
            .symbolic
            .reserve_expression_bytes(kind, comment);
        let simplified = self.simplify(current.as_ref())?;
        Ok(self
            .state_mut()?
            .symbolic
            .publish_expression(pending, simplified))
    }

    /// Run the AST callback overload for `kind` on `node`, without walking children.
    /// No architecture is required. With no callbacks of any kind, return the same optional owner.
    pub fn process_ast_callbacks(
        &mut self,
        kind: CallbackKind,
        node: Option<&NodeHandle>,
    ) -> Result<Option<NodeHandle>, String> {
        if !self.callbacks.is_defined() {
            return Ok(node.cloned());
        }
        if kind != CallbackKind::SymbolicSimplification {
            return Err("Callbacks::processCallbacks(): Invalid kind of callback for this C++ polymorphism.".into());
        }
        let mut current = node.cloned();
        let mut index = 0;
        while index < self.callbacks.symbolic_simplification.len() {
            let callback = self.callbacks.symbolic_simplification[index].1.clone();
            // Symbolic callbacks have no concrete-kind suppression, including on failure.
            current = callback(&mut CallbackContext { owner: self }, current.as_ref())?;
            if current.is_none() {
                return Err("Callbacks::processCallbacks(SYMBOLIC_SIMPLIFICATION): You cannot return a nullptr node.".into());
            }
            let Some(next) =
                next_callback(&self.callbacks.symbolic_simplification, index, &callback)
            else {
                break;
            };
            index = next;
        }
        Ok(current)
    }

    /// Remove the earliest registration matching `kind` and `id`, or return the missing-ID error.
    pub fn remove_callback(&mut self, kind: CallbackKind, id: CallbackId) -> Result<(), String> {
        match kind {
            CallbackKind::MemoryRead => remove(&mut self.callbacks.memory_read, id),
            CallbackKind::RegisterRead => remove(&mut self.callbacks.register_read, id),
            CallbackKind::MemoryWrite => remove(&mut self.callbacks.memory_write, id),
            CallbackKind::RegisterWrite => remove(&mut self.callbacks.register_write, id),
            CallbackKind::SymbolicSimplification => {
                remove(&mut self.callbacks.symbolic_simplification, id)
            }
        }
    }

    /// Remove all callback registrations without resetting concrete-kind suppression.
    /// No architecture is required; active traversals retain only their current Rc owners.
    pub fn clear_callbacks(&mut self) {
        self.callbacks = Callbacks::default();
    }

    fn dispatch<F: ?Sized>(
        &mut self,
        enabled: bool,
        kind: CallbackKind,
        select: fn(&Callbacks) -> &Entries<F>,
        call: impl Fn(&F, &mut CallbackContext<'_>) -> Result<(), String>,
    ) -> Result<(), String> {
        if enabled && let Some(owner) = self.concrete_callback_owner.clone() {
            return owner
                .try_borrow_mut()
                .map_err(|_| "Concrete callback owner is already borrowed.")?
                .dispatch_local(enabled, kind, select, call);
        }
        self.dispatch_local(enabled, kind, select, call)
    }

    fn dispatch_local<F: ?Sized>(
        &mut self,
        enabled: bool,
        kind: CallbackKind,
        select: fn(&Callbacks) -> &Entries<F>,
        call: impl Fn(&F, &mut CallbackContext<'_>) -> Result<(), String>,
    ) -> Result<(), String> {
        let slot = match kind {
            CallbackKind::MemoryRead => 0,
            CallbackKind::RegisterRead => 1,
            CallbackKind::MemoryWrite => 2,
            CallbackKind::RegisterWrite => 3,
            CallbackKind::SymbolicSimplification => {
                return Err("Concrete dispatch requires a concrete callback kind.".into());
            }
        };
        if !enabled || self.suppressed[slot] {
            return Ok(());
        }
        self.suppressed[slot] = true;
        let mut index = 0;
        while index < select(&self.callbacks).len() {
            // Retain only this callback so mutation can shift/reallocate the
            // Vec and promptly release removed noncurrent callback captures.
            let callback = select(&self.callbacks)[index].1.clone();
            // Native dispatch leaves this kind suppressed if the callback fails.
            call(callback.as_ref(), &mut CallbackContext { owner: self })?;
            let Some(next) = next_callback(select(&self.callbacks), index, &callback) else {
                break;
            };
            index = next;
        }
        self.suppressed[slot] = false;
        Ok(())
    }

    pub fn read_register(
        &mut self,
        register: &Register,
        callbacks: bool,
    ) -> Result<BigUint, String> {
        self.cpu()?;
        self.active_register_reads.push(None);
        let dispatched = self.dispatch(
            callbacks,
            CallbackKind::RegisterRead,
            |c| &c.register_read,
            |hook, owner| hook(owner, register),
        );
        let mut retired = self.active_register_reads.pop().flatten();
        dispatched?;
        // A callback can replace the CPU whose read is suspended. Keep its physical
        // state safely rather than following a freed native CPU or the replacement.
        let cpu = match retired.as_mut() {
            Some(cpu) => cpu,
            None => self.cpu_mut()?,
        };
        cpu.read_concrete_register_value(register.get_id())
            .map_err(|error| {
                error.replace(
                    "Cpu::getRegister(): Invalid register for this architecture.",
                    "Cpu::getConcreteRegisterValue(): Invalid register.",
                )
            })
    }

    pub fn write_register(
        &mut self,
        register: &Register,
        value: &BigUint,
        callbacks: bool,
    ) -> Result<(), String> {
        self.cpu()?
            .validate_register_write(register.get_bit_size(), value)?;
        self.dispatch(
            callbacks,
            CallbackKind::RegisterWrite,
            |c| &c.register_write,
            |hook, owner| hook(owner, register, value),
        )?;
        self.write_register_state(register, value)?;
        self.concretize_register(register)
    }

    pub fn read_memory(
        &mut self,
        memory: &MemoryAccess,
        callbacks: bool,
    ) -> Result<BigUint, String> {
        self.read_memory_with_lea(&mut memory.clone(), callbacks)
    }

    /// Read concrete memory, exposing callback-driven LEA and address changes to the caller.
    /// A callback or refresh error retains the native suppression state for its active kind.
    pub fn read_memory_with_lea(
        &mut self,
        memory: &mut MemoryAccess,
        callbacks: bool,
    ) -> Result<BigUint, String> {
        self.cpu()?;
        self.dispatch_memory_read(memory, callbacks)?;
        self.cpu()?.read_memory(memory)
    }

    fn dispatch_memory_read(
        &mut self,
        memory: &mut MemoryAccess,
        callbacks: bool,
    ) -> Result<(), String> {
        self.dispatch_memory_read_with_lea_policy(memory, callbacks, false)
    }

    fn dispatch_memory_read_with_lea_policy(
        &mut self,
        memory: &mut MemoryAccess,
        callbacks: bool,
        preserve_synthetic: bool,
    ) -> Result<(), String> {
        if callbacks && let Some(owner) = self.concrete_callback_owner.clone() {
            // The copied CPU retains the donor's callbacks, including donor LEA refresh.
            return owner
                .try_borrow_mut()
                .map_err(|_| "Concrete callback owner is already borrowed.")?
                .dispatch_memory_read_local_with_lea_policy(memory, callbacks, preserve_synthetic);
        }
        self.dispatch_memory_read_local_with_lea_policy(memory, callbacks, preserve_synthetic)
    }

    fn dispatch_memory_read_local(
        &mut self,
        memory: &mut MemoryAccess,
        callbacks: bool,
    ) -> Result<(), String> {
        self.dispatch_memory_read_local_with_lea_policy(memory, callbacks, false)
    }

    fn dispatch_memory_read_local_with_lea_policy(
        &mut self,
        memory: &mut MemoryAccess,
        callbacks: bool,
        preserve_synthetic: bool,
    ) -> Result<(), String> {
        let slot = CallbackKind::MemoryRead as usize;
        if callbacks && !self.suppressed[slot] {
            let mut index = 0;
            while index < self.callbacks.memory_read.len() {
                self.suppressed[slot] = true;
                let callback = self.callbacks.memory_read[index].1.clone();
                let before_callback = memory.clone();
                let before_lea = memory.lea();
                callback(&mut CallbackContext { owner: self }, memory)?;
                if memory.lea().is_some() {
                    let after_lea = memory
                        .lea()
                        .ok_or("Memory LEA disappeared during refresh.")?;
                    // Synthetic lane addresses include vector indices and TBI controls
                    // which cannot be reconstructed from their constant metadata snapshot.
                    let unchanged_synthetic_lea = preserve_synthetic
                        && before_lea
                            .as_ref()
                            .is_some_and(|lea| lea.identical(&after_lea))
                        && before_callback.eq(memory)
                        && !self.has_valid_lea_register(&before_callback)?;
                    if !unchanged_synthetic_lea {
                        self.init_lea_ast(memory, true)?;
                    }
                }
                // Native dispatch clears suppression only after the LEA refresh succeeds.
                self.suppressed[slot] = false;
                let Some(next) = next_callback(&self.callbacks.memory_read, index, &callback)
                else {
                    break;
                };
                index = next;
            }
        }
        Ok(())
    }

    fn has_valid_lea_register(&self, memory: &MemoryAccess) -> Result<bool, String> {
        let cpu = self.cpu()?;
        Ok([memory.base(), memory.index(), memory.segment()]
            .into_iter()
            .any(|register| cpu.get_register(register.get_id()).is_ok()))
    }

    fn read_concretization_byte(&mut self, address: u64) -> Result<BigUint, String> {
        let mut temporary = MemoryAccess::new(address, 1)?;
        self.dispatch_memory_read(&mut temporary, true)?;
        // Native's address overload refreshes the temporary LEA but looks up
        // its captured address, independently of edits to that operand.
        self.cpu()?.read_concrete_memory_value(address, 1)
    }

    /// Read a decorated register AST after callbacks have selected its current owner.
    pub fn register_ast(&mut self, register: &Register) -> Result<NodeHandle, String> {
        self.state.as_ref().ok_or(NO_SYMBOLIC)?;
        let value = self.read_register(register, true)?;
        let state = self.state_mut()?;
        let node = state
            .symbolic
            .register_ast_from_value(&state.cpu, register, value)?;
        let context = self.ast.clone();
        SymbolicRegistry::decorate_register_ast_with_reader(&context, register, node, |id| {
            let extra = self.cpu()?.get_register(id)?;
            self.register_ast(&extra)
        })
    }

    /// Build an immediate AST, dispatching any extra count/carry read through Context.
    pub fn immediate_ast(&mut self, immediate: &Immediate) -> Result<NodeHandle, String> {
        self.state.as_ref().ok_or(NO_SYMBOLIC)?;
        let context = self.ast.clone();
        SymbolicRegistry::immediate_ast_with_reader(&context, immediate, |id| {
            let register = self.cpu()?.get_register(id)?;
            self.register_ast(&register)
        })
    }

    /// Allocate a volatile `root` and return the instruction's final attached expression.
    /// Conflicting caller-held instruction borrows return an ownership error.
    pub fn create_volatile_expression(
        &mut self,
        instruction: &InstructionHandle,
        root: Option<&NodeHandle>,
        comment: String,
    ) -> Result<ExpressionHandle, String> {
        self.create_volatile_expression_bytes(instruction, root, comment.into_bytes())
    }

    /// Create the expression with exact comment bytes through the same staged operation.
    pub fn create_volatile_expression_bytes(
        &mut self,
        instruction: &InstructionHandle,
        root: Option<&NodeHandle>,
        comment: Vec<u8>,
    ) -> Result<ExpressionHandle, String> {
        self.create_volatile_expression_live_bytes(
            &mut LiveInstruction::Shared(instruction),
            root,
            comment,
        )
    }

    fn create_volatile_expression_live(
        &mut self,
        instruction: &mut LiveInstruction<'_>,
        root: Option<&NodeHandle>,
        comment: String,
    ) -> Result<ExpressionHandle, String> {
        self.create_volatile_expression_live_bytes(instruction, root, comment.into_bytes())
    }

    /// Run the live instruction operation with exact comment bytes.
    fn create_volatile_expression_live_bytes(
        &mut self,
        instruction: &mut LiveInstruction<'_>,
        root: Option<&NodeHandle>,
        comment: Vec<u8>,
    ) -> Result<ExpressionHandle, String> {
        self.state.as_ref().ok_or(NO_SYMBOLIC)?;
        instruction.edit_expression(|_| ())?;
        let first = self.state()?.symbolic.next_expression_id();
        let _expression = self.new_expression_bytes(root, comment)?;
        instruction.edit_expression(|value| {
            self.state_mut()?
                .symbolic
                .attach_instruction_expressions(value, first)
        })?
    }

    /// Simplify and assign `node`, dispatch the raw parent write, then attach to `instruction`.
    /// Callbacks run without CPU, registry or instruction borrows and can change the final tail.
    pub fn create_register_expression(
        &mut self,
        instruction: &InstructionHandle,
        node: &NodeHandle,
        register: &Register,
        comment: String,
    ) -> Result<ExpressionHandle, String> {
        self.create_register_expression_bytes(instruction, node, register, comment.into_bytes())
    }

    /// Create the expression with exact comment bytes through the same staged operation.
    pub fn create_register_expression_bytes(
        &mut self,
        instruction: &InstructionHandle,
        node: &NodeHandle,
        register: &Register,
        comment: Vec<u8>,
    ) -> Result<ExpressionHandle, String> {
        self.create_register_expression_live_bytes(
            &mut LiveInstruction::Shared(instruction),
            node,
            register,
            comment,
        )
    }

    fn create_register_expression_live(
        &mut self,
        instruction: &mut LiveInstruction<'_>,
        node: &NodeHandle,
        register: &Register,
        comment: String,
    ) -> Result<ExpressionHandle, String> {
        self.create_register_expression_live_bytes(
            instruction,
            node,
            register,
            comment.into_bytes(),
        )
    }

    /// Run the live instruction operation with exact comment bytes.
    fn create_register_expression_live_bytes(
        &mut self,
        instruction: &mut LiveInstruction<'_>,
        node: &NodeHandle,
        register: &Register,
        comment: Vec<u8>,
    ) -> Result<ExpressionHandle, String> {
        let state = self.state.as_ref().ok_or(NO_SYMBOLIC)?;
        let first = state.symbolic.next_expression_id();
        let parent = state.cpu.get_register(register.get_parent())?;
        let is_flag = state
            .cpu
            .get_register(register.get_id())
            .is_ok_and(|canonical| canonical.get_bit_size() == 1);
        let root = SymbolicRegistry::insert_register_ast_with_reader(
            &self.ast.clone(),
            register,
            &parent,
            is_flag,
            node,
            true,
            |parent| self.register_ast(parent),
        )?;
        let expression = self.new_expression_with_callbacks_bytes(Some(&root), 1, comment)?;
        // Native insertion temporaries expire before assignment and cannot retain discarded auxiliaries.
        drop(root);
        let state = self.state_mut()?;
        let parent = state.cpu.get_register(register.get_parent())?;
        let value =
            state
                .symbolic
                .assign_register_expression(&mut state.cpu, &expression, &parent)?;
        if let Some(value) = value {
            self.write_symbolic_register(&parent, &value)?;
        }
        instruction.edit_expression(|value| {
            value.writes_mut().insert(register, Some(node));
            self.state_mut()?
                .symbolic
                .attach_instruction_expressions(value, first)
        })?
    }

    /// Simplify descending memory owners, synchronize the store, then attach live expressions.
    /// No CPU, registry, AST or instruction borrow spans callback dispatch.
    pub fn create_memory_expression(
        &mut self,
        instruction: &InstructionHandle,
        node: &NodeHandle,
        memory: &MemoryAccess,
        comment: String,
    ) -> Result<ExpressionHandle, String> {
        self.create_memory_expression_bytes(instruction, node, memory, comment.into_bytes())
    }

    /// Create the expression with exact comment bytes through the same staged operation.
    pub fn create_memory_expression_bytes(
        &mut self,
        instruction: &InstructionHandle,
        node: &NodeHandle,
        memory: &MemoryAccess,
        comment: Vec<u8>,
    ) -> Result<ExpressionHandle, String> {
        // Explicit analysis writes follow debugger memory APIs. Only the live
        // instruction store path raises architectural aborts and unwinds dispatch.
        self.create_memory_expression_unchecked_live_bytes(
            &mut LiveInstruction::Shared(instruction),
            node,
            memory,
            comment,
        )
    }

    fn create_memory_expression_live(
        &mut self,
        instruction: &mut LiveInstruction<'_>,
        node: &NodeHandle,
        memory: &MemoryAccess,
        comment: String,
    ) -> Result<ExpressionHandle, String> {
        self.create_memory_expression_live_bytes(instruction, node, memory, comment.into_bytes())
    }

    /// Run the live instruction operation with exact comment bytes.
    fn create_memory_expression_live_bytes(
        &mut self,
        instruction: &mut LiveInstruction<'_>,
        node: &NodeHandle,
        memory: &MemoryAccess,
        comment: Vec<u8>,
    ) -> Result<ExpressionHandle, String> {
        self.state.as_ref().ok_or(NO_SYMBOLIC)?;
        self.check_aarch64_memory_access(memory, true)?;
        self.create_memory_expression_unchecked_live_bytes(instruction, node, memory, comment)
    }

    fn create_memory_expression_unchecked_live(
        &mut self,
        instruction: &mut LiveInstruction<'_>,
        node: &NodeHandle,
        memory: &MemoryAccess,
        comment: String,
    ) -> Result<ExpressionHandle, String> {
        self.create_memory_expression_unchecked_live_bytes(
            instruction,
            node,
            memory,
            comment.into_bytes(),
        )
    }

    fn create_memory_expression_unchecked_live_bytes(
        &mut self,
        instruction: &mut LiveInstruction<'_>,
        node: &NodeHandle,
        memory: &MemoryAccess,
        comment: Vec<u8>,
    ) -> Result<ExpressionHandle, String> {
        self.state.as_ref().ok_or(NO_SYMBOLIC)?;
        let (address, size) = (memory.address(), memory.size());
        let mut first = self.state()?.symbolic.next_expression_id();
        if self.is_mode_enabled(Mode::AlignedMemory) && !self.is_mode_enabled(Mode::MemoryArray) {
            let aligned = self.new_expression_with_callbacks_bytes(
                Some(node),
                0,
                [b"Aligned optimization - ".as_slice(), comment.as_slice()].concat(),
            )?;
            aligned.set_origin_memory(memory);
            self.state_mut()?
                .symbolic
                .add_aligned_memory(memory, &aligned);
            // This entire phase, including nested allocations, precedes the outer sweep.
            first = self.state()?.symbolic.next_expression_id();
        }
        let (mut last_byte, mut last_expression) = (None, None);
        for offset in (0..size).rev() {
            let low = offset * 8;
            let byte = AstContext::extract(&self.ast, low + 7, low, node)?;
            // Native keeps its extracted temporary through the final allocation's callbacks.
            drop(last_byte.replace(byte.clone()));
            let at = address.wrapping_add(u64::from(offset));
            let expression = if self.is_mode_enabled(Mode::MemoryArray) {
                let cell = {
                    let width = self.cpu()?.gpr_bit_size();
                    let index = SymbolicRegistry::instruction_store_index(
                        &self.ast,
                        memory,
                        address,
                        offset,
                        width,
                        self.is_mode_enabled(Mode::SymbolizeStore),
                    )?;
                    let array = match self.state()?.symbolic.current_memory_array() {
                        Some(array) => array,
                        None => {
                            let root = AstContext::array(&self.ast, width);
                            let array = self.new_expression_with_callbacks_bytes(
                                Some(&root),
                                2,
                                Vec::new(),
                            )?;
                            self.state_mut()?.symbolic.install_memory_array(&array);
                            array
                        }
                    };
                    let reference = AstContext::reference(&self.ast, array)?;
                    AstContext::store_node(&self.ast, &reference, &index, &byte)?
                };
                self.new_expression_with_callbacks_bytes(
                    Some(&cell),
                    0,
                    [b"Byte reference - ".as_slice(), comment.as_slice()].concat(),
                )?
            } else {
                let expression = self.new_expression_with_callbacks_bytes(
                    Some(&byte),
                    0,
                    [b"Byte reference - ".as_slice(), comment.as_slice()].concat(),
                )?;
                // Replacing native's `se` releases the previous byte only after callbacks return.
                drop(last_expression.replace(expression.clone()));
                expression
            };
            self.state_mut()?
                .symbolic
                .install_memory_byte(at, expression)?;
        }
        for register in [memory.segment(), memory.base(), memory.index()] {
            if self.cpu()?.get_register(register.get_id()).is_ok() {
                let input = self.register_ast(register)?;
                instruction
                    .edit_expression(|value| value.reads_mut().insert(register, Some(&input)))?;
            }
        }
        instruction.edit_expression(|value| value.stores_mut().insert(memory, Some(node)))?;
        // The raw setter captures this value; callbacks may mutate its live source or owners.
        self.write_physical(memory, &node.evaluate(), true)?;
        let expression = self.new_expression_with_callbacks_bytes(
            Some(node),
            0,
            [b"Original memory access - ".as_slice(), comment.as_slice()].concat(),
        )?;
        drop(last_expression.replace(expression.clone()));
        expression.set_origin_memory(memory);
        let result = instruction.edit_expression(|value| {
            self.state_mut()?
                .symbolic
                .attach_instruction_expressions(value, first)
        })?;
        drop(last_expression);
        drop(last_byte);
        result
    }

    /// Dispatch memory/register creation, checking configuration before inspecting `destination`.
    pub fn create_expression(
        &mut self,
        instruction: &InstructionHandle,
        node: &NodeHandle,
        destination: &OperandWrapper,
        comment: String,
    ) -> Result<ExpressionHandle, String> {
        self.create_expression_bytes(instruction, node, destination, comment.into_bytes())
    }

    /// Dispatch memory/register creation with exact comment bytes.
    pub fn create_expression_bytes(
        &mut self,
        instruction: &InstructionHandle,
        node: &NodeHandle,
        destination: &OperandWrapper,
        comment: Vec<u8>,
    ) -> Result<ExpressionHandle, String> {
        self.state.as_ref().ok_or(NO_SYMBOLIC)?;
        match destination.kind() {
            OperandType::Memory => self.create_memory_expression_bytes(
                instruction,
                node,
                destination.memory(),
                comment,
            ),
            OperandType::Register => self.create_register_expression_bytes(
                instruction,
                node,
                destination.register(),
                comment,
            ),
            OperandType::Immediate => {
                Err("SymbolicEngine::createSymbolicExpression(): Invalid operand.".into())
            }
        }
    }

    /// Read memory once with callbacks, retaining address/LEA mutations in `memory`.
    /// The registry projects old-address owners over bytes read after callback refresh.
    pub fn memory_ast(&mut self, memory: &mut MemoryAccess) -> Result<NodeHandle, String> {
        self.state.as_ref().ok_or(NO_SYMBOLIC)?;
        let origin = self.prepare_memory_ast(memory)?;
        self.prepared_memory_ast(memory, origin)
    }

    fn prepare_memory_ast(&mut self, memory: &mut MemoryAccess) -> Result<(u64, u32), String> {
        let origin = (memory.address(), memory.size());
        self.dispatch_memory_read(memory, true)?;
        Ok(origin)
    }

    fn prepare_instruction_memory_ast(
        &mut self,
        memory: &mut MemoryAccess,
    ) -> Result<(u64, u32), String> {
        let origin = (memory.address(), memory.size());
        self.dispatch_memory_read_with_lea_policy(memory, true, true)?;
        Ok(origin)
    }

    fn prepared_memory_ast(
        &mut self,
        memory: &MemoryAccess,
        (address, size): (u64, u32),
    ) -> Result<NodeHandle, String> {
        let concrete = self.cpu()?.read_memory(memory)?;
        let state = self.state_mut()?;
        state
            .symbolic
            .memory_ast_from_value(&state.cpu, address, size, memory, concrete)
    }

    /// Read the active payload, exposing memory refresh through the wrapper's own storage.
    pub fn operand_ast(&mut self, operand: &mut OperandWrapper) -> Result<NodeHandle, String> {
        self.state.as_ref().ok_or(NO_SYMBOLIC)?;
        match operand.kind() {
            OperandType::Immediate => self.immediate_ast(operand.immediate()),
            OperandType::Memory => self.memory_ast(operand.memory_mut()),
            OperandType::Register => self.register_ast(operand.register()),
        }
    }

    /// Append the original register metadata only after its complete decorated read succeeds.
    pub fn register_ast_for_instruction(
        &mut self,
        instruction: &mut Instruction,
        register: &Register,
    ) -> Result<NodeHandle, String> {
        let node = self.register_ast(register)?;
        instruction.reads_mut().insert(register, Some(&node));
        Ok(node)
    }

    /// Append a completed immediate, keeping count/carry callbacks outside instruction inputs.
    pub fn immediate_ast_for_instruction(
        &mut self,
        instruction: &mut Instruction,
        immediate: &Immediate,
    ) -> Result<NodeHandle, String> {
        let node = self.immediate_ast(immediate)?;
        instruction.immediates_mut().insert(immediate, Some(&node));
        Ok(node)
    }

    /// Publish a load before valid segment/base/index reads; later errors retain earlier inputs.
    pub fn memory_ast_for_instruction(
        &mut self,
        instruction: &mut Instruction,
        memory: &mut MemoryAccess,
    ) -> Result<NodeHandle, String> {
        let node = self.memory_ast(memory)?;
        instruction.loads_mut().insert(memory, Some(&node));
        for register in [memory.segment(), memory.base(), memory.index()] {
            if self.cpu()?.get_register(register.get_id()).is_ok() {
                self.register_ast_for_instruction(instruction, register)?;
            }
        }
        Ok(node)
    }

    /// Dispatch an instruction input while retaining wrapper-owned memory mutations.
    pub fn operand_ast_for_instruction(
        &mut self,
        instruction: &mut Instruction,
        operand: &mut OperandWrapper,
    ) -> Result<NodeHandle, String> {
        self.state.as_ref().ok_or(NO_SYMBOLIC)?;
        match operand.kind() {
            OperandType::Immediate => {
                self.immediate_ast_for_instruction(instruction, operand.immediate())
            }
            OperandType::Memory => {
                self.memory_ast_for_instruction(instruction, operand.memory_mut())
            }
            OperandType::Register => {
                self.register_ast_for_instruction(instruction, operand.register())
            }
        }
    }

    /// Rebuild an ARM effective address, preserving Context's ignored force flag.
    pub fn init_lea_ast(&mut self, memory: &mut MemoryAccess, _force: bool) -> Result<(), String> {
        self.init_lea_ast_engine(memory, true)
    }

    /// Rebuild an LEA with CPU-valid base/index/segment IDs and callback-enabled reads.
    /// Preserve a nonzero address when `force` is false; return read/factory errors before publication.
    pub fn init_lea_ast_engine(
        &mut self,
        memory: &mut MemoryAccess,
        force: bool,
    ) -> Result<(), String> {
        let state = self.state.as_ref().ok_or(NO_SYMBOLIC)?;
        let width = state.cpu.gpr_bit_size();
        let validity = LeaRegisterValidity {
            base: state.cpu.get_register(memory.base().get_id()).is_ok(),
            index: state.cpu.get_register(memory.index().get_id()).is_ok(),
            segment: state.cpu.get_register(memory.segment().get_id()).is_ok(),
        };
        let context = self.ast.clone();
        SymbolicRegistry::init_lea_ast_with_reader(
            &context,
            memory,
            width,
            force,
            validity,
            |register| self.register_ast(register),
        )
    }

    pub fn read_byte(&mut self, address: u64, callbacks: bool) -> Result<u8, String> {
        let value = self.read_memory(&MemoryAccess::new(address, 1)?, callbacks)?;
        u8::try_from(&value).map_err(|error| error.to_string())
    }

    pub fn read_memory_area(
        &mut self,
        address: u64,
        size: usize,
        callbacks: bool,
    ) -> Result<Vec<u8>, String> {
        let cpu = self.cpu()?;
        if !callbacks
            || (self.concrete_callback_owner.is_none()
                && (self.suppressed[CallbackKind::MemoryRead as usize]
                    || self.callbacks.memory_read.is_empty()))
        {
            return Ok(cpu.read_concrete_memory_area(address, size));
        }
        addresses(address, size)
            .map(|at| self.read_byte(at, true))
            .collect()
    }

    fn write_physical(
        &mut self,
        memory: &MemoryAccess,
        value: &BigUint,
        callbacks: bool,
    ) -> Result<(), String> {
        self.cpu()?.validate_memory_write(memory, value)?;
        self.dispatch(
            callbacks,
            CallbackKind::MemoryWrite,
            |c| &c.memory_write,
            |hook, owner| hook(owner, memory, value),
        )?;
        self.cpu_mut()?.write_memory(memory, value)
    }

    pub fn write_memory(
        &mut self,
        memory: &MemoryAccess,
        value: &BigUint,
        callbacks: bool,
    ) -> Result<(), String> {
        self.write_physical(memory, value, callbacks)?;
        self.sync_memory(memory.address(), memory.size() as usize)
    }

    pub fn write_byte(&mut self, address: u64, value: u8, callbacks: bool) -> Result<(), String> {
        self.write_memory(
            &MemoryAccess::new(address, 1)?,
            &BigUint::from(value),
            callbacks,
        )
    }

    pub fn write_memory_area(
        &mut self,
        address: u64,
        bytes: &[u8],
        callbacks: bool,
    ) -> Result<(), String> {
        self.cpu()?;
        if callbacks
            && (self.concrete_callback_owner.is_some()
                || (!self.suppressed[CallbackKind::MemoryWrite as usize]
                    && !self.callbacks.memory_write.is_empty()))
        {
            for (at, &byte) in addresses(address, bytes.len()).zip(bytes) {
                self.write_physical(&MemoryAccess::new(at, 1)?, &BigUint::from(byte), true)?;
            }
        } else {
            self.cpu_mut()?.write_concrete_memory_area(address, bytes);
        }
        self.sync_memory(address, bytes.len())
    }

    /// Drop `memory`'s symbolic byte owners, importing physical bytes into an active array.
    pub fn concretize_memory(&mut self, memory: &MemoryAccess) -> Result<(), String> {
        self.state.as_ref().ok_or(NO_SYMBOLIC)?;
        self.sync_memory(memory.address(), memory.size() as usize)
    }

    fn sync_memory(&mut self, address: u64, size: usize) -> Result<(), String> {
        if size != 0 {
            self.state.as_ref().ok_or(NO_SYMBOLIC)?;
            // No callbacks run while dropping ordinary symbolic byte owners.
            // Borrow the registry once when no array stores need to be built.
            if !self.is_mode_enabled(Mode::MemoryArray) {
                let symbolic = &mut self.state_mut()?.symbolic;
                if !symbolic.has_symbolic_memory_entries() {
                    return Ok(());
                }
                for at in addresses(address, size) {
                    symbolic.erase_memory_byte(at);
                }
                return Ok(());
            }
        }
        for at in addresses(address, size) {
            if self.is_mode_enabled(Mode::MemoryArray) {
                // The physical pass is complete. The read may reenter Context or
                // fail before this byte's symbolic state has been changed.
                let concrete = self.read_concretization_byte(at)?;
                let array = match self.state()?.symbolic.current_memory_array() {
                    Some(array) => array,
                    None => {
                        let width = self.cpu()?.gpr_bit_size();
                        let root = AstContext::array(&self.ast, width);
                        let array =
                            self.new_expression_with_callbacks(Some(&root), 2, String::new())?;
                        self.state_mut()?.symbolic.install_memory_array(&array);
                        array
                    }
                };
                let reference = AstContext::reference(&self.ast, array)?;
                let value = AstContext::bitvector(&self.ast, concrete, 8)?;
                let cell = AstContext::store(&self.ast, &reference, BigUint::from(at), &value)?;
                let expression =
                    self.new_expression_with_callbacks(Some(&cell), 0, "Concretization".into())?;
                self.state_mut()?.symbolic.install_memory_array(&expression);
                expression.set_origin_memory(&MemoryAccess::new(at, 1)?);
                // The original STORE retains its prior array until this byte
                // returns, even if simplification replaced the entire graph.
                self.state_mut()?.symbolic.erase_memory_byte(at);
            } else {
                self.state_mut()?.symbolic.erase_memory_byte(at);
            }
        }
        Ok(())
    }

    /// Erase `memory`'s physical bytes, retaining analysis state or returning a CPU error.
    pub fn clear_memory(&mut self, memory: &MemoryAccess) -> Result<(), String> {
        self.clear_memory_area(memory.address(), memory.size() as usize)
    }

    /// Return whether every byte in `memory` exists, or the missing-architecture error.
    pub fn is_memory_defined(&self, memory: &MemoryAccess) -> Result<bool, String> {
        self.is_memory_area_defined(memory.address(), memory.size() as usize)
    }

    pub fn symbolic_registry(&self) -> Result<&SymbolicRegistry, String> {
        Ok(&self.state()?.symbolic)
    }

    /// Resolve canonical CPU metadata for `id` without performing a concrete read.
    pub fn register_by_id(
        &self,
        id: ferriton_architecture_values_core::RegisterId,
    ) -> Result<Register, String> {
        self.cpu()
            .map_err(|_| "Architecture::getRegister(): You must define an architecture.")?
            .get_register(id)
    }

    /// Borrow the callback-free registry; release it before requesting callback dispatch.
    pub fn symbolic_registry_mut(&mut self) -> Result<&mut SymbolicRegistry, String> {
        Ok(&mut self.state_mut()?.symbolic)
    }

    /// Remove an expression through its existing kind-specific registry operation.
    pub fn remove_symbolic_expression(
        &mut self,
        expression: &ExpressionHandle,
    ) -> Result<(), String> {
        let state = self.state.as_mut().ok_or(NO_SYMBOLIC)?;
        match expression.kind() {
            0 => state.symbolic.remove_memory_expression(expression),
            1 => state
                .symbolic
                .remove_register_expression(&state.cpu, expression),
            _ => state.symbolic.remove_volatile(expression)?,
        }
        Ok(())
    }

    /// Snapshot live expression handles using the registry's existing weak-owner cleanup.
    pub fn symbolic_expressions(
        &mut self,
    ) -> Result<std::collections::HashMap<u64, ExpressionHandle>, String> {
        Ok(self
            .state
            .as_mut()
            .ok_or(NO_SYMBOLIC)?
            .symbolic
            .expressions())
    }

    /// Snapshot live variables using the registry's existing weak-owner cleanup.
    pub fn symbolic_variables(
        &mut self,
    ) -> Result<std::collections::BTreeMap<usize, VariableHandle>, String> {
        Ok(self.state.as_mut().ok_or(NO_SYMBOLIC)?.symbolic.variables())
    }

    /// Seed a volatile expression without invoking symbolic callbacks.
    pub fn new_expression_without_callbacks(
        &mut self,
        root: &NodeHandle,
        comment: String,
    ) -> Result<ExpressionHandle, String> {
        self.state_mut()?
            .symbolic
            .new_expression(Some(root), 2, comment)
    }

    /// Seed a callback-free volatile expression with exact native comment bytes.
    pub fn new_expression_bytes_without_callbacks(
        &mut self,
        root: &NodeHandle,
        comment: Vec<u8>,
    ) -> Result<ExpressionHandle, String> {
        self.state_mut()?
            .symbolic
            .new_expression_bytes(Some(root), 2, comment)
    }

    /// Symbolize the pre-read range with `alias`, returning its outer variable.
    /// Expose callback/LEA operand changes and retain completed stages on failure.
    pub fn symbolize_memory(
        &mut self,
        memory: &mut MemoryAccess,
        alias: String,
    ) -> Result<VariableHandle, String> {
        self.symbolize_memory_bytes(memory, alias.into_bytes())
    }

    /// Symbolize the operand with exact alias bytes before any staged callbacks.
    pub fn symbolize_memory_bytes(
        &mut self,
        memory: &mut MemoryAccess,
        alias: Vec<u8>,
    ) -> Result<VariableHandle, String> {
        self.state.as_ref().ok_or(NO_SYMBOLIC)?;
        let (address, size) = (memory.address(), memory.size());
        let concrete = self.read_memory_with_lea(memory, true)?;
        let (variable, node) = self
            .state_mut()?
            .symbolic
            .begin_memory_symbolization_bytes(address, size, alias)?;
        let destination = self
            .state()?
            .symbolic
            .update_memory_variable_value(&variable, &concrete)?;
        if let Some(destination) = destination {
            self.write_physical(&destination, &concrete, true)?;
        }
        if self.is_mode_enabled(Mode::AlignedMemory) && !self.is_mode_enabled(Mode::MemoryArray) {
            let aligned =
                self.new_expression_with_callbacks(Some(&node), 0, "Aligned optimization".into())?;
            aligned.set_origin_memory(memory);
            self.state_mut()?
                .symbolic
                .install_aligned_memory(address, size, &aligned)?;
        }
        for offset in (0..size).rev() {
            let low = offset * 8;
            let byte = AstContext::extract(&self.ast, low + 7, low, &node)?;
            let at = address.wrapping_add(u64::from(offset));
            let root = if self.is_mode_enabled(Mode::MemoryArray) {
                let array = match self.state()?.symbolic.current_memory_array() {
                    Some(array) => array,
                    None => {
                        let root = AstContext::array(&self.ast, self.cpu()?.gpr_bit_size());
                        let array =
                            self.new_expression_with_callbacks(Some(&root), 2, String::new())?;
                        self.state_mut()?.symbolic.install_memory_array(&array);
                        array
                    }
                };
                let reference = AstContext::reference(&self.ast, array)?;
                let root = AstContext::store(&self.ast, &reference, at.into(), &byte)?;
                // Native's reference argument expires before symbolic callbacks run.
                drop(reference);
                root
            } else {
                byte.clone()
            };
            let expression =
                self.new_expression_with_callbacks(Some(&root), 0, "Byte reference".into())?;
            self.state_mut()?
                .symbolic
                .install_memory_byte(at, expression)?;
        }
        // Keep the original node through every callback, even after all roots replace it.
        drop(node);
        Ok(variable)
    }

    /// Symbolize `size` ascending bytes at `address`, retaining completed effects on error.
    /// Each byte uses an empty alias and releases its returned variable before the next read.
    pub fn symbolize_memory_area(&mut self, address: u64, size: usize) -> Result<(), String> {
        self.state.as_ref().ok_or(NO_SYMBOLIC)?;
        for offset in 0..size {
            let mut memory = MemoryAccess::new(address.wrapping_add(offset as u64), 1)?;
            self.symbolize_memory(&mut memory, String::new())?;
        }
        Ok(())
    }

    /// Seed symbolic state through the existing callback-free registry operation.
    pub fn symbolize_memory_without_callbacks(
        &mut self,
        memory: &MemoryAccess,
        alias: String,
    ) -> Result<VariableHandle, String> {
        self.symbolize_memory_without_callbacks_bytes(memory, alias.into_bytes())
    }

    /// Seed callback-free symbolic ownership with exact alias bytes.
    pub fn symbolize_memory_without_callbacks_bytes(
        &mut self,
        memory: &MemoryAccess,
        alias: Vec<u8>,
    ) -> Result<VariableHandle, String> {
        let state = self.state_mut()?;
        state
            .symbolic
            .symbolize_memory_bytes(&mut state.cpu, memory, alias)
    }

    /// Symbolize `register` with `alias`, returning its variable after both raw writes.
    /// Callback failures retain completed state and consumed variable/expression IDs.
    pub fn symbolize_register(
        &mut self,
        register: &Register,
        alias: String,
    ) -> Result<VariableHandle, String> {
        self.symbolize_register_bytes(register, alias.into_bytes())
    }

    /// Symbolize the operand with exact alias bytes before any staged callbacks.
    pub fn symbolize_register_bytes(
        &mut self,
        register: &Register,
        alias: Vec<u8>,
    ) -> Result<VariableHandle, String> {
        let state = self.state.as_ref().ok_or(NO_SYMBOLIC)?;
        let parent = state.cpu.get_register(register.get_parent())?;
        let concrete = self.read_register(register, true)?;
        if !register.is_mutable() {
            return Err("SymbolicEngine::symbolizeRegister(): This register is immutable".into());
        }
        let (variable, node) = self
            .state_mut()?
            .symbolic
            .begin_register_symbolization_bytes(register, alias)?;
        let is_flag = self
            .cpu()?
            .get_register(register.get_id())
            .is_ok_and(|canonical| canonical.get_bit_size() == 1);
        let root = SymbolicRegistry::insert_register_ast_with_reader(
            &self.ast.clone(),
            register,
            &parent,
            is_flag,
            &node,
            false,
            |parent| self.register_ast(parent),
        )?;
        // Native's variable-node argument expires after insertion; only the root retains it.
        drop(node);
        let origin = self
            .state()?
            .symbolic
            .update_register_variable_value(&variable, &concrete)?;
        let origin = self.register_by_id(origin)?;
        self.write_symbolic_register(&origin, &concrete)?;
        let expression = self.new_expression_with_callbacks(Some(&root), 1, String::new())?;
        let state = self.state_mut()?;
        let value =
            state
                .symbolic
                .assign_register_expression(&mut state.cpu, &expression, &parent)?;
        if let Some(value) = value {
            self.write_symbolic_register(&parent, &value)?;
        }
        // Native binds the insertion temporary through assignment, even after root replacement.
        drop(root);
        Ok(variable)
    }

    fn write_symbolic_register(
        &mut self,
        register: &Register,
        value: &BigUint,
    ) -> Result<(), String> {
        // Ordinary Context writes concretize the owner; these native raw writes must retain it.
        self.cpu()?
            .validate_register_write(register.get_bit_size(), value)?;
        self.dispatch(
            true,
            CallbackKind::RegisterWrite,
            |c| &c.register_write,
            |hook, owner| hook(owner, register, value),
        )?;
        self.write_register_state(register, value)
    }

    /// Seed symbolic state through the existing callback-free registry operation.
    pub fn symbolize_register_without_callbacks(
        &mut self,
        register: &Register,
        alias: String,
    ) -> Result<VariableHandle, String> {
        self.symbolize_register_without_callbacks_bytes(register, alias.into_bytes())
    }

    /// Seed callback-free symbolic ownership with exact alias bytes.
    pub fn symbolize_register_without_callbacks_bytes(
        &mut self,
        register: &Register,
        alias: Vec<u8>,
    ) -> Result<VariableHandle, String> {
        let state = self.state_mut()?;
        state
            .symbolic
            .symbolize_register_bytes(&mut state.cpu, register, alias)
    }

    pub fn symbolic_register(
        &mut self,
        register: &Register,
    ) -> Result<Option<ExpressionHandle>, String> {
        let state = self.state.as_mut().ok_or(NO_SYMBOLIC)?;
        state.symbolic.symbolic_register(&state.cpu, register)
    }

    pub fn is_register_symbolized(&mut self, register: &Register) -> Result<bool, String> {
        let state = self.state.as_mut().ok_or(NO_SYMBOLIC)?;
        state.symbolic.is_register_symbolized(&state.cpu, register)
    }

    /// Clear `register`'s valid parent owner; fail if the symbolic engine is undefined.
    /// Retained expression and AST references keep their existing ownership.
    pub fn concretize_register(&mut self, register: &Register) -> Result<(), String> {
        let state = self.state.as_mut().ok_or(NO_SYMBOLIC)?;
        state.symbolic.concretize_register(&state.cpu, register);
        Ok(())
    }

    /// Clear every register owner, preserving physical state and IDs; require an engine.
    pub fn concretize_all_registers(&mut self) -> Result<(), String> {
        let state = self.state.as_mut().ok_or(NO_SYMBOLIC)?;
        state.symbolic.concretize_all_registers(&state.cpu);
        Ok(())
    }

    /// Clear array, byte and aligned owners without reads or allocation; require an engine.
    pub fn concretize_all_memory(&mut self) -> Result<(), String> {
        self.state
            .as_mut()
            .ok_or(NO_SYMBOLIC)?
            .symbolic
            .concretize_all_memory();
        Ok(())
    }

    /// Update a register variable and its physical register without discarding its owner.
    pub fn set_concrete_register_variable(
        &mut self,
        variable: &VariableHandle,
        value: BigUint,
    ) -> Result<(), String> {
        let state = self.state_mut()?;
        state
            .symbolic
            .set_concrete_register_variable(&mut state.cpu, variable, value)
    }

    /// Update a retained memory variable and its physical bytes without discarding its owner.
    pub fn set_concrete_memory_variable(
        &mut self,
        variable: &VariableHandle,
        value: BigUint,
    ) -> Result<(), String> {
        let state = self.state_mut()?;
        state
            .symbolic
            .set_concrete_memory_variable(&mut state.cpu, variable, value)
    }
}

fn addresses(base: u64, size: usize) -> impl Iterator<Item = u64> {
    (0..size).map(move |offset| base.wrapping_add(offset as u64))
}

/// Scoped access to the owning Context during concrete or symbolic callbacks.
pub struct CallbackContext<'a> {
    owner: &'a mut ArmContext,
}

impl CallbackContext<'_> {
    /// Export `expression` through the live owner's Python lifter, returning its text or error.
    pub fn lift_to_python(
        &self,
        expression: Option<&ExpressionHandle>,
        instruction_comments: bool,
    ) -> Result<String, String> {
        self.owner.lift_to_python(expression, instruction_comments)
    }

    /// Export `expression` through the live owner's SMT lifter with optional assertions/comments.
    pub fn lift_to_smt(
        &self,
        expression: Option<&ExpressionHandle>,
        assertions: bool,
        instruction_comments: bool,
    ) -> Result<String, String> {
        self.owner
            .lift_to_smt(expression, assertions, instruction_comments)
    }

    /// Decode `address` through the owner with its live mutable `filter` and current CPU.
    /// Return a block or error with the owner's cursor, copy, capacity and retained-state rules.
    pub fn disassemble_with_filter<F>(
        &mut self,
        address: u64,
        filter: Option<&mut F>,
    ) -> Result<BasicBlock, String>
    where
        F: FnMut(&mut CallbackContext<'_>, &mut Vec<Instruction>) -> Result<bool, String> + ?Sized,
    {
        self.owner.disassemble_with_filter(address, filter)
    }

    /// Decode from `address` through the owner, including its first control-flow instruction.
    /// Return its block or error with the same copy, capacity and retained-state rules.
    pub fn disassemble_until_control_flow(&mut self, address: u64) -> Result<BasicBlock, String> {
        self.owner.disassemble_until_control_flow(address)
    }

    /// Decode live `block` values from `address` through the owning Context and its current CPU.
    /// Return its first error with the same cursor, partial writes and retained-state rules.
    pub fn disassemble_block(
        &mut self,
        block: &mut BasicBlock,
        address: u64,
    ) -> Result<(), String> {
        self.owner.disassemble_block(block, address)
    }

    /// Decode up to `count` instructions from `address` through the owning Context.
    /// Return its vector or error with the same copy, capacity and retained-state rules.
    pub fn disassemble_memory(
        &mut self,
        address: u64,
        count: usize,
    ) -> Result<Vec<Instruction>, String> {
        self.owner.disassemble_memory(address, count)
    }

    /// Decode `instruction` through the owner, retaining its CPU, IT state and callbacks.
    /// Return the same partial-update and error behavior as owning Context disassembly.
    pub fn disassemble(&mut self, instruction: &mut Instruction) -> Result<(), String> {
        self.owner.disassemble(instruction)
    }

    /// Return the owner's current ARM32 Thumb flag, or false for other/unconfigured targets.
    pub fn is_thumb(&self) -> bool {
        self.owner.is_thumb()
    }

    /// Set the owner's ARM32 Thumb flag immediately; ignore other/unconfigured targets.
    /// A pending successful odd PC write can turn the flag on again after this callback.
    pub fn set_thumb(&mut self, thumb: bool) {
        self.owner.set_thumb(thumb);
    }

    /// Clear the owner's physical CPU state, returning unit or its unconfigured error.
    /// Retain engines and callbacks; pending access and LEA work follow their existing order.
    pub fn clear_architecture(&mut self) -> Result<(), String> {
        self.owner.clear_architecture()
    }

    /// Clear all registrations through the owning Context, without resetting suppression.
    /// Each erased traversal ends after its current callback and any LEA refresh succeed.
    /// Existing errors still propagate. Later registrations remain available to fresh dispatch.
    /// This active-clear behavior is a safe Rust extension, without native parity.
    pub fn clear_callbacks(&mut self) {
        self.owner.clear_callbacks();
    }

    /// Remove the earliest registration matching `kind` and `id`, or return the missing-ID error.
    /// Native parity covers entries which anchor no active traversal, including suspended ones.
    /// If a Rust caller removes an active anchor, its traversal ends after callback/LEA success;
    /// failures still propagate and concrete-kind suppression follows the existing rules.
    pub fn remove_callback(&mut self, kind: CallbackKind, id: CallbackId) -> Result<(), String> {
        self.owner.remove_callback(kind, id)
    }

    /// Append `callback` under `id`; new entries join any active memory-read traversal.
    pub fn on_memory_read(
        &mut self,
        id: CallbackId,
        callback: impl Fn(&mut CallbackContext<'_>, &MemoryAccess) -> Result<(), String> + 'static,
    ) {
        self.owner.on_memory_read(id, callback);
    }

    /// Append a mutable read `callback` under `id`, sharing the live operand and LEA refresh.
    pub fn on_memory_read_mut(
        &mut self,
        id: CallbackId,
        callback: impl Fn(&mut CallbackContext<'_>, &mut MemoryAccess) -> Result<(), String> + 'static,
    ) {
        self.owner.on_memory_read_mut(id, callback);
    }

    /// Append `callback` under `id`; duplicate identities retain insertion order.
    pub fn on_register_read(
        &mut self,
        id: CallbackId,
        callback: impl Fn(&mut CallbackContext<'_>, &Register) -> Result<(), String> + 'static,
    ) {
        self.owner.on_register_read(id, callback);
    }

    /// Append a memory-write `callback` under `id` without changing suppression state.
    pub fn on_memory_write(
        &mut self,
        id: CallbackId,
        callback: impl Fn(&mut CallbackContext<'_>, &MemoryAccess, &BigUint) -> Result<(), String>
        + 'static,
    ) {
        self.owner.on_memory_write(id, callback);
    }

    /// Append a register-write `callback` under `id`, immediately visible to nested calls.
    pub fn on_register_write(
        &mut self,
        id: CallbackId,
        callback: impl Fn(&mut CallbackContext<'_>, &Register, &BigUint) -> Result<(), String> + 'static,
    ) {
        self.owner.on_register_write(id, callback);
    }

    /// Append `callback` under `id`; its returned owner feeds the next symbolic entry.
    /// Callers must bound recursive registration and symbolic reentry themselves.
    pub fn on_symbolic_simplification(
        &mut self,
        id: CallbackId,
        callback: impl Fn(
            &mut CallbackContext<'_>,
            Option<&NodeHandle>,
        ) -> Result<Option<NodeHandle>, String>
        + 'static,
    ) {
        self.owner.on_symbolic_simplification(id, callback);
    }

    /// Symbolize `size` ascending bytes through the owner, returning its first error.
    pub fn symbolize_memory_area(&mut self, address: u64, size: usize) -> Result<(), String> {
        self.owner.symbolize_memory_area(address, size)
    }

    /// Update a memory variable through the existing callback-free value synchronization API.
    pub fn set_concrete_memory_variable(
        &mut self,
        variable: &VariableHandle,
        value: BigUint,
    ) -> Result<(), String> {
        self.owner.set_concrete_memory_variable(variable, value)
    }

    /// Symbolize `memory` through the owning Context and return its outer variable.
    pub fn symbolize_memory(
        &mut self,
        memory: &mut MemoryAccess,
        alias: String,
    ) -> Result<VariableHandle, String> {
        self.symbolize_memory_bytes(memory, alias.into_bytes())
    }

    /// Symbolize the operand with exact alias bytes before any staged callbacks.
    pub fn symbolize_memory_bytes(
        &mut self,
        memory: &mut MemoryAccess,
        alias: Vec<u8>,
    ) -> Result<VariableHandle, String> {
        self.owner.symbolize_memory_bytes(memory, alias)
    }

    /// Clone the owner's AST context for constructing callback replacement nodes.
    pub fn ast_context(&self) -> ContextHandle {
        self.owner.ast_context()
    }

    /// Read the owner's current `mode` flag without dispatching callbacks.
    pub fn is_mode_enabled(&self, mode: Mode) -> bool {
        self.owner.is_mode_enabled(mode)
    }

    /// Set the owner's shared `mode` to `enabled`, immediately affecting later operations.
    pub fn set_mode(&mut self, mode: Mode, enabled: bool) {
        self.owner.set_mode(mode, enabled);
    }

    /// Clear the owner's shared flags without resetting engines or callback suppression.
    pub fn clear_modes(&mut self) {
        self.owner.clear_modes();
    }

    /// Simplify `root` through the owning Context, allowing bounded nested symbolic callbacks.
    pub fn simplify(&mut self, root: Option<&NodeHandle>) -> Result<NodeHandle, String> {
        self.owner.simplify(root)
    }

    /// Dispatch `kind` on the optional `node` through the owning Context without a tree walk.
    pub fn process_ast_callbacks(
        &mut self,
        kind: CallbackKind,
        node: Option<&NodeHandle>,
    ) -> Result<Option<NodeHandle>, String> {
        self.owner.process_ast_callbacks(kind, node)
    }

    /// Allocate a volatile expression through the owner's callback-safe staged path.
    pub fn new_expression(
        &mut self,
        root: Option<&NodeHandle>,
        comment: String,
    ) -> Result<ExpressionHandle, String> {
        self.owner.new_expression(root, comment)
    }

    /// Allocate byte metadata through the owner's staged callback/auxiliary path.
    pub fn new_expression_bytes(
        &mut self,
        root: Option<&NodeHandle>,
        comment: Vec<u8>,
    ) -> Result<ExpressionHandle, String> {
        self.owner.new_expression_bytes(root, comment)
    }

    /// Create a volatile expression while permitting nested appends to the same instruction.
    pub fn create_volatile_expression(
        &mut self,
        instruction: &InstructionHandle,
        root: Option<&NodeHandle>,
        comment: String,
    ) -> Result<ExpressionHandle, String> {
        self.create_volatile_expression_bytes(instruction, root, comment.into_bytes())
    }

    /// Create the expression with exact comment bytes through the same staged operation.
    pub fn create_volatile_expression_bytes(
        &mut self,
        instruction: &InstructionHandle,
        root: Option<&NodeHandle>,
        comment: Vec<u8>,
    ) -> Result<ExpressionHandle, String> {
        self.owner
            .create_volatile_expression_bytes(instruction, root, comment)
    }

    /// Create a register expression through the owner's active callback suppression boundary.
    pub fn create_register_expression(
        &mut self,
        instruction: &InstructionHandle,
        node: &NodeHandle,
        register: &Register,
        comment: String,
    ) -> Result<ExpressionHandle, String> {
        self.create_register_expression_bytes(instruction, node, register, comment.into_bytes())
    }

    /// Create the expression with exact comment bytes through the same staged operation.
    pub fn create_register_expression_bytes(
        &mut self,
        instruction: &InstructionHandle,
        node: &NodeHandle,
        register: &Register,
        comment: Vec<u8>,
    ) -> Result<ExpressionHandle, String> {
        self.owner
            .create_register_expression_bytes(instruction, node, register, comment)
    }

    /// Create a memory expression through the owner's active callback suppression boundary.
    pub fn create_memory_expression(
        &mut self,
        instruction: &InstructionHandle,
        node: &NodeHandle,
        memory: &MemoryAccess,
        comment: String,
    ) -> Result<ExpressionHandle, String> {
        self.create_memory_expression_bytes(instruction, node, memory, comment.into_bytes())
    }

    /// Create the expression with exact comment bytes through the same staged operation.
    pub fn create_memory_expression_bytes(
        &mut self,
        instruction: &InstructionHandle,
        node: &NodeHandle,
        memory: &MemoryAccess,
        comment: Vec<u8>,
    ) -> Result<ExpressionHandle, String> {
        self.owner
            .create_memory_expression_bytes(instruction, node, memory, comment)
    }

    /// Dispatch a memory/register destination while allowing nested instruction publication.
    pub fn create_expression(
        &mut self,
        instruction: &InstructionHandle,
        node: &NodeHandle,
        destination: &OperandWrapper,
        comment: String,
    ) -> Result<ExpressionHandle, String> {
        self.create_expression_bytes(instruction, node, destination, comment.into_bytes())
    }

    /// Dispatch memory/register creation with exact comment bytes.
    pub fn create_expression_bytes(
        &mut self,
        instruction: &InstructionHandle,
        node: &NodeHandle,
        destination: &OperandWrapper,
        comment: Vec<u8>,
    ) -> Result<ExpressionHandle, String> {
        self.owner
            .create_expression_bytes(instruction, node, destination, comment)
    }

    /// Borrow existing callback-free registry state during this scoped callback.
    pub fn symbolic_registry_mut(&mut self) -> Result<&mut SymbolicRegistry, String> {
        self.owner.symbolic_registry_mut()
    }

    /// Snapshot the current symbolic owner without dispatching another concrete read.
    pub fn symbolic_register(
        &mut self,
        register: &Register,
    ) -> Result<Option<ExpressionHandle>, String> {
        self.owner.symbolic_register(register)
    }

    /// Remove an expression while preserving native concretization and registry semantics.
    pub fn remove_symbolic_expression(
        &mut self,
        expression: &ExpressionHandle,
    ) -> Result<(), String> {
        self.owner.remove_symbolic_expression(expression)
    }

    /// Read memory through the owner's suppression boundary, retaining operand refresh.
    pub fn memory_ast(&mut self, memory: &mut MemoryAccess) -> Result<NodeHandle, String> {
        self.owner.memory_ast(memory)
    }

    /// Dispatch the wrapper's active payload through the owning Context.
    pub fn operand_ast(&mut self, operand: &mut OperandWrapper) -> Result<NodeHandle, String> {
        self.owner.operand_ast(operand)
    }

    /// Append a completed decorated register read through the owning Context.
    pub fn register_ast_for_instruction(
        &mut self,
        instruction: &mut Instruction,
        register: &Register,
    ) -> Result<NodeHandle, String> {
        self.owner
            .register_ast_for_instruction(instruction, register)
    }

    /// Append a completed immediate read through the owning Context.
    pub fn immediate_ast_for_instruction(
        &mut self,
        instruction: &mut Instruction,
        immediate: &Immediate,
    ) -> Result<NodeHandle, String> {
        self.owner
            .immediate_ast_for_instruction(instruction, immediate)
    }

    /// Publish a load and its sequential implicit inputs through the owning Context.
    pub fn memory_ast_for_instruction(
        &mut self,
        instruction: &mut Instruction,
        memory: &mut MemoryAccess,
    ) -> Result<NodeHandle, String> {
        self.owner.memory_ast_for_instruction(instruction, memory)
    }

    /// Append the active wrapper payload while retaining its memory mutations.
    pub fn operand_ast_for_instruction(
        &mut self,
        instruction: &mut Instruction,
        operand: &mut OperandWrapper,
    ) -> Result<NodeHandle, String> {
        self.owner.operand_ast_for_instruction(instruction, operand)
    }

    /// Build a register AST through the owner's active callback suppression boundary.
    pub fn register_ast(&mut self, register: &Register) -> Result<NodeHandle, String> {
        self.owner.register_ast(register)
    }

    /// Build an immediate AST with the owner's modes and extra register reads.
    pub fn immediate_ast(&mut self, immediate: &Immediate) -> Result<NodeHandle, String> {
        self.owner.immediate_ast(immediate)
    }

    /// Symbolize `register` through the owner's staged callbacks and return its variable.
    pub fn symbolize_register(
        &mut self,
        register: &Register,
        alias: String,
    ) -> Result<VariableHandle, String> {
        self.symbolize_register_bytes(register, alias.into_bytes())
    }

    /// Symbolize the operand with exact alias bytes before any staged callbacks.
    pub fn symbolize_register_bytes(
        &mut self,
        register: &Register,
        alias: Vec<u8>,
    ) -> Result<VariableHandle, String> {
        self.owner.symbolize_register_bytes(register, alias)
    }

    /// Change symbolic ownership without recursively dispatching concrete callbacks.
    pub fn symbolize_register_without_callbacks(
        &mut self,
        register: &Register,
        alias: String,
    ) -> Result<VariableHandle, String> {
        self.symbolize_register_without_callbacks_bytes(register, alias.into_bytes())
    }

    /// Seed callback-free symbolic ownership with exact alias bytes.
    pub fn symbolize_register_without_callbacks_bytes(
        &mut self,
        register: &Register,
        alias: Vec<u8>,
    ) -> Result<VariableHandle, String> {
        self.owner
            .symbolize_register_without_callbacks_bytes(register, alias)
    }

    /// Concretize memory through the owner without rewriting its physical bytes.
    pub fn concretize_memory(&mut self, memory: &MemoryAccess) -> Result<(), String> {
        self.owner.concretize_memory(memory)
    }

    /// Remove current symbolic ownership through the callback's owning Context.
    pub fn concretize_register(&mut self, register: &Register) -> Result<(), String> {
        self.owner.concretize_register(register)
    }

    /// Clear the owner's register slots without dispatching callbacks; require an engine.
    pub fn concretize_all_registers(&mut self) -> Result<(), String> {
        self.owner.concretize_all_registers()
    }

    /// Clear the owner's memory containers without reads or allocation; require an engine.
    pub fn concretize_all_memory(&mut self) -> Result<(), String> {
        self.owner.concretize_all_memory()
    }

    /// Borrow the owner's current taint state without dispatching callbacks.
    pub fn taint_engine(&self) -> Result<&TaintEngine, String> {
        self.owner.taint_engine()
    }

    /// Set the owner's `memory` taint during a callback and return the requested flag.
    pub fn set_memory_taint(
        &mut self,
        memory: &MemoryAccess,
        enabled: bool,
    ) -> Result<bool, String> {
        self.owner.set_memory_taint(memory, enabled)
    }

    /// Update a retained register variable and its concrete state during a callback.
    pub fn set_concrete_register_variable(
        &mut self,
        variable: &VariableHandle,
        value: BigUint,
    ) -> Result<(), String> {
        self.owner.set_concrete_register_variable(variable, value)
    }

    /// Rebuild the operand through its owning Context, including nested register callbacks.
    pub fn init_lea_ast(&mut self, memory: &mut MemoryAccess, force: bool) -> Result<(), String> {
        self.owner.init_lea_ast(memory, force)
    }

    /// Read through the owning Context and retain the operand's refreshed address and LEA.
    pub fn read_memory_with_lea(
        &mut self,
        memory: &mut MemoryAccess,
        callbacks: bool,
    ) -> Result<BigUint, String> {
        self.owner.read_memory_with_lea(memory, callbacks)
    }
    pub fn register(&self, name: &str) -> Result<Register, String> {
        self.owner.register(name)
    }

    pub fn read_register(
        &mut self,
        register: &Register,
        callbacks: bool,
    ) -> Result<BigUint, String> {
        self.owner.read_register(register, callbacks)
    }

    pub fn write_register(
        &mut self,
        register: &Register,
        value: &BigUint,
        callbacks: bool,
    ) -> Result<(), String> {
        self.owner.write_register(register, value, callbacks)
    }

    pub fn read_memory(
        &mut self,
        memory: &MemoryAccess,
        callbacks: bool,
    ) -> Result<BigUint, String> {
        self.owner.read_memory(memory, callbacks)
    }

    pub fn read_byte(&mut self, address: u64, callbacks: bool) -> Result<u8, String> {
        self.owner.read_byte(address, callbacks)
    }

    /// Clear the owner's concrete bytes selected by `memory`, retaining symbolic state.
    /// Return the owning clear operation's architecture error or successful unit.
    pub fn clear_memory(&mut self, memory: &MemoryAccess) -> Result<(), String> {
        self.owner.clear_memory(memory)
    }

    pub fn read_memory_area(
        &mut self,
        address: u64,
        size: usize,
        callbacks: bool,
    ) -> Result<Vec<u8>, String> {
        self.owner.read_memory_area(address, size, callbacks)
    }

    pub fn write_memory(
        &mut self,
        memory: &MemoryAccess,
        value: &BigUint,
        callbacks: bool,
    ) -> Result<(), String> {
        self.owner.write_memory(memory, value, callbacks)
    }

    pub fn write_byte(&mut self, address: u64, value: u8, callbacks: bool) -> Result<(), String> {
        self.owner.write_byte(address, value, callbacks)
    }

    pub fn write_memory_area(
        &mut self,
        address: u64,
        bytes: &[u8],
        callbacks: bool,
    ) -> Result<(), String> {
        self.owner.write_memory_area(address, bytes, callbacks)
    }

    pub fn symbolic_registry(&self) -> Result<&SymbolicRegistry, String> {
        self.owner.symbolic_registry()
    }

    pub fn is_register_symbolized(&mut self, register: &Register) -> Result<bool, String> {
        self.owner.is_register_symbolized(register)
    }

    /// Write through the CPU directly, bypassing dispatch and symbolic synchronization.
    pub fn write_raw_byte(&mut self, address: u64, value: u8) -> Result<(), String> {
        self.owner
            .cpu_mut()?
            .write_concrete_memory_area(address, &[value]);
        Ok(())
    }
}
