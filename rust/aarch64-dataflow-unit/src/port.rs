//! Characterization transport for the binding-free AArch64 execution capability.
#![forbid(unsafe_code)]

use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackContext, CallbackId, CallbackKind, InstructionHandle,
};
use ferriton_ast_foundation_core::{
    BasicBlock, EffectSet, EffectValue, Instruction, MemoryAccess, NodeHandle, print_node,
};
use ferriton_modes_core::Mode;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::OnceLock,
};

const INVALID: &str = "\"invalid request\"";
const SEEDS: [u64; 8] = [
    0,
    1,
    0x7fffffff,
    0x80000000,
    0xffffffff,
    0x7fffffffffffffff,
    0x8000000000000000,
    u64::MAX,
];
const REGISTERS: [&str; 12] = [
    "x0", "x1", "x2", "x3", "x10", "x11", "sp", "pc", "n", "z", "c", "v",
];
type Rows = Rc<RefCell<Vec<Value>>>;
type Faults = Rc<RefCell<Vec<u32>>>;
type Programs = Vec<Vec<Vec<u8>>>;

#[derive(Clone, Copy)]
struct Request {
    program: usize,
    seed: usize,
    modes: u64,
    entry: u64,
    hook: u64,
}

fn programs() -> Result<&'static Programs, String> {
    static PROGRAMS: OnceLock<Result<Programs, String>> = OnceLock::new();
    PROGRAMS
        .get_or_init(|| {
            #[derive(Deserialize)]
            struct Program {
                code: Vec<String>,
            }
            let values: Vec<Program> = serde_json::from_str(include_str!(
                "../../aarch64-dataflow-fixtures/programs.json"
            ))
            .map_err(|e| e.to_string())?;
            values
                .into_iter()
                .map(|p| {
                    p.code
                        .into_iter()
                        .map(|hex| {
                            hex.as_bytes()
                                .chunks(2)
                                .map(|pair| {
                                    let s = std::str::from_utf8(pair).map_err(|e| e.to_string())?;
                                    u8::from_str_radix(s, 16).map_err(|e| e.to_string())
                                })
                                .collect()
                        })
                        .collect()
                })
                .collect()
        })
        .as_ref()
        .map_err(Clone::clone)
}

fn parse(request: &str) -> Option<Request> {
    let v: Value = serde_json::from_str(request).ok()?;
    let object = v.as_object()?;
    if object.len() != 5 {
        return None;
    }
    let arg = Request {
        program: usize::try_from(v.get("program")?.as_u64()?).ok()?,
        seed: usize::try_from(v.get("seed")?.as_u64()?).ok()?,
        modes: v.get("modes")?.as_u64()?,
        entry: v.get("entry")?.as_u64()?,
        hook: v.get("hook")?.as_u64()?,
    };
    (arg.program < programs().ok()?.len()
        && arg.seed < 8
        && arg.modes < 8
        && arg.entry < 6
        && arg.hook < 7)
        .then_some(arg)
}

fn node(root: &NodeHandle) -> Result<Value, String> {
    Ok(json!([
        print_node(root)?,
        root.evaluate().to_string(),
        root.bitvector_size(),
        root.is_symbolized()
    ]))
}

fn effects<T: EffectValue>(
    values: &EffectSet<T>,
    key: impl Fn(&T) -> (String, u32),
) -> Result<Value, String> {
    let mut rows = Vec::new();
    for entry in values.groups().flat_map(|g| g.members()) {
        let (key, width) = key(entry.value());
        rows.push(json!([key, width, entry.node().map(node).transpose()?]));
    }
    Ok(Value::Array(rows))
}

