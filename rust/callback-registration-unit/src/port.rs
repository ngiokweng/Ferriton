//! Recorded registration traces through binding-free production Context APIs.
#![forbid(unsafe_code)]

use ferriton_architecture_values_core::Register;
use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackContext, CallbackId, CallbackKind,
};
use ferriton_ast_foundation_core::{AstContext, ContextHandle, MemoryAccess, NodeHandle};
use ferriton_modes_core::Mode;
use ferriton_symbolic_variable_core::VariableKind;
use pyo3::{
    prelude::*,
    types::{PyBool, PyDict, PyInt},
};
use serde_json::json;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const INVALID: &str = "\"invalid request\"";
const KINDS: [&str; 5] = [
    "memory_read",
    "register_read",
    "memory_write",
    "register_write",
    "symbolic",
];

#[derive(Clone)]
struct Request {
    arch: Option<Architecture>,
    outer: usize,
    target: usize,
    duplicate: bool,
    failure: usize,
    nested: bool,
    preexisting: bool,
    chain: usize,
}

fn parse(text: &str, lea: bool) -> Option<Request> {
    // Verification transport retains stdlib JSON semantics. Production cores
    // have no dependency on Python, transport parsing or the original observer.
    Python::initialize();
    Python::attach(|py| {
        let value = py
            .import("json")
            .ok()?
            .call_method1("loads", (text,))
            .ok()?;
        let fields = value.cast::<PyDict>().ok()?;
        if fields.len() != if lea { 2 } else { 8 } {
            return None;
        }
        let string = |key: &str| fields.get_item(key).ok()??.extract::<String>().ok();
        let integer = |key: &str| {
            let value = fields.get_item(key).ok()??;
            if value.is_instance_of::<PyBool>() {
                return None;
            }
            value.cast::<PyInt>().ok()?.extract::<usize>().ok()
        };
        let flag = |key: &str| match integer(key)? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        };
        let selector = |key: &str| {
            let text = string(key)?;
            KINDS.iter().position(|kind| *kind == text)
        };
        let arch = match string("arch")?.as_str() {
            "arm32" => Some(Architecture::Arm32),
            "aarch64" => Some(Architecture::Aarch64),
            "unconfigured" if !lea => None,
            _ => return None,
        };
        let failure = integer("failure")?;
        if failure > 2 {
            return None;
        }
        if lea {
            return Some(Request {
                arch,
                failure,
                outer: 0,
                target: 0,
                duplicate: false,
                nested: false,
                preexisting: false,
                chain: 0,
            });
        }
        let outer = selector("outer")?;
        let target = selector("target")?;
        let nested = flag("nested")?;
        let chain = integer("chain")?;
        if chain > 2
            || (failure == 2 && outer != 4)
            || (arch.is_none() && (outer != 4 || (nested && target != 4)))
        {
            return None;
        }
        Some(Request {
            arch,
            outer,
            target,
            failure,
            nested,
            chain,
            duplicate: flag("duplicate")?,
            preexisting: flag("preexisting")?,
        })
    })
}

#[derive(Clone, Default)]
struct Trace(Rc<RefCell<Vec<String>>>);
impl Trace {
    fn event(&self, label: &str, token: usize, kind: usize) {
        self.0
            .borrow_mut()
            .push(json!([label, token, kind]).to_string());
    }
    fn finish(&self) -> String {
        format!("[{}]", self.0.borrow().join(","))
    }
}

struct View {
    request: Request,
    ast: ContextHandle,
    held: NodeHandle,
    registers: Option<[Register; 2]>,
}

struct State {
    armed: Cell<bool>,
    chain_left: Cell<usize>,
    chain_added: Cell<usize>,
}

// Owning and scoped registration use the same typed list and caller identities.
macro_rules! install {
    ($owner:expr, $trace:expr, $view:expr, $state:expr, $kind:expr, $token:expr) => {{
        let (trace, view, state, kind, token) =
            ($trace.clone(), $view.clone(), $state.clone(), $kind, $token);
        let id = CallbackId(if token == 3 { 2 } else { token as u64 });
        let hook = move |owner: &mut CallbackContext<'_>| {
            state.callback(owner, &trace, &view, token, kind)
        };
        match kind {
            0 => $owner.on_memory_read(id, move |owner, _| hook(owner).map(|_| ())),
            1 => $owner.on_register_read(id, move |owner, _| hook(owner).map(|_| ())),
            2 => $owner.on_memory_write(id, move |owner, _, _| hook(owner).map(|_| ())),
            3 => $owner.on_register_write(id, move |owner, _, _| hook(owner).map(|_| ())),
            _ => $owner.on_symbolic_simplification(id, move |owner, node| {
                if hook(owner)? {
                    Ok(None)
                } else {
                    Ok(node.cloned())
                }
            }),
        }
    }};
}

