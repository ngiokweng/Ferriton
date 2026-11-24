//! Differential observations of callback-aware instruction memory allocation in binding-free cores.
#![forbid(unsafe_code)]

use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackContext, CallbackId, CallbackKind, InstructionHandle,
};
use ferriton_ast_foundation_core::{
    AstContext, ExpressionHandle, Instruction, MemoryAccess, NodeHandle, NodeType, OperandWrapper,
    VariableHandle,
};
use ferriton_modes_core::Mode;
use ferriton_symbolic_variable_core::VariableKind;
use num_bigint::BigUint;
use serde_json::{Value, json, value::RawValue};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::Rc,
};

const INVALID: &str = "\"invalid request\"";
const MODES: [&str; 24] = [
    "plain",
    "replace",
    "wrong_width",
    "null_return",
    "symbolic_failure",
    "nested_volatile",
    "nested_memory",
    "dropped_nested",
    "metadata",
    "read_failure",
    "read_nested",
    "read_nested_failure",
    "write_failure",
    "write_nested",
    "write_mutation",
    "only_symbolized",
    "symbolic_store",
    "remove_owner",
    "extension",
    "array_width",
    "bad_lea",
    "narrow_input",
    "large_fit",
    "large_overflow",
];

fn number(value: BigUint) -> Result<Value, String> {
    serde_json::from_str(&value.to_string()).map_err(|error| error.to_string())
}

#[derive(Clone, Default)]
struct Trace(Rc<RefCell<Vec<Value>>>);
impl Trace {
    fn row(&self, row: Value) {
        self.0.borrow_mut().push(row);
    }
    fn expression(&self, label: &str, expression: Option<&ExpressionHandle>) -> Result<(), String> {
        let Some(expression) = expression else {
            self.row(json!([label, -1]));
            return Ok(());
        };
        let root = expression.root()?;
        let origin = expression.origin_memory();
        self.row(json!([
            label,
            expression.id(),
            expression.kind(),
            origin.address(),
            origin.size(),
            expression.comment(),
            expression.address(),
            expression.disassembly(),
            root.node_type() as u32,
            root.bitvector_size(),
            number(root.evaluate())?,
            root.is_symbolized()
        ]));
        if root.node_type() == NodeType::Store {
            let children = root.children();
            let index = children
                .get(1)
                .and_then(Option::as_ref)
                .ok_or("Missing STORE index")?;
            let value = children
                .get(2)
                .and_then(Option::as_ref)
                .ok_or("Missing STORE value")?;
            self.row(json!([
                "store-index",
                label,
                expression.id(),
                index.bitvector_size(),
                number(index.evaluate())?,
                index.is_symbolized(),
                value.bitvector_size(),
                number(value.evaluate())?
            ]));
        }
        Ok(())
    }
}

// Owning and scoped Contexts expose these snapshots without invoking user code.
macro_rules! snapshot {
    ($trace:expr, $label:expr, $owner:expr, $memory:expr, $instruction:expr) => {{
        let mut physical = Vec::new();
        let mut owners = Vec::new();
        for offset in 0..$memory.size() {
            let at = $memory.address().wrapping_add(u64::from(offset));
            physical.push(number(
                $owner.read_memory(&MemoryAccess::new(at, 1)?, false)?,
            )?);
            owners.push(
                $owner
                    .symbolic_registry()?
                    .symbolic_memory_byte(at)
                    .map_or(-1i64, |expression| expression.id() as i64),
            );
        }
        let mut live = $owner
            .symbolic_registry_mut()?
            .expressions()
            .into_keys()
            .collect::<Vec<_>>();
        live.sort_unstable();
        let instruction = $instruction
            .try_borrow()
            .map_err(|error| error.to_string())?;
        $trace.row(json!([
            $label,
            physical,
            owners,
            live,
            instruction.reads().len(),
            instruction.stores().len(),
            instruction.expressions().len()
        ]));
    }};
}

