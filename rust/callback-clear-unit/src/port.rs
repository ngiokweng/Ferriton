//! Native idle-clear observations through binding-free owning Context APIs.
#![forbid(unsafe_code)]

use ferriton_architecture_values_core::Register;
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, CallbackKind};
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

struct Request {
    arch: Option<Architecture>,
    kind: usize,
    failure: usize,
    copies: usize,
    clears: usize,
    mask: usize,
}

fn parse(text: &str) -> Option<Request> {
    // Stdlib parsing preserves duplicate keys and exact int typing in this verification seam.
    Python::initialize();
    Python::attach(|py| {
        let value = py
            .import("json")
            .ok()?
            .call_method1("loads", (text,))
            .ok()?;
        let fields = value.cast::<PyDict>().ok()?;
        if fields.len() != 6 {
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
        let kind = KINDS.iter().position(|kind| *kind == kind_text)?;
        let (failure, copies, clears, mask) = (
            integer("failure")?,
            integer("copies")?,
            integer("clears")?,
            integer("mask")?,
        );
        if failure > 2
            || !(1..=2).contains(&copies)
            || !(1..=2).contains(&clears)
            || mask > 31
            || (failure == 2 && kind != 4)
            || (arch.is_none() && kind != 4)
        {
            return None;
        }
        Some(Request {
            arch,
            kind,
            failure,
            copies,
            clears,
            mask,
        })
    })
}

struct Fixture {
    owner: ArmContext,
    request: Request,
    ast: ContextHandle,
    held: NodeHandle,
    registers: Option<[Register; 2]>,
    rows: Rc<RefCell<Vec<String>>>,
    armed: Rc<Cell<bool>>,
    lives: Vec<Weak<()>>,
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
            request,
            ast,
            held,
            registers,
            rows: Rc::default(),
            armed: Rc::new(Cell::new(true)),
            lives: std::iter::repeat_with(Weak::new).take(15).collect(),
        })
    }

    fn install(&mut self, kind: usize, slot: usize) {
        let token = kind * 3 + slot;
        let life = Rc::new(());
        self.lives[token] = Rc::downgrade(&life);
        let (rows, armed) = (self.rows.clone(), self.armed.clone());
        let (failed_kind, failure) = (self.request.kind, self.request.failure);
        let hook = move || -> Result<bool, String> {
            // Only the registration owns this sentinel; observations retain Weak handles.
            let _keep_alive = &life;
            rows.borrow_mut()
                .push(json!(["visit", token, kind]).to_string());
            let fail = kind == failed_kind && armed.replace(false);
            if fail && failure == 1 {
                return Err("clear callback failure".into());
            }
            Ok(fail && failure == 2)
        };
        let id = CallbackId(kind as u64);
        match kind {
            0 => self
                .owner
                .on_memory_read(id, move |_, _| hook().map(|_| ())),
            1 => self
                .owner
                .on_register_read(id, move |_, _| hook().map(|_| ())),
            2 => self
                .owner
                .on_memory_write(id, move |_, _, _| hook().map(|_| ())),
            3 => self
                .owner
                .on_register_write(id, move |_, _, _| hook().map(|_| ())),
            _ => self.owner.on_symbolic_simplification(id, move |_, node| {
                if hook()? { Ok(None) } else { Ok(node.cloned()) }
            }),
        }
    }

    fn invoke(&mut self, kind: usize) -> Result<(), String> {
        match kind {
            0 => {
                self.owner.read_byte(4096, true)?;
            }
            1 => {
                let register = self
                    .registers
                    .as_ref()
                    .map(|r| r[0].clone())
                    .unwrap_or_default();
                self.owner.read_register(&register, true)?;
            }
            2 => self.owner.write_byte(8192, 71, true)?,
            3 => {
                let register = self
                    .registers
                    .as_ref()
                    .map(|r| r[1].clone())
                    .unwrap_or_default();
                self.owner.write_register(&register, &71u32.into(), true)?;
            }
            _ => {
                let result = self.owner.process_ast_callbacks(
                    CallbackKind::SymbolicSimplification,
                    Some(&self.held),
                )?;
                if !result.is_some_and(|node| node.ptr_eq(&self.held)) {
                    return Err("unexpected symbolic replacement".into());
                }
            }
        }
        Ok(())
    }

    fn snapshot(&mut self, label: &str, result: Result<(), String>) -> Result<(), String> {
        let overload = match self
            .owner
            .process_ast_callbacks(CallbackKind::MemoryRead, Some(&self.held))
        {
            Ok(node) if node.as_ref().is_some_and(|node| node.ptr_eq(&self.held)) => "same".into(),
            Ok(_) => "changed".into(),
            Err(error) => error,
        };
        let mut physical = Vec::new();
        let mut seeds = Vec::<u64>::new();
        let mut taint = Vec::<u8>::new();
        let mut next = Vec::<u64>::new();
        if let Some(registers) = &self.registers {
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
                // Counter-observation owners die before any following callback boundary.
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
            .lives
            .iter()
            .enumerate()
            .filter_map(|(token, life)| (life.strong_count() != 0).then_some(token))
            .collect();
        self.rows.borrow_mut().push(format!(
            r#"{{"label":{},"status":{},"overload":{},"same_ast":{},"held":{},"mask":{},"physical":[{}],"seeds":{},"taint":{},"next":{},"live":{}}}"#,
            json!(label), json!(result.err().unwrap_or_else(|| "ok".into())), json!(overload),
            Rc::ptr_eq(&self.ast, &self.owner.ast_context()) as u8, self.held.evaluate(), mask,
            physical.join(","), json!(seeds), json!(taint), json!(next), json!(live)));
        Ok(())
    }

    fn operate(&mut self, label: &str, kind: usize) -> Result<(), String> {
        let result = self.invoke(kind);
        self.snapshot(label, result)
    }

    fn run(mut self) -> Result<String, String> {
        for kind in 0..5 {
            for slot in 0..self.request.copies {
                self.install(kind, slot);
            }
        }
        self.snapshot("installed", Ok(()))?;
        self.operate("before", self.request.kind)?;
        for index in 0..self.request.clears {
            self.owner.clear_callbacks();
            self.snapshot(&format!("clear{index}"), Ok(()))?;
        }
        for kind in 0..5 {
            self.operate(&format!("empty{kind}"), kind)?;
        }
        for kind in 0..5 {
            if self.request.mask & (1 << kind) != 0 {
                self.install(kind, 2);
            }
        }
        self.snapshot("reinstalled", Ok(()))?;
        for kind in 0..5 {
            self.operate(&format!("after{kind}"), kind)?;
        }
        self.owner.clear_callbacks();
        self.snapshot("released", Ok(()))?;
        Ok(format!("[{}]", self.rows.borrow().join(",")))
    }
}

