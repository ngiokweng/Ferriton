//! Differential observations of callback-aware memory symbolization in binding-free cores.
#![forbid(unsafe_code)]

use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackContext, CallbackId, CallbackKind,
};
use ferriton_ast_foundation_core::{
    AstContext, ExpressionHandle, MemoryAccess, SymbolicRegistry, VariableHandle,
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
const MODES: [&str; 18] = [
    "plain",
    "replace",
    "nested_volatile",
    "nested_symbolize",
    "symbolic_failure",
    "wrong_width",
    "null_return",
    "read_failure",
    "read_nested",
    "read_nested_failure",
    "write_failure",
    "write_nested",
    "write_nested_failure",
    "variable_mutation",
    "read_retarget",
    "read_shrink",
    "read_grow",
    "late_failure",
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

    fn variable(
        &self,
        label: &str,
        variable: &VariableHandle,
        registry: &SymbolicRegistry,
    ) -> Result<(), String> {
        let value = match registry.concrete_variable_value(variable) {
            Ok(value) => number(value)?,
            Err(error) => json!(format!("error: {error}")),
        };
        let variable = variable.try_borrow().map_err(|error| error.to_string())?;
        self.row(json!([
            label,
            variable.get_id(),
            variable.get_type() as u32,
            variable.get_origin(),
            variable.get_size(),
            variable.get_alias(),
            value
        ]));
        Ok(())
    }
}

// No user code runs during these shared owning/scoped Context observations.
macro_rules! snapshot {
    ($trace:expr, $label:expr, $owner:expr, $memory:expr) => {{
        let physical = $owner.read_memory($memory, false)?;
        let registry = $owner.symbolic_registry_mut()?;
        let mut expressions = registry.expressions().into_keys().collect::<Vec<_>>();
        expressions.sort_unstable();
        let variables = registry.variables().into_keys().collect::<Vec<_>>();
        let bytes = registry.symbolic_memory().into_keys().collect::<Vec<_>>();
        $trace.row(json!([
            $label,
            number(physical)?,
            expressions,
            variables,
            bytes
        ]));
    }};
}

macro_rules! variables {
    ($trace:expr, $label:expr, $owner:expr) => {{
        let vars = $owner.symbolic_registry_mut()?.variables();
        for variable in vars.values() {
            $trace.variable($label, variable, $owner.symbolic_registry()?)?;
        }
    }};
}

#[derive(Default)]
struct State {
    depth: Cell<u32>,
    reads: Cell<u32>,
    writes: Cell<u32>,
    visits: Cell<u32>,
    read_fired: Cell<bool>,
    write_fired: Cell<bool>,
    symbolic_fired: Cell<bool>,
    kept_variables: RefCell<Vec<VariableHandle>>,
    kept_expressions: RefCell<Vec<ExpressionHandle>>,
}

fn nested(
    owner: &mut CallbackContext<'_>,
    memory: &MemoryAccess,
    state: &State,
    trace: &Trace,
    label: &str,
) -> Result<(), String> {
    state.depth.set(state.depth.get() + 1);
    let variable = owner.symbolize_memory(&mut memory.clone(), "nested".into())?;
    state.kept_variables.borrow_mut().push(variable.clone());
    trace.variable(label, &variable, owner.symbolic_registry()?)?;
    state.depth.set(state.depth.get() - 1);
    Ok(())
}

struct Fixture {
    context: ArmContext,
    memory: MemoryAccess,
    original: MemoryAccess,
    trace: Trace,
    state: Rc<State>,
}

impl Fixture {
    fn new(architecture: Architecture, target: usize, address: u32) -> Result<Self, String> {
        let mut context = ArmContext::new();
        context.set_architecture(architecture);
        let original = MemoryAccess::new(
            if address == 0 { 0x1000 } else { u64::MAX - 1 },
            [1, 2, 4, 64][target],
        )?;
        for offset in 0..64u64 {
            context.write_byte(
                original.address().wrapping_add(offset),
                0x30 + (offset % 16) as u8,
                false,
            )?;
            context.write_byte(0x4000 + offset, 0x70 + (offset % 16) as u8, false)?;
        }
        Ok(Self {
            context,
            memory: original.clone(),
            original,
            trace: Trace::default(),
            state: Rc::default(),
        })
    }

    fn install(&mut self, mode: usize) {
        let (trace, original, state) = (
            self.trace.clone(),
            self.original.clone(),
            self.state.clone(),
        );
        self.context
            .on_memory_read_mut(CallbackId(0), move |owner, memory| {
                state.reads.set(state.reads.get() + 1);
                trace.row(json!([
                    "read",
                    state.reads.get(),
                    state.depth.get(),
                    memory.address(),
                    memory.size()
                ]));
                snapshot!(trace, "read-state", owner, &original);
                variables!(trace, "read-variable", owner);
                if state.depth.get() != 0 || state.read_fired.replace(true) {
                    return Ok(());
                }
                if mode == 7 {
                    return Err("memory symbolization read failure".into());
                }
                if matches!(mode, 8 | 9) {
                    nested(owner, &original, &state, &trace, "read-nested")?;
                    if mode == 9 {
                        return Err("memory symbolization read failure".into());
                    }
                }
                if matches!(mode, 14..=16) {
                    *memory = MemoryAccess::new(
                        0x4000,
                        if mode == 15 {
                            1
                        } else if mode == 16 {
                            64
                        } else {
                            original.size()
                        },
                    )?;
                    trace.row(json!(["read-changed", memory.address(), memory.size()]));
                }
                Ok(())
            });
        let (trace, original, state) = (
            self.trace.clone(),
            self.original.clone(),
            self.state.clone(),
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
                snapshot!(trace, "write-state", owner, &original);
                variables!(trace, "write-variable", owner);
                if state.depth.get() != 0 || state.write_fired.replace(true) {
                    return Ok(());
                }
                if mode == 10 {
                    return Err("memory symbolization write failure".into());
                }
                if matches!(mode, 11 | 12) {
                    nested(owner, &original, &state, &trace, "write-nested")?;
                    if mode == 12 {
                        return Err("memory symbolization write failure".into());
                    }
                }
                if mode == 13 {
                    let vars = owner.symbolic_registry_mut()?.variables();
                    let (_, variable) = vars
                        .last_key_value()
                        .ok_or("Missing variable during mutation")?;
                    owner.set_concrete_memory_variable(variable, 1u32.into())?;
                    trace.variable("variable-mutated", variable, owner.symbolic_registry()?)?;
                }
                Ok(())
            });
        let (trace, original, state) = (
            self.trace.clone(),
            self.original.clone(),
            self.state.clone(),
        );
        self.context
            .on_symbolic_simplification(CallbackId(0), move |owner, node| {
                let node = node.ok_or("Missing symbolic callback root")?;
                trace.row(json!([
                    "visit",
                    state.depth.get(),
                    node.node_type() as u32,
                    node.bitvector_size(),
                    number(node.evaluate())?
                ]));
                snapshot!(trace, "visit-state", owner, &original);
                variables!(trace, "visit-variable", owner);
                if state.depth.get() != 0 {
                    return Ok(Some(node.clone()));
                }
                state.visits.set(state.visits.get() + 1);
                if mode == 17 && state.visits.get() == 4 {
                    return Err("memory symbolization late failure".into());
                }
                if state.symbolic_fired.replace(true) {
                    return Ok(Some(node.clone()));
                }
                let ast = owner.ast_context();
                if mode == 1 {
                    return Ok(Some(AstContext::bitvector(
                        &ast,
                        2u32.into(),
                        if node.is_array() {
                            8
                        } else {
                            node.bitvector_size()
                        },
                    )?));
                }
                if mode == 5 {
                    return Ok(Some(AstContext::bitvector(&ast, 1u32.into(), 1)?));
                }
                if mode == 6 {
                    return Ok(None);
                }
                if mode == 3 {
                    nested(owner, &original, &state, &trace, "symbolic-nested")?;
                }
                if matches!(mode, 2 | 4) {
                    state.depth.set(state.depth.get() + 1);
                    let root = AstContext::bitvector(&ast, 5u32.into(), 8)?;
                    let expr = owner.new_expression(Some(&root), "nested volatile".into())?;
                    state.kept_expressions.borrow_mut().push(expr.clone());
                    trace.row(json!(["nested-expression", expr.id()]));
                    state.depth.set(state.depth.get() - 1);
                    if mode == 4 {
                        return Err("memory symbolization symbolic failure".into());
                    }
                }
                Ok(Some(node.clone()))
            });
    }

    fn project(&mut self, label: &str, mut memory: MemoryAccess) -> Result<(), String> {
        match self.context.memory_ast(&mut memory) {
            Ok(root) => self.trace.row(json!([
                label,
                root.bitvector_size(),
                number(root.evaluate())?,
                root.is_symbolized(),
                root.node_type() as u32
            ])),
            Err(error) => self.trace.row(json!([label, error])),
        }
        Ok(())
    }

    fn run(&mut self, request: &Request) -> Result<(), String> {
        self.context
            .set_mode(Mode::AlignedMemory, matches!(request.storage, 1 | 3));
        self.context
            .set_mode(Mode::MemoryArray, request.storage >= 2);
        self.context
            .set_mode(Mode::AstOptimizations, request.optimized != 0);
        if request.prepopulate != 0 {
            self.context
                .symbolize_memory(&mut self.memory, "prior".into())?;
        }
        self.install(request.mode);
        self.trace.row(json!([
            "target",
            self.original.address(),
            self.original.size()
        ]));
        snapshot!(self.trace, "before", self.context, &self.original);
        let result = match self
            .context
            .symbolize_memory(&mut self.memory, "outer 雪".into())
        {
            Ok(variable) => {
                self.trace
                    .variable("result", &variable, self.context.symbolic_registry()?)?;
                Some(variable)
            }
            Err(error) => {
                self.trace.row(json!(["error", error]));
                None
            }
        };
        self.trace.row(json!([
            "live-memory",
            self.memory.address(),
            self.memory.size()
        ]));
        snapshot!(self.trace, "after", self.context, &self.original);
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
        variables!(self.trace, "live-variable", self.context);
        drop(result);
        snapshot!(self.trace, "released", self.context, &self.original);
        self.context
            .remove_callback(CallbackKind::SymbolicSimplification, CallbackId(0))?;
        if matches!(request.mode, 7 | 9) {
            self.trace.row(json!([
                "retry-read",
                number(self.context.read_memory(&self.original, true)?)?
            ]));
        }
        if matches!(request.mode, 10 | 12) {
            self.context
                .write_memory(&self.original, &3u32.into(), true)?;
            self.trace.row(json!([
                "retry-write",
                number(self.context.read_memory(&self.original, false)?)?
            ]));
        }
        self.context
            .remove_callback(CallbackKind::MemoryRead, CallbackId(0))?;
        self.context
            .remove_callback(CallbackKind::MemoryWrite, CallbackId(0))?;
        let root = AstContext::bitvector(&self.context.ast_context(), 0u32.into(), 8)?;
        let probe = self.context.new_expression(Some(&root), String::new())?;
        let variable = self.context.symbolic_registry_mut()?.new_variable(
            VariableKind::Undefined,
            0,
            8,
            "next variable".into(),
        )?;
        self.trace
            .row(json!(["next-ids", probe.id(), variable.borrow().get_id()]));
        drop(probe);
        drop(variable);
        self.project("project-old", self.original.clone())?;
        self.project("project-live", self.memory.clone())?;
        Ok(())
    }
}

