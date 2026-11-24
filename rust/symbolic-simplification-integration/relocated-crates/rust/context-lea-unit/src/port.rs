//! Differential observer of the shared ARM Context's LEA and callback operations.
#![forbid(unsafe_code)]

use ferriton_architecture_values_core::Register;
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId};
use ferriton_ast_foundation_core::{AstContext, MemoryAccess, NodeHandle};
use num_bigint::BigUint;
use serde_json::{Value, json, value::RawValue};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

const INVALID: &str = "\"invalid request\"";

struct Request {
    arch: Architecture,
    family: String,
    a: u32,
    b: u32,
    c: u32,
}

fn parse(request: &str) -> Option<Request> {
    let fields: BTreeMap<String, &RawValue> = serde_json::from_str(request).ok()?;
    if fields.len() != 5 {
        return None;
    }
    let text = |key: &str| serde_json::from_str::<String>(fields.get(key)?.get()).ok();
    let integer = |key: &str| match fields.get(key)?.get() {
        "-0" => Some(0),
        value => serde_json::from_str::<u32>(value).ok(),
    };
    let arch = match text("arch")?.as_str() {
        "arm32" => Architecture::Arm32,
        "aarch64" => Architecture::Aarch64,
        _ => return None,
    };
    let (family, a, b, c) = (text("family")?, integer("a")?, integer("b")?, integer("c")?);
    let valid = match family.as_str() {
        "init" => a < 4 && b < 3 && c < 4,
        "refresh" => a < 3 && b < 2 && c < 4,
        "failure" | "symbolic" => a < 2 && b < 2 && c < 2,
        "boundary" => a < 4 && b < 2 && c == 0,
        "read-order" => a < 3 && b < 2 && c < 2,
        _ => false,
    };
    valid.then_some(Request {
        arch,
        family,
        a,
        b,
        c,
    })
}

fn scalar(value: &BigUint) -> u64 {
    value.to_u64_digits().first().copied().unwrap_or_default()
}

#[derive(Clone, Default)]
struct Trace(Rc<RefCell<Vec<Value>>>);

impl Trace {
    fn row(&self, value: Value) {
        self.0.borrow_mut().push(value);
    }

    fn state(&self, label: &str, memory: &MemoryAccess) {
        let node = memory.lea();
        self.row(json!([
            label,
            memory.address(),
            node.as_ref().map_or(0, |n| scalar(&n.evaluate())),
            node.as_ref().map_or(0, NodeHandle::bitvector_size),
            node.as_ref().is_some_and(NodeHandle::is_symbolized)
        ]));
    }

    fn attempt(&self, label: &str, result: Result<BigUint, String>) {
        self.row(match result {
            Ok(value) => json!([label, scalar(&value)]),
            Err(error) => json!([label, error]),
        });
    }
}

fn changed(old: &Option<NodeHandle>, memory: &MemoryAccess) -> bool {
    match (old, memory.lea()) {
        (Some(old), Some(new)) => !old.ptr_eq(&new),
        (None, None) => false,
        _ => true,
    }
}

struct Fixture {
    ctx: ArmContext,
    base: Register,
    index: Register,
    trace: Trace,
}

impl Fixture {
    fn new(arch: Architecture) -> Result<Self, String> {
        let mut ctx = ArmContext::new();
        ctx.set_architecture(arch);
        let (base, index) = if arch == Architecture::Arm32 {
            ("r0", "r1")
        } else {
            ("x0", "x1")
        };
        let (base, index) = (ctx.register(base)?, ctx.register(index)?);
        ctx.write_register(&base, &256u32.into(), false)?;
        ctx.write_register(&index, &3u32.into(), false)?;
        Ok(Self {
            ctx,
            base,
            index,
            trace: Trace::default(),
        })
    }

    fn memory(&self, address: u64, model: u32) -> Result<MemoryAccess, String> {
        let mut memory = MemoryAccess::new(address, 4)?;
        *memory.base_mut() = self.base.clone();
        *memory.index_mut() = self.index.clone();
        memory
            .index_mut()
            .properties_mut()
            .set_subtracted(model & 1 != 0);
        memory.scale_mut().set_value(4, self.base.get_size())?;
        memory
            .displacement_mut()
            .set_value(8, self.base.get_size())?;
        if model & 2 != 0 {
            memory.set_pc_relative(1024);
        }
        Ok(memory)
    }

    fn register_trace(&mut self, fail: bool) {
        let trace = self.trace.clone();
        self.ctx
            .on_register_read(CallbackId(2), move |owner, register| {
                trace.row(json!([
                    "register",
                    register.get_name(),
                    scalar(&owner.read_register(register, false)?)
                ]));
                if fail {
                    return Err("lea register failure".into());
                }
                Ok(())
            });
    }