fn instruction(i: &Instruction) -> Result<Value, String> {
    let expressions = i
        .expressions()
        .iter()
        .map(|e| {
            Ok(json!([
                e.id(),
                e.kind(),
                e.comment(),
                e.is_tainted(),
                node(&e.root()?)?
            ]))
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(
        json!({"address":i.address().to_string(),"size":i.size(),"type":i.instruction_type(),"text":i.to_string(),
        "tainted":i.is_tainted(),"symbolized":i.is_symbolized(),"update_flags":i.is_update_flag(),"writeback":i.is_write_back(),
        "reads":effects(i.reads(),|r| (r.get_id().0.to_string(),r.get_bit_size()))?,
        "writes":effects(i.writes(),|r| (r.get_id().0.to_string(),r.get_bit_size()))?,
        "loads":effects(i.loads(),|m| (m.address().to_string(),m.bit_size()))?,
        "stores":effects(i.stores(),|m| (m.address().to_string(),m.bit_size()))?,
        "immediates":effects(i.immediates(),|v| (v.get_value().to_string(),v.get_bit_size()))?,"expressions":expressions}),
    )
}

trait Runner {
    fn run(
        &mut self,
        request: Request,
        instructions: &[InstructionHandle],
        block: &Rc<RefCell<BasicBlock>>,
        faults: &Faults,
    ) -> Result<(), String>;
}

macro_rules! runner {
    ($type:ty) => {
        impl Runner for $type {
            fn run(
                &mut self,
                request: Request,
                instructions: &[InstructionHandle],
                block: &Rc<RefCell<BasicBlock>>,
                faults: &Faults,
            ) -> Result<(), String> {
                match request.entry {
                    1 | 4 => {
                        let mut block = block
                            .try_borrow_mut()
                            .map_err(|_| "Fixture block is borrowed.")?;
                        let result = self.processing_block(&mut block, 0x4000)?;
                        faults.borrow_mut().push(result as u32);
                    }
                    3 | 5 => {
                        let mut block = block
                            .try_borrow_mut()
                            .map_err(|_| "Fixture block is borrowed.")?;
                        let result = self.build_semantics_block(&mut block)?;
                        faults.borrow_mut().push(result as u32);
                    }
                    _ => {
                        for inst in instructions {
                            let fault = if request.entry == 0 {
                                self.processing(inst)?
                            } else {
                                self.build_semantics(inst)?
                            };
                            faults.borrow_mut().push(fault as u32);
                            if fault as u32 != 0 {
                                break;
                            }
                        }
                    }
                }
                Ok(())
            }
        }
    };
}
runner!(ArmContext);
runner!(CallbackContext<'_>);

fn callbacks(ctx: &mut ArmContext, hook: u64, trace: &Rows, faults: &Faults) {
    if hook == 0 {
        return;
    }
    let fired = Rc::new(Cell::new(false));
    let (rows, done) = (trace.clone(), fired.clone());
    ctx.on_register_read(CallbackId(1), move |owner, register| {
        let value = owner.read_register(register, false)?;
        rows.borrow_mut().push(json!([
            "read-register",
            register.get_id().0,
            value.to_string()
        ]));
        if hook == 2 && !done.replace(true) {
            return Err("dataflow-read-stop".into());
        }
        Ok(())
    });
    let (rows, done) = (trace.clone(), fired.clone());
    ctx.on_register_write(CallbackId(2), move |_, register, value| {
        rows.borrow_mut().push(json!([
            "write-register",
            register.get_id().0,
            value.to_string()
        ]));
        if hook == 3 && register.get_name() != "pc" && !done.replace(true) {
            return Err("dataflow-write-stop".into());
        }
        Ok(())
    });
    let rows = trace.clone();
    ctx.on_memory_read(CallbackId(3), move |_, memory| {
        rows.borrow_mut().push(json!([
            "read-memory",
            memory.address().to_string(),
            memory.size()
        ]));
        Ok(())
    });
    let (rows, done) = (trace.clone(), fired.clone());
    ctx.on_memory_write(CallbackId(4), move |_, memory, value| {
        rows.borrow_mut().push(json!([
            "write-memory",
            memory.address().to_string(),
            memory.size(),
            value.to_string()
        ]));
        if hook == 4 && !done.replace(true) {
            return Err("dataflow-store-stop".into());
        }
        Ok(())
    });
    let (rows, done, results) = (trace.clone(), fired, faults.clone());
    ctx.on_symbolic_simplification(CallbackId(5), move |owner, root| {
        let root = root.ok_or("Missing fixture callback root.")?;
        let parts = node(root)?;
        let mut row = vec![json!("simplify")];
        row.extend(
            parts
                .as_array()
                .ok_or("Invalid node observation.")?
                .iter()
                .cloned(),
        );
        rows.borrow_mut().push(Value::Array(row));
        if hook == 5 && !done.replace(true) {
            return Err("dataflow-simplify-stop".into());
        }
        if hook == 6 && !done.replace(true) {
            let mut nested = Instruction::default();
            nested.set_opcode(&[0x1f, 0x20, 3, 0xd5])?;
            nested.set_address(0x8000);
            let nested = Rc::new(RefCell::new(nested));
            let fault = owner.processing(&nested)?;
            results.borrow_mut().push(fault as u32);
            rows.borrow_mut()
                .push(json!(["nested", instruction(&nested.borrow())?]));
        }
        Ok(Some(root.clone()))
    });
}

fn execute(request: Request) -> Result<Value, String> {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    let seed = SEEDS[request.seed];
    for (mode, enabled) in [
        (Mode::OnlyOnSymbolized, request.modes == 3),
        (Mode::OnlyOnTainted, request.modes == 4),
        (Mode::AlignedMemory, request.modes == 5),
        (Mode::MemoryArray, request.modes == 6),
        (Mode::TaintThroughPointers, request.modes == 7),
    ] {
        ctx.set_mode(mode, enabled);
    }
    for (name, value) in [
        ("x0", seed),
        ("x1", seed ^ 1),
        ("x2", seed),
        ("x3", 3),
        ("x10", 0x1000),
        ("x11", 0x1020),
        ("sp", 0x1040),
        ("pc", 0x4000),
        ("n", 1),
        ("z", 0),
        ("c", 1),
        ("v", 0),
    ] {
        let reg = ctx.register(name)?;
        ctx.write_register(&reg, &value.into(), false)?;
    }
    let bytes: Vec<u8> = (0..128).map(|i| seed.wrapping_add(i) as u8).collect();
    ctx.write_memory_area(0x0ff0, &bytes, false)?;
    if request.modes != 0 {
        let reg = ctx.register("x1")?;
        ctx.symbolize_register(&reg, "input".into())?;
        ctx.symbolize_memory(&mut MemoryAccess::new(0x1000, 8)?, "memory".into())?;
    }
    if matches!(request.modes, 2 | 4 | 7) {
        let reg = ctx.register("x1")?;
        ctx.set_register_taint(&reg, true)?;
        ctx.set_memory_taint(&MemoryAccess::new(0x1000, 8)?, true)?;
    }
    if request.modes == 7 {
        let reg = ctx.register("x10")?;
        ctx.set_register_taint(&reg, true)?;
    }
    let mut values = Vec::new();
    for (index, code) in programs()?[request.program].iter().enumerate() {
        let mut value = Instruction::default();
        value.set_opcode(code)?;
        value.set_address(0x4000 + index as u64 * 4);
        values.push(value);
    }
    let mut block = BasicBlock::from_instructions(&values);
    let preparation = if matches!(request.entry, 2 | 3 | 5) {
        ctx.disassemble_block(&mut block, 0x4000)
    } else {
        Ok(())
    };
    let instructions: Vec<InstructionHandle> = if matches!(request.entry, 2 | 3 | 5) {
        block
            .instructions()
            .iter()
            .cloned()
            .map(|i| Rc::new(RefCell::new(i)))
            .collect()
    } else {
        values
            .into_iter()
            .map(|i| Rc::new(RefCell::new(i)))
            .collect()
    };
    let block = Rc::new(RefCell::new(block));
    let trace = Rc::new(RefCell::new(Vec::new()));
    let faults = Rc::new(RefCell::new(Vec::new()));
    callbacks(&mut ctx, request.hook, &trace, &faults);
    let result = preparation.and_then(|()| {
        if matches!(request.entry, 4 | 5) {
            let (items, block, faults) = (instructions.clone(), block.clone(), faults.clone());
            ctx.on_register_read(CallbackId(100), move |owner, _| {
                owner.run(request, &items, &block, &faults)
            });
            let reg = ctx.register("x20")?;
            ctx.read_register(&reg, true)?;
            ctx.remove_callback(CallbackKind::RegisterRead, CallbackId(100))?;
            Ok(())
        } else {
            ctx.run(request, &instructions, &block, &faults)
        }
    });
    let mut registers = serde_json::Map::new();
    for name in REGISTERS {
        let reg = ctx.register(name)?;
        let expression = ctx
            .symbolic_register(&reg)?
            .map(|e| Ok::<_, String>(json!([e.id(), node(&e.root()?)?, e.is_tainted()])))
            .transpose()?;
        registers.insert(
            name.into(),
            json!([
                ctx.read_register(&reg, false)?.to_string(),
                ctx.taint_engine()?.is_register_tainted(&reg),
                expression
            ]),
        );
    }
    let observed = if matches!(request.entry, 1 | 3 | 4 | 5) {
        block
            .borrow()
            .instructions()
            .iter()
            .map(instruction)
            .collect::<Result<Vec<_>, _>>()?
    } else {
        instructions
            .iter()
            .map(|i| instruction(&i.borrow()))
            .collect::<Result<Vec<_>, _>>()?
    };
    let memory = ctx
        .read_memory_area(0x0ff0, 128, false)?
        .iter()
        .map(|v| format!("{v:02x}"))
        .collect::<String>();
    let mut taint = ctx
        .taint_engine()?
        .tainted_memory()
        .iter()
        .copied()
        .collect::<Vec<_>>();
    taint.sort_unstable();
    Ok(
        json!({"faults":*faults.borrow(),"error":result.err(),"trace":*trace.borrow(),"registers":registers,
        "memory":memory,"tainted_memory":taint,"instructions":observed,"paths":ctx.symbolic_registry()?.path_manager().paths().len()}),
    )
}

/// Run a validated fixture `request`, returning complete native-shaped JSON observations.
/// Invalid requests return the original sentinel; internal transport errors return `Err`.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(request) = parse(&request) else {
        return Ok(INVALID.into());
    };
    serde_json::to_string(&execute(request)?).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frozen_dataflow_workload_observes_a_stored_symbolic_result() {
        let output =
            scenario(r#"{"program":0,"seed":1,"modes":2,"entry":1,"hook":0}"#.into()).unwrap();
        let output: Value = serde_json::from_str(&output).unwrap();
        assert!(output["error"].is_null());
        assert_eq!(output["faults"], json!([0]));
        assert_eq!(output["registers"]["x2"][0], "1735880461161533969");
        assert_eq!(
            output["instructions"][2]["stores"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert_eq!(output["instructions"][1]["symbolized"], true);
    }
}
