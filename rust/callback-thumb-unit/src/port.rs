//! Recorded Thumb queries and updates executed through the binding-free Rust Context.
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

#[derive(Clone, Copy)]
struct Request {
    arch: Option<Architecture>,
    kind: usize,
    failure: usize,
    repeats: usize,
    position: usize,
    nesting: usize,
    initial: bool,
    target: bool,
    odd: u32,
    lea: usize,
}

fn parse(text: &str) -> Option<Request> {
    // Python stdlib preserves duplicate keys and exact int/token rules in verification only.
    Python::initialize();
    Python::attach(|py| {
        let value = py
            .import("json")
            .ok()?
            .call_method1("loads", (text,))
            .ok()?;
        let fields = value.cast::<PyDict>().ok()?;
        if fields.len() != 10 {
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
        let arch = match string("arch")?.as_str() {
            "arm32" => Some(Architecture::Arm32),
            "aarch64" => Some(Architecture::Aarch64),
            "unconfigured" => None,
            _ => return None,
        };
        let kind_text = string("kind")?;
        let kind = KINDS.iter().position(|name| *name == kind_text)?;
        let (failure, repeats, position, nesting, initial, target, odd, lea) = (
            integer("failure")?,
            integer("repeats")?,
            integer("position")?,
            integer("nesting")?,
            integer("initial")?,
            integer("target")?,
            integer("odd")?,
            integer("lea")?,
        );
        if failure > 2
            || !(1..=2).contains(&repeats)
            || position > 1
            || nesting > 2
            || initial > 1
            || target > 1
            || odd > 1
            || lea > 2
            || (failure == 2 && kind != 4)
            || (arch.is_none() && kind != 4)
            || (lea != 0 && (kind != 0 || arch.is_none() || nesting != 0))
        {
            return None;
        }
        Some(Request {
            arch,
            kind,
            failure,
            repeats,
            position,
            nesting,
            initial: initial != 0,
            target: target != 0,
            odd: odd as u32,
            lea,
        })
    })
}

struct View {
    request: Request,
    ast: ContextHandle,
    held: NodeHandle,
    held_lea: Option<NodeHandle>,
    registers: [Register; 3],
    lives: RefCell<Vec<Weak<()>>>,
    rows: RefCell<Vec<String>>,
}

#[derive(Default)]
struct State {
    armed: Cell<bool>,
    refresh_fail: Cell<bool>,
}

// Observation owners expire before dispatch. Field order is part of the returned JSON text.
macro_rules! snapshot {
    ($owner:expr, $view:expr, $memory:expr, $label:expr, $result:expr) => {{
        let view = &$view;
        let (status, value) = match $result {
            Ok(value) => ("ok".to_owned(), value),
            Err(error) => (error, "-".to_owned()),
        };
        let mut physical = Vec::<String>::new();
        let mut seeds = Vec::<String>::new();
        let mut taint = Vec::<u8>::new();
        let mut next = Vec::<u64>::new();
        if view.request.arch.is_some() {
            for register in &view.registers[..2] { physical.push($owner.read_register(register, false)?.to_string()); }
            for address in [4096, 8192] { physical.push($owner.read_byte(address, false)?.to_string()); }
            physical.push($owner.read_register(&view.registers[2], false)?.to_string());
            {
                let reg = $owner.symbolic_register(&view.registers[0])?.ok_or("Missing seed register")?;
                let mem = $owner.symbolic_registry()?.symbolic_memory().get(&4096).cloned().ok_or("Missing seed memory")?;
                seeds.extend([reg.id().to_string(), reg.root()?.evaluate().to_string(), mem.id().to_string(), mem.root()?.evaluate().to_string()]);
            }
            {
                let mut registry = $owner.symbolic_registry()?.clone();
                next.push(registry.next_expression_id());
                next.push(u64::try_from(registry.new_variable(VariableKind::Undefined, 0, 1, String::new())?.borrow().get_id()).map_err(|error| error.to_string())?);
            }
            let engine = $owner.taint_engine()?;
            taint.extend([engine.is_register_tainted(&view.registers[0]) as u8, engine.is_memory_range_tainted(4096, 1) as u8]);
        }
        let lea = if view.request.lea != 0 {
            let memory: &MemoryAccess = $memory.ok_or("Missing observed operand")?;
            let current = memory.lea().ok_or("Missing current LEA")?;
            let held = view.held_lea.as_ref().ok_or("Missing held LEA")?;
            format!("[{},{},{},{}]", memory.address(), current.evaluate(), held.evaluate(), current.ptr_eq(held) as u8)
        } else { "[]".into() };
        let mask = Mode::ALL.iter().fold(0u16, |mask, mode| mask | (u16::from($owner.is_mode_enabled(*mode)) << *mode as u8));
        let live: Vec<usize> = view.lives.borrow().iter().enumerate().filter_map(|(i, weak)| (weak.strong_count() != 0).then_some(i)).collect();
        view.rows.borrow_mut().push(format!(
            r#"{{"label":{},"status":{},"value":{},"thumb":{},"same_ast":{},"held":{},"mask":{},"physical":[{}],"seeds":[{}],"taint":{},"next":{},"lea":{},"live":{}}}"#,
            json!($label), json!(status), json!(value), $owner.is_thumb() as u8, Rc::ptr_eq(&view.ast, &$owner.ast_context()) as u8,
            view.held.evaluate(), mask, physical.join(","), seeds.join(","), json!(taint), json!(next), lea, json!(live)));
    }};
}

macro_rules! invoke {
    ($owner:expr, $view:expr, $memory:expr, $kind:expr) => {{
        (|| -> Result<String, String> {
            let view = &$view;
            match $kind {
                0 => Ok($owner.read_memory_with_lea($memory, true)?.to_string()),
                1 => Ok($owner.read_register(&view.registers[0], true)?.to_string()),
                2 => {
                    $owner.write_byte(8192, 71, true)?;
                    Ok("-".into())
                }
                3 => {
                    $owner.write_register(
                        &view.registers[2],
                        &(4096 + view.request.odd).into(),
                        true,
                    )?;
                    Ok("-".into())
                }
                _ => {
                    let node = $owner.process_ast_callbacks(
                        CallbackKind::SymbolicSimplification,
                        Some(&view.held),
                    )?;
                    if !node.is_some_and(|node| node.ptr_eq(&view.held)) {
                        return Err("unexpected symbolic replacement".into());
                    }
                    Ok(view.held.evaluate().to_string())
                }
            }
        })()
    }};
}

impl State {
    fn callback(
        &self,
        view: &View,
        owner: &mut CallbackContext<'_>,
        current: usize,
        slot: usize,
        memory: Option<&MemoryAccess>,
    ) -> Result<bool, String> {
        view.rows
            .borrow_mut()
            .push(json!(["visit", current, slot, owner.is_thumb() as u8]).to_string());
        if current == 1 && slot == 0 && self.refresh_fail.replace(false) {
            return Err("thumb refresh failure".into());
        }
        if current != view.request.kind
            || slot != view.request.position
            || !self.armed.replace(false)
        {
            return Ok(false);
        }
        snapshot!(
            owner,
            view,
            memory,
            "before-set",
            Ok::<_, String>("-".into())
        );
        for index in 0..view.request.repeats {
            owner.set_thumb(view.request.target);
            snapshot!(
                owner,
                view,
                memory,
                format!("set{index}"),
                Ok::<_, String>("-".into())
            );
        }
        if view.request.nesting != 0 {
            let kind = if view.request.nesting == 1 {
                view.request.kind
            } else if view.request.kind == 4 {
                1
            } else {
                (view.request.kind + 1) % 4
            };
            let mut nested = MemoryAccess::new(4096, 1)?;
            let result = invoke!(owner, view, &mut nested, kind);
            snapshot!(owner, view, memory, "nested", result);
        }
        self.refresh_fail.set(view.request.lea == 2);
        if view.request.failure == 1 {
            return Err("thumb callback failure".into());
        }
        Ok(view.request.failure == 2)
    }
}

struct Fixture {
    owner: ArmContext,
    view: Rc<View>,
    state: Rc<State>,
    memory: MemoryAccess,
}

impl Fixture {
    fn new(request: Request) -> Result<Self, String> {
        let mut owner = ArmContext::new();
        let mut memory = MemoryAccess::new(4096, 1)?;
        let mut registers = std::array::from_fn(|_| Register::default());
        if let Some(arch) = request.arch {
            owner.set_architecture(arch);
            let names = if arch == Architecture::Arm32 {
                ["r0", "r1"]
            } else {
                ["x0", "x1"]
            };
            registers = [
                owner.register(names[0])?,
                owner.register(names[1])?,
                owner.register("pc")?,
            ];
            owner.write_register(&registers[0], &19u32.into(), false)?;
            owner.write_register(&registers[1], &23u32.into(), false)?;
            owner.write_byte(4096, 48, false)?;
            owner.write_byte(27, 77, false)?;
            drop(owner.symbolize_register(&registers[0], "seed-register".into())?);
            drop(owner.symbolize_memory(&mut MemoryAccess::new(4096, 1)?, "seed-memory".into())?);
            owner.set_register_taint(&registers[0], true)?;
            owner.set_memory_taint(&MemoryAccess::new(4096, 1)?, true)?;
            if request.lea != 0 {
                memory.set_address(0);
                *memory.base_mut() = registers[1].clone();
                memory
                    .displacement_mut()
                    .set_value(4, registers[1].get_size())?;
                owner.init_lea_ast(&mut memory, true)?;
            }
        }
        owner.set_thumb(request.initial);
        let ast = owner.ast_context();
        let held = AstContext::bitvector(&ast, 7u32.into(), 8)?;
        let view = Rc::new(View {
            request,
            ast,
            held,
            held_lea: memory.lea(),
            registers,
            lives: RefCell::new(std::iter::repeat_with(Weak::new).take(10).collect()),
            rows: RefCell::default(),
        });
        Ok(Self {
            owner,
            view,
            state: Rc::new(State {
                armed: Cell::new(true),
                ..State::default()
            }),
            memory,
        })
    }

    fn install(&mut self, kind: usize, slot: usize) {
        let life = Rc::new(());
        self.view.lives.borrow_mut()[kind * 2 + slot] = Rc::downgrade(&life);
        let (view, state) = (self.view.clone(), self.state.clone());
        let hook = move |owner: &mut CallbackContext<'_>, memory: Option<&MemoryAccess>| {
            let _keep_alive = &life;
            state.callback(&view, owner, kind, slot, memory)
        };
        let id = CallbackId(kind as u64);
        match kind {
            0 => self.owner.on_memory_read(id, move |owner, memory| {
                hook(owner, Some(memory)).map(|_| ())
            }),
            1 => self
                .owner
                .on_register_read(id, move |owner, _| hook(owner, None).map(|_| ())),
            2 => self
                .owner
                .on_memory_write(id, move |owner, _, _| hook(owner, None).map(|_| ())),
            3 => self
                .owner
                .on_register_write(id, move |owner, _, _| hook(owner, None).map(|_| ())),
            _ => self
                .owner
                .on_symbolic_simplification(id, move |owner, node| {
                    if hook(owner, None)? {
                        Ok(None)
                    } else {
                        Ok(node.cloned())
                    }
                }),
        }
    }

    fn snapshot(&mut self, label: &str, result: Result<String, String>) -> Result<(), String> {
        snapshot!(self.owner, self.view, Some(&self.memory), label, result);
        Ok(())
    }

    fn operate(&mut self, label: &str, kind: usize) -> Result<(), String> {
        let result = invoke!(self.owner, self.view, &mut self.memory, kind);
        self.snapshot(label, result)
    }

    fn run(mut self) -> Result<String, String> {
        for kind in 0..5 {
            for slot in 0..2 {
                self.install(kind, slot);
            }
        }
        self.snapshot("installed", Ok("-".into()))?;
        self.operate("outer", self.view.request.kind)?;
        self.operate("retry", self.view.request.kind)?;
        for kind in 0..5 {
            self.operate(&format!("after{kind}"), kind)?;
        }
        self.owner.clear_callbacks();
        self.snapshot("released", Ok("-".into()))?;
        Ok(format!("[{}]", self.view.rows.borrow().join(",")))
    }
}

