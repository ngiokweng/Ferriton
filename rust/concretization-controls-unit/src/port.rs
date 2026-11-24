//! Native-compatible concretization observations driven by binding-free Context APIs.
#![forbid(unsafe_code)]

use ferriton_architecture_values_core::{MemoryState, Register};
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackContext, CallbackId};
use ferriton_ast_foundation_core::{AstContext, ExpressionHandle, MemoryAccess, NodeHandle};
use ferriton_modes_core::Mode;
use ferriton_symbolic_variable_core::VariableKind;
use num_bigint::BigUint;
use serde_json::{json, value::RawValue};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::Rc,
};

const INVALID: &str = "\"invalid request\"";

struct Request {
    arch: Option<Architecture>,
    operation: usize,
    target: usize,
    storage: usize,
    retention: usize,
    trigger: usize,
    failure: bool,
}

fn parse(text: &str) -> Option<Request> {
    let fields: BTreeMap<String, &RawValue> = serde_json::from_str(text).ok()?;
    if fields.len() != 7 {
        return None;
    }
    let string = |key: &str| serde_json::from_str::<String>(fields.get(key)?.get()).ok();
    let selector = |key: &str, table: &[&str]| {
        let text = string(key)?;
        table.iter().position(|value| *value == text)
    };
    let arch = match string("arch")?.as_str() {
        "arm32" => Some(Architecture::Arm32),
        "aarch64" => Some(Architecture::Aarch64),
        "unconfigured" => None,
        _ => return None,
    };
    let operation = selector("operation", &["register", "registers", "memory"])?;
    let target = selector(
        "target",
        &[
            "parent", "alias", "other", "flag", "invalid", "foreign", "vector", "zero",
        ],
    )?;
    let storage = selector(
        "storage",
        &["bitvector", "aligned", "array", "array_aligned"],
    )?;
    let retention = selector("retention", &["none", "handles", "references"])?;
    let trigger = selector(
        "trigger",
        &[
            "direct",
            "register_read",
            "memory_read",
            "register_write",
            "symbolic",
        ],
    )?;
    let failure = match fields.get("failure")?.get() {
        "0" | "-0" => false,
        "1" => true,
        _ => return None,
    };
    if (operation != 0 && target != 0)
        || (trigger == 0 && failure)
        || (arch.is_none()
            && (target != 0 || storage != 0 || retention != 0 || trigger != 0 || failure))
    {
        return None;
    }
    Some(Request {
        arch,
        operation,
        target,
        storage,
        retention,
        trigger,
        failure,
    })
}