macro_rules! invoke {
    ($owner:expr, $view:expr, $kind:expr) => {{
        (|| -> Result<(), String> {
            match $kind {
                0 => {
                    $owner.read_byte(4096, true)?;
                }
                1 => {
                    $owner.read_register(
                        &$view
                            .registers
                            .as_ref()
                            .map(|r| r[0].clone())
                            .unwrap_or_default(),
                        true,
                    )?;
                }
                2 => $owner.write_byte(8192, 71, true)?,
                3 => $owner.write_register(
                    &$view
                        .registers
                        .as_ref()
                        .map(|r| r[1].clone())
                        .unwrap_or_default(),
                    &71u32.into(),
                    true,
                )?,
                _ => {
                    let result = $owner.process_ast_callbacks(
                        CallbackKind::SymbolicSimplification,
                        Some(&$view.held),
                    )?;
                    if !result.is_some_and(|node| node.ptr_eq(&$view.held)) {
                        return Err("unexpected symbolic replacement".into());
                    }
                }
            }
            Ok(())
        })()
    }};
}

impl State {
    fn callback(
        self: &Rc<Self>,
        owner: &mut CallbackContext<'_>,
        trace: &Trace,
        view: &Rc<View>,
        token: usize,
        kind: usize,
    ) -> Result<bool, String> {
        trace.event("visit", token, kind);
        if (token == 2 || token >= 6) && self.chain_left.get() != 0 {
            self.chain_left.set(self.chain_left.get() - 1);
            let added = 6 + self.chain_added.get();
            self.chain_added.set(self.chain_added.get() + 1);
            install!(owner, trace, view, self, view.request.target, added);
            trace.event("append", added, view.request.target);
        }
        if token != 0 || !self.armed.replace(false) {
            return Ok(false);
        }
        for added in 2..if view.request.duplicate { 4 } else { 3 } {
            install!(owner, trace, view, self, view.request.target, added);
            trace.event("append", added, view.request.target);
        }
        if view.request.nested {
            invoke!(owner, view, view.request.target)?;
            trace.event("nested-ok", 0, view.request.target);
        }
        if view.request.failure == 1 {
            return Err("registration callback failure".into());
        }
        Ok(view.request.failure == 2)
    }
}

struct Fixture {
    owner: ArmContext,
    view: Rc<View>,
    state: Rc<State>,
    trace: Trace,
}

impl Fixture {
    fn new(request: Request) -> Result<Self, String> {
        let mut owner = ArmContext::new();
        let registers = if let Some(arch) = request.arch {
            owner.set_architecture(arch);
            let first = owner.register(if arch == Architecture::Arm32 {
                "r0"
            } else {
                "x0"
            })?;
            let second = owner.register(if arch == Architecture::Arm32 {
                "r1"
            } else {
                "x1"
            })?;
            owner.write_register(&first, &19u32.into(), false)?;
            owner.write_register(&second, &23u32.into(), false)?;
            owner.write_byte(4096, 48, false)?;
            drop(owner.symbolize_register(&first, "seed-register".into())?);
            drop(owner.symbolize_memory(&mut MemoryAccess::new(4096, 1)?, "seed-memory".into())?);
            owner.set_register_taint(&first, true)?;
            owner.set_memory_taint(&MemoryAccess::new(4096, 1)?, true)?;
            Some([first, second])
        } else {
            None
        };
        let ast = owner.ast_context();
        let held = AstContext::bitvector(&ast, 7u32.into(), 8)?;
        let chain = request.chain;
        Ok(Self {
            owner,
            view: Rc::new(View {
                request,
                ast,
                held,
                registers,
            }),
            trace: Trace::default(),
            state: Rc::new(State {
                armed: Cell::new(true),
                chain_left: Cell::new(chain),
                chain_added: Cell::new(0),
            }),
        })
    }