/// Execute a strict JSON `request` through real Rust Context APIs; return its trace or invalid text.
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
    fn strict_json_fields_keep_native_token_and_duplicate_key_rules() -> Result<(), String> {
        let base = r#"{"arch":"arm32","kind":"memory_read","initial":0,"target":1,"repeats":1,"position":0,"failure":0,"nesting":0,"odd":0,"lea":0}"#;
        let expected = scenario(base.into())?;
        for replacement in [
            "-0",
            "NaN,\"initial\":0",
            "999999999999999999999999999999,\"initial\":0",
        ] {
            assert_eq!(
                scenario(base.replace("\"initial\":0", &format!("\"initial\":{replacement}")))?,
                expected
            );
        }
        for replacement in [
            "true",
            "0.0",
            "1e0",
            "NaN",
            "Infinity",
            "-1",
            "18446744073709551616",
        ] {
            assert_eq!(
                scenario(base.replace("\"initial\":0", &format!("\"initial\":{replacement}")))?,
                INVALID
            );
        }
        Ok(())
    }

    #[test]
    fn odd_pc_write_observes_callback_flag_before_commit_and_retry() -> Result<(), String> {
        let request = r#"{"arch":"arm32","kind":"register_write","initial":1,"target":0,"repeats":2,"position":1,"failure":1,"nesting":0,"odd":1,"lea":0}"#;
        let rows: serde_json::Value =
            serde_json::from_str(&scenario(request.into())?).map_err(|error| error.to_string())?;
        let rows = rows.as_array().ok_or("Missing rows")?;
        let find = |label| {
            rows.iter()
                .find(|row| row["label"] == label)
                .ok_or("Missing row")
        };
        assert_eq!(find("set1")?["thumb"], 0);
        assert_eq!(find("outer")?["thumb"], 0);
        assert_eq!(find("outer")?["physical"], json!([19, 23, 48, 0, 0]));
        assert_eq!(find("outer")?["status"], "thumb callback failure");
        assert_eq!(find("retry")?["thumb"], 1);
        assert_eq!(find("retry")?["physical"], json!([19, 23, 48, 0, 4096]));
        assert_eq!(find("set1")?["seeds"], json!([0, 19, 1, 48]));
        assert_eq!(rows.last().ok_or("Missing release")?["live"], json!([]));
        Ok(())
    }

    #[test]
    fn refresh_failure_retains_real_thumb_and_suppresses_memory_retry() -> Result<(), String> {
        let request = r#"{"arch":"arm32","kind":"memory_read","initial":0,"target":1,"repeats":1,"position":0,"failure":0,"nesting":0,"odd":0,"lea":2}"#;
        let rows: serde_json::Value =
            serde_json::from_str(&scenario(request.into())?).map_err(|error| error.to_string())?;
        let rows = rows.as_array().ok_or("Missing rows")?;
        let outer = rows
            .iter()
            .find(|row| row["label"] == "outer")
            .ok_or("Missing outer")?;
        let retry = rows
            .iter()
            .find(|row| row["label"] == "retry")
            .ok_or("Missing retry")?;
        assert_eq!(outer["status"], "thumb refresh failure");
        assert_eq!(outer["lea"], json!([27, 27, 27, 1]));
        assert_eq!(outer["thumb"], 1);
        assert_eq!(retry["status"], "ok");
        assert_eq!(retry["thumb"], 1);
        assert_eq!(retry["lea"], outer["lea"]);
        assert!(rows.contains(&json!(["visit", 1, 0, 1])));
        Ok(())
    }
}