struct Request {
    arch: Architecture,
    target: usize,
    mode: usize,
    storage: usize,
    optimized: u32,
    prepopulate: u32,
    address: u32,
}

fn parse(text: &str) -> Option<Request> {
    let fields: BTreeMap<String, &RawValue> = serde_json::from_str(text).ok()?;
    if fields.len() != 7 {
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
    let text = string("target")?;
    let target = ["byte", "word", "dword", "wide"]
        .iter()
        .position(|value| *value == text)?;
    let text = string("mode")?;
    let mode = MODES.iter().position(|value| *value == text)?;
    let text = string("storage")?;
    let storage = ["bitvector", "aligned", "array", "array_aligned"]
        .iter()
        .position(|value| *value == text)?;
    let (optimized, prepopulate, address) = (
        integer("optimized")?,
        integer("prepopulate")?,
        integer("address")?,
    );
    (optimized < 2 && prepopulate < 2 && address < 2).then_some(Request {
        arch,
        target,
        mode,
        storage,
        optimized,
        prepopulate,
        address,
    })
}

/// Return ordered native-compatible observations for `request`, or invalid-request JSON text.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(request) = parse(&request) else {
        return Ok(INVALID.into());
    };
    let mut fixture = Fixture::new(request.arch, request.target, request.address)?;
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
    fn selector_flags_preserve_integer_tokens_and_duplicate_keys() {
        let base = r#"{"arch":"arm32","target":"byte","mode":"plain","storage":"bitvector","optimized":0,"prepopulate":0,"address":0}"#;
        assert!(parse(&base.replace("\"address\":0", "\"address\":-0")).is_some());
        assert!(parse(&base.replace("\"address\":0", "\"address\":999,\"address\":0")).is_some());
        for token in ["true", "0.0", "0e0", "null", "-1", "2"] {
            assert!(
                parse(&base.replace("\"address\":0", &format!("\"address\":{token}"))).is_none()
            );
        }
    }

    fn field(request: &Value, name: &str) -> Result<u32, String> {
        request[name]
            .as_u64()
            .and_then(|value| value.try_into().ok())
            .ok_or_else(|| format!("Missing {name}"))
    }

    fn supplemental_request(value: &Value, mode: usize, storage: usize) -> Result<Request, String> {
        Ok(Request {
            arch: if field(value, "arch")? == 0 {
                Architecture::Arm32
            } else {
                Architecture::Aarch64
            },
            target: field(value, "target")? as usize,
            mode,
            storage,
            optimized: field(value, "optimized")?,
            prepopulate: field(value, "prepopulate")?,
            address: field(value, "address")?,
        })
    }

    #[test]
    fn all_frozen_aligned_filter_and_lea_supplements_match() -> Result<(), String> {
        let text = include_str!("../../memory-symbolization-planning/extras/observations.jsonl");
        for line in text.split('\n').filter(|line| !line.is_empty()) {
            let case: Value = serde_json::from_str(line).map_err(|error| error.to_string())?;
            let input = &case["request"];
            let family = field(input, "family")?;
            let request = supplemental_request(
                input,
                usize::from(family == 0),
                field(input, "storage")? as usize,
            )?;
            let mut fixture = Fixture::new(request.arch, request.target, request.address)?;
            if family == 0 {
                fixture.context.set_mode(Mode::OnlyOnSymbolized, true);
            } else {
                let base = fixture
                    .context
                    .register(if request.arch == Architecture::Arm32 {
                        "r1"
                    } else {
                        "x1"
                    })?;
                fixture
                    .context
                    .write_register(&base, &0x4000u32.into(), false)?;
                *fixture.memory.base_mut() = base.clone();
                fixture.memory.scale_mut().set_value(1, base.get_size())?;
                fixture
                    .memory
                    .displacement_mut()
                    .set_value(0, base.get_size())?;
                let lea = AstContext::bitvector(
                    &fixture.context.ast_context(),
                    fixture.original.address().into(),
                    base.get_bit_size(),
                )?;
                fixture.memory.set_lea(Some(&lea));
            }
            fixture.run(&request)?;
            let lea = fixture.memory.lea();
            fixture.trace.row(json!([
                "supplement",
                family,
                fixture.memory.address(),
                number(
                    lea.as_ref()
                        .map_or_else(BigUint::default, |node| node.evaluate())
                )?,
                lea.as_ref().map_or(0, |node| node.bitvector_size())
            ]));
            let expected: Value =
                serde_json::from_str(case["ok"].as_str().ok_or("Missing native rows")?)
                    .map_err(|error| error.to_string())?;
            assert_eq!(
                Value::Array(fixture.trace.0.borrow().clone()),
                expected,
                "{input}"
            );
        }
        Ok(())
    }

    #[test]
    fn all_frozen_callback_array_index_widths_match() -> Result<(), String> {
        let text =
            include_str!("../../memory-symbolization-planning/array-width/observations.jsonl");
        for line in text.split('\n').filter(|line| !line.is_empty()) {
            let case: Value = serde_json::from_str(line).map_err(|error| error.to_string())?;
            let input = &case["request"];
            let mut fields = input.clone();
            fields["prepopulate"] = json!(0);
            let request = supplemental_request(&fields, 0, 2)?;
            let mut fixture = Fixture::new(request.arch, request.target, request.address)?;
            let width = if field(input, "width")? == 0 { 8 } else { 16 };
            let fired = Cell::new(false);
            fixture
                .context
                .on_symbolic_simplification(CallbackId(9), move |owner, node| {
                    if let Some(node) = node
                        && !fired.get()
                        && node.is_array()
                    {
                        fired.set(true);
                        return Ok(Some(AstContext::array(&owner.ast_context(), width)));
                    }
                    Ok(node.cloned())
                });
            fixture.run(&request)?;
            let store = fixture
                .context
                .symbolic_registry()?
                .symbolic_memory_byte(fixture.original.address())
                .ok_or("Missing store")?
                .root()?;
            let width = store
                .children()
                .get(1)
                .cloned()
                .flatten()
                .ok_or("Missing store index")?
                .bitvector_size();
            fixture.trace.row(json!(["array-index-width", width]));
            let expected: Value =
                serde_json::from_str(case["ok"].as_str().ok_or("Missing native rows")?)
                    .map_err(|error| error.to_string())?;
            assert_eq!(
                Value::Array(fixture.trace.0.borrow().clone()),
                expected,
                "{input}"
            );
        }
        Ok(())
    }
}
