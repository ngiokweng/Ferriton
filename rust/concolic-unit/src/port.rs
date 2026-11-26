//! Verification transport for Context concolic input replay and path inspection.
#![forbid(unsafe_code)]

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId};
use ferriton_ast_foundation_core::{
    AstContext, ExpressionHandle, Instruction, MemoryAccess, NodeHandle, VariableHandle, print_node,
};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;
use serde::Serialize;
use serde_json::{Value, json, value::RawValue};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::Rc,
};

struct Request {
    arch: usize,
    seed: usize,
    mode: usize,
    hook: usize,
    action: usize,
}

fn parse(request: &str) -> Option<Request> {
    // Native JSON keeps the last decoded duplicate key and parses -0 as an integer.
    let fields: BTreeMap<String, Box<RawValue>> = serde_json::from_str(request).ok()?;
    if fields.len() != 5 {
        return None;
    }
    let number = |name: &str, limit| {
        let value = usize::try_from(fields.get(name)?.get().parse::<i64>().ok()?).ok()?;
        (value < limit).then_some(value)
    };
    Some(Request {
        arch: number("arch", 3)?,
        seed: number("seed", 5)?,
        mode: number("mode", 3)?,
        hook: number("hook", 4)?,
        action: number("action", 5)?,
    })
}

fn node(root: &NodeHandle) -> Result<Value, String> {
    Ok(json!([
        print_node(root)?,
        root.evaluate().to_string(),
        root.bitvector_size(),
        root.is_symbolized()
    ]))
}

#[derive(Serialize)]
struct PathRow {
    thread: i32,
    comment: String,
    branches: Vec<Value>,
}

#[derive(Serialize)]
struct Snapshot {
    variables: Vec<String>,
    register: String,
    memory: String,
    area: String,
    byte: u8,
    physical: Vec<String>,
    predicate: Value,
    paths: Vec<PathRow>,
    count: usize,
    range: usize,
    thread: usize,
    reach: Vec<Value>,
    slice: Vec<u64>,
    owners: Vec<usize>,
    lookup: Value,
    free: Value,
}

struct Program {
    ctx: ArmContext,
    variables: [VariableHandle; 3],
    free: ExpressionHandle,
    expression: ExpressionHandle,
    size: u32,
    arm: bool,
    at: u64,
    // Instructions retain native weak-registry owners through every observation.
    _instructions: Vec<Rc<RefCell<Instruction>>>,
    _free_node: NodeHandle,
}

impl Program {
    fn new(arg: &Request) -> Result<Self, String> {
        let arm = arg.arch != 0;
        let size = if arm { 4 } else { 8 };
        let mut ctx = ArmContext::new();
        ctx.set_architecture(if arm {
            Architecture::Arm32
        } else {
            Architecture::Aarch64
        });
        ctx.set_thumb(arg.arch == 2);
        ctx.set_mode(Mode::PcTrackingSymbolic, false);
        if arg.mode != 0 {
            ctx.set_mode(
                if arg.mode == 1 {
                    Mode::AlignedMemory
                } else {
                    Mode::MemoryArray
                },
                true,
            );
        }
        let source = ctx.register(if arm { "r0" } else { "x0" })?;
        let base = ctx.register(if arg.arch == 2 {
            "r3"
        } else if arm {
            "r11"
        } else {
            "x10"
        })?;
        ctx.write_register(&source, &37u32.into(), false)?;
        ctx.write_register(&base, &0x1000u32.into(), false)?;
        let mut memory = MemoryAccess::new(0x1000, size)?;
        ctx.write_memory(&memory, &5u32.into(), false)?;
        let reg = ctx.symbolize_register(&source, "reg_輸入".into())?;
        let mem = ctx.symbolize_memory(&mut memory, "mem_input".into())?;
        let free_var = ctx.new_symbolic_variable(8, "free_input".into())?;
        let ast = ctx.ast_context();
        let free_node = AstContext::variable(&ast, free_var.clone())?;
        let free = ctx.new_expression(Some(&free_node), "retained free input".into())?;
        let codes: Vec<Vec<u8>> = match arg.arch {
            0 => [
                0xf9400141u32,
                0x8b010002,
                0xf9000542,
                0xf100a85f,
                0x54000040,
            ]
            .iter()
            .map(|w| w.to_le_bytes().to_vec())
            .collect(),
            1 => [
                0xe59b1000u32,
                0xe0802001,
                0xe58b2004,
                0xe352002a,
                0x0a000000,
            ]
            .iter()
            .map(|w| w.to_le_bytes().to_vec())
            .collect(),
            _ => [0x6819u16, 0x1842, 0x605a, 0x2a2a, 0xd001]
                .iter()
                .map(|w| w.to_le_bytes().to_vec())
                .collect(),
        };
        let mut instructions = Vec::new();
        let mut at = 0x4000;
        for code in codes {
            let mut instruction = Instruction::default();
            instruction.set_opcode(&code)?;
            instruction.set_address(at);
            let instruction = Rc::new(RefCell::new(instruction));
            ctx.processing(&instruction)?;
            instructions.push(instruction);
            at += code.len() as u64;
        }
        let result = ctx.register(if arm { "r2" } else { "x2" })?;
        let expression = ctx
            .symbolic_register(&result)?
            .ok_or("missing result expression")?;
        Ok(Self {
            ctx,
            variables: [reg, mem, free_var],
            free,
            expression,
            size,
            arm,
            at,
            _instructions: instructions,
            _free_node: free_node,
        })
    }

