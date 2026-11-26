//! Characterization transport for the binding-free AArch64 native SIMD capability.
#![forbid(unsafe_code)]

use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackContext, CallbackId, CallbackKind, InstructionHandle,
};
use ferriton_ast_foundation_core::{
    BasicBlock, EffectSet, EffectValue, Instruction, MemoryAccess, NodeHandle, print_node,
};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;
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
const REGISTERS: [&str; 15] = [
    "x0", "x1", "x2", "x3", "x11", "x30", "pc", "n", "z", "c", "v", "v0", "v1", "v2", "v3",
];
type Rows = Rc<RefCell<Vec<Value>>>;
type Faults = Rc<RefCell<Vec<u32>>>;
#[derive(Deserialize)]
struct Block {
    address: u64,
    code: Vec<String>,
}
#[derive(Deserialize)]
struct Program {
    blocks: Vec<Block>,
}
type Programs = Vec<Program>;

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
            serde_json::from_str(include_str!("../../aarch64-simd-fixtures/programs.json"))
                .map_err(|e| e.to_string())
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
        && arg.seed < 16
        && arg.modes < 8
        && arg.entry < 6
        && arg.hook < 15)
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
    // Preserve every equivalent-key member without native allocator pointer order.
    rows.sort_by_key(|r| {
        (
            r[0].as_str()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0),
            r[1].as_u64().unwrap_or(0),
            r[2].to_string(),
        )
    });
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
        "taken":i.is_condition_taken(),"control_flow":i.is_control_flow(),"thread":i.thread_id(),"tainted":i.is_tainted(),"symbolized":i.is_symbolized(),"update_flags":i.is_update_flag(),"writeback":i.is_write_back(),
        "reads":effects(i.reads(),|r| (r.get_id().0.to_string(),r.get_bit_size()))?,
        "writes":effects(i.writes(),|r| (r.get_id().0.to_string(),r.get_bit_size()))?,
        "loads":effects(i.loads(),|m| (m.address().to_string(),m.bit_size()))?,
        "stores":effects(i.stores(),|m| (m.address().to_string(),m.bit_size()))?,
        "immediates":effects(i.immediates(),|v| (v.get_value().to_string(),v.get_bit_size()))?,"expressions":expressions}),
    )
}

fn instructions(definition: &Block, seed: usize) -> Result<Vec<Instruction>, String> {
    definition
        .code
        .iter()
        .enumerate()
        .map(|(index, hex)| {
            let code = hex
                .as_bytes()
                .chunks(2)
                .map(|pair| {
                    let text = std::str::from_utf8(pair).map_err(|e| e.to_string())?;
                    u8::from_str_radix(text, 16).map_err(|e| e.to_string())
                })
                .collect::<Result<Vec<_>, String>>()?;
            let mut inst = Instruction::default();
            inst.set_opcode(&code)?;
            inst.set_address(definition.address + index as u64 * 4);
            inst.set_thread_id(seed as u32);
            Ok(inst)
        })
        .collect()
}

trait Runner {
    fn run(&mut self, request: Request, trace: &Rows, faults: &Faults) -> Result<(), String>;
}