#[derive(Default)]
struct State {
    depth: Cell<u32>,
    visits: Cell<u32>,
    allocations: Cell<u32>,
    remaining: Cell<u32>,
    fired: Cell<bool>,
    kept: RefCell<Vec<ExpressionHandle>>,
}
impl State {
    fn nested(
        &self,
        owner: &mut CallbackContext<'_>,
        instruction: &InstructionHandle,
        trace: &Trace,
        memory: bool,
    ) -> Result<(), String> {
        self.depth.set(self.depth.get() + 1);
        let node = AstContext::bitvector(&owner.ast_context(), 9u32.into(), 8)?;
        let expression = if memory {
            owner.create_memory_expression(
                instruction,
                &node,
                &MemoryAccess::new(0x3000, 1)?,
                "nested memory".into(),
            )?
        } else {
            owner.create_volatile_expression(instruction, Some(&node), "nested volatile".into())?
        };
        self.kept.borrow_mut().push(expression.clone());
        trace.expression("nested", Some(&expression))?;
        self.depth.set(self.depth.get() - 1);
        Ok(())
    }
    fn allocation_root(
        &self,
        node: &NodeHandle,
        selected: u32,
        trace: &Trace,
    ) -> Result<bool, String> {
        if self.depth.get() != 0 {
            return Ok(false);
        }
        if self.remaining.get() != 0 {
            self.remaining.set(self.remaining.get() - 1);
            return Ok(false);
        }
        let allocation = self.allocations.get();
        trace.row(json!([
            "allocation",
            allocation,
            node.node_type() as u32,
            node.bitvector_size(),
            number(node.evaluate())?
        ]));
        self.allocations.set(allocation + 1);
        let (mut count, mut pending) = (0, vec![node.clone()]);
        while let Some(node) = pending.pop() {
            count += 1;
            pending.extend(
                node.children()
                    .into_iter()
                    .flatten()
                    .filter(|child| child.bitvector_size() != 0),
            );
        }
        self.remaining.set(count - 1);
        Ok(allocation == selected && !self.fired.get())
    }
}

struct Fixture {
    context: ArmContext,
    instruction: InstructionHandle,
    memory: MemoryAccess,
    trace: Trace,
    state: Rc<State>,
}
impl Fixture {
    fn retry_write(&mut self, memory: &MemoryAccess) -> Result<(), String> {
        if !self.context.is_mode_enabled(Mode::MemoryArray) {
            return self.context.write_memory(memory, &3u32.into(), true);
        }
        // Automatic concretization allocation remains a separate production unit.
        // Replay this fixture-only tail with the existing raw scoped writer and allocator.
        let address = memory.address();
        self.context
            .on_memory_read(CallbackId(99), move |owner, _| {
                owner.write_raw_byte(address, 3)
            });
        self.context.read_byte(address, true)?;
        self.context
            .remove_callback(CallbackKind::MemoryRead, CallbackId(99))?;
        let ast = self.context.ast_context();
        let cell = {
            let array = self
                .context
                .symbolic_registry()?
                .current_memory_array()
                .ok_or("Missing retry array")?;
            let reference = AstContext::reference(&ast, array)?;
            let byte = AstContext::bitvector(&ast, 3u32.into(), 8)?;
            AstContext::store(&ast, &reference, address.into(), &byte)?
        };
        let expression = self
            .context
            .new_expression(Some(&cell), "Concretization".into())?;
        expression.set_type(0);
        expression.set_origin_memory(memory);
        let registry = self.context.symbolic_registry_mut()?;
        registry.install_memory_array(&expression);
        registry.concretize_memory_with_array(&Aarch64Cpu::new(), memory, false)
    }