    fn snapshot(&mut self, arch: usize) -> Result<Snapshot, String> {
        let ctx = &mut self.ctx;
        let count = ctx.path_constraint_count()?;
        let range = ctx
            .path_constraints_in_range(if count == 0 { 1 } else { 0 }, count + 1)?
            .len();
        let thread = ctx.path_constraints_of_thread(0)?.len();
        let variables = self
            .variables
            .iter()
            .map(|v| ctx.concrete_variable_value(v).map(|v| v.to_string()))
            .collect::<Result<_, _>>()?;
        let source = ctx.register(if self.arm { "r0" } else { "x0" })?;
        let result = ctx.register(if self.arm { "r2" } else { "x2" })?;
        let register = ctx.symbolic_register_value(&result)?.to_string();
        let mut destination = MemoryAccess::new(0x1000 + u64::from(self.size), self.size)?;
        let memory = ctx.symbolic_memory_value(&mut destination)?.to_string();
        let area = ctx
            .symbolic_memory_area_value(destination.address(), self.size as usize)?
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let byte = ctx.symbolic_byte_value(destination.address())?;
        let physical = vec![
            ctx.read_register(&source, false)?.to_string(),
            ctx.read_register(&result, false)?.to_string(),
            ctx.read_memory(&MemoryAccess::new(0x1000, self.size)?, false)?
                .to_string(),
            ctx.read_memory(&destination, false)?.to_string(),
        ];
        let predicate = node(&ctx.path_predicate()?)?;
        let paths = ctx
            .path_constraints()?
            .iter()
            .map(|path| {
                Ok(PathRow {
                    thread: path.thread_id() as i32,
                    comment: path.comment().into(),
                    branches: path
                        .branch_constraints()
                        .iter()
                        .map(|b| {
                            Ok(json!([
                                b.is_taken(),
                                b.source_address().to_string(),
                                b.destination_address().to_string(),
                                node(b.predicate())?
                            ]))
                        })
                        .collect::<Result<_, String>>()?,
                })
            })
            .collect::<Result<_, String>>()?;
        let reach = ctx
            .predicates_to_reach_address(self.at + if arch == 2 { 2 } else { 4 })?
            .iter()
            .map(node)
            .collect::<Result<_, _>>()?;
        let mut slice: Vec<_> = ctx
            .slice_expressions(Some(&self.expression))?
            .into_keys()
            .collect();
        slice.sort_unstable();
        let owners = vec![
            ctx.symbolic_registers()?.len(),
            ctx.symbolic_memory()?.len(),
            ctx.symbolic_memory_byte(destination.address())?
                .ok_or("missing memory owner")?
                .id() as usize,
        ];
        let reg_id = self.variables[0].borrow().get_id();
        let free_name = self.variables[2].borrow().get_name().to_owned();
        let lookup = json!([
            ctx.symbolic_expression(self.expression.id())?.id(),
            ctx.symbolic_expression_exists(self.expression.id())?,
            ctx.symbolic_variable(reg_id)?.borrow().get_id(),
            ctx.symbolic_variable_by_name("mem_input")?
                .borrow()
                .get_id(),
            ctx.symbolic_variable_by_name(&free_name)?.borrow().get_id()
        ]);
        Ok(Snapshot {
            variables,
            register,
            memory,
            area,
            byte,
            physical,
            predicate,
            paths,
            count,
            range,
            thread,
            reach,
            slice,
            owners,
            lookup,
            free: node(&self.free.root()?)?,
        })
    }
}

fn capture<T: Serialize>(
    output: &mut Vec<(String, Box<RawValue>)>,
    name: &str,
    result: Result<T, String>,
) -> Result<(), String> {
    let text = match result {
        Ok(value) => serde_json::to_string(&value),
        Err(error) => serde_json::to_string(&json!({"error": error})),
    }
    .map_err(|e| e.to_string())?;
    output.push((
        name.into(),
        RawValue::from_string(text).map_err(|e| e.to_string())?,
    ));
    Ok(())
}

#[derive(Serialize)]
struct Output {
    outputs: Vec<(String, Box<RawValue>)>,
    events: Vec<Value>,
}

