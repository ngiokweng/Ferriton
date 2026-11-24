//! Differential observations of memory concretization in binding-free Rust cores.
#![forbid(unsafe_code)]

use ferriton_architecture_values_core::{Immediate, MemoryState};
use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackContext, CallbackId, CallbackKind,
};
use ferriton_ast_foundation_core::{AstContext, ExpressionHandle, MemoryAccess, NodeHandle};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;
use serde_json::{Value, json, value::RawValue};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::Rc,
};

const INVALID: &str = "\"invalid request\"";
const MODES: [&str; 20] = [
    "plain",
    "scalar",
    "array_width",
    "null_return",
    "symbolic_failure",
    "nested_retained",
    "nested_dropped",
    "nested_concretize",
    "clear",
    "read_failure",
    "read_operand",
    "read_nested",
    "write_failure",
    "write_nested",
    "extension",
    "later_byte",
    "only_symbolized",
    "read_lea",
    "read_lea_failure",
    "nested_failure",
];

fn number(value: BigUint) -> Result<Value, String> {
    serde_json::from_str(&value.to_string()).map_err(|error| error.to_string())
}

// Physical seed bytes are already installed. Registry assignment needs only
// target index width and its callback-free write boundary in this fixture.
struct SeedCpu(u32);
impl MemoryState for SeedCpu {
    fn gpr_bit_size(&self) -> u32 {
        self.0
    }
    fn read_concrete_memory_value(&self, _: u64, _: usize) -> Result<BigUint, String> {
        Err("Unexpected physical read during fixture seeding".into())
    }
    fn write_concrete_memory_value(&mut self, _: u64, _: usize, _: &BigUint) -> Result<(), String> {
        Ok(())
    }
    fn read_concrete_memory_area(&self, _: u64, size: usize) -> Vec<u8> {
        vec![0; size]
    }
    fn write_concrete_memory_area(&mut self, _: u64, _: &[u8]) {}
    fn is_concrete_memory_defined(&self, _: u64, _: usize) -> bool {
        false
    }
    fn clear_concrete_memory(&mut self, _: u64, _: usize) {}
}

#[derive(Clone, Default)]
struct Trace(Rc<RefCell<Vec<Value>>>);
impl Trace {
    fn row(&self, value: Value) {
        self.0.borrow_mut().push(value);
    }
}

#[derive(Clone)]
struct View {
    memory: MemoryAccess,
    size: u32,
    width: u32,
    storage: usize,
    seed: Option<ExpressionHandle>,
}

// The same public queries are available on owning and scoped Contexts.
macro_rules! snapshot {
    ($trace:expr, $label:expr, $owner:expr, $view:expr) => {{
        let view = &$view;
        let (mut physical, mut owners) = (Vec::new(), Vec::new());
        for offset in 0..view.size {
            let at = view.memory.address().wrapping_add(u64::from(offset));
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
        let mut ids = $owner
            .symbolic_registry_mut()?
            .expressions()
            .into_keys()
            .collect::<Vec<_>>();
        ids.sort_unstable();
        let mut aligned = Vec::<Value>::new();
        if view.storage == 1
            && let Some(seed) = &view.seed
        {
            // This fixture has one possible aligned key. The cache-aware public
            // reader returns that exact root only while the key remains present.
            let root = $owner.symbolic_registry_mut()?.memory_ast_from_value(
                &SeedCpu(view.width),
                view.memory.address(),
                view.size,
                &view.memory,
                0u32.into(),
            )?;
            if root.ptr_eq(&seed.root()?) {
                aligned.push(json!([view.memory.address(), view.size, seed.id()]));
            }
        }
        let registry = $owner.symbolic_registry()?;
        $trace.row(json!([
            $label,
            physical,
            owners,
            ids,
            registry.next_expression_id(),
            registry
                .current_memory_array()
                .map_or(-1i64, |array| array.id() as i64),
            aligned
        ]));
    }};
}

#[derive(Default)]
struct State {
    depth: Cell<u32>,
    allocations: Cell<u32>,
    remaining: Cell<u32>,
    reads: Cell<u32>,
    writes: Cell<u32>,
    fired: Cell<bool>,
    kept: RefCell<Vec<ExpressionHandle>>,
}
impl State {
    fn nested(
        &self,
        owner: &mut CallbackContext<'_>,
        trace: &Trace,
        concretize: bool,
        retain: bool,
    ) -> Result<(), String> {
        self.depth.set(self.depth.get() + 1);
        if concretize {
            owner.concretize_memory(&MemoryAccess::new(0x3000, 1)?)?;
            trace.row(json!(["nested-concretized"]));
        } else {
            let root = AstContext::bitvector(&owner.ast_context(), 9u32.into(), 8)?;
            let expression = owner.new_expression(Some(&root), "nested".into())?;
            trace.row(json!(["nested", expression.id(), retain]));
            if retain {
                self.kept.borrow_mut().push(expression);
            }
        }
        self.depth.set(self.depth.get() - 1);
        Ok(())
    }
    fn root(&self, root: &NodeHandle, selected: u32, trace: &Trace) -> Result<bool, String> {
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
            root.node_type() as u32,
            root.bitvector_size(),
            number(root.evaluate())?
        ]));
        self.allocations.set(allocation + 1);
        let (mut count, mut pending) = (0, vec![root.clone()]);
        while let Some(node) = pending.pop() {
            count += 1;
            pending.extend(
                node.children()
                    .into_iter()
                    .flatten()
                    .filter(|node| node.bitvector_size() != 0),
            );
        }
        self.remaining.set(count - 1);
        Ok(allocation == selected && !self.fired.get())
    }
}

