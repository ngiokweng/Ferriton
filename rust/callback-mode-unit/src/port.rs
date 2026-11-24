//! Native-compatible mode traces through the binding-free Context and callback APIs.
#![forbid(unsafe_code)]

use ferriton_architecture_values_core::Register;
use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackContext, CallbackId, CallbackKind,
};
use ferriton_ast_foundation_core::{AstContext, ContextHandle, MemoryAccess, NodeHandle, NodeType};
use ferriton_modes_core::Mode;
use ferriton_numeric_core::BinaryOp;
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

#[derive(Clone)]
struct Request {
    arch: Option<Architecture>,
    action: usize,
    mode: Mode,
    mask: u16,
    trigger: usize,
    failure: bool,
}

fn parse(text: &str) -> Option<Request> {
    // Verification transport retains Python's duplicate-key, nonstandard-number,
    // integer-digit and nesting rules. The production Context has no Python dependency.
    Python::initialize();
    Python::attach(|py| {
        let root = py
            .import("json")
            .ok()?
            .call_method1("loads", (text,))
            .ok()?;
        let fields = root.cast::<PyDict>().ok()?;
        if fields.len() != 6 {
            return None;
        }
        let string = |key: &str| fields.get_item(key).ok()??.extract::<String>().ok();
        let selector = |key: &str, choices: &[&str]| {
            let value = string(key)?;
            choices.iter().position(|choice| *choice == value)
        };
        let integer = |key: &str| {
            let value = fields.get_item(key).ok()??;
            if value.is_instance_of::<PyBool>() {
                return None;
            }
            value.cast::<PyInt>().ok()?.extract::<usize>().ok()
        };
        let arch = match string("arch")?.as_str() {
            "arm32" => Some(Architecture::Arm32),
            "aarch64" => Some(Architecture::Aarch64),
            "unconfigured" => None,
            _ => return None,
        };
        let action = selector("action", &["enable", "disable", "clear"])?;
        let mode_id = integer("mode")?;
        let mode = *Mode::ALL.get(mode_id)?;
        let mask = u16::try_from(integer("mask")?).ok()?;
        let trigger = selector(
            "trigger",
            &[
                "direct",
                "memory_read",
                "register_read",
                "memory_write",
                "register_write",
                "symbolic",
            ],
        )?;
        let failure = match integer("failure")? {
            0 => false,
            1 => true,
            _ => return None,
        };
        if mask > 4095
            || (action == 2 && mode_id != 0)
            || (trigger == 0 && failure)
            || (arch.is_none() && trigger != 0 && trigger != 5)
        {
            return None;
        }
        Some(Request {
            arch,
            action,
            mode,
            mask,
            trigger,
            failure,
        })
    })
}

fn bvor(context: &ContextHandle, left: &NodeHandle) -> Result<NodeHandle, String> {
    let right = AstContext::bitvector(context, 0u32.into(), 8)?;
    AstContext::binary(context, BinaryOp::Or, left, &right)
}

