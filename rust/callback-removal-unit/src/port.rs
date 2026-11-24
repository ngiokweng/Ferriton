//! Recorded removal traces through binding-free production Context APIs.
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
    rc::{Rc, Weak},
};

const INVALID: &str = "\"invalid request\"";
const KINDS: [&str; 5] = [
    "memory_read",
    "register_read",
    "memory_write",
    "register_write",
    "symbolic",
];
const CALLBACK_KINDS: [CallbackKind; 5] = [
    CallbackKind::MemoryRead,
    CallbackKind::RegisterRead,
    CallbackKind::MemoryWrite,
    CallbackKind::RegisterWrite,
    CallbackKind::SymbolicSimplification,
];
const POSITIONS: [&str; 5] = ["before", "after", "duplicate", "missing", "same_id"];

#[derive(Clone)]
struct Request {
    arch: Option<Architecture>,
    outer: usize,
    target: usize,
    position: usize,
    nested: usize,
    failure: usize,
    append: bool,
    caught: bool,
    refresh: bool,
}

fn parse(text: &str, lea: bool) -> Option<Request> {
    // Only the verification bridge uses stdlib JSON; production remains binding-free.
    Python::initialize();
    Python::attach(|py| {
        let value = py
            .import("json")
            .ok()?
            .call_method1("loads", (text,))
            .ok()?;
        let fields = value.cast::<PyDict>().ok()?;
        if fields.len() != if lea { 5 } else { 8 } {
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
        let arch = match string("arch")?.as_str() {
            "arm32" => Some(Architecture::Arm32),
            "aarch64" => Some(Architecture::Aarch64),
            "unconfigured" if !lea => None,
            _ => return None,
        };
        let position_text = string("position")?;
        let position = POSITIONS[..if lea { 2 } else { 5 }]
            .iter()
            .position(|item| *item == position_text)?;
        let failure = integer("failure")?;
        if failure > 2 {
            return None;
        }
        if lea {
            return Some(Request {
                arch,
                position,
                failure,
                append: flag("append")?,
                refresh: flag("refresh")?,
                outer: 0,
                target: 0,
                nested: 0,
                caught: false,
            });
        }
        let selector = |key: &str| {
            let text = string(key)?;
            KINDS.iter().position(|kind| *kind == text)
        };
        let outer = selector("outer")?;
        let target = selector("target")?;
        let nested = integer("nested")?;
        if nested > 2
            || (nested == 2 && outer == target)
            || (failure == 2 && (if nested == 2 { target } else { outer }) != 4)
            || (arch.is_none() && (outer != 4 || nested == 2))
        {
            return None;
        }
        Some(Request {
            arch,
            outer,
            target,
            position,
            nested,
            failure,
            append: flag("append")?,
            caught: flag("caught")?,
            refresh: false,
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
    entered: Cell<bool>,
    lives: RefCell<Vec<Weak<()>>>,
}

fn identity(position: usize, token: usize) -> CallbackId {
    CallbackId(match (position, token) {
        (2, 3) => 2,
        (2, 8) => 6,
        (4, 1 | 5) => (token - 1) as u64,
        _ => token as u64,
    })
}

macro_rules! install {
    ($owner:expr, $trace:expr, $view:expr, $state:expr, $kind:expr, $token:expr) => {{
        let (trace, view, state, kind, token) =
            ($trace.clone(), $view.clone(), $state.clone(), $kind, $token);
        let id = identity(view.request.position, token);
        let life = Rc::new(());
        state.lives.borrow_mut()[token] = Rc::downgrade(&life);
        let hook = move |owner: &mut CallbackContext<'_>| {
            // Each closure owns only its own sentinel; the fixture retains Weak probes.
            let _keep_alive = &life;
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
        let request = &view.request;
        trace.event("visit", token, kind);
        if request.nested == 2 && token == 1 && !self.entered.replace(true) {
            invoke!(owner, view, request.target)?;
            trace.event("nested-ok", token, request.target);
        }
        if token != if request.nested == 2 { 5 } else { 1 } || !self.armed.replace(false) {
            return Ok(false);
        }
        let victim_kind = if request.nested == 2 {
            request.outer
        } else {
            request.target
        };
        let base = if victim_kind == request.outer { 0 } else { 4 };
        let victim = if request.position == 3 {
            10
        } else {
            base + if matches!(request.position, 1 | 2) {
                2
            } else {
                0
            }
        };
        match owner.remove_callback(
            CALLBACK_KINDS[victim_kind],
            identity(request.position, victim),
        ) {
            Ok(()) => {
                trace.event("remove", victim, victim_kind);
                trace.event(
                    "expired",
                    victim,
                    usize::from(self.lives.borrow()[victim].strong_count() == 0),
                );
            }
            Err(_) if request.caught => trace.event("missing", victim, victim_kind),
            Err(error) => return Err(error),
        }
        if request.append {
            install!(owner, trace, view, self, victim_kind, 7);
            trace.event("append", 7, victim_kind);
        }
        if request.nested == 1 {
            invoke!(owner, view, request.target)?;
            trace.event("nested-ok", token, request.target);
        }
        if request.failure == 1 {
            return Err("removal callback failure".into());
        }
        Ok(request.failure == 2)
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
            let names = if arch == Architecture::Arm32 {
                ["r0", "r1"]
            } else {
                ["x0", "x1"]
            };
            let registers = [owner.register(names[0])?, owner.register(names[1])?];
            owner.write_register(&registers[0], &19u32.into(), false)?;
            owner.write_register(&registers[1], &23u32.into(), false)?;
            owner.write_byte(4096, 48, false)?;
            drop(owner.symbolize_register(&registers[0], "seed-register".into())?);
            drop(owner.symbolize_memory(&mut MemoryAccess::new(4096, 1)?, "seed-memory".into())?);
            owner.set_register_taint(&registers[0], true)?;
            owner.set_memory_taint(&MemoryAccess::new(4096, 1)?, true)?;
            Some(registers)
        } else {
            None
        };
        let ast = owner.ast_context();
        let held = AstContext::bitvector(&ast, 7u32.into(), 8)?;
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
                entered: Cell::new(false),
                lives: RefCell::new(std::iter::repeat_with(Weak::new).take(10).collect()),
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
                // This observation copy dies before any subsequent callback boundary.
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
        let live: Vec<usize> = self
            .state
            .lives
            .borrow()
            .iter()
            .enumerate()
            .filter_map(|(token, life)| (life.strong_count() != 0).then_some(token))
            .collect();
        self.trace.0.borrow_mut().push(format!(
            r#"{{"label":{},"status":{},"same_ast":{},"held":{},"mask":{},"physical":[{}],"seeds":{},"taint":{},"next":{},"live":{}}}"#,
            json!(label), json!(result.err().unwrap_or_else(|| "ok".into())),
            Rc::ptr_eq(&self.view.ast, &self.owner.ast_context()) as u8, self.view.held.evaluate(), mask,
            physical.join(","), json!(seeds), json!(taint), json!(next), json!(live)));
        Ok(())
    }

    fn run(mut self) -> Result<String, String> {
        let request = self.view.request.clone();
        for token in 0..4 {
            install!(
                self.owner,
                self.trace,
                self.view,
                self.state,
                request.outer,
                token
            );
        }
        if request.outer != request.target {
            for token in [4, 5, 6, 8] {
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
            ("cleared", request.outer),
            ("readded", request.outer),
        ] {
            if label == "cleared" {
                self.owner.clear_callbacks();
            }
            if label == "readded" {
                install!(
                    self.owner,
                    self.trace,
                    self.view,
                    self.state,
                    request.outer,
                    9
                );
            }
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

fn erase_memory(
    owner: &mut CallbackContext<'_>,
    request: &Request,
    trace: &Trace,
    base: &Register,
    cell: &MemoryAccess,
) -> Result<(), String> {
    owner.remove_callback(
        CallbackKind::MemoryRead,
        CallbackId(if request.position == 0 { 0 } else { 2 }),
    )?;
    lea_row(
        trace,
        "removed",
        cell,
        owner.read_register(base, false)?.to_string(),
    )?;
    if request.append {
        let (trace, base) = (trace.clone(), base.clone());
        owner.on_memory_read(CallbackId(3), move |owner, cell| {
            lea_row(
                &trace,
                "appended",
                cell,
                owner.read_register(&base, false)?.to_string(),
            )
        });
    }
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
    owner.write_byte(528, 77, false)?;
    let trace = Trace::default();
    let ready = Rc::new(Cell::new(false));
    // The register callback cannot borrow the actively borrowed mutable operand.
    // Consume its actual pre-refresh clone before the refresh can update it.
    let before_refresh = Rc::new(RefCell::new(None::<MemoryAccess>));
    for token in 0..3 {
        let (trace, base, request, ready, before_refresh) = (
            trace.clone(),
            base.clone(),
            request.clone(),
            ready.clone(),
            before_refresh.clone(),
        );
        let armed = Cell::new(true);
        owner.on_memory_read_mut(CallbackId(token), move |owner, cell| {
            lea_row(
                &trace,
                ["before", "actor", "after"][token as usize],
                cell,
                owner.read_register(&base, false)?.to_string(),
            )?;
            if token != 1 || !armed.replace(false) {
                return Ok(());
            }
            ready.set(true);
            cell.displacement_mut().set_value(16, base.get_size())?;
            owner.write_register(&base, &512u32.into(), false)?;
            if !request.refresh {
                erase_memory(owner, &request, &trace, &base, cell)?;
            }
            if request.failure == 1 {
                return Err("removing memory callback failure".into());
            }
            *before_refresh.borrow_mut() = Some(cell.clone());
            Ok(())
        });
    }
    let (captured_trace, captured_base) = (trace.clone(), base.clone());
    owner.on_register_read(CallbackId(4), move |owner, _| {
        if !ready.replace(false) {
            return Ok(());
        }
        let cell = before_refresh
            .borrow_mut()
            .take()
            .ok_or("Missing pre-refresh observation")?;
        lea_row(
            &captured_trace,
            "refresh",
            &cell,
            owner.read_register(&captured_base, false)?.to_string(),
        )?;
        if request.refresh {
            erase_memory(owner, &request, &captured_trace, &captured_base, &cell)?;
        }
        if request.failure == 2 {
            return Err("removing LEA refresh failure".into());
        }
        Ok(())
    });
    for label in ["read", "retry"] {
        let status = match owner.read_memory_with_lea(&mut memory, true) {
            Ok(value) => value.to_string(),
            Err(error) => error,
        };
        lea_row(
            &trace,
            label,
            &memory,
            owner.read_register(&base, false)?.to_string(),
        )?;
        trace.0.borrow_mut().push(format!(
            "[{},{},{}]",
            json!(status),
            memory.lea().ok_or("Missing final LEA")?.ptr_eq(&held) as u8,
            held.evaluate()
        ));
    }
    Ok(trace.finish())
}

/// Return ordered production removal rows for `request`, or the malformed-request result.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(request) = parse(&request, false) else {
        return Ok(INVALID.into());
    };
    Fixture::new(request)?.run()
}

/// Return live memory/LEA removal rows for `request`, or the malformed-request result.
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
    fn exact_flag_types_and_overwritten_keys_follow_stdlib_json() {
        let base = r#"{"arch":"arm32","outer":"memory_read","target":"memory_read","position":"before","nested":0,"failure":0,"append":0,"caught":0}"#;
        for key in ["nested", "failure", "append", "caught"] {
            for token in ["false", "0.0", "0e0", "18446744073709551616"] {
                assert!(
                    parse(
                        &base.replace(&format!("\"{key}\":0"), &format!("\"{key}\":{token}")),
                        false
                    )
                    .is_none()
                );
            }
            assert!(
                parse(
                    &base.replace(
                        &format!("\"{key}\":0"),
                        &format!("\"{key}\":NaN,\"{key}\":-0")
                    ),
                    false
                )
                .is_some()
            );
        }
    }

    #[test]
    fn same_active_id_removes_prior_capture_without_skipping_tail() -> Result<(), String> {
        let rows: Vec<serde_json::Value> = serde_json::from_str(&scenario(r#"{"arch":"unconfigured","outer":"symbolic","target":"symbolic","position":"same_id","nested":0,"failure":0,"append":1,"caught":0}"#.into())?).map_err(|e| e.to_string())?;
        assert_eq!(
            &rows[..8],
            &[
                json!(["visit", 0, 4]),
                json!(["visit", 1, 4]),
                json!(["remove", 0, 4]),
                json!(["expired", 0, 1]),
                json!(["append", 7, 4]),
                json!(["visit", 2, 4]),
                json!(["visit", 3, 4]),
                json!(["visit", 7, 4])
            ]
        );
        Ok(())
    }

    #[test]
    fn refresh_erasure_relocates_the_memory_anchor() -> Result<(), String> {
        let rows: Vec<serde_json::Value> = serde_json::from_str(&lea_scenario(
            r#"{"arch":"aarch64","position":"before","refresh":1,"failure":0,"append":1}"#.into(),
        )?)
        .map_err(|e| e.to_string())?;
        assert_eq!(rows[3], json!(["removed", 264, 264, 16, 512]));
        assert_eq!(rows[4], json!(["after", 528, 528, 16, 512]));
        assert_eq!(rows[5], json!(["appended", 528, 528, 16, 512]));
        Ok(())
    }
}