    fn init(&mut self, entry: u32, address: u32, model: u32) -> Result<(), String> {
        let mut memory = self.memory(
            match address {
                0 => 0,
                1 => 8192,
                _ => u64::MAX,
            },
            model,
        )?;
        let initialize = |ctx: &mut ArmContext, memory: &mut MemoryAccess| {
            if entry < 2 {
                ctx.init_lea_ast(memory, entry & 1 != 0)
            } else {
                ctx.init_lea_ast_engine(memory, entry & 1 != 0)
            }
        };
        initialize(&mut self.ctx, &mut memory)?;
        self.trace.state("initial", &memory);
        let retained = memory.lea();
        self.ctx.write_register(&self.base, &512u32.into(), false)?;
        self.ctx.write_register(&self.index, &5u32.into(), false)?;
        initialize(&mut self.ctx, &mut memory)?;
        self.trace.state("second", &memory);
        self.trace.row(json!([
            "retained",
            retained.as_ref().map_or(0, |n| scalar(&n.evaluate())),
            changed(&retained, &memory)
        ]));
        Ok(())
    }

    fn refresh(&mut self, hooks: u32, lea: u32, flags: u32) -> Result<(), String> {
        let mut memory = self.memory(if flags & 2 != 0 { 0 } else { 8192 }, 0)?;
        if lea != 0 {
            self.ctx.init_lea_ast(&mut memory, true)?;
        }
        let retained = memory.lea();
        self.ctx.write_byte(memory.address(), 90, false)?;
        self.ctx.write_byte(540, 170, false)?;
        self.ctx.write_byte(800, 187, false)?;
        self.register_trace(false);
        for hook in 0..hooks {
            let (trace, base, index) = (self.trace.clone(), self.base.clone(), self.index.clone());
            self.ctx
                .on_memory_read(CallbackId(u64::from(hook)), move |owner, cell| {
                    trace.state(if hook == 0 { "hook0" } else { "hook1" }, cell);
                    owner.write_register(&base, &(512 + hook * 256).into(), false)?;
                    owner.write_register(&index, &(5 + hook).into(), false)
                });
        }
        self.trace.attempt(
            "read",
            self.ctx.read_memory_with_lea(&mut memory, flags & 1 != 0),
        );
        self.trace.state("after", &memory);
        self.trace.row(json!([
            "retained",
            retained.as_ref().map_or(0, |n| scalar(&n.evaluate())),
            changed(&retained, &memory)
        ]));
        Ok(())
    }

    fn failure(&mut self, stage: u32, second: u32, repeat: u32) -> Result<(), String> {
        let mut memory = self.memory(8192, 0)?;
        self.ctx.init_lea_ast(&mut memory, true)?;
        let retained = memory.lea();
        self.ctx.write_byte(memory.address(), 90, false)?;
        self.register_trace(stage == 1);
        let (trace, base) = (self.trace.clone(), self.base.clone());
        self.ctx.on_memory_read(CallbackId(0), move |owner, cell| {
            trace.state("hook0", cell);
            owner.write_register(&base, &512u32.into(), false)?;
            if stage == 0 {
                return Err("lea memory failure".into());
            }
            Ok(())
        });
        if second != 0 {
            let trace = self.trace.clone();
            self.ctx.on_memory_read(CallbackId(1), move |_, cell| {
                trace.state("hook1", cell);
                Ok(())
            });
        }
        self.trace
            .attempt("read", self.ctx.read_memory_with_lea(&mut memory, true));
        self.trace.state("after", &memory);
        if repeat != 0 {
            self.trace
                .attempt("retry", self.ctx.read_memory_with_lea(&mut memory, true));
            self.trace
                .attempt("register-retry", self.ctx.read_register(&self.base, true));
        }
        self.trace.row(json!([
            "retained",
            retained.as_ref().map_or(0, |n| scalar(&n.evaluate())),
            changed(&retained, &memory)
        ]));
        Ok(())
    }

    fn symbolic(&mut self, replace: u32, force: u32, address: u32) -> Result<(), String> {
        let variable = self
            .ctx
            .symbolize_register_without_callbacks(&self.base, "base".into())?;
        let mut memory = self.memory(if address == 0 { 0 } else { 8192 }, 0)?;
        self.ctx.init_lea_ast(&mut memory, true)?;
        let retained = memory.lea();
        self.trace.state("initial", &memory);
        if replace != 0 {
            self.ctx.write_register(&self.base, &512u32.into(), false)?;
        } else {
            AstContext::update_variable(
                &self.ctx.ast_context(),
                variable.borrow().get_name(),
                512u32.into(),
            )?;
        }
        self.trace.state("live", &memory);
        self.ctx.init_lea_ast_engine(&mut memory, force != 0)?;
        self.trace.state("rebuilt", &memory);
        self.trace.row(json!([
            "retained",
            retained.as_ref().map_or(0, |n| scalar(&n.evaluate())),
            retained.as_ref().is_some_and(NodeHandle::is_symbolized),
            changed(&retained, &memory)
        ]));
        Ok(())
    }