#[derive(Clone, Default)]
struct Trace(Rc<RefCell<Vec<String>>>);
impl Trace {
    fn status(&self, label: &str, result: Result<(), String>) {
        let status = result.err().unwrap_or_else(|| "ok".into());
        self.0.borrow_mut().push(format!(
            r#"{{"label":{},"status":{}}}"#,
            json!(label),
            json!(status)
        ));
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

#[derive(Default)]
struct State {
    armed: Cell<bool>,
    counts: Cell<[u32; 5]>,
}

// Both views use the real public state. Text field order is observable because
// the adapter's return value is JSON text, rather than an object.
macro_rules! snapshot {
    ($trace:expr, $label:expr, $owner:expr, $view:expr, $state:expr) => {{
        let view = &$view;
        let mask = Mode::ALL.iter().fold(0u16, |mask, mode| mask | (u16::from($owner.is_mode_enabled(*mode)) << *mode as u8));
        let left = AstContext::bitvector(&view.ast, 7u32.into(), 8)?;
        let probe = bvor(&view.ast, &left)?;
        let same_ast = Rc::ptr_eq(&view.ast, &$owner.ast_context()) as u8;
        let mut physical = Vec::<String>::new();
        let mut seeds = Vec::<u64>::new();
        let mut taint = Vec::<u8>::new();
        let mut next = Vec::<u64>::new();
        if let Some(registers) = &view.registers {
            for register in registers { physical.push($owner.read_register(register, false)?.to_string()); }
            physical.push($owner.read_memory(&MemoryAccess::new(4096, 1)?, false)?.to_string());
            seeds.push($owner.symbolic_register(&registers[0])?.ok_or("Missing seed register owner")?.id());
            seeds.push($owner.symbolic_registry()?.symbolic_memory().get(&4096).ok_or("Missing seed memory owner")?.id());
            {
                // Drop the observation copy before a callback or mode control can run.
                let mut registry = $owner.symbolic_registry()?.clone();
                next.push(registry.next_expression_id());
                next.push(u64::try_from(registry.new_variable(VariableKind::Undefined, 0, 1, String::new())?.borrow().get_id()).map_err(|error| error.to_string())?);
            }
            let engine = $owner.taint_engine()?;
            taint.extend([engine.is_register_tainted(&registers[0]) as u8, engine.is_memory_range_tainted(4096, 1) as u8]);
        }
        $trace.0.borrow_mut().push(format!(
            r#"{{"label":{},"mask":{},"same_ast":{},"held":[{},{}],"factory":[{},{},{}],"callbacks":{},"physical":[{}],"seeds":{},"taint":{},"next":{}}}"#,
            json!($label), mask, same_ast, (view.held.node_type() == NodeType::Or) as u8, view.held.evaluate(),
            (probe.node_type() == NodeType::BitVector) as u8, probe.ptr_eq(&left) as u8, probe.evaluate(),
            json!($state.counts.get()), physical.join(","), json!(seeds), json!(taint), json!(next)));
    }};
}

macro_rules! control {
    ($trace:expr, $owner:expr, $view:expr, $state:expr) => {{
        snapshot!($trace, "before-control", $owner, $view, $state);
        if $view.request.action == 2 {
            $owner.clear_modes();
        } else {
            $owner.set_mode($view.request.mode, $view.request.action == 0);
        }
        snapshot!($trace, "after-control", $owner, $view, $state);
    }};
}

impl State {
    fn callback(
        &self,
        trace: &Trace,
        owner: &mut CallbackContext<'_>,
        view: &View,
        token: u64,
    ) -> Result<(), String> {
        let mut counts = self.counts.get();
        counts[view.request.trigger - 1] += 1;
        self.counts.set(counts);
        snapshot!(
            trace,
            if token == 0 {
                "first-callback"
            } else {
                "second-callback"
            },
            owner,
            view,
            self
        );
        if token == 0 && self.armed.replace(false) {
            control!(trace, owner, view, self);
            if view.request.failure {
                return Err("mode callback failure".into());
            }
        }
        Ok(())
    }
}

struct Fixture {
    owner: ArmContext,
    view: Rc<View>,
    trace: Trace,
    state: Rc<State>,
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
        let held = bvor(&ast, &AstContext::bitvector(&ast, 7u32.into(), 8)?)?;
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
                ..State::default()
            }),
        })
    }

    fn install(&mut self) {
        for token in 0..2 {
            let (view, state, trace) = (self.view.clone(), self.state.clone(), self.trace.clone());
            let hook =
                move |owner: &mut CallbackContext<'_>| state.callback(&trace, owner, &view, token);
            match self.view.request.trigger {
                1 => self
                    .owner
                    .on_memory_read(CallbackId(token), move |owner, _| hook(owner)),
                2 => self
                    .owner
                    .on_register_read(CallbackId(token), move |owner, _| hook(owner)),
                3 => self
                    .owner
                    .on_memory_write(CallbackId(token), move |owner, _, _| hook(owner)),
                4 => self
                    .owner
                    .on_register_write(CallbackId(token), move |owner, _, _| hook(owner)),
                5 => {
                    self.owner
                        .on_symbolic_simplification(CallbackId(token), move |owner, node| {
                            hook(owner)?;
                            Ok(node.cloned())
                        })
                }
                _ => {}
            }
        }
    }

    fn operate(&mut self) -> Result<(), String> {
        if self.view.request.trigger == 0 {
            control!(self.trace, self.owner, self.view, self.state);
        } else if self.view.request.trigger == 5 {
            self.owner.process_ast_callbacks(
                CallbackKind::SymbolicSimplification,
                Some(&self.view.held),
            )?;
        } else {
            let registers = self
                .view
                .registers
                .as_ref()
                .ok_or("Missing configured registers")?;
            match self.view.request.trigger {
                1 => {
                    self.owner.read_byte(4096, true)?;
                }
                2 => {
                    self.owner.read_register(&registers[0], true)?;
                }
                3 => self.owner.write_byte(8192, 19, true)?,
                4 => self
                    .owner
                    .write_register(&registers[1], &23u32.into(), true)?,
                _ => return Err("Invalid fixture trigger".into()),
            }
        }
        Ok(())
    }

    fn run(mut self) -> Result<String, String> {
        snapshot!(self.trace, "default", self.owner, self.view, self.state);
        self.owner.clear_modes();
        for mode in Mode::ALL {
            self.owner
                .set_mode(mode, self.view.request.mask & (1 << mode as u8) != 0);
        }
        self.install();
        snapshot!(self.trace, "initial", self.owner, self.view, self.state);
        let result = self.operate();
        self.trace.status("operation", result);
        snapshot!(
            self.trace,
            "after-operation",
            self.owner,
            self.view,
            self.state
        );
        let result = self.operate();
        self.trace.status("retry", result);
        snapshot!(self.trace, "after-retry", self.owner, self.view, self.state);
        Ok(self.trace.finish())
    }
}