// A cloned registry can answer the cache query without physical access. Every
// probe is dropped before a control, matching the native short snapshot lifetime.
struct ProbeCpu(u32);
impl MemoryState for ProbeCpu {
    fn gpr_bit_size(&self) -> u32 {
        self.0
    }
    fn read_concrete_memory_value(&self, _: u64, _: usize) -> Result<BigUint, String> {
        Err("Unexpected physical read during cache observation".into())
    }
    fn write_concrete_memory_value(&mut self, _: u64, _: usize, _: &BigUint) -> Result<(), String> {
        Err("Unexpected physical write during cache observation".into())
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
struct Trace(Rc<RefCell<Vec<String>>>);
impl Trace {
    fn error(&self, error: &str) {
        self.0
            .borrow_mut()
            .push(format!(r#"{{"label":"error","message":{}}}"#, json!(error)));
    }
    fn id(&self, label: &str, id: u64) {
        self.0
            .borrow_mut()
            .push(format!(r#"{{"label":{},"id":{id}}}"#, json!(label)));
    }
    fn finish(&self) -> String {
        format!("[{}]", self.0.borrow().join(","))
    }
}

#[derive(Clone)]
struct View {
    registers: Vec<Register>,
    target: Register,
    operation: usize,
    trigger: usize,
    failure: bool,
    width: u32,
    aligned_id: Option<u64>,
}

// Both public Context views expose the same actual-state queries. Formatting
// fields in native order matters because the outer API returns JSON as text.
macro_rules! snapshot {
    ($trace:expr, $label:expr, $owner:expr, $view:expr, $state:expr) => {{
        let view = &$view;
        let mut physical = Vec::new();
        for register in view.registers.iter().take(3) {
            physical.push($owner.read_register(register, false)?.to_string());
        }
        for offset in 0..4 { physical.push($owner.read_memory(&MemoryAccess::new(4096 + offset, 1)?, false)?.to_string()); }
        let mut registers = Vec::new();
        for register in &view.registers {
            if let Some(owner) = $owner.symbolic_register(register)? {
                registers.push([u64::from(register.get_id().0), owner.id()]);
            }
        }
        registers.sort_unstable();
        let bytes = $owner.symbolic_registry()?.symbolic_memory().into_iter()
            .map(|(address, owner)| [address, owner.id()]).collect::<Vec<_>>();
        let mut expressions = $owner.symbolic_registry_mut()?.expressions().into_keys().collect::<Vec<_>>();
        expressions.sort_unstable();
        let variables = $owner.symbolic_registry_mut()?.variables().into_keys().collect::<Vec<_>>();
        let (mut probe, mut aligned) = ($owner.symbolic_registry()?.clone(), Vec::<[u64;3]>::new());
        if let Some(id) = view.aligned_id
            && let Ok(expression) = probe.expression(id) {
            let memory = MemoryAccess::new(4096, 4)?;
            let root = probe.memory_ast_from_value(&ProbeCpu(view.width), 4096, 4, &memory, 0u32.into())?;
            if root.ptr_eq(&expression.root()?) { aligned.push([4096, 4, id]); }
        }
        let array = probe.current_memory_array().map_or(-1i64, |owner| owner.id() as i64);
        let next_expression = probe.next_expression_id();
        // new_variable only changes this copy's weak map/counter, never the shared AST.
        let next_variable = probe.new_variable(VariableKind::Undefined, 0, 1, String::new())?.borrow().get_id();
        let taint = $owner.taint_engine()?;
        let taint = [taint.is_register_tainted(&view.registers[0]) as u8,
                     taint.is_register_tainted(&view.registers[1]) as u8,
                     taint.is_memory_range_tainted(4096, 1) as u8];
        let modes = [$owner.is_mode_enabled(Mode::AlignedMemory) as u8,
                     $owner.is_mode_enabled(Mode::MemoryArray) as u8];
        $trace.0.borrow_mut().push(format!(
            r#"{{"label":{},"physical":[{}],"registers":{},"bytes":{},"expressions":{},"variables":{},"next":[{},{}],"array":{},"aligned":{},"callbacks":{},"taint":{},"modes":{}}}"#,
            json!($label), physical.join(","), json!(registers), json!(bytes), json!(expressions), json!(variables),
            next_expression, next_variable, array, json!(aligned), json!($state.counts.get()), json!(taint), json!(modes)));
    }};
}

macro_rules! control {
    ($trace:expr, $owner:expr, $view:expr, $state:expr) => {{
        snapshot!($trace, "before-control", $owner, $view, $state);
        match $view.operation {
            0 => $owner.concretize_register(&$view.target)?,
            1 => $owner.concretize_all_registers()?,
            _ => $owner.concretize_all_memory()?,
        }
        snapshot!($trace, "after-control", $owner, $view, $state);
    }};
}

#[derive(Default)]
struct State {
    active: Cell<bool>,
    counts: Cell<[u32; 5]>,
}
impl State {
    fn callback(
        &self,
        trace: &Trace,
        owner: &mut CallbackContext<'_>,
        view: &View,
        kind: usize,
    ) -> Result<(), String> {
        let mut counts = self.counts.get();
        counts[kind] += 1;
        self.counts.set(counts);
        snapshot!(trace, "callback", owner, view, self);
        if self.active.get()
            && ((view.trigger < 4 && view.trigger == kind + 1) || (view.trigger == 4 && kind == 4))
        {
            control!(trace, owner, view, self);
            if view.failure {
                return Err("controls callback failure".into());
            }
        }
        Ok(())
    }
}

struct Fixture {
    owner: ArmContext,
    view: View,
    trace: Trace,
    state: Rc<State>,
    kept: Vec<ExpressionHandle>,
    references: Vec<NodeHandle>,
}
impl Fixture {
    fn new(request: &Request, arch: Architecture) -> Result<Self, String> {
        let mut owner = ArmContext::new();
        owner.set_architecture(arch);
        let a64 = arch == Architecture::Aarch64;
        let mut registers = vec![
            owner.register(if a64 { "x0" } else { "r0" })?,
            owner.register(if a64 { "x1" } else { "r1" })?,
            owner.register("c")?,
        ];
        if a64 {
            registers.push(owner.register("q0")?);
        }
        let target = if request.target == 4 {
            Register::default()
        } else if request.target == 5 {
            let mut other = ArmContext::new();
            other.set_architecture(if a64 {
                Architecture::Arm32
            } else {
                Architecture::Aarch64
            });
            other.register(if a64 { "r0" } else { "x0" })?
        } else {
            let names = if a64 {
                ["x0", "w0", "x1", "c", "x0", "x0", "b0", "xzr"]
            } else {
                ["r0", "r0", "r1", "c", "r0", "r0", "r1", "r0"]
            };
            owner.register(names[request.target])?
        };
        for (register, value) in registers.iter().take(3).zip([19u32, 23, 1]) {
            owner.write_register(register, &value.into(), false)?;
        }
        owner.write_memory_area(4096, &[48, 49, 50, 51], false)?;
        owner.set_mode(
            Mode::AlignedMemory,
            request.storage == 1 || request.storage == 3,
        );
        owner.set_mode(Mode::MemoryArray, request.storage >= 2);
        for (register, alias) in registers.iter().zip(["first", "second", "flag", "vector"]) {
            drop(owner.symbolize_register(register, alias.into())?);
        }
        let aligned_id = (request.storage == 1)
            .then(|| owner.symbolic_registry().map(|r| r.next_expression_id()))
            .transpose()?;
        drop(owner.symbolize_memory(&mut MemoryAccess::new(4096, 4)?, "bytes".into())?);
        owner.set_register_taint(&registers[0], true)?;
        owner.set_memory_taint(&MemoryAccess::new(4096, 1)?, true)?;
        let (mut kept, mut references) = (Vec::new(), Vec::new());
        if request.retention != 0 {
            for expression in owner.symbolic_expressions()?.into_values() {
                if request.retention == 1 {
                    kept.push(expression);
                } else {
                    references.push(AstContext::reference(&owner.ast_context(), expression)?);
                }
            }
        }
        let view = View {
            registers,
            target,
            operation: request.operation,
            trigger: request.trigger,
            failure: request.failure,
            width: owner.gpr_bit_size()?,
            aligned_id,
        };
        let mut fixture = Self {
            owner,
            view,
            trace: Trace::default(),
            state: Rc::new(State {
                active: Cell::new(true),
                ..State::default()
            }),
            kept,
            references,
        };
        fixture.install();
        Ok(fixture)
    }

    fn install(&mut self) {
        let (trace, state, view) = (self.trace.clone(), self.state.clone(), self.view.clone());
        self.owner.on_register_read(CallbackId(0), move |owner, _| {
            state.callback(&trace, owner, &view, 0)
        });
        let (trace, state, view) = (self.trace.clone(), self.state.clone(), self.view.clone());
        self.owner.on_memory_read(CallbackId(0), move |owner, _| {
            state.callback(&trace, owner, &view, 1)
        });
        let (trace, state, view) = (self.trace.clone(), self.state.clone(), self.view.clone());
        self.owner
            .on_register_write(CallbackId(0), move |owner, _, _| {
                state.callback(&trace, owner, &view, 2)
            });
        let (trace, state, view) = (self.trace.clone(), self.state.clone(), self.view.clone());
        self.owner
            .on_memory_write(CallbackId(0), move |owner, _, _| {
                state.callback(&trace, owner, &view, 3)
            });
        let (trace, state, view) = (self.trace.clone(), self.state.clone(), self.view.clone());
        self.owner
            .on_symbolic_simplification(CallbackId(0), move |owner, node| {
                state.callback(&trace, owner, &view, 4)?;
                Ok(node.cloned())
            });
    }

    fn invoke(&mut self) -> Result<(), String> {
        match self.view.trigger {
            0 => {
                control!(self.trace, self.owner, self.view, self.state);
            }
            1 => {
                self.owner.read_register(&self.view.registers[1], true)?;
            }
            2 => {
                self.owner.read_memory(&MemoryAccess::new(4096, 1)?, true)?;
            }
            3 => self
                .owner
                .write_register(&self.view.registers[1], &7u32.into(), true)?,
            _ => {
                let root = AstContext::bitvector(&self.owner.ast_context(), 5u32.into(), 8)?;
                let expression = self.owner.new_expression(Some(&root), "outer".into())?;
                self.trace.id("allocated", expression.id());
            }
        }
        Ok(())
    }

    fn run(&mut self) -> Result<String, String> {
        let valid = self
            .owner
            .register_by_id(self.view.target.get_parent())
            .is_ok();
        self.trace.0.borrow_mut().push(format!(
            r#"{{"label":"target","parent":{},"valid":{}}}"#,
            self.view.target.get_parent().0,
            valid as u8
        ));
        snapshot!(self.trace, "initial", self.owner, self.view, self.state);
        if let Err(error) = self.invoke() {
            self.trace.error(&error);
        }
        snapshot!(self.trace, "after", self.owner, self.view, self.state);
        if self.view.failure {
            if let Err(error) = self.invoke() {
                self.trace.error(&error);
            }
            snapshot!(self.trace, "retry", self.owner, self.view, self.state);
        } else if self.view.trigger == 0 {
            control!(self.trace, self.owner, self.view, self.state);
            snapshot!(self.trace, "repeat", self.owner, self.view, self.state);
        }
        self.state.active.set(false);
        self.kept.clear();
        self.references.clear();
        snapshot!(self.trace, "released", self.owner, self.view, self.state);
        let root = AstContext::bitvector(&self.owner.ast_context(), 9u32.into(), 8)?;
        let sentinel = self.owner.new_expression(Some(&root), "sentinel".into())?;
        self.trace.id("sentinel", sentinel.id());
        snapshot!(self.trace, "final", self.owner, self.view, self.state);
        Ok(self.trace.finish())
    }
}

/// Return native-compatible trace JSON for `request`, or exact invalid-request text.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(request) = parse(&request) else {
        return Ok(INVALID.into());
    };
    let Some(arch) = request.arch else {
        let mut owner = ArmContext::new();
        let result = match request.operation {
            0 => owner.concretize_register(&Register::default()),
            1 => owner.concretize_all_registers(),
            _ => owner.concretize_all_memory(),
        };
        let trace = Trace::default();
        if let Err(error) = result {
            trace.error(&error);
        }
        return Ok(trace.finish());
    };
    Fixture::new(&request, arch)?.run()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_integer_tokens_and_last_decoded_keys() {
        let base = r#"{"arch":"arm32","operation":"register","target":"parent","storage":"array","retention":"none","trigger":"direct","failure":0}"#;
        assert!(parse(base).is_some());
        for token in ["false", "0.0", "0e0", "1e9999"] {
            assert!(
                parse(&base.replace("\"failure\":0", &format!("\"failure\":{token}"))).is_none()
            );
        }
        assert!(parse(&base.replace("\"failure\":0", "\"failure\":-0")).is_some());
        assert!(
            parse(&base.replace(
                "\"arch\":\"arm32\"",
                "\"arch\":false,\"\\u0061rch\":\"arm32\""
            ))
            .is_some()
        );
    }

    #[test]
    fn retained_array_owners_expire_only_after_release() -> Result<(), String> {
        let text = r#"{"arch":"aarch64","operation":"memory","target":"parent","storage":"array","retention":"references","trigger":"direct","failure":0}"#;
        let rows: Vec<serde_json::Value> =
            serde_json::from_str(&scenario(text.into())?).map_err(|error| error.to_string())?;
        let row = |label: &str| {
            rows.iter()
                .find(|row| row["label"] == label)
                .ok_or_else(|| format!("Missing {label}"))
        };
        assert_eq!(row("after")?["array"], -1);
        assert_eq!(row("initial")?["expressions"], row("after")?["expressions"]);
        assert_eq!(row("released")?["expressions"], json!([0, 1, 2, 3]));
        assert_eq!(row("after")?["callbacks"], json!([0, 0, 0, 0, 0]));
        Ok(())
    }
}
