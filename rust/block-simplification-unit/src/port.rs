//! Capability transport for native ARM block simplification, callbacks and preserved state.
#![forbid(unsafe_code)]

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId};
use ferriton_ast_foundation_core::{BasicBlock, EffectSet, Instruction, MemoryAccess, print_node};
use ferriton_modes_core::Mode;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::OnceLock,
};

const INVALID: &str = "\"invalid request\"";
const PROGRAMS: &str = include_str!("../../block-simplification-fixtures/programs.json");
type Trace = Rc<RefCell<Vec<Value>>>;

struct Request {
    program: usize,
    padding: bool,
    seed: usize,
    hook: usize,
}

fn parse(request: &str) -> Option<Request> {
    // Python keeps the last decoded duplicate key and parses -0 as an integer.
    // Raw tokens preserve those rules while rejecting floats such as 0.0 and 0e0.
    let fields: std::collections::BTreeMap<String, Box<serde_json::value::RawValue>> =
        serde_json::from_str(request).ok()?;
    if fields.len() != 4 {
        return None;
    }
    let integer = |name: &str| usize::try_from(fields.get(name)?.get().parse::<i64>().ok()?).ok();
    Some(Request {
        program: integer("program")?,
        padding: match fields.get("padding")?.get() {
            "true" => true,
            "false" => false,
            _ => return None,
        },
        seed: integer("seed")?,
        hook: integer("hook")?,
    })
}

#[derive(Deserialize)]
struct Program {
    arch: String,
    code: Vec<String>,
    #[serde(default)]
    thumb: bool,
    #[serde(default)]
    unconfigured: bool,
}

#[derive(Serialize)]
struct InstructionRow {
    address: String,
    opcode: String,
    size: u32,
    r#type: u32,
    disassembly: Option<String>,
    expressions: Vec<Value>,
    loads: Vec<Value>,
    stores: Vec<Value>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum BlockResult {
    Block { block: Vec<InstructionRow> },
    Error { error: String },
}

#[derive(Serialize)]
struct Output {
    outputs: Vec<BlockResult>,
    trace: Vec<Value>,
    input: Vec<InstructionRow>,
    #[serde(flatten)]
    state: Option<State>,
}

#[derive(Serialize)]
struct State {
    registers: Vec<String>,
    memory: String,
    thumb: bool,
    symbolic: Vec<u64>,
    tainted: bool,
}

fn programs() -> Result<&'static Vec<Program>, String> {
    static DATA: OnceLock<Result<Vec<Program>, String>> = OnceLock::new();
    DATA.get_or_init(|| serde_json::from_str(PROGRAMS).map_err(|e| e.to_string()))
        .as_ref()
        .map_err(Clone::clone)
}

fn effects(set: &EffectSet<MemoryAccess>) -> Result<Vec<Value>, String> {
    set.groups()
        .flat_map(|group| group.members())
        .map(|entry| {
            let memory = entry.value();
            let node = entry.node().ok_or("Missing access AST")?;
            let lea = memory
                .lea()
                .as_ref()
                .map(print_node)
                .transpose()?
                .unwrap_or_else(|| "None".into());
            Ok(json!([
                memory.address().to_string(),
                memory.size(),
                print_node(node)?,
                lea
            ]))
        })
        .collect()
}

fn block_rows(block: &BasicBlock) -> Result<Vec<InstructionRow>, String> {
    block
        .instructions()
        .iter()
        .map(|i| {
            let expressions = i
                .expressions()
                .iter()
                .map(|expr| {
                    let root = expr.root()?;
                    Ok(json!([
                        expr.id(),
                        expr.kind(),
                        expr.comment(),
                        print_node(&root)?,
                        root.evaluate().to_string()
                    ]))
                })
                .collect::<Result<_, String>>()?;
            Ok(InstructionRow {
                address: i.address().to_string(),
                opcode: hex::encode(&i.opcode_buffer()[..i.size() as usize]),
                size: i.size(),
                r#type: i.instruction_type(),
                disassembly: (!i.disassembly().is_empty()).then(|| i.disassembly().into()),
                expressions,
                loads: effects(i.loads())?,
                stores: effects(i.stores())?,
            })
        })
        .collect()
}

fn callbacks(ctx: &mut ArmContext, arg: &Request, arm: bool, trace: &Trace) {
    if arg.hook == 0 {
        return;
    }
    let fired = Rc::new(Cell::new(false));
    let hook = arg.hook;
    let name = if arm { "r0" } else { "x0" };
    let (events, done) = (trace.clone(), fired.clone());
    ctx.on_register_read(CallbackId(1), move |owner, register| {
        let value = owner.read_register(register, false)?;
        events.borrow_mut().push(json!([
            "read-register",
            register.get_name(),
            value.to_string()
        ]));
        if hook == 2 && !done.replace(true) {
            let r = owner.register(name)?;
            owner.write_register(&r, &99u32.into(), false)?;
        }
        if hook == 3 && !done.replace(true) {
            return Err("block-read-stop".into());
        }
        Ok(())
    });
    let events = trace.clone();
    ctx.on_register_write(CallbackId(2), move |_, register, value| {
        events.borrow_mut().push(json!([
            "write-register",
            register.get_name(),
            value.to_string()
        ]));
        Ok(())
    });
    let (events, done) = (trace.clone(), fired.clone());
    ctx.on_memory_read_mut(CallbackId(3), move |owner, memory| {
        events.borrow_mut().push(json!([
            "read-memory",
            memory.address().to_string(),
            memory.size()
        ]));
        if hook == 4 && !done.replace(true) {
            let r = owner.register(if arm { "r10" } else { "x10" })?;
            owner.write_register(&r, &0x1008u32.into(), false)?;
        }
        if hook == 5 && !done.replace(true) {
            return Err("block-memory-stop".into());
        }
        Ok(())
    });
    let events = trace.clone();
    ctx.on_memory_write(CallbackId(4), move |_, memory, value| {
        events.borrow_mut().push(json!([
            "write-memory",
            memory.address().to_string(),
            memory.size(),
            value.to_string()
        ]));
        if hook == 6 && !fired.replace(true) {
            return Err("block-store-stop".into());
        }
        Ok(())
    });
    let events = trace.clone();
    ctx.on_symbolic_simplification(CallbackId(5), move |_, node| {
        events
            .borrow_mut()
            .push(json!(["unexpected-simplification"]));
        Ok(node.cloned())
    });
}