/// Return ordered native-compatible rows for `request`, or exact invalid-request text.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(request) = parse(&request) else {
        return Ok(INVALID.into());
    };
    Fixture::new(request)?.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integer_tokens_and_decoded_duplicate_keys_match_python() {
        let base = r#"{"arch":"arm32","action":"enable","mode":0,"mask":0,"trigger":"direct","failure":0}"#;
        for key in ["mode", "mask", "failure"] {
            assert!(
                parse(&base.replace(&format!("\"{key}\":0"), &format!("\"{key}\":-0"))).is_some()
            );
            for token in ["false", "0.0", "0e0", "1e9999", "18446744073709551616"] {
                assert!(
                    parse(&base.replace(&format!("\"{key}\":0"), &format!("\"{key}\":{token}")))
                        .is_none()
                );
            }
            for token in ["NaN", "Infinity", "-Infinity"] {
                assert!(
                    parse(&base.replace(
                        &format!("\"{key}\":0"),
                        &format!("\"{key}\":{token},\"{key}\":0")
                    ))
                    .is_some()
                );
            }
        }
        assert!(
            parse(&base.replace(
                "\"arch\":\"arm32\"",
                "\"arch\":false,\"\\u0061rch\":\"arm32\""
            ))
            .is_some()
        );
        assert!(parse(&base.replace("\"mode\":0", "\"mode\":12")).is_none());
    }

    #[test]
    fn array_write_allocations_follow_mode_mutation_after_failure() -> Result<(), String> {
        let request = r#"{"arch":"aarch64","action":"enable","mode":4,"mask":0,"trigger":"memory_write","failure":1}"#;
        let rows: Vec<serde_json::Value> =
            serde_json::from_str(&scenario(request.into())?).map_err(|error| error.to_string())?;
        let row = |label| {
            rows.iter()
                .find(|row| row["label"] == label)
                .ok_or("Missing row")
        };
        assert_eq!(row("after-operation")?["next"], json!([2, 2]));
        assert_eq!(row("after-retry")?["next"], json!([4, 2]));
        assert_eq!(row("after-retry")?["callbacks"], json!([0, 0, 1, 0, 0]));
        assert_eq!(row("after-retry")?["mask"], 16);
        Ok(())
    }
}