struct Request {
    arch: Architecture,
    operation: usize,
    target: usize,
    storage: usize,
    mode: usize,
    optimized: u32,
    prepopulate: u32,
    stage: u32,
    enabled: u32,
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
    let selector = |key: &str, table: &[&str]| {
        let text = string(key)?;
        table.iter().position(|value| *value == text)
    };
    let operation = selector(
        "operation",
        &[
            "address",
            "access",
            "write_byte",
            "write_access",
            "write_vector",
            "write_pointer",
        ],
    )?;
    let target = selector("target", &["byte", "word", "wide", "wrapping", "empty"])?;
    let storage = selector(
        "storage",
        &["bitvector", "aligned", "array", "array_aligned"],
    )?;
    let mode = selector("mode", &MODES)?;
    let (optimized, prepopulate, stage, enabled) = (
        integer("optimized")?,
        integer("prepopulate")?,
        integer("stage")?,
        integer("enabled")?,
    );
    (optimized < 2
        && prepopulate < 2
        && stage < 3
        && enabled < 2
        && !(target == 4 && operation < 4))
        .then_some(Request {
            arch,
            operation,
            target,
            storage,
            mode,
            optimized,
            prepopulate,
            stage,
            enabled,
        })
}

struct Fixture {
    context: ArmContext,
    view: View,
    trace: Trace,
    state: Rc<State>,
}
impl Fixture {
    fn new(request: &Request) -> Result<Self, String> {
        let mut context = ArmContext::new();
        context.set_architecture(request.arch);
        let size = [1, 4, 64, 4, 0][request.target];
        let at: u64 = if request.target == 3 {
            u64::MAX - 1
        } else {
            0x1000
        };
        for offset in 0..size {
            context.write_byte(
                at.wrapping_add(u64::from(offset)),
                (0x20 + offset % 16) as u8,
                false,
            )?;
        }
        context.write_byte(0x3000, 0xe1, false)?;
        let view = View {
            memory: MemoryAccess::new(at, size.max(1))?,
            size,
            width: context.gpr_bit_size()?,
            storage: request.storage,
            seed: None,
        };
        Ok(Self {
            context,
            view,
            trace: Trace::default(),
            state: Rc::default(),
        })
    }
    fn install(&mut self, mode: usize, selected: u32) {
        let trace = self.trace.clone();
        self.context
            .on_register_read(CallbackId(0), move |_, register| {
                trace.row(json!(["register-read", register.get_name()]));
                if mode == 18 {
                    return Err("concretization LEA failure".into());
                }
                Ok(())
            });
        let (trace, state, view) = (self.trace.clone(), self.state.clone(), self.view.clone());
        self.context
            .on_memory_read_mut(CallbackId(0), move |owner, memory| {
                let read = state.reads.get();
                state.reads.set(read + 1);
                trace.row(json!([
                    "read",
                    state.depth.get(),
                    memory.address(),
                    memory.size(),
                    read
                ]));
                snapshot!(trace, "read-state", owner, view);
                if state.depth.get() != 0 || state.fired.get() || read != selected {
                    return Ok(());
                }
                if matches!(mode, 9..=11 | 15 | 17 | 18) {
                    state.fired.set(true);
                    if mode == 9 {
                        return Err("concretization read failure".into());
                    }
                    if mode == 10 {
                        memory.set_address(0x3000);
                        memory.range_mut().set_bits(15, 0)?;
                        trace.row(json!(["mutated-read", memory.address(), memory.size()]));
                    }
                    if mode == 11 {
                        state.nested(owner, &trace, true, false)?;
                    }
                    if mode == 15 {
                        owner.write_raw_byte(
                            view.memory.address().wrapping_add(u64::from(view.size - 1)),
                            0xd2,
                        )?;
                    }
                    if mode == 17 || mode == 18 {
                        let ast = owner.ast_context();
                        memory.set_lea(Some(&AstContext::bitvector(
                            &ast,
                            0u32.into(),
                            view.width,
                        )?));
                        *memory.base_mut() =
                            owner.register(if view.width == 32 { "r1" } else { "x1" })?;
                        *memory.displacement_mut() =
                            Immediate::new(0x3000u32.into(), view.width / 8)?;
                    }
                }
                Ok(())
            });
        let (trace, state, view) = (self.trace.clone(), self.state.clone(), self.view.clone());
        self.context
            .on_memory_write(CallbackId(0), move |owner, memory, value| {
                let write = state.writes.get();
                state.writes.set(write + 1);
                trace.row(json!([
                    "write",
                    state.depth.get(),
                    memory.address(),
                    memory.size(),
                    number(value.clone())?,
                    write
                ]));
                snapshot!(trace, "write-state", owner, view);
                if state.depth.get() != 0 || state.fired.get() || write != selected {
                    return Ok(());
                }
                if mode == 12 || mode == 13 {
                    state.fired.set(true);
                    if mode == 12 {
                        return Err("concretization write failure".into());
                    }
                    state.nested(owner, &trace, false, true)?;
                }
                Ok(())
            });
        let (trace, state, view) = (self.trace.clone(), self.state.clone(), self.view.clone());
        self.context
            .on_symbolic_simplification(CallbackId(0), move |owner, node| {
                let node = node.ok_or("Missing callback node")?;
                let trigger = state.root(node, selected, &trace)?;
                trace.row(json!([
                    "visit",
                    state.depth.get(),
                    node.node_type() as u32,
                    node.bitvector_size(),
                    number(node.evaluate())?
                ]));
                snapshot!(trace, "visit-state", owner, view);
                if !trigger || mode == 0 || mode >= 9 && mode != 14 && mode != 19 {
                    return Ok(Some(node.clone()));
                }
                state.fired.set(true);
                let ast = owner.ast_context();
                if mode == 1 {
                    state.remaining.set(0);
                    return Ok(Some(AstContext::bitvector(&ast, 2u32.into(), 8)?));
                }
                if mode == 2 {
                    state.remaining.set(0);
                    return Ok(Some(AstContext::array(&ast, 8)));
                }
                if mode == 3 {
                    return Ok(None);
                }
                if mode == 4 {
                    return Err("concretization symbolic failure".into());
                }
                if mode == 5 || mode == 6 {
                    state.nested(owner, &trace, false, mode == 5)?;
                }
                if mode == 7 {
                    state.nested(owner, &trace, true, false)?;
                }
                if mode == 19 {
                    state.nested(owner, &trace, true, false)?;
                    return Err("concretization nested failure".into());
                }
                if mode == 8 {
                    owner.symbolic_registry_mut()?.concretize_all_memory();
                    trace.row(json!(["cleared"]));
                    snapshot!(trace, "cleared-state", owner, view);
                }
                if mode == 14 {
                    state.remaining.set(0);
                    return Ok(Some(AstContext::zx(
                        &ast,
                        8,
                        &AstContext::bitvector(&ast, 3u32.into(), 8)?,
                    )?));
                }
                Ok(Some(node.clone()))
            });
    }
    fn run(&mut self, request: &Request) -> Result<(), String> {
        let ast = self.context.ast_context();
        self.context
            .set_mode(Mode::MemoryArray, request.storage >= 2);
        self.context
            .set_mode(Mode::AlignedMemory, matches!(request.storage, 1 | 3));
        if request.prepopulate != 0 && self.view.size != 0 {
            let mut value = BigUint::from(0u32);
            for offset in 0..self.view.size {
                value |= BigUint::from(0x20 + offset % 16) << (8 * offset);
            }
            let root = AstContext::bitvector(&ast, value, self.view.size * 8)?;
            let seed = self.context.new_expression(Some(&root), "seed".into())?;
            self.context
                .symbolic_registry_mut()?
                .assign_memory_expression(
                    &mut SeedCpu(self.view.width),
                    &seed,
                    &self.view.memory,
                )?;
            self.view.seed = Some(seed);
        }
        self.context
            .set_mode(Mode::AstOptimizations, request.optimized != 0);
        self.context
            .set_mode(Mode::OnlyOnSymbolized, request.mode == 16);
        let selected = match request.stage {
            0 => 0,
            1 => u32::from(request.storage >= 2 && request.prepopulate == 0),
            _ => self.view.size / 2,
        };
        self.trace.row(json!([
            "request",
            self.view.memory.address(),
            self.view.size,
            selected,
            request.enabled
        ]));
        snapshot!(self.trace, "before", self.context, self.view);
        self.install(request.mode, selected);
        let at = self.view.memory.address();
        let enabled = request.enabled != 0;
        let result = match request.operation {
            0 => self.context.concretize_memory(&MemoryAccess::new(at, 1)?),
            1 => self.context.concretize_memory(&self.view.memory),
            2 => self.context.write_byte(at, 0x41, enabled),
            3 => {
                let mut value = BigUint::from(0u32);
                for offset in 0..self.view.size {
                    value |= BigUint::from(0x41 + offset % 16) << (8 * offset);
                }
                self.context
                    .write_memory(&self.view.memory, &value, enabled)
            }
            _ => {
                let bytes = (0..self.view.size)
                    .map(|i| (0x41 + i % 16) as u8)
                    .collect::<Vec<_>>();
                self.context.write_memory_area(at, &bytes, enabled)
            }
        };
        match result {
            Ok(()) => self.trace.row(json!(["ok"])),
            Err(error) => self.trace.row(json!(["error", error])),
        }
        snapshot!(self.trace, "after", self.context, self.view);
        if matches!(request.mode, 9 | 12 | 18) {
            let result = if request.mode == 9 || request.mode == 18 {
                self.context
                    .read_byte(at, true)
                    .map(|byte| self.trace.row(json!(["retry-read", byte])))
            } else {
                self.context
                    .write_byte(at, 7, true)
                    .map(|()| self.trace.row(json!(["retry-write"])))
            };
            if let Err(error) = result {
                self.trace.row(json!(["retry-error", error]));
            }
            snapshot!(self.trace, "retry-state", self.context, self.view);
        }
        self.context
            .remove_callback(CallbackKind::SymbolicSimplification, CallbackId(0))?;
        let registry = self.context.symbolic_registry()?;
        self.trace
            .row(json!(["next-id", registry.next_expression_id()]));
        if let Some(array) = registry.current_memory_array() {
            let node = array.root()?;
            self.trace.row(json!([
                "array",
                array.id(),
                node.node_type() as u32,
                node.bitvector_size(),
                array.comment(),
                array.origin_memory().address(),
                array.origin_memory().size()
            ]));
            if node.is_array() {
                for offset in 0..self.view.size {
                    let result = AstContext::select(
                        &ast,
                        &AstContext::reference(&ast, array.clone())?,
                        BigUint::from(at.wrapping_add(u64::from(offset))),
                    );
                    match result {
                        Ok(node) => {
                            self.trace
                                .row(json!(["select", offset, number(node.evaluate())?]))
                        }
                        Err(error) => self.trace.row(json!(["select-error", offset, error])),
                    }
                }
            }
        }
        Ok(())
    }
}