macro_rules! runner {
    ($type:ty) => {
        impl Runner for $type {
            fn run(
                &mut self,
                request: Request,
                trace: &Rows,
                faults: &Faults,
            ) -> Result<(), String> {
                for _ in 0..16 {
                    let pc = self.register("pc")?;
                    let address = self
                        .read_register(&pc, false)?
                        .iter_u64_digits()
                        .next()
                        .unwrap_or(0);
                    let Some(definition) = programs()?[request.program]
                        .blocks
                        .iter()
                        .find(|b| b.address == address)
                    else {
                        return Ok(());
                    };
                    let values = instructions(definition, request.seed)?;
                    let mut block = BasicBlock::from_instructions(&values);
                    let mut items: Vec<InstructionHandle> = values
                        .into_iter()
                        .map(|i| Rc::new(RefCell::new(i)))
                        .collect();
                    let mut prepared = false;
                    let result = (|| -> Result<(), String> {
                        if matches!(request.entry, 2 | 3 | 5) {
                            self.disassemble_block(&mut block, address)?;
                            prepared = true;
                            items = block
                                .instructions()
                                .iter()
                                .cloned()
                                .map(|i| Rc::new(RefCell::new(i)))
                                .collect();
                        }
                        match request.entry {
                            1 | 4 => {
                                let fault = self.processing_block(&mut block, address)?;
                                faults.borrow_mut().push(fault as u32);
                            }
                            3 | 5 => {
                                let fault = self.build_semantics_block(&mut block)?;
                                faults.borrow_mut().push(fault as u32);
                            }
                            _ => {
                                for inst in &items {
                                    let fault = if request.entry == 0 {
                                        self.processing(inst)?
                                    } else {
                                        self.build_semantics(inst)?
                                    };
                                    faults.borrow_mut().push(fault as u32);
                                    if fault as u32 != 0 || inst.borrow().is_control_flow() {
                                        break;
                                    }
                                }
                            }
                        }
                        Ok(())
                    })();
                    let observations = if matches!(request.entry, 1 | 4)
                        || (prepared && matches!(request.entry, 3 | 5))
                    {
                        block
                            .instructions()
                            .iter()
                            .map(instruction)
                            .collect::<Result<Vec<_>, _>>()?
                    } else {
                        items
                            .iter()
                            .map(|i| instruction(&i.borrow()))
                            .collect::<Result<Vec<_>, _>>()?
                    };
                    trace
                        .borrow_mut()
                        .push(json!(["block", address.to_string(), observations]));
                    result?;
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
            return Err("controlflow-read-stop".into());
        }
        Ok(())
    });
    let (rows, done) = (trace.clone(), fired.clone());
    ctx.on_register_write(CallbackId(2), move |owner, register, value| {
        rows.borrow_mut().push(json!([
            "write-register",
            register.get_id().0,
            value.to_string()
        ]));
        if hook == 13 && matches!(register.get_name().as_str(), "q1" | "q2") && !done.replace(true)
        {
            return Err("simd-vector-write-stop".into());
        }
        if hook == 14 && register.get_name() == "q0" && !done.replace(true) {
            owner.write_register(&owner.register("x11")?, &0x2000u32.into(), false)?;
        }
        if ((hook == 3 && matches!(register.get_name().as_str(), "x2" | "v2"))
            || (hook == 4 && register.get_name() == "pc"))
            && !done.replace(true)
        {
            return Err("controlflow-write-stop".into());
        }
        Ok(())
    });
    let (rows, done) = (trace.clone(), fired.clone());
    ctx.on_memory_read(CallbackId(3), move |owner, memory| {
        rows.borrow_mut().push(json!([
            "read-memory",
            memory.address().to_string(),
            memory.size()
        ]));
        if hook == 11 && !done.replace(true) {
            return Err("simd-memory-stop".into());
        }
        if hook == 12 && !done.replace(true) {
            owner.write_memory(
                &MemoryAccess::new(memory.address(), 1)?,
                &0xabu32.into(),
                false,
            )?;
            owner.set_memory_taint(&MemoryAccess::new(memory.address(), 1)?, true)?;
        }
        Ok(())
    });
    let (rows, done, results) = (trace.clone(), fired, faults.clone());
    ctx.on_symbolic_simplification(CallbackId(5), move |owner, root| {
        let root = root.ok_or("Missing fixture callback root.")?;
        let mut row = vec![json!("simplify")];
        row.extend(
            node(root)?
                .as_array()
                .ok_or("Invalid node observation.")?
                .iter()
                .cloned(),
        );
        rows.borrow_mut().push(Value::Array(row));
        if hook == 5 && !done.replace(true) {
            return Err("controlflow-simplify-stop".into());
        }
        if hook == 6 && !done.replace(true) {
            let mut nested = Instruction::default();
            nested.set_opcode(&0x14000008u32.to_le_bytes())?;
            nested.set_address(0x8000);
            let nested = Rc::new(RefCell::new(nested));
            let fault = owner.processing(&nested)?;
            results.borrow_mut().push(fault as u32);
            rows.borrow_mut()
                .push(json!(["nested", instruction(&nested.borrow())?]));
        }
        if hook == 9 && !done.replace(true) {
            let mut nested = Instruction::default();
            nested.set_opcode(&0xd4200000u32.to_le_bytes())?;
            nested.set_address(0x8000);
            let nested = Rc::new(RefCell::new(nested));
            let fault = owner.processing(&nested)?;
            results.borrow_mut().push(fault as u32);
            rows.borrow_mut()
                .push(json!(["nested", instruction(&nested.borrow())?]));
        }
        if hook == 10 && !done.replace(true) {
            for name in ["pc", "v1"] {
                let reg = owner.register(name)?;
                owner.set_register_taint(&reg, false)?;
            }
        }
        if hook == 7 && !done.replace(true) {
            let reg = owner.register("z")?;
            owner.set_register_taint(&reg, true)?;
            owner.write_register(&reg, &1u32.into(), false)?;
        }
        if hook == 8 && !done.replace(true) {
            return Ok(Some(ferriton_ast_foundation_core::AstContext::bitvector(
                &owner.ast_context(),
                0x5000u32.into(),
                root.bitvector_size(),
            )?));
        }
        Ok(Some(root.clone()))
    });
}

fn execute(request: Request) -> Result<Value, String> {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    let seed = SEEDS[request.seed % 8];
    for (mode, enabled) in [
        (Mode::OnlyOnSymbolized, request.modes == 3),
        (Mode::OnlyOnTainted, request.modes == 4),
        (Mode::PcTrackingSymbolic, !matches!(request.modes, 5 | 7)),
        (Mode::AstOptimizations, request.modes == 6),
        (Mode::SymbolizeIndexRotation, request.modes == 7),
    ] {
        ctx.set_mode(mode, enabled);
    }
    for (index, name) in REGISTERS.into_iter().enumerate() {
        let value: BigUint = match index {
            0 | 1 => seed.into(),
            2 => 0u32.into(),
            3 => 3u32.into(),
            4 => 0x1000u32.into(),
            5 => 0x5000u32.into(),
            6 => 0x4000u32.into(),
            7..=10 => ((request.seed >> (index - 7)) & 1).into(),
            11 | 13 => BigUint::from(u128::MAX),
            12 => BigUint::from(u128::from(seed) | (u128::from(seed ^ u64::MAX) << 64)),
            _ => BigUint::from(0x0102030405060708090a0b0c0d0e0fffu128),
        };
        let reg = ctx.register(name)?;
        ctx.write_register(&reg, &value, false)?;
    }
    let memory: Vec<u8> = (0..128)
        .map(|i| ((i * 17 + request.seed) & 255) as u8)
        .collect();
    ctx.write_memory_area(0x1000, &memory, false)?;
    if !matches!(request.modes, 0 | 5) {
        for address in [0x1000, 0x1007, 0x101f, 0x102f] {
            ctx.symbolize_memory(
                &mut MemoryAccess::new(address, 1)?,
                format!("byte_{address:x}"),
            )?;
        }
    }
    if matches!(request.modes, 2 | 4 | 7) {
        for address in [0x1000, 0x1005, 0x101f, 0x102f] {
            ctx.set_memory_taint(&MemoryAccess::new(address, 1)?, true)?;
        }
    }
    if !matches!(request.modes, 0 | 5) {
        for name in [
            "x1", "x30", "n", "z", "c", "v", "pc", "v0", "v1", "v2", "v3",
        ] {
            let reg = ctx.register(name)?;
            ctx.symbolize_register(&reg, name.into())?;
        }
    }
    if matches!(request.modes, 2 | 4 | 7) {
        for name in [
            "x1", "x30", "n", "z", "c", "v", "pc", "v0", "v1", "v2", "v3",
        ] {
            let reg = ctx.register(name)?;
            ctx.set_register_taint(&reg, true)?;
        }
    }
    let trace = Rc::new(RefCell::new(Vec::new()));
    let faults = Rc::new(RefCell::new(Vec::new()));
    callbacks(&mut ctx, request.hook, &trace, &faults);
    let result = if matches!(request.entry, 4 | 5) {
        let (rows, results) = (trace.clone(), faults.clone());
        ctx.on_register_read(CallbackId(100), move |owner, _| {
            owner.run(request, &rows, &results)
        });
        let reg = ctx.register("x20")?;
        ctx.read_register(&reg, true)
            .and_then(|_| ctx.remove_callback(CallbackKind::RegisterRead, CallbackId(100)))
    } else {
        ctx.run(request, &trace, &faults)
    };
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
    let manager = ctx.symbolic_registry()?.path_manager();
    let paths = manager
        .paths()
        .iter()
        .map(|p| {
            let branches = p
                .branch_constraints()
                .iter()
                .map(|b| {
                    Ok::<_, String>(json!([
                        b.is_taken(),
                        b.source_address().to_string(),
                        b.destination_address().to_string(),
                        node(b.predicate())?
                    ]))
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok::<_, String>(json!([p.thread_id(), branches]))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let predicate = node(&manager.path_predicate()?)?;
    let memory = ctx
        .read_memory_area(0x1000, 128, false)?
        .iter()
        .map(|v| format!("{v:02x}"))
        .collect::<String>();
    Ok(
        json!({"faults":*faults.borrow(),"error":result.err(),"trace":*trace.borrow(),"registers":registers,"paths":paths,"predicate":predicate,"memory":memory}),
    )
}

/// Observe a validated JSON `request`; return native-shaped JSON or the invalid-input sentinel.
/// Internal transport failures return an error instead of a partial observation.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(request) = parse(&request) else {
        return Ok(INVALID.into());
    };
    serde_json::to_string(&execute(request)?).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn simd_transport_checks_invalid_requests_and_vector_state() {
        assert_eq!(super::scenario("null".into()).unwrap(), super::INVALID);
        let result =
            super::scenario(r#"{"program":0,"seed":2,"modes":2,"entry":1,"hook":0}"#.into())
                .unwrap();
        let result: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert!(result["error"].is_null());
        assert!(result["registers"].get("v2").is_some());
    }
}