    fn snapshot(&mut self, label: &str, result: Result<(), String>) -> Result<(), String> {
        let mut physical = Vec::new();
        let mut seeds = Vec::<u64>::new();
        let mut taint = Vec::<u8>::new();
        let mut next = Vec::<u64>::new();
        if let Some(registers) = &self.view.registers {
            for register in registers {
                physical.push(self.owner.read_register(register, false)?.to_string());
            }
            for address in [4096, 8192] {
                physical.push(self.owner.read_byte(address, false)?.to_string());
            }
            seeds.push(
                self.owner
                    .symbolic_register(&registers[0])?
                    .ok_or("Missing seed register")?
                    .id(),
            );
            seeds.push(
                self.owner
                    .symbolic_registry()?
                    .symbolic_memory()
                    .get(&4096)
                    .ok_or("Missing seed memory")?
                    .id(),
            );
            {
                // Destroy the observation copy before any later callback boundary.
                let mut registry = self.owner.symbolic_registry()?.clone();
                next.push(registry.next_expression_id());
                next.push(
                    u64::try_from(
                        registry
                            .new_variable(VariableKind::Undefined, 0, 1, String::new())?
                            .borrow()
                            .get_id(),
                    )
                    .map_err(|e| e.to_string())?,
                );
            }
            let engine = self.owner.taint_engine()?;
            taint.extend([
                engine.is_register_tainted(&registers[0]) as u8,
                engine.is_memory_range_tainted(4096, 1) as u8,
            ]);
        }
        let mask = Mode::ALL.iter().fold(0u16, |mask, mode| {
            mask | (u16::from(self.owner.is_mode_enabled(*mode)) << *mode as u8)
        });
        self.trace.0.borrow_mut().push(format!(
            r#"{{"label":{},"status":{},"same_ast":{},"held":{},"mask":{},"physical":[{}],"seeds":{},"taint":{},"next":{}}}"#,
            json!(label), json!(result.err().unwrap_or_else(|| "ok".into())),
            Rc::ptr_eq(&self.view.ast, &self.owner.ast_context()) as u8, self.view.held.evaluate(),
            mask, physical.join(","), json!(seeds), json!(taint), json!(next)));
        Ok(())
    }

    fn run(mut self) -> Result<String, String> {
        let request = self.view.request.clone();
        for token in 0..2 {
            install!(
                self.owner,
                self.trace,
                self.view,
                self.state,
                request.outer,
                token
            );
        }
        if request.preexisting && request.target != request.outer {
            for token in 4..6 {
                install!(
                    self.owner,
                    self.trace,
                    self.view,
                    self.state,
                    request.target,
                    token
                );
            }
        }
        for (label, kind) in [
            ("first", request.outer),
            ("retry", request.outer),
            ("target", request.target),
            ("target-retry", request.target),
        ] {
            let result = invoke!(self.owner, self.view, kind);
            self.snapshot(label, result)?;
        }
        Ok(self.trace.finish())
    }
}

fn lea_row(
    trace: &Trace,
    label: &str,
    memory: &MemoryAccess,
    base_value: String,
) -> Result<(), String> {
    trace.0.borrow_mut().push(format!(
        "[{},{},{},{},{}]",
        json!(label),
        memory.address(),
        memory.lea().ok_or("Missing observed LEA")?.evaluate(),
        memory.displacement().get_value(),
        base_value
    ));
    Ok(())
}