/// Return native-compatible ordered trace JSON for `request`, or invalid-request JSON text.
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
    #[test]
    fn strict_tokens_and_decoded_duplicate_keys() {
        let base = r#"{"arch":"arm32","operation":"access","target":"byte","storage":"array","mode":"plain","optimized":0,"prepopulate":0,"stage":0,"enabled":0}"#;
        assert!(parse(base).is_some());
        for token in ["false", "0.0", "0e0", "1e9999"] {
            assert!(parse(&base.replace("\"stage\":0", &format!("\"stage\":{token}"))).is_none());
        }
        assert!(parse(&base.replace("\"stage\":0", "\"stage\":-0")).is_some());
        assert!(
            parse(&base.replace(
                "\"arch\":\"arm32\"",
                "\"arch\":false,\"\\u0061rch\":\"arm32\""
            ))
            .is_some()
        );
    }
    #[test]
    fn captured_address_and_disabled_set_callbacks_still_sync() -> Result<(), String> {
        let base = r#"{"arch":"aarch64","operation":"write_access","target":"word","storage":"array","mode":"read_operand","optimized":0,"prepopulate":0,"stage":0,"enabled":0}"#;
        let rows: Vec<Value> =
            serde_json::from_str(&scenario(base.into())?).map_err(|error| error.to_string())?;
        assert!(
            !rows
                .iter()
                .any(|row| row[0] == "write" || row[0] == "error")
        );
        assert!(
            rows.iter()
                .any(|row| row == &json!(["mutated-read", 0x3000, 2]))
        );
        assert!(rows.iter().any(|row| row == &json!(["select", 0, 0x41])));
        assert!(rows.iter().any(|row| row == &json!(["select", 3, 0x44])));
        Ok(())
    }
}