/// Replay a structured concolic scenario, returning exact observations or a fixture error.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(arg) = parse(&request) else {
        return Ok("\"invalid request\"".into());
    };
    let mut p = Program::new(&arg)?;
    let events = Rc::new(RefCell::new(Vec::new()));
    let updating = Rc::new(Cell::new(false));
    if arg.hook != 0 {
        for (index, kind) in ["rr", "rw", "mr", "mw"].into_iter().enumerate() {
            let events = events.clone();
            let updating = updating.clone();
            let variable = p.variables[0].clone();
            let mode = arg.hook;
            let observe = move |ctx: &mut ferriton_arm_context_core::CallbackContext<'_>,
                                key: u64,
                                value: Option<&BigUint>| {
                events.borrow_mut().push(json!([
                    kind,
                    key.to_string(),
                    value.map(ToString::to_string).unwrap_or_default(),
                    ctx.concrete_variable_value(&variable)?.to_string()
                ]));
                if updating.get() && ((mode == 2 && kind == "rw") || (mode == 3 && kind == "mw")) {
                    return Err("input write blocked".into());
                }
                Ok(())
            };
            match index {
                0 => p.ctx.on_register_read(CallbackId(0), move |ctx, reg| {
                    observe(ctx, u64::from(reg.get_id().0), None)
                }),
                1 => p
                    .ctx
                    .on_register_write(CallbackId(0), move |ctx, reg, value| {
                        observe(ctx, u64::from(reg.get_id().0), Some(value))
                    }),
                2 => p.ctx.on_memory_read(CallbackId(0), move |ctx, mem| {
                    observe(ctx, mem.address(), None)
                }),
                _ => p
                    .ctx
                    .on_memory_write(CallbackId(0), move |ctx, mem, value| {
                        observe(ctx, mem.address(), Some(value))
                    }),
            }
        }
    }
    let mut outputs = Vec::new();
    capture(&mut outputs, "before", p.snapshot(arg.arch))?;
    let width = p.size * 8;
    let value = match arg.seed {
        0 => 0u32.into(),
        1 => 1u32.into(),
        2 => 37u32.into(),
        3 => BigUint::from(1u32) << (width - 1),
        _ => (BigUint::from(1u32) << width) - 1u32,
    };
    updating.set(true);
    capture(
        &mut outputs,
        "register-update",
        p.ctx
            .set_concrete_variable_value(&p.variables[0], value.clone()),
    )?;
    capture(
        &mut outputs,
        "memory-update",
        p.ctx
            .set_concrete_variable_value(&p.variables[1], value.clone()),
    )?;
    capture(
        &mut outputs,
        "free-update",
        p.ctx
            .set_concrete_variable_value(&p.variables[2], &value & BigUint::from(255u32)),
    )?;
    updating.set(false);
    capture(&mut outputs, "after", p.snapshot(arg.arch))?;
    match arg.action {
        0 => capture(
            &mut outputs,
            "overflow",
            p.ctx
                .set_concrete_variable_value(&p.variables[2], 256u32.into()),
        )?,
        1 => {
            let ast = p.ctx.ast_context();
            let free_node = p.free.root()?;
            let constant = AstContext::bitvector(&ast, &value & BigUint::from(255u32), 8)?;
            let condition = AstContext::equal(&ast, &free_node, &constant)?;
            // The Python binding passes comments as C strings and truncates at NUL.
            capture(
                &mut outputs,
                "push",
                p.ctx.push_path_constraint(&condition, "manual".into()),
            )?;
            capture(&mut outputs, "pushed", p.snapshot(arg.arch))?;
            capture(&mut outputs, "pop", p.ctx.pop_path_constraint())?;
        }
        2 => {
            capture(
                &mut outputs,
                "bad-range",
                p.ctx.path_constraints_in_range(0, 0).map(|v| v.len()),
            )?;
            capture(
                &mut outputs,
                "missing-expression",
                p.ctx.symbolic_expression(999999).map(|e| e.id()),
            )?;
            capture(
                &mut outputs,
                "missing-variable",
                p.ctx.symbolic_variable(999999).map(|v| v.borrow().get_id()),
            )?;
            capture(
                &mut outputs,
                "missing-name",
                p.ctx
                    .symbolic_variable_by_name("missing")
                    .map(|v| v.borrow().get_id()),
            )?;
        }
        3 => {
            p.ctx.clear_path_constraints()?;
            capture(&mut outputs, "cleared", p.snapshot(arg.arch))?;
            p.ctx.pop_path_constraint()?;
        }
        _ => {
            let replacement = p
                .ctx
                .symbolize_expression(p.free.id(), 8, "replacement".into())?;
            p.ctx
                .set_concrete_variable_value(&replacement, 19u32.into())?;
            capture(&mut outputs, "replaced", node(&p.free.root()?))?;
        }
    }
    capture(&mut outputs, "final", p.snapshot(arg.arch))?;
    serde_json::to_string(&Output {
        outputs,
        events: events.take(),
    })
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_tokens_match_python_integer_and_duplicate_key_rules() {
        assert!(parse(r#"{"arch":-0,"seed":0,"mode":0,"hook":0,"action":0}"#).is_some());
        assert!(parse(r#"{"arch":0.0,"seed":0,"mode":0,"hook":0,"action":0}"#).is_none());
        assert_eq!(
            parse(r#"{"arch":99,"arch":1,"seed":0,"mode":0,"hook":0,"action":0}"#).map(|r| r.arch),
            Some(1)
        );
    }
}
