//! Differential observations of callback-aware memory-area symbolization in binding-free cores.
#![forbid(unsafe_code)]

use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackContext, CallbackId, CallbackKind,
};
use ferriton_ast_foundation_core::{AstContext, MemoryAccess, SymbolicRegistry, VariableHandle};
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
const MODES: [&str; 13] = [
    "plain",
    "read_failure",
    "write_failure",
    "symbolic_failure",
    "replace",
    "wrong_width",
    "null_return",
    "nested_read",
    "nested_write",
    "nested_symbolic",
    "read_retarget",
    "read_expand",
    "write_mutation",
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

    fn variables(&self, label: &str, registry: &mut SymbolicRegistry) -> Result<(), String> {
        let variables = registry.variables();
        for (id, variable) in variables {
            let value = match registry.concrete_variable_value(&variable) {
                Ok(value) => number(value)?,
                Err(error) => json!(format!("error: {error}")),
            };
            let variable = variable.try_borrow().map_err(|error| error.to_string())?;
            self.row(json!([
                label,
                id,
                variable.get_type() as u32,
                variable.get_origin(),
                variable.get_size(),
                variable.get_alias(),
                value
            ]));
        }
        Ok(())
    }
}

// Owning and scoped contexts share these observations; snapshots never run user code.
macro_rules! snapshot {
    ($trace:expr, $label:expr, $owner:expr, $address:expr, $size:expr) => {{
        let mut concrete = Vec::with_capacity($size);
        for offset in 0..$size {
            let memory = MemoryAccess::new($address.wrapping_add(offset as u64), 1)?;
            concrete.push(number($owner.read_memory(&memory, false)?)?);
        }
        let registry = $owner.symbolic_registry_mut()?;
        let mut expressions = registry.expressions().into_keys().collect::<Vec<_>>();
        expressions.sort_unstable();
        let variables = registry.variables().into_keys().collect::<Vec<_>>();
        let bytes = registry.symbolic_memory().into_keys().collect::<Vec<_>>();
        $trace.row(json!([$label, concrete, expressions, variables, bytes]));
    }};
}

#[derive(Default)]
struct State {
    current: Cell<u32>,
    depth: Cell<u32>,
    reads: Cell<u32>,
    writes: Cell<u32>,
    visits: Cell<u32>,
    fired: Cell<bool>,
    kept: RefCell<Vec<VariableHandle>>,
}

impl State {
    fn trigger(&self, selected: usize) -> bool {
        if self.depth.get() != 0 || self.fired.get() || self.current.get() as usize != selected {
            return false;
        }
        self.fired.set(true);
        true
    }

    fn nested(&self, owner: &mut CallbackContext<'_>) -> Result<(), String> {
        self.depth.set(self.depth.get() + 1);
        owner.symbolize_memory_area(0x8000, 2)?;
        self.depth.set(self.depth.get() - 1);
        Ok(())
    }
}

struct Fixture {
    context: ArmContext,
    address: u64,
    size: usize,
    selected: usize,
    state: Rc<State>,
    trace: Trace,
}

impl Fixture {
    fn new(request: &Request, arch: Architecture) -> Result<Self, String> {
        let mut context = ArmContext::new();
        context.set_architecture(arch);
        let size: usize = [0, 1, 3, 8, 65][request.length];
        let selected = match request.position {
            0 => 0,
            1 => size / 2,
            _ => size.saturating_sub(1),
        };
        let address = if request.wrapping == 0 {
            0x1000u64
        } else {
            u64::MAX - 1
        };
        for offset in 0..66u64 {
            context.write_byte(
                address.wrapping_add(offset),
                0x30 + (offset % 16) as u8,
                false,
            )?;
            context.write_byte(0x4000 + offset, 0x70 + (offset % 16) as u8, false)?;
        }
        Ok(Self {
            context,
            address,
            size,
            selected,
            state: Rc::default(),
            trace: Trace::default(),
        })
    }