fn lea_run(request: Request) -> Result<String, String> {
    let mut owner = ArmContext::new();
    let arch = request.arch.ok_or("Missing LEA architecture")?;
    owner.set_architecture(arch);
    let base = owner.register(if arch == Architecture::Arm32 {
        "r0"
    } else {
        "x0"
    })?;
    owner.write_register(&base, &256u32.into(), false)?;
    let mut memory = MemoryAccess::new(0, 1)?;
    *memory.base_mut() = base.clone();
    memory.displacement_mut().set_value(8, base.get_size())?;
    owner.init_lea_ast(&mut memory, true)?;
    let held = memory.lea().ok_or("Missing initial LEA")?;
    owner.write_byte(264, 9, false)?;
    owner.write_byte(792, 77, false)?;
    let trace = Trace::default();
    // A nested register callback cannot borrow the active operand. Consume
    // its actual pre-refresh observation before refresh can change it.
    let before_refresh = Rc::new(RefCell::new(None::<MemoryAccess>));
    let armed = Cell::new(true);
    let (captured_trace, captured_base, captured_refresh) =
        (trace.clone(), base.clone(), before_refresh.clone());
    owner.on_memory_read_mut(CallbackId(0), move |owner, cell| {
        lea_row(
            &captured_trace,
            "initial",
            cell,
            owner.read_register(&captured_base, false)?.to_string(),
        )?;
        if !armed.replace(false) {
            return Ok(());
        }
        let (trace, base) = (captured_trace.clone(), captured_base.clone());
        let added_armed = Cell::new(true);
        owner.on_memory_read_mut(CallbackId(2), move |owner, cell| {
            lea_row(
                &trace,
                "added",
                cell,
                owner.read_register(&base, false)?.to_string(),
            )?;
            if added_armed.replace(false) {
                cell.displacement_mut().set_value(24, base.get_size())?;
                owner.write_register(&base, &768u32.into(), false)?;
            }
            Ok(())
        });
        cell.displacement_mut()
            .set_value(16, captured_base.get_size())?;
        owner.write_register(&captured_base, &512u32.into(), false)?;
        if request.failure == 2 {
            *captured_refresh.borrow_mut() = Some(cell.clone());
        }
        if request.failure == 1 {
            return Err("appending memory callback failure".into());
        }
        Ok(())
    });
    let (captured_trace, captured_base) = (trace.clone(), base.clone());
    owner.on_memory_read(CallbackId(1), move |owner, cell| {
        lea_row(
            &captured_trace,
            "tail",
            cell,
            owner.read_register(&captured_base, false)?.to_string(),
        )
    });
    if request.failure == 2 {
        let (trace, base) = (trace.clone(), base.clone());
        owner.on_register_read(CallbackId(3), move |owner, _| {
            let cell = before_refresh
                .borrow_mut()
                .take()
                .ok_or("Missing pre-refresh observation")?;
            lea_row(
                &trace,
                "refresh",
                &cell,
                owner.read_register(&base, false)?.to_string(),
            )?;
            Err("appending LEA refresh failure".into())
        });
    }
    for label in ["read", "retry"] {
        let status = match owner.read_memory_with_lea(&mut memory, true) {
            Ok(value) => value.to_string(),
            Err(error) => error,
        };
        trace
            .0
            .borrow_mut()
            .push(json!([label, status]).to_string());
        lea_row(
            &trace,
            "after",
            &memory,
            owner.read_register(&base, false)?.to_string(),
        )?;
    }
    trace.0.borrow_mut().push(format!(
        "[\"held\",{},{}]",
        held.evaluate(),
        memory.lea().ok_or("Missing final LEA")?.ptr_eq(&held) as u8
    ));
    Ok(trace.finish())
}

/// Return ordered production-API registration rows for `request`, or invalid-request text.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(request) = parse(&request, false) else {
        return Ok(INVALID.into());
    };
    Fixture::new(request)?.run()
}

/// Return mutable-read/LEA registration rows for `request`, or invalid-request text.
pub fn lea_scenario(request: String) -> Result<String, String> {
    let Some(request) = parse(&request, true) else {
        return Ok(INVALID.into());
    };
    lea_run(request)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_integer_flags_and_duplicate_keys_preserve_stdlib_json_rules() {
        let base = r#"{"arch":"arm32","outer":"memory_read","target":"memory_read","duplicate":0,"failure":0,"nested":0,"preexisting":0,"chain":0}"#;
        for key in ["duplicate", "failure", "nested", "preexisting", "chain"] {
            let token = format!("\"{key}\":0");
            for invalid in ["false", "0.0", "0e0", "18446744073709551616"] {
                assert!(
                    parse(
                        &base.replace(&token, &format!("\"{key}\":{invalid}")),
                        false
                    )
                    .is_none()
                );
            }
            for ignored in ["NaN", "Infinity", "-Infinity"] {
                assert!(
                    parse(
                        &base.replace(&token, &format!("\"{key}\":{ignored},\"{key}\":-0")),
                        false
                    )
                    .is_some()
                );
            }
        }
        assert!(parse(&base.replace("\"arch\"", "\"\\u0061rch\""), false).is_some());
    }

    #[test]
    fn symbolic_null_failure_commits_appends_for_retry() -> Result<(), String> {
        let rows: Vec<serde_json::Value> = serde_json::from_str(&scenario(r#"{"arch":"unconfigured","outer":"symbolic","target":"symbolic","duplicate":1,"failure":2,"nested":0,"preexisting":0,"chain":2}"#.into())?).map_err(|e| e.to_string())?;
        assert_eq!(rows[1], json!(["append", 2, 4]));
        assert!(rows.iter().any(|row| row == &json!(["visit", 7, 4])));
        assert!(
            rows.iter()
                .any(|row| row["label"] == "retry" && row["status"] == "ok")
        );
        Ok(())
    }

    #[test]
    fn appended_memory_callback_sees_refreshed_operand() -> Result<(), String> {
        let rows: Vec<serde_json::Value> =
            serde_json::from_str(&lea_scenario(r#"{"arch":"aarch64","failure":0}"#.into())?)
                .map_err(|e| e.to_string())?;
        assert_eq!(rows[1], json!(["tail", 528, 528, 16, 512]));
        assert_eq!(rows[2], json!(["added", 528, 528, 16, 512]));
        assert_eq!(rows[4], json!(["after", 792, 792, 24, 768]));
        Ok(())
    }
}