    fn new(request: &Request) -> Result<Self, String> {
        let mut context = ArmContext::new();
        context.set_architecture(request.arch);
        let size = [1, 4, 64, 4][request.target];
        let address = if request.target == 3 {
            u64::MAX - 1
        } else {
            0x1000
        };
        let mut memory = MemoryAccess::new(address, size)?;
        let names = if request.arch == Architecture::Arm32 {
            ["r3", "r1", "r2"]
        } else {
            ["x3", "x1", "x2"]
        };
        *memory.segment_mut() = context.register(names[0])?;
        *memory.base_mut() = context.register(names[1])?;
        *memory.index_mut() = context.register(names[2])?;
        for offset in 0..size {
            context.write_byte(
                address.wrapping_add(u64::from(offset)),
                (0x70 + offset % 16) as u8,
                false,
            )?;
        }
        context.write_register(memory.base(), &0x1000u32.into(), false)?;
        context.write_register(memory.index(), &4u32.into(), false)?;
        let mut instruction = Instruction::default();
        instruction.set_address(0x400);
        instruction.set_disassembly("memory allocation".into());
        Ok(Self {
            context,
            instruction: Rc::new(RefCell::new(instruction)),
            memory,
            trace: Trace::default(),
            state: Rc::default(),
        })
    }
    fn variable(
        &mut self,
        width: u32,
        alias: &str,
        value: BigUint,
    ) -> Result<(VariableHandle, NodeHandle), String> {
        let variable = self.context.symbolic_registry_mut()?.new_variable(
            VariableKind::Undefined,
            0,
            width,
            alias.into(),
        )?;
        let ast = self.context.ast_context();
        let node = AstContext::variable(&ast, variable.clone())?;
        AstContext::update_variable(&ast, variable.borrow().get_name(), value)?;
        Ok((variable, node))
    }
    fn install(
        &mut self,
        mode: usize,
        selected: u32,
        source: Option<VariableHandle>,
        input: &NodeHandle,
    ) {
        let (trace, state, memory, instruction) = (
            self.trace.clone(),
            self.state.clone(),
            self.memory.clone(),
            self.instruction.clone(),
        );
        self.context
            .on_register_read(CallbackId(0), move |owner, register| {
                trace.row(json!(["read", state.depth.get(), register.get_name()]));
                snapshot!(trace, "read-state", owner, memory, instruction);
                if state.depth.get() == 0 && !state.fired.get() && matches!(mode, 9..=11) {
                    state.fired.set(true);
                    if mode != 9 {
                        state.nested(owner, &instruction, &trace, false)?;
                    }
                    if mode != 10 {
                        return Err("memory allocation read failure".into());
                    }
                }
                Ok(())
            });
        let (trace, state, memory, instruction, input) = (
            self.trace.clone(),
            self.state.clone(),
            self.memory.clone(),
            self.instruction.clone(),
            input.clone(),
        );
        self.context
            .on_memory_write(CallbackId(0), move |owner, destination, value| {
                trace.row(json!([
                    "write",
                    state.depth.get(),
                    destination.address(),
                    destination.size(),
                    number(value.clone())?
                ]));
                snapshot!(trace, "write-state", owner, memory, instruction);
                if state.depth.get() != 0 || state.fired.get() {
                    return Ok(());
                }
                if matches!(mode, 12..=14) {
                    state.fired.set(true);
                    if mode == 12 {
                        return Err("memory allocation write failure".into());
                    }
                    if mode == 13 {
                        state.nested(owner, &instruction, &trace, false)?;
                    }
                    if mode == 14 {
                        let source = source.as_ref().ok_or("Missing source variable")?;
                        owner
                            .symbolic_registry()?
                            .set_concrete_variable_value(source, 1u32.into())?;
                        trace.row(json!(["mutated-source", number(input.evaluate())?]));
                    }
                }
                Ok(())
            });
        let (trace, state, memory, instruction) = (
            self.trace.clone(),
            self.state.clone(),
            self.memory.clone(),
            self.instruction.clone(),
        );
        self.context
            .on_symbolic_simplification(CallbackId(0), move |owner, node| {
                let node = node.ok_or("Missing symbolic callback node")?;
                let trigger = state.allocation_root(node, selected, &trace)?;
                state.visits.set(state.visits.get() + 1);
                trace.row(json!([
                    "visit",
                    state.visits.get(),
                    state.depth.get(),
                    node.node_type() as u32,
                    node.bitvector_size(),
                    number(node.evaluate())?,
                    node.is_symbolized()
                ]));
                snapshot!(trace, "visit-state", owner, memory, instruction);
                if !trigger || !matches!(mode, 1..=8 | 17 | 19) {
                    return Ok(Some(node.clone()));
                }
                state.fired.set(true);
                trace.row(json!(["trigger", selected]));
                let ast = owner.ast_context();
                if matches!(mode, 1 | 2 | 19) {
                    state.remaining.set(0);
                    return Ok(Some(match mode {
                        1 => AstContext::bitvector(
                            &ast,
                            2u32.into(),
                            if node.bitvector_size() == 0 {
                                8
                            } else {
                                node.bitvector_size()
                            },
                        )?,
                        2 => AstContext::bitvector(&ast, 1u32.into(), 1)?,
                        _ => AstContext::array(&ast, 8),
                    }));
                }
                if mode == 3 {
                    return Ok(None);
                }
                if matches!(mode, 4..=6) {
                    state.nested(owner, &instruction, &trace, mode == 6)?;
                    if mode == 4 {
                        return Err("memory allocation symbolic failure".into());
                    }
                }
                if mode == 7 {
                    state.depth.set(state.depth.get() + 1);
                    let node = AstContext::bitvector(&ast, 9u32.into(), 8)?;
                    let expression = owner.new_expression(Some(&node), "dropped nested".into())?;
                    trace.expression("dropped", Some(&expression))?;
                    state.depth.set(state.depth.get() - 1);
                }
                if mode == 8 {
                    let mut instruction = instruction
                        .try_borrow_mut()
                        .map_err(|error| error.to_string())?;
                    instruction.set_address(0x500);
                    instruction.set_disassembly("callback memory allocation".into());
                }
                if mode == 17 {
                    // With array=false, this existing helper never reads its CPU parameter.
                    owner
                        .symbolic_registry_mut()?
                        .concretize_memory_with_array(&Aarch64Cpu::new(), &memory, false)?;
                    snapshot!(trace, "removed-state", owner, memory, instruction);
                }
                Ok(Some(node.clone()))
            });
    }
    fn run(&mut self, request: &Request) -> Result<(), String> {
        let ast = self.context.ast_context();
        let size = self.memory.size();
        self.context
            .set_mode(Mode::MemoryArray, request.storage >= 2);
        self.context
            .set_mode(Mode::AlignedMemory, matches!(request.storage, 1 | 3));
        self.context
            .set_mode(Mode::SymbolizeStore, request.mode == 16);
        let mut value = BigUint::from(0u32);
        for offset in 0..size {
            value |= BigUint::from(1 + offset % 16) << (offset * 8);
        }
        let width = size * 8 - u32::from(request.mode == 21)
            + if matches!(request.mode, 22 | 23) {
                8
            } else {
                0
            };
        if request.mode == 23 {
            value |= BigUint::from(1u32) << (size * 8);
        }
        if request.mode == 21 {
            value &= (BigUint::from(1u32) << width) - 1u32;
        }
        let (source, mut input) = if request.symbolic != 0 || request.mode == 14 {
            let (source, input) = self.variable(width, "source", value)?;
            (Some(source), input)
        } else {
            (None, AstContext::bitvector(&ast, value, width)?)
        };
        if request.mode == 18 && size > 1 {
            input = AstContext::zx(
                &ast,
                size * 8 - 8,
                &AstContext::bitvector(&ast, 7u32.into(), 8)?,
            )?;
        }
        let _address_variable = if request.mode == 16 {
            let (variable, lea) = self.variable(
                self.context.gpr_bit_size()?,
                "address",
                self.memory.address().into(),
            )?;
            self.memory.set_lea(Some(&lea));
            Some(variable)
        } else {
            None
        };
        if request.prepopulate != 0 {
            let root = AstContext::bitvector(&ast, 0x11u32.into(), size * 8)?;
            let prior = self.context.create_memory_expression(
                &self.instruction,
                &root,
                &self.memory,
                "prior".into(),
            )?;
            self.state.kept.borrow_mut().push(prior);
        }
        if request.mode == 20 {
            self.memory
                .set_lea(Some(&AstContext::bitvector(&ast, 0x1000u32.into(), 8)?));
        }
        self.context
            .set_mode(Mode::AstOptimizations, request.optimized != 0);
        self.context
            .set_mode(Mode::OnlyOnSymbolized, request.mode == 15);
        let prefix =
            u32::from(request.storage == 1 || request.storage >= 2 && request.prepopulate == 0);
        let selected = match request.stage {
            0 => 0,
            1 => prefix,
            2 => prefix + size / 2,
            3 => prefix + size - 1,
            _ => prefix + size,
        };
        self.trace.row(json!([
            "request",
            self.memory.address(),
            size,
            number(input.evaluate())?,
            input.bitvector_size(),
            input.is_symbolized(),
            selected
        ]));
        self.install(request.mode, selected, source, &input);
        snapshot!(
            self.trace,
            "before",
            self.context,
            self.memory,
            self.instruction
        );
        let result = if request.wrapper {
            self.context.create_expression(
                &self.instruction,
                &input,
                &OperandWrapper::from_memory(&self.memory),
                "outer memory".into(),
            )
        } else {
            self.context.create_memory_expression(
                &self.instruction,
                &input,
                &self.memory,
                "outer memory".into(),
            )
        };
        let _result = match result {
            Ok(expression) => {
                self.trace.expression("result", Some(&expression))?;
                Some(expression)
            }
            Err(error) => {
                self.trace.row(json!(["error", error]));
                None
            }
        };
        snapshot!(
            self.trace,
            "after",
            self.context,
            self.memory,
            self.instruction
        );
        for offset in 0..size {
            let at = self.memory.address().wrapping_add(u64::from(offset));
            self.trace.row(json!(["cell-address", offset, at]));
            self.trace.expression(
                "cell",
                self.context
                    .symbolic_registry()?
                    .symbolic_memory_byte(at)
                    .as_ref(),
            )?;
        }
        {
            let instruction = self
                .instruction
                .try_borrow()
                .map_err(|error| error.to_string())?;
            for expression in instruction.expressions() {
                self.trace.expression("attached", Some(expression))?;
            }
            for group in instruction.reads().groups() {
                for entry in group.members() {
                    let node = entry.node().ok_or("Missing read-effect node")?;
                    self.trace.row(json!([
                        "read-effect",
                        entry.value().get_name(),
                        number(node.evaluate())?,
                        node.bitvector_size()
                    ]));
                }
            }
            for group in instruction.stores().groups() {
                let mut entries = group.members().collect::<Vec<_>>();
                // Only normalize the established equivalent-key pointer tie.
                entries.sort_by_key(|entry| entry.node().is_some_and(|node| node.ptr_eq(&input)));
                for entry in entries {
                    let node = entry.node().ok_or("Missing store-effect node")?;
                    self.trace.row(json!([
                        "store-effect",
                        entry.value().address(),
                        entry.value().size(),
                        node.ptr_eq(&input),
                        number(node.evaluate())?
                    ]));
                }
            }
        }
        if matches!(request.mode, 9 | 11) {
            self.trace.row(json!([
                "retry-read",
                number(self.context.read_register(self.memory.base(), true)?)?
            ]));
        }
        if request.mode == 12 {
            let memory = MemoryAccess::new(self.memory.address(), 1)?;
            self.retry_write(&memory)?;
            self.trace.row(json!([
                "retry-write",
                number(self.context.read_memory(&memory, false)?)?
            ]));
        }
        self.context
            .remove_callback(CallbackKind::SymbolicSimplification, CallbackId(0))?;
        let root = AstContext::bitvector(&ast, 0u32.into(), 8)?;
        let probe = self
            .context
            .new_expression(Some(&root), "next ID probe".into())?;
        self.trace.row(json!(["next-id", probe.id()]));
        Ok(())
    }
}

