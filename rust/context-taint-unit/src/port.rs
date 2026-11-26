//! Differential transport for Context taint workloads and native binding limits.
#![forbid(unsafe_code)]

use ferriton_architecture_values_core::{Immediate, Register};
use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackContext, CallbackId, InstructionHandle,
};
use ferriton_ast_foundation_core::{
    ExpressionHandle, Instruction, MemoryAccess, OperandWrapper, SymbolicRegistry,
};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;
use serde::Serialize;
use serde_json::{Value, json, value::RawValue};
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashSet},
    rc::Rc,
};

struct Request {
    arch: usize,
    mode: usize,
    seed: usize,
    action: usize,
    entry: usize,
}

fn parse(request: &str) -> Option<Request> {
    let fields: BTreeMap<String, Box<RawValue>> = serde_json::from_str(request).ok()?;
    if fields.len() != 5 {
        return None;
    }
    let number = |name: &str, bound| {
        let value = usize::try_from(fields.get(name)?.get().parse::<i64>().ok()?).ok()?;
        (value < bound).then_some(value)
    };
    Some(Request {
        arch: number("arch", 4)?,
        mode: number("mode", 4)?,
        seed: number("seed", 4)?,
        action: number("action", 5)?,
        entry: number("entry", 3)?,
    })
}

trait Owner {
    fn memory(&self) -> Result<&HashSet<u64>, String>;
    fn registers(&self) -> Result<Vec<Register>, String>;
    fn query(&self, op: &OperandWrapper) -> Result<bool, String>;
    fn memory_query(&self, mem: &MemoryAccess) -> Result<bool, String>;
    fn range(&self, address: u64, size: u32) -> Result<bool, String>;
    fn reg_query(&self, reg: &Register) -> Result<bool, String>;
    fn set_mem(&mut self, mem: &MemoryAccess, value: bool) -> Result<bool, String>;
    fn set_reg(&mut self, reg: &Register, value: bool) -> Result<bool, String>;
    fn set_byte(&mut self, address: u64, value: bool) -> Result<bool, String>;
    fn set(&mut self, op: &OperandWrapper, value: bool) -> Result<bool, String>;
    fn assign(&mut self, dst: &OperandWrapper, src: &OperandWrapper) -> Result<bool, String>;
    fn union(&mut self, dst: &OperandWrapper, src: &OperandWrapper) -> Result<bool, String>;
    fn flagged(&mut self) -> Result<Vec<ExpressionHandle>, String>;
    fn registry(&mut self) -> Result<&mut SymbolicRegistry, String>;
    fn read_reg(&mut self, reg: &Register) -> Result<BigUint, String>;
    fn read_mem(&mut self, mem: &MemoryAccess) -> Result<BigUint, String>;
    fn process(&mut self, inst: &InstructionHandle) -> Result<u32, String>;
}