    fn install(&mut self, mode: usize) {
        let (trace, state, address, size, selected) = (
            self.trace.clone(),
            self.state.clone(),
            self.address,
            self.size,
            self.selected,
        );
        self.context
            .on_memory_read_mut(CallbackId(0), move |owner, memory| {
                if state.depth.get() == 0 {
                    state
                        .current
                        .set(memory.address().wrapping_sub(address) as u32);
                }
                state.reads.set(state.reads.get() + 1);
                trace.row(json!([
                    "read",
                    state.reads.get(),
                    state.depth.get(),
                    memory.address(),
                    memory.size()
                ]));
                snapshot!(trace, "read-state", owner, address, size);
                if matches!(mode, 1 | 7 | 10 | 11) && state.trigger(selected) {
                    if mode == 1 {
                        return Err("area read failure".into());
                    }
                    if mode == 7 {
                        state.nested(owner)?;
                    }
                    if matches!(mode, 10 | 11) {
                        *memory = MemoryAccess::new(0x4000, if mode == 11 { 2 } else { 1 })?;
                        trace.row(json!(["retarget", memory.address(), memory.size()]));
                    }
                }
                Ok(())
            });
        let (trace, state, address, size, selected) = (
            self.trace.clone(),
            self.state.clone(),
            self.address,
            self.size,
            self.selected,
        );
        self.context
            .on_memory_write(CallbackId(0), move |owner, memory, value| {
                state.writes.set(state.writes.get() + 1);
                trace.row(json!([
                    "write",
                    state.writes.get(),
                    state.depth.get(),
                    memory.address(),
                    memory.size(),
                    number(value.clone())?
                ]));
                snapshot!(trace, "write-state", owner, address, size);
                trace.variables("write-variable", owner.symbolic_registry_mut()?)?;
                if matches!(mode, 2 | 8 | 12) && state.trigger(selected) {
                    if mode == 2 {
                        return Err("area write failure".into());
                    }
                    if mode == 8 {
                        state.nested(owner)?;
                    }
                    if mode == 12 {
                        let variables = owner.symbolic_registry_mut()?.variables();
                        let (id, variable) =
                            variables.last_key_value().ok_or("Missing area variable")?;
                        state.kept.borrow_mut().push(variable.clone());
                        owner.set_concrete_memory_variable(variable, 1u32.into())?;
                        trace.row(json!(["mutated", id]));
                    }
                }
                Ok(())
            });
        let (trace, state, selected) = (self.trace.clone(), self.state.clone(), self.selected);
        self.context
            .on_symbolic_simplification(CallbackId(0), move |owner, node| {
                let node = node.ok_or("Missing symbolic callback root")?;
                state.visits.set(state.visits.get() + 1);
                trace.row(json!([
                    "visit",
                    state.visits.get(),
                    state.depth.get(),
                    state.current.get(),
                    node.node_type() as u32,
                    node.bitvector_size(),
                    number(node.evaluate())?
                ]));
                if matches!(mode, 3..=6 | 9) && state.trigger(selected) {
                    if mode == 3 {
                        return Err("area symbolic failure".into());
                    }
                    if matches!(mode, 4 | 5) {
                        let width = if mode == 5 {
                            1
                        } else if node.is_array() {
                            8
                        } else {
                            node.bitvector_size()
                        };
                        return Ok(Some(AstContext::bitvector(
                            &owner.ast_context(),
                            if mode == 5 { 1u32.into() } else { 2u32.into() },
                            width,
                        )?));
                    }
                    if mode == 6 {
                        return Ok(None);
                    }
                    if mode == 9 {
                        state.nested(owner)?;
                    }
                }
                Ok(Some(node.clone()))
            });
    }

    fn run(&mut self, request: &Request) -> Result<(), String> {
        self.context
            .set_mode(Mode::AlignedMemory, matches!(request.storage, 1 | 3));
        self.context
            .set_mode(Mode::MemoryArray, request.storage >= 2);
        self.context
            .set_mode(Mode::AstOptimizations, request.optimized != 0);
        if request.prepopulate != 0 {
            for offset in 0..self.size {
                let mut memory = MemoryAccess::new(self.address.wrapping_add(offset as u64), 1)?;
                self.context.symbolize_memory(&mut memory, "prior".into())?;
            }
        }
        self.install(request.mode);
        self.trace
            .row(json!(["target", self.address, self.size, self.selected]));
        snapshot!(self.trace, "before", self.context, self.address, self.size);
        match self.context.symbolize_memory_area(self.address, self.size) {
            Ok(()) => self.trace.row(json!(["success"])),
            Err(error) => self.trace.row(json!(["error", error])),
        }
        self.trace.row(json!([
            "counts",
            self.state.reads.get(),
            self.state.writes.get(),
            self.state.visits.get()
        ]));
        snapshot!(self.trace, "after", self.context, self.address, self.size);
        self.trace
            .variables("live-variable", self.context.symbolic_registry_mut()?)?;
        let owners = self.context.symbolic_registry()?.symbolic_memory();
        for (address, expression) in &owners {
            let root = expression.root()?;
            let origin = expression.origin_memory();
            self.trace.row(json!([
                "owner",
                address,
                expression.id(),
                expression.kind(),
                root.node_type() as u32,
                root.bitvector_size(),
                number(root.evaluate())?,
                root.is_symbolized(),
                origin.address(),
                origin.size(),
                expression.comment()
            ]));
        }
        drop(owners);
        self.context
            .remove_callback(CallbackKind::SymbolicSimplification, CallbackId(0))?;
        let root = AstContext::bitvector(&self.context.ast_context(), 0u32.into(), 8)?;
        let probe = self.context.new_expression(Some(&root), String::new())?;
        let variable = self.context.symbolic_registry_mut()?.new_variable(
            VariableKind::Undefined,
            0,
            8,
            String::new(),
        )?;
        self.trace
            .row(json!(["next-ids", probe.id(), variable.borrow().get_id()]));
        drop(probe);
        drop(variable);
        if request.mode == 1 && self.state.fired.get() {
            let before = self.state.reads.get();
            let memory = MemoryAccess::new(self.address, 1)?;
            let value = self.context.read_memory(&memory, true)?;
            self.trace.row(json!([
                "retry-read",
                self.state.reads.get() - before,
                number(value)?
            ]));
        }
        if request.mode == 2 && self.state.fired.get() {
            let before = self.state.writes.get();
            let memory = MemoryAccess::new(self.address, 1)?;
            self.context.write_memory(&memory, &3u32.into(), true)?;
            let value = self.context.read_memory(&memory, false)?;
            self.trace.row(json!([
                "retry-write",
                self.state.writes.get() - before,
                number(value)?
            ]));
        }
        self.context
            .remove_callback(CallbackKind::MemoryRead, CallbackId(0))?;
        self.context
            .remove_callback(CallbackKind::MemoryWrite, CallbackId(0))?;
        self.state.kept.borrow_mut().clear();
        self.trace
            .variables("released-variable", self.context.symbolic_registry_mut()?)?;
        Ok(())
    }
}