struct Request {
    arch: Architecture,
    wrapper: bool,
    target: usize,
    storage: usize,
    mode: usize,
    optimized: u32,
    prepopulate: u32,
    stage: u32,
    symbolic: u32,
}
fn parse(text: &str) -> Option<Request> {
    let fields: BTreeMap<String, &RawValue> = serde_json::from_str(text).ok()?;
    if fields.len() != 9 {
        return None;
    }
    let string = |key: &str| serde_json::from_str::<String>(fields.get(key)?.get()).ok();
    let integer = |key: &str| match fields.get(key)?.get() {
        "-0" => Some(0),
        token => serde_json::from_str::<u32>(token).ok(),
    };
    let arch = match string("arch")?.as_str() {
        "arm32" => Architecture::Arm32,
        "aarch64" => Architecture::Aarch64,
        _ => return None,
    };
    let wrapper = match string("operation")?.as_str() {
        "direct" => false,
        "wrapper" => true,
        _ => return None,
    };
    let text = string("target")?;
    let target = ["byte", "word", "wide", "wrapping"]
        .iter()
        .position(|value| *value == text)?;
    let text = string("storage")?;
    let storage = ["bitvector", "aligned", "array", "array_aligned"]
        .iter()
        .position(|value| *value == text)?;
    let text = string("mode")?;
    let mode = MODES.iter().position(|value| *value == text)?;
    let (optimized, prepopulate, stage, symbolic) = (
        integer("optimized")?,
        integer("prepopulate")?,
        integer("stage")?,
        integer("symbolic")?,
    );
    (optimized < 2
        && prepopulate < 2
        && stage < 5
        && symbolic < 2
        && !(target == 2 && matches!(mode, 22 | 23)))
    .then_some(Request {
        arch,
        wrapper,
        target,
        storage,
        mode,
        optimized,
        prepopulate,
        stage,
        symbolic,
    })
}