macro_rules! owner {
    ($owner:ty) => {
        impl Owner for $owner {
            fn memory(&self) -> Result<&HashSet<u64>, String> {
                self.tainted_memory()
            }
            fn registers(&self) -> Result<Vec<Register>, String> {
                self.tainted_registers()
            }
            fn query(&self, op: &OperandWrapper) -> Result<bool, String> {
                self.is_tainted(op)
            }
            fn memory_query(&self, mem: &MemoryAccess) -> Result<bool, String> {
                self.is_memory_tainted(mem)
            }
            fn range(&self, address: u64, size: u32) -> Result<bool, String> {
                self.is_memory_range_tainted(address, size)
            }
            fn reg_query(&self, reg: &Register) -> Result<bool, String> {
                self.is_register_tainted(reg)
            }
            fn set_mem(&mut self, mem: &MemoryAccess, value: bool) -> Result<bool, String> {
                self.set_memory_taint(mem, value)
            }
            fn set_reg(&mut self, reg: &Register, value: bool) -> Result<bool, String> {
                self.set_register_taint(reg, value)
            }
            fn set_byte(&mut self, address: u64, value: bool) -> Result<bool, String> {
                self.set_address_taint(address, value)
            }
            fn set(&mut self, op: &OperandWrapper, value: bool) -> Result<bool, String> {
                self.set_taint(op, value)
            }
            fn assign(
                &mut self,
                dst: &OperandWrapper,
                src: &OperandWrapper,
            ) -> Result<bool, String> {
                self.taint_assignment(dst, src)
            }
            fn union(
                &mut self,
                dst: &OperandWrapper,
                src: &OperandWrapper,
            ) -> Result<bool, String> {
                self.taint_union(dst, src)
            }
            fn flagged(&mut self) -> Result<Vec<ExpressionHandle>, String> {
                self.tainted_symbolic_expressions()
            }
            fn registry(&mut self) -> Result<&mut SymbolicRegistry, String> {
                self.symbolic_registry_mut()
            }
            fn read_reg(&mut self, reg: &Register) -> Result<BigUint, String> {
                self.read_register(reg, false)
            }
            fn read_mem(&mut self, mem: &MemoryAccess) -> Result<BigUint, String> {
                self.read_memory(mem, false)
            }
            fn process(&mut self, inst: &InstructionHandle) -> Result<u32, String> {
                self.processing(inst).map(|v| v as u32)
            }
        }
    };
}
owner!(ArmContext);
owner!(CallbackContext<'_>);

struct Fixture {
    regs: Vec<Register>,
    src: MemoryAccess,
    dst: MemoryAccess,
    imm: OperandWrapper,
    complete: bool,
}

#[derive(Clone, Serialize)]
struct Snapshot {
    memory: Vec<String>,
    registers: Vec<u32>,
    queries: Vec<bool>,
    expressions: Vec<Value>,
    tainted: Vec<u64>,
    physical: Vec<String>,
}

#[derive(Clone, Serialize)]
#[serde(untagged)]
enum Payload {
    State(Snapshot),
    Other(Value),
}

impl From<Snapshot> for Payload {
    fn from(value: Snapshot) -> Self {
        Self::State(value)
    }
}
impl From<Value> for Payload {
    fn from(value: Value) -> Self {
        Self::Other(value)
    }
}
type Rows = Vec<(String, Payload)>;

fn observe<T: Into<Payload>>(
    outputs: &mut Rows,
    name: &str,
    operation: impl FnOnce() -> Result<T, String>,
) {
    let result = match operation() {
        Ok(value) => value.into(),
        Err(error) => Payload::Other(json!({"error":error})),
    };
    outputs.push((name.into(), result));
}

impl Fixture {
    fn snapshot(&self, ctx: &mut impl Owner) -> Result<Snapshot, String> {
        let mut memory: Vec<_> = ctx.memory()?.iter().copied().collect();
        memory.sort_unstable();
        let memory: Vec<_> = memory.iter().map(u64::to_string).collect();
        let mut registers: Vec<_> = ctx.registers()?.iter().map(|r| r.get_id().0).collect();
        registers.sort_unstable();
        let queries = [
            ctx.reg_query(&self.regs[0])?,
            ctx.reg_query(&self.regs[1])?,
            ctx.reg_query(&self.regs[2])?,
            ctx.memory_query(&self.src)?,
            ctx.memory_query(&self.dst)?,
            ctx.range(self.src.address(), self.src.size())?,
            ctx.range(self.src.address(), 0)?,
        ];
        if !self.complete {
            return Err("'TritonContext' object has no attribute 'isTainted'".into());
        }
        let mut queries = queries.to_vec();
        queries.extend([
            ctx.query(&self.imm)?,
            ctx.query(&OperandWrapper::from_register(&self.regs[0]))?,
            ctx.query(&OperandWrapper::from_memory(&self.dst))?,
        ]);
        let mut expressions: Vec<_> = ctx
            .registry()?
            .expressions()
            .values()
            .map(|e| (e.id(), e.is_tainted()))
            .collect();
        expressions.sort_unstable();
        let expressions: Vec<_> = expressions
            .iter()
            .map(|(id, flag)| json!([id, flag]))
            .collect();
        let mut tainted: Vec<_> = ctx.flagged()?.iter().map(ExpressionHandle::id).collect();
        tainted.sort_unstable();
        let mut physical = Vec::new();
        for reg in &self.regs[..3] {
            physical.push(ctx.read_reg(reg)?.to_string());
        }
        for mem in [&self.src, &self.dst] {
            physical.push(ctx.read_mem(mem)?.to_string());
        }
        Ok(Snapshot {
            memory,
            registers,
            queries,
            expressions,
            tainted,
            physical,
        })
    }

    fn work(
        &self,
        ctx: &mut impl Owner,
        request: &Request,
        outputs: &mut Rows,
        kept: &mut Vec<ExpressionHandle>,
    ) -> Result<(), String> {
        observe(outputs, "before", || self.snapshot(ctx));
        let reg = |i| OperandWrapper::from_register(&self.regs[i]);
        let src = OperandWrapper::from_memory(&self.src);
        let dst = OperandWrapper::from_memory(&self.dst);
        match request.action {
            0 => {
                observe(outputs, "byte-on", || {
                    ctx.set_byte(u64::MAX, true).map(Value::Bool)
                });
                observe(outputs, "byte-off", || {
                    ctx.set_byte(u64::MAX, false).map(Value::Bool)
                });
                observe(outputs, "reg-on", || {
                    ctx.set_reg(&self.regs[1], true).map(Value::Bool)
                });
                observe(outputs, "reg-off", || {
                    ctx.set_reg(&self.regs[1], false).map(Value::Bool)
                });
                observe(outputs, "mem-on", || {
                    ctx.set_mem(&self.dst, true).map(Value::Bool)
                });
                observe(outputs, "mem-off", || {
                    ctx.set_mem(&self.dst, false).map(Value::Bool)
                });
                observe(outputs, "generic-imm", || {
                    ctx.set(&self.imm, true).map(Value::Bool)
                });
                observe(outputs, "generic-reg", || {
                    ctx.set(&reg(1), true).map(Value::Bool)
                });
                observe(outputs, "generic-mem", || {
                    ctx.set(
                        &OperandWrapper::from_memory(&MemoryAccess::new(0x1000, 1)?),
                        false,
                    )
                    .map(Value::Bool)
                });
            }
            1 | 2 => {
                for (name, destination, source) in [
                    ("reg-reg", reg(1), reg(0)),
                    ("mem-reg", dst.clone(), reg(0)),
                    ("reg-mem", reg(2), src.clone()),
                    ("mem-mem", dst.clone(), src),
                    ("reg-imm", reg(1), self.imm.clone()),
                    ("mem-imm", dst, self.imm.clone()),
                ] {
                    observe(outputs, name, || {
                        if request.action == 1 {
                            ctx.assign(&destination, &source)
                        } else {
                            ctx.union(&destination, &source)
                        }
                        .map(Value::Bool)
                    });
                    observe(outputs, &format!("{name}-state"), || self.snapshot(ctx));
                }
            }
            3 => {
                // The Python binding rejects these kinds before calling the C++ engine.
                observe(outputs, "bad-assignment", || {
                    Err::<Value, _>(
                        "TritonContext::taintAssignment(): Invalid kind of parameter.".into(),
                    )
                });
                observe(outputs, "bad-union", || {
                    Err::<Value, _>(
                        "TritonContext::taintUnion(): Invalid kind of parameter.".into(),
                    )
                });
                observe(outputs, "alias-clear", || {
                    ctx.set_reg(&self.regs[0], false).map(Value::Bool)
                });
                observe(outputs, "set-memory", || {
                    ctx.set_mem(&self.dst, true).map(Value::Bool)
                });
                observe(outputs, "set-register", || {
                    ctx.set_reg(&self.regs[1], true).map(Value::Bool)
                });
            }
            _ => {
                let codes: Vec<Vec<u8>> = match request.arch {
                    0 => [0xf9400061u32, 0x8b010002, 0xf9000462]
                        .iter()
                        .map(|v| v.to_le_bytes().to_vec())
                        .collect(),
                    1 => [0xe5931000u32, 0xe0802001, 0xe5832004]
                        .iter()
                        .map(|v| v.to_le_bytes().to_vec())
                        .collect(),
                    _ => [0x6819u16, 0x1842, 0x605a]
                        .iter()
                        .map(|v| v.to_le_bytes().to_vec())
                        .collect(),
                };
                let mut at = 0x4000;
                for code in codes {
                    let live = Rc::new(RefCell::new(Instruction::at(at, &code)?));
                    at += code.len() as u64;
                    let fault = ctx.process(&live)?;
                    kept.extend(live.borrow().expressions().iter().cloned());
                    outputs.push((
                        "instruction".into(),
                        Payload::Other(json!([
                            fault,
                            live.borrow().is_tainted(),
                            ctx.reg_query(&self.regs[2])?,
                            ctx.memory_query(&self.dst)?
                        ])),
                    ));
                }
                observe(outputs, "manual-clear", || {
                    ctx.assign(&dst, &self.imm).map(Value::Bool)
                });
            }
        }
        observe(outputs, "after", || self.snapshot(ctx));
        Ok(())
    }
}

fn run(request: String, complete: bool) -> Result<String, String> {
    let Some(arg) = parse(&request) else {
        return Ok("\"invalid request\"".into());
    };
    let arm = matches!(arg.arch, 1 | 2);
    let mut ctx = ArmContext::new();
    let mut metadata = ArmContext::new();
    let arch = if arm {
        Architecture::Arm32
    } else {
        Architecture::Aarch64
    };
    metadata.set_architecture(arch);
    let regs = (0..8)
        .map(|i| metadata.register(&format!("{}{i}", if arm { "r" } else { "x" })))
        .collect::<Result<Vec<_>, _>>()?;
    let size = if arm { 4 } else { 8 };
    let mut fixture = Fixture {
        regs,
        src: MemoryAccess::new(0x1000, size)?,
        dst: MemoryAccess::new(0x1000 + u64::from(size), size)?,
        imm: OperandWrapper::from_immediate(&Immediate::new(1u32.into(), size)?),
        complete,
    };
    let mut outputs = Vec::new();
    let events = Rc::new(RefCell::new(Vec::<u32>::new()));
    if arg.arch == 3 {
        observe(&mut outputs, "memory", || {
            ctx.tainted_memory().map(|_| json!([]))
        });
        observe(&mut outputs, "registers", || {
            ctx.tainted_registers().map(|_| json!([]))
        });
        observe(&mut outputs, "generic-query", || {
            if complete {
                // The observer first resolves a register on its unconfigured native owner.
                Err::<Value, _>(
                    "Architecture::getRegister(): You must define an architecture.".into(),
                )
            } else {
                Err("'TritonContext' object has no attribute 'isTainted'".into())
            }
        });
        observe(&mut outputs, "range-query", || {
            ctx.is_memory_range_tainted(0, 0).map(Value::Bool)
        });
        observe(&mut outputs, "memory-query", || {
            ctx.is_memory_tainted(&fixture.src).map(Value::Bool)
        });
        observe(&mut outputs, "register-query", || {
            ctx.is_register_tainted(&fixture.regs[0]).map(Value::Bool)
        });
        observe(&mut outputs, "memory-set", || {
            ctx.set_memory_taint(&fixture.src, true).map(Value::Bool)
        });
        observe(&mut outputs, "register-set", || {
            ctx.set_register_taint(&fixture.regs[0], true)
                .map(Value::Bool)
        });
        observe(&mut outputs, "generic-set", || {
            ctx.set_taint(&fixture.imm, true).map(Value::Bool)
        });
        observe(&mut outputs, "byte-on", || {
            ctx.set_address_taint(0, true).map(Value::Bool)
        });
        observe(&mut outputs, "byte-off", || {
            ctx.set_address_taint(0, false).map(Value::Bool)
        });
        observe(&mut outputs, "assignment", || {
            ctx.taint_assignment(
                &OperandWrapper::from_register(&fixture.regs[1]),
                &OperandWrapper::from_register(&fixture.regs[0]),
            )
            .map(Value::Bool)
        });
        observe(&mut outputs, "union", || {
            ctx.taint_union(
                &OperandWrapper::from_register(&fixture.regs[1]),
                &OperandWrapper::from_register(&fixture.regs[0]),
            )
            .map(Value::Bool)
        });
        observe(&mut outputs, "expressions", || {
            ctx.tainted_symbolic_expressions().map(|_| json!([]))
        });
    } else {
        ctx.set_architecture(arch);
        ctx.set_thumb(arg.arch == 2);
        match arg.mode {
            1 => ctx.set_mode(Mode::AlignedMemory, true),
            2 => ctx.set_mode(Mode::MemoryArray, true),
            3 => ctx.set_mode(Mode::TaintThroughPointers, true),
            _ => {}
        }
        ctx.write_register(&fixture.regs[0], &37u32.into(), false)?;
        ctx.write_register(&fixture.regs[3], &0x1000u32.into(), false)?;
        ctx.write_memory(&fixture.src, &5u32.into(), false)?;
        ctx.symbolize_register(&fixture.regs[0], "input".into())?;
        ctx.symbolize_memory(&mut fixture.src, "bytes".into())?;
        let kept = Rc::new(RefCell::new(
            ctx.symbolic_expressions()?
                .into_values()
                .collect::<Vec<_>>(),
        ));
        if arg.seed & 1 != 0 {
            ctx.set_register_taint(&fixture.regs[0], true)?;
        }
        if arg.seed & 2 != 0 {
            ctx.set_memory_taint(&fixture.src, true)?;
        }
        *fixture.src.base_mut() = fixture.regs[0].clone();
        *fixture.dst.base_mut() = fixture.regs[1].clone();
        let fixture = Rc::new(fixture);
        if arg.entry != 0 {
            let rows = Rc::new(RefCell::new(Vec::new()));
            let rows_hook = rows.clone();
            let events_hook = events.clone();
            let fixture_hook = fixture.clone();
            let kept_hook = kept.clone();
            let trigger = fixture.regs[7].clone();
            let entry = arg.entry;
            ctx.on_register_read(
                CallbackId(130),
                move |owner: &mut CallbackContext<'_>, reg: &Register| {
                    events_hook.borrow_mut().push(reg.get_id().0);
                    fixture_hook.work(
                        owner,
                        &arg,
                        &mut rows_hook.borrow_mut(),
                        &mut kept_hook.borrow_mut(),
                    )?;
                    if entry == 2 {
                        return Err("taint callback stopped".into());
                    }
                    Ok(())
                },
            );
            let callback = ctx
                .read_register(&trigger, true)
                .map(|v| json!(v.to_string()));
            outputs.extend(rows.borrow().iter().cloned());
            observe(&mut outputs, "callback", || callback);
            if entry == 2 {
                observe(&mut outputs, "retry", || {
                    ctx.read_register(&trigger, true)
                        .map(|v| json!(v.to_string()))
                });
            }
        } else {
            fixture.work(&mut ctx, &arg, &mut outputs, &mut kept.borrow_mut())?;
        }
        observe(&mut outputs, "final", || fixture.snapshot(&mut ctx));
    }
    #[derive(Serialize)]
    struct Output<'a> {
        outputs: Rows,
        events: &'a [u32],
    }
    serde_json::to_string(&Output {
        outputs,
        events: &events.borrow(),
    })
    .map_err(|e| e.to_string())
}

/// Replay the original Python binding's fixture, preserving missing-method observations.
pub fn scenario(request: String) -> Result<String, String> {
    run(request, false)
}

/// Replay complete C++-backed Context queries and ARM taint workloads.
pub fn complete(request: String) -> Result<String, String> {
    run(request, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transport_integer_tokens_and_duplicate_keys() {
        assert!(parse(r#"{"arch":-0,"mode":0,"seed":0,"action":0,"entry":0}"#).is_some());
        assert!(parse(r#"{"arch":2,"arch":0,"mode":0,"seed":0,"action":0,"entry":0}"#).is_some());
        assert!(parse(r#"{"arch":0.0,"mode":0,"seed":0,"action":0,"entry":0}"#).is_none());
    }
}