/// Return native-compatible idle-clear rows for JSON request, or the malformed-request result.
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
    fn exact_types_and_overwritten_keys_follow_python_json() {
        let base =
            r#"{"arch":"arm32","kind":"memory_read","failure":0,"copies":1,"clears":1,"mask":0}"#;
        for (key, value) in [("failure", 0), ("copies", 1), ("clears", 1), ("mask", 0)] {
            for token in ["false", "0.0", "1e0", "18446744073709551616"] {
                assert!(
                    parse(
                        &base.replace(&format!("\"{key}\":{value}"), &format!("\"{key}\":{token}"))
                    )
                    .is_none()
                );
            }
            assert!(
                parse(&base.replace(
                    &format!("\"{key}\":{value}"),
                    &format!("\"{key}\":NaN,\"{key}\":{value}")
                ))
                .is_some()
            );
        }
    }

    #[test]
    fn clear_releases_all_captures_without_rearming_failed_concrete_kind() -> Result<(), String> {
        let output = scenario(r#"{"arch":"aarch64","kind":"register_read","failure":1,"copies":2,"clears":2,"mask":31}"#.into())?;
        let rows: Vec<serde_json::Value> =
            serde_json::from_str(&output).map_err(|e| e.to_string())?;
        let clear = rows
            .iter()
            .find(|row| row["label"] == "clear0")
            .ok_or("Missing clear")?;
        assert_eq!(clear["live"], json!([]));
        assert_eq!(clear["overload"], "same");
        assert!(!rows.contains(&json!(["visit", 5, 1])));
        for (token, kind) in [(2, 0), (8, 2), (11, 3), (14, 4)] {
            assert!(rows.contains(&json!(["visit", token, kind])));
        }
        Ok(())
    }

    #[test]
    fn symbolic_null_has_unsuppressed_retry_after_idle_clear() -> Result<(), String> {
        let output = scenario(r#"{"arch":"unconfigured","kind":"symbolic","failure":2,"copies":2,"clears":1,"mask":16}"#.into())?;
        let rows: Vec<serde_json::Value> =
            serde_json::from_str(&output).map_err(|e| e.to_string())?;
        assert!(rows.contains(&json!(["visit", 12, 4])));
        assert!(rows.contains(&json!(["visit", 14, 4])));
        let before = rows
            .iter()
            .find(|row| row["label"] == "before")
            .ok_or("Missing before")?;
        assert_eq!(
            before["status"],
            "Callbacks::processCallbacks(SYMBOLIC_SIMPLIFICATION): You cannot return a nullptr node."
        );
        Ok(())
    }
}