struct Request {
    arch: Option<Architecture>,
    length: usize,
    mode: usize,
    storage: usize,
    optimized: u32,
    prepopulate: u32,
    position: u32,
    wrapping: u32,
}

fn parse(text: &str) -> Option<Request> {
    let fields: BTreeMap<String, &RawValue> = serde_json::from_str(text).ok()?;
    if fields.len() != 8 {
        return None;
    }
    let string = |key: &str| serde_json::from_str::<String>(fields.get(key)?.get()).ok();
    let integer = |key: &str| match fields.get(key)?.get() {
        "-0" => Some(0),
        token => serde_json::from_str::<u32>(token).ok(),
    };
    let arch = match string("arch")?.as_str() {
        "arm32" => Some(Architecture::Arm32),
        "aarch64" => Some(Architecture::Aarch64),
        "unconfigured" => None,
        _ => return None,
    };
    let text = string("length")?;
    let length = ["empty", "byte", "three", "eight", "sixty_five"]
        .iter()
        .position(|value| *value == text)?;
    let text = string("mode")?;
    let mode = MODES.iter().position(|value| *value == text)?;
    let text = string("storage")?;
    let storage = ["bitvector", "aligned", "array", "array_aligned"]
        .iter()
        .position(|value| *value == text)?;
    let (optimized, prepopulate, position, wrapping) = (
        integer("optimized")?,
        integer("prepopulate")?,
        integer("position")?,
        integer("wrapping")?,
    );
    if optimized > 1 || prepopulate > 1 || position > 2 || wrapping > 1 {
        return None;
    }
    if arch.is_none()
        && (length > 1
            || mode != 0
            || storage != 0
            || optimized + prepopulate + position + wrapping != 0)
    {
        return None;
    }
    Some(Request {
        arch,
        length,
        mode,
        storage,
        optimized,
        prepopulate,
        position,
        wrapping,
    })
}

/// Return exact native-compatible JSON observations for `request`, or invalid-request JSON text.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(request) = parse(&request) else {
        return Ok(INVALID.into());
    };
    let Some(arch) = request.arch else {
        let mut context = ArmContext::new();
        return serde_json::to_string(&match context
            .symbolize_memory_area(0x1000, usize::from(request.length != 0))
        {
            Ok(()) => json!([["success"]]),
            Err(error) => json!([["error", error]]),
        })
        .map_err(|error| error.to_string());
    };
    let mut fixture = Fixture::new(&request, arch)?;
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

    #[test]
    fn selectors_keep_strict_integer_tokens_and_decoded_duplicate_keys() {
        let base = r#"{"arch":"arm32","length":"empty","mode":"plain","storage":"bitvector","optimized":0,"prepopulate":0,"position":0,"wrapping":0}"#;
        assert!(parse(&base.replace("\"wrapping\":0", "\"wrapping\":-0")).is_some());
        assert!(
            parse(&base.replace("\"wrapping\":0", "\"wrapping\":999,\"wrapping\":0")).is_some()
        );
        assert!(parse(&base.replace("\"arch\"", "\"\\u0061rch\"")).is_some());
        for token in ["false", "0.0", "0e0", "null", "-1", "2"] {
            assert!(
                parse(&base.replace("\"wrapping\":0", &format!("\"wrapping\":{token}"))).is_none()
            );
        }
    }

    #[test]
    fn unconfigured_empty_area_retains_engine_error_precedence() -> Result<(), String> {
        let input = r#"{"arch":"unconfigured","length":"empty","mode":"plain","storage":"bitvector","optimized":0,"prepopulate":0,"position":0,"wrapping":0}"#;
        assert_eq!(
            scenario(input.into())?,
            r#"[["error","Context::checkSymbolic(): Symbolic engine is undefined, you should define an architecture first."]]"#
        );
        Ok(())
    }
}