/// Return exact native-compatible JSON observations for `request`, or invalid-request JSON text.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(request) = parse(&request) else {
        return Ok(INVALID.into());
    };
    let mut fixture = Fixture::new(&request)?;
    if let Err(error) = fixture.run(&request) {
        return serde_json::to_string(&json!([["fixture-error", error]]))
            .map_err(|error| error.to_string());
    }
    serde_json::to_string(&Value::Array(fixture.trace.0.borrow().clone()))
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn callback_count(root: &NodeHandle) -> u32 {
        let (mut count, mut pending) = (0, vec![root.clone()]);
        while let Some(node) = pending.pop() {
            count += 1;
            pending.extend(
                node.children()
                    .into_iter()
                    .flatten()
                    .filter(|n| n.bitvector_size() != 0),
            );
        }
        count
    }

    fn lifetime_rows(request: &Value) -> Result<Vec<Value>, String> {
        let mut owner = ArmContext::new();
        let arch = if request["arch"] == "arm32" {
            Architecture::Arm32
        } else {
            Architecture::Aarch64
        };
        owner.set_architecture(arch);
        let ast = owner.ast_context();
        let mut memory = MemoryAccess::new(0x1000, 2)?;
        *memory.base_mut() = owner.register(if arch == Architecture::Arm32 {
            "r1"
        } else {
            "x1"
        })?;
        let instruction = Rc::new(RefCell::new(Instruction::default()));
        let array_mode = request["mode"] == "array_cell";
        let (input, replacement, old_id) = if array_mode {
            owner.set_mode(Mode::MemoryArray, true);
            owner.symbolize_memory(
                &mut MemoryAccess::new(0x2000, 1)?,
                "old array source".into(),
            )?;
            let old_id = owner
                .symbolic_registry()?
                .symbolic_memory_byte(0x2000)
                .ok_or("Missing old array")?
                .id();
            let width = memory.base().get_bit_size();
            let array = owner.new_expression(
                Some(&AstContext::array(&ast, width)),
                "replacement array".into(),
            )?;
            let replacement = AstContext::store_node(
                &ast,
                &AstContext::reference(&ast, array)?,
                &AstContext::bitvector(&ast, 9u32.into(), width)?,
                &AstContext::bitvector(&ast, 3u32.into(), 8)?,
            )?;
            (
                AstContext::bitvector(&ast, 0x702u32.into(), 16)?,
                Some(replacement),
                Some(old_id),
            )
        } else {
            let variable = owner.symbolic_registry_mut()?.new_variable(
                VariableKind::Undefined,
                0,
                8,
                "temporary source".into(),
            )?;
            let low = AstContext::variable(&ast, variable.clone())?;
            AstContext::update_variable(&ast, variable.borrow().get_name(), 2u32.into())?;
            (
                AstContext::concat(&ast, &AstContext::bitvector(&ast, 7u32.into(), 8)?, &low)?,
                None,
                None,
            )
        };
        owner.set_mode(Mode::AstOptimizations, request["optimized"] == 1);
        let flags = move |registry: &ferriton_ast_foundation_core::SymbolicRegistry| {
            (
                registry.variable(0).is_ok(),
                old_id.is_some_and(|id| registry.expression_exists(id)),
            )
        };
        let trace = Trace::default();
        let (alive, array_alive) = flags(owner.symbolic_registry()?);
        trace.row(json!([
            "start",
            alive,
            array_alive,
            number(input.evaluate())?
        ]));
        let (rows, source) = (trace.clone(), input.clone());
        owner.on_register_read(CallbackId(0), move |scoped, _| {
            let (alive, array_alive) = flags(scoped.symbolic_registry()?);
            rows.row(json!([
                "read",
                alive,
                array_alive,
                number(source.evaluate())?
            ]));
            Ok(())
        });
        let (rows, source) = (trace.clone(), input.clone());
        owner.on_memory_write(CallbackId(0), move |scoped, _, value| {
            let (alive, array_alive) = flags(scoped.symbolic_registry()?);
            rows.row(json!([
                "write",
                alive,
                array_alive,
                number(source.evaluate())?,
                number(value.clone())?
            ]));
            Ok(())
        });
        let (rows, source) = (trace.clone(), input.clone());
        let (allocations, remaining) = (Cell::new(0), Cell::new(0));
        owner.on_symbolic_simplification(CallbackId(0), move |scoped, node| {
            let node = node.ok_or("Missing lifetime callback node")?;
            let root = remaining.get() == 0;
            if root {
                allocations.set(allocations.get() + 1);
                remaining.set(callback_count(node) - 1);
            } else {
                remaining.set(remaining.get() - 1);
            }
            let (alive, array_alive) = flags(scoped.symbolic_registry()?);
            rows.row(json!([
                if root { "root" } else { "child" },
                allocations.get(),
                node.node_type() as u32,
                node.bitvector_size(),
                number(node.evaluate())?,
                alive,
                array_alive
            ]));
            if root && !array_mode && allocations.get() == 2 {
                source.set_child(
                    1,
                    Some(&AstContext::bitvector(
                        &scoped.ast_context(),
                        5u32.into(),
                        8,
                    )?),
                )?;
                let (alive, array_alive) = flags(scoped.symbolic_registry()?);
                rows.row(json!([
                    "mutated",
                    alive,
                    array_alive,
                    number(source.evaluate())?
                ]));
                remaining.set(0);
                return Ok(Some(AstContext::bitvector(
                    &scoped.ast_context(),
                    2u32.into(),
                    8,
                )?));
            }
            if root && array_mode && allocations.get() == 1 {
                scoped.symbolic_registry_mut()?.concretize_all_memory();
                let (alive, array_alive) = flags(scoped.symbolic_registry()?);
                rows.row(json!([
                    "cleared",
                    alive,
                    array_alive,
                    number(source.evaluate())?
                ]));
                let replacement = replacement.as_ref().ok_or("Missing lifetime replacement")?;
                remaining.set(callback_count(replacement) - 1);
                return Ok(Some(replacement.clone()));
            }
            Ok(Some(node.clone()))
        });
        let result = if request["operation"] == "wrapper" {
            owner.create_expression(
                &instruction,
                &input,
                &OperandWrapper::from_memory(&memory),
                "lifetime".into(),
            )?
        } else {
            owner.create_memory_expression(&instruction, &input, &memory, "lifetime".into())?
        };
        let (alive, array_alive) = flags(owner.symbolic_registry()?);
        trace.row(json!([
            "done",
            result.id(),
            alive,
            array_alive,
            number(input.evaluate())?,
            number(owner.read_memory(&memory, false)?)?,
            instruction.borrow().expressions().len()
        ]));
        for expression in instruction.borrow().expressions() {
            let root = expression.root()?;
            let origin = expression.origin_memory();
            trace.row(json!([
                "attached",
                expression.id(),
                expression.kind(),
                origin.address(),
                origin.size(),
                root.node_type() as u32,
                root.bitvector_size(),
                number(root.evaluate())?
            ]));
        }
        let rows = trace.0.borrow().clone();
        Ok(rows)
    }

    #[test]
    fn detached_tmp_and_array_cell_match_every_frozen_native_lifetime_row() -> Result<(), String> {
        let cases: Vec<Value> = serde_json::from_str(include_str!(
            "../../memory-allocation-integration/lifetime/observations.json"
        ))
        .map_err(|error| error.to_string())?;
        assert_eq!(cases.len(), 16);
        for case in cases {
            assert_eq!(
                Value::Array(lifetime_rows(&case["request"])?),
                case["rows"],
                "{}",
                case["request"]
            );
        }
        Ok(())
    }
    #[test]
    fn request_flags_preserve_strict_tokens_and_decoded_duplicate_keys() {
        let base = r#"{"arch":"arm32","operation":"direct","target":"word","storage":"bitvector","mode":"plain","optimized":0,"prepopulate":0,"stage":0,"symbolic":0}"#;
        assert!(parse(&base.replace("\"optimized\":0", "\"optimized\":-0")).is_some());
        assert!(
            parse(&base.replace("\"optimized\":0", "\"optimized\":999,\"optimized\":0")).is_some()
        );
        assert!(parse(&base.replace("\"arch\"", "\"\\u0061rch\"")).is_some());
        for token in ["false", "0.0", "0e0", "null", "-1", "2"] {
            assert!(
                parse(&base.replace("\"optimized\":0", &format!("\"optimized\":{token}")))
                    .is_none()
            );
        }
    }
    #[test]
    fn nested_aligned_allocation_is_excluded_from_the_outer_sweep() -> Result<(), String> {
        let input = r#"{"arch":"arm32","operation":"direct","target":"word","storage":"aligned","mode":"nested_volatile","optimized":0,"prepopulate":0,"stage":0,"symbolic":0}"#;
        let rows: Vec<Value> =
            serde_json::from_str(&scenario(input.into())?).map_err(|error| error.to_string())?;
        let ids = rows
            .iter()
            .filter(|row| row[0] == "attached")
            .map(|row| row[1].clone())
            .collect::<Vec<_>>();
        assert_eq!(
            ids,
            vec![json!(1), json!(2), json!(3), json!(4), json!(5), json!(6)]
        );
        Ok(())
    }
}