/// Simplify an immutable recorded program twice, returning exact native-shaped JSON.
/// Invalid requests return the original sentinel; internal fixture failures return errors.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(arg) = parse(&request) else {
        return Ok(INVALID.into());
    };
    let programs = programs()?;
    if arg.program >= programs.len() || arg.seed >= 3 || arg.hook >= 7 {
        return Ok(INVALID.into());
    }
    let fixture = &programs[arg.program];
    let arm = fixture.arch == "arm32";
    let mut ctx = ArmContext::new();
    ctx.set_architecture(if arm {
        Architecture::Arm32
    } else {
        Architecture::Aarch64
    });
    ctx.set_thumb(fixture.thumb);
    let names = if arm {
        ["r0", "r1", "r2", "r10", "r11", "pc"]
    } else {
        ["x0", "x1", "x2", "x10", "x11", "pc"]
    };
    let values = [
        arg.seed as u64 + 7,
        3,
        0,
        0x1000,
        0x2000,
        [0, 0x4000, 4][arg.seed],
    ];
    for (name, value) in names.iter().zip(values) {
        let register = ctx.register(name)?;
        ctx.write_register(&register, &value.into(), false)?;
    }
    ctx.write_memory_area(0x1000, &(0u8..32).collect::<Vec<_>>(), false)?;
    ctx.write_memory_area(0x2000, &(32u8..64).collect::<Vec<_>>(), false)?;
    let register = ctx.register(names[0])?;
    ctx.symbolize_register(&register, "retained_input".into())?;
    ctx.set_register_taint(&register, true)?;
    ctx.set_mode(Mode::ConstantFolding, true);
    ctx.set_mode(Mode::OnlyOnSymbolized, true);
    let mut block = BasicBlock::new();
    for code in &fixture.code {
        block.add(&Instruction::at(
            0,
            &hex::decode(code).map_err(|e| e.to_string())?,
        )?);
    }
    let trace = Rc::new(RefCell::new(Vec::new()));
    callbacks(&mut ctx, &arg, arm, &trace);
    if fixture.unconfigured {
        ctx = ArmContext::new();
    }
    let outputs = (0..2)
        .map(|_| {
            match ctx
                .simplify_block(&block, arg.padding)
                .and_then(|out| block_rows(&out))
            {
                Ok(block) => BlockResult::Block { block },
                Err(error) => BlockResult::Error { error },
            }
        })
        .collect();
    let state = if fixture.unconfigured {
        None
    } else {
        let registers = names
            .iter()
            .map(|name| {
                let r = ctx.register(name)?;
                ctx.read_register(&r, false).map(|v| v.to_string())
            })
            .collect::<Result<_, String>>()?;
        let memory = hex::encode(ctx.read_memory_area(0x1000, 32, false)?)
            + &hex::encode(ctx.read_memory_area(0x2000, 32, false)?);
        let mut expressions: Vec<_> = ctx.symbolic_expressions()?.into_keys().collect();
        expressions.sort_unstable();
        Some(State {
            registers,
            memory,
            thumb: ctx.is_thumb(),
            symbolic: expressions,
            tainted: ctx.taint_engine()?.is_register_tainted(&register),
        })
    };
    serde_json::to_string(&Output {
        outputs,
        trace: trace.borrow().clone(),
        input: block_rows(&block)?,
        state,
    })
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_requests_never_reach_the_native_domain() {
        for request in [
            "null",
            "{}",
            "[]",
            "NaN",
            "{\"program\":-1,\"padding\":false,\"seed\":0,\"hook\":0}",
        ] {
            assert_eq!(scenario(request.into()).unwrap(), INVALID);
        }
    }

    #[test]
    fn integer_tokens_and_duplicate_keys_follow_python_json_rules() {
        for request in [
            "{\"program\":-0,\"padding\":false,\"seed\":0,\"hook\":0}",
            "{\"program\":99,\"program\":0,\"padding\":false,\"seed\":0,\"hook\":0}",
            "{\"pr\\u006fgram\":0,\"padding\":false,\"seed\":0,\"hook\":0}",
        ] {
            assert_ne!(scenario(request.into()).unwrap(), INVALID);
        }
        for token in ["0.0", "0e0", "false", "1e9999"] {
            let request =
                format!("{{\"program\":{token},\"padding\":false,\"seed\":0,\"hook\":0}}");
            assert_eq!(scenario(request).unwrap(), INVALID);
        }
    }
}