    fn boundary(&mut self, kind: u32, force: u32) -> Result<(), String> {
        match kind {
            0 => {
                let mut empty = ArmContext::new();
                let mut memory = self.memory(8192, 0)?;
                self.trace.attempt(
                    "unconfigured",
                    empty
                        .init_lea_ast(&mut memory, force != 0)
                        .map(|()| 0u32.into()),
                );
                self.trace.state("after", &memory);
            }
            1 => {
                let mut memory = MemoryAccess::default();
                let sentinel = AstContext::bitvector(&self.ctx.ast_context(), 7u32.into(), 8)?;
                memory.set_lea(Some(&sentinel));
                self.ctx.init_lea_ast_engine(&mut memory, force != 0)?;
                self.trace.state("zero-width", &memory);
                self.trace.row(json!([
                    "same",
                    memory.lea().is_some_and(|n| n.ptr_eq(&sentinel))
                ]));
            }
            _ => {
                let mut memory = if kind == 2 {
                    self.memory(8192, 0)?
                } else {
                    MemoryAccess::new(8192, 4)?
                };
                memory
                    .displacement_mut()
                    .set_value(if kind == 2 { 8 } else { 255 }, 1)?;
                self.ctx.init_lea_ast(&mut memory, force != 0)?;
                self.trace.state(
                    if kind == 2 {
                        "base-width"
                    } else {
                        "displacement-width"
                    },
                    &memory,
                );
            }
        }
        Ok(())
    }

    fn read_order(&mut self, mutation: u32, pc: u32, symbolic: u32) -> Result<(), String> {
        if symbolic != 0 {
            self.ctx
                .symbolize_register_without_callbacks(&self.base, "base".into())?;
        }
        let mut memory = self.memory(8192, if pc != 0 { 2 } else { 0 })?;
        let (trace, base, index) = (self.trace.clone(), self.base.clone(), self.index.clone());
        self.ctx
            .on_register_read(CallbackId(2), move |owner, register| {
                trace.row(json!([
                    "register",
                    register.get_name(),
                    scalar(&owner.read_register(register, false)?)
                ]));
                if register.get_id() == base.get_id() && mutation != 1 {
                    owner.write_register(&index, &7u32.into(), false)?;
                }
                if register.get_id() == index.get_id() && mutation != 0 {
                    owner.write_register(&base, &512u32.into(), false)?;
                }
                Ok(())
            });
        self.ctx.init_lea_ast(&mut memory, true)?;
        self.trace.state("after", &memory);
        self.trace.row(json!([
            "physical",
            scalar(&self.ctx.read_register(&self.base, false)?),
            scalar(&self.ctx.read_register(&self.index, false)?),
            self.ctx.is_register_symbolized(&self.base)?
        ]));
        Ok(())
    }
}

/// Run a validated native-observer request and return its ordered JSON trace.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(req) = parse(&request) else {
        return Ok(INVALID.into());
    };
    let mut fixture = Fixture::new(req.arch)?;
    let result = match req.family.as_str() {
        "init" => fixture.init(req.a, req.b, req.c),
        "refresh" => fixture.refresh(req.a, req.b, req.c),
        "failure" => fixture.failure(req.a, req.b, req.c),
        "symbolic" => fixture.symbolic(req.a, req.b, req.c),
        "boundary" => fixture.boundary(req.a, req.b),
        _ => fixture.read_order(req.a, req.b, req.c),
    };
    Ok(match result {
        Ok(()) => {
            serde_json::to_string(&*fixture.trace.0.borrow()).map_err(|error| error.to_string())?
        }
        Err(error) => json!({ "error": error }).to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_integer_tokens_and_duplicate_keys_match_python() {
        let input = r#"{"arch":"arm32","family":"init","a":-0,"b":0,"c":0}"#;
        assert!(parse(input).is_some());
        assert!(parse(&input.replace(":-0", ":-0.0")).is_none());
        assert!(parse(&input.replace(":-0", ":0e0")).is_none());
        assert!(parse(&input.replace(":-0", ":false")).is_none());
        assert!(parse(&input.replace("\"a\":-0", "\"a\":999,\"a\":0")).is_some());
    }
}
