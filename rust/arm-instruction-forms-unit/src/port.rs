//! Characterization transport for complete ARM instruction-form compatibility.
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
    collections::BTreeMap,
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
type Rows = Rc<RefCell<Vec<Value>>>;
type Faults = Rc<RefCell<Vec<u32>>>;

#[derive(Deserialize)]
struct Program {
    arch: String,
    code: Vec<String>,
    #[serde(default)]
    registers: BTreeMap<String, String>,
    #[serde(default)]
    prepared: Option<Prepared>,
}

#[derive(Default, Deserialize)]
struct Prepared {
    #[serde(default, rename = "type")]
    kind: u32,
    flags: Option<u32>,
    shift: Option<u32>,
    vas: Option<u32>,
    lane: Option<i32>,
    condition: Option<u32>,
    #[serde(default)]
    operands: Vec<PreparedOperand>,
}

#[derive(Deserialize)]
struct PreparedOperand {
    index: usize,
    register: Option<String>,
    immediate: Option<u64>,
    memory: Option<u64>,
    size: Option<u32>,
    vas: Option<u32>,
    shift_type: Option<u32>,
}

fn prepare(
    inst: &mut Instruction,
    patch: &Prepared,
    register: impl Fn(&str) -> Result<ferriton_architecture_values_core::Register, String>,
) -> Result<(), String> {
    if patch.kind != 0 {
        inst.set_instruction_type(patch.kind);
    }
    if let Some(flags) = patch.flags {
        inst.set_update_flag(flags != 0);
    }
    if let Some(shift) = patch.shift
        && let Some(op) = inst.operands_mut().last_mut()
    {
        match op.kind() {
            ferriton_ast_foundation_core::OperandType::Register => op
                .register_mut()
                .properties_mut()
                .set_shift_immediate(shift),
            ferriton_ast_foundation_core::OperandType::Immediate => op
                .immediate_mut()
                .properties_mut()
                .set_shift_immediate(shift),
            _ => (),
        }
    }
    if let Some(vas) = patch.vas
        && let Some(op) = inst.operands_mut().first_mut()
    {
        op.register_mut().properties_mut().set_vas_type(vas)?;
    }
    if let Some(lane) = patch.lane
        && let Some(op) = inst.operands_mut().get_mut(1)
    {
        op.register_mut().properties_mut().set_vector_index(lane);
    }
    for change in &patch.operands {
        use ferriton_architecture_values_core::Immediate;
        use ferriton_ast_foundation_core::OperandWrapper;
        let replacement = if let Some(name) = &change.register {
            Some(OperandWrapper::from_register(&register(name)?))
        } else if let (Some(value), Some(size)) = (change.immediate, change.size) {
            Some(OperandWrapper::from_immediate(&Immediate::new(
                value, size,
            )?))
        } else if let (Some(address), Some(size)) = (change.memory, change.size) {
            Some(OperandWrapper::from_memory(&MemoryAccess::new(
                address, size,
            )?))
        } else {
            None
        };
        if let Some(operand) = replacement {
            if change.index == inst.operands().len() {
                inst.operands_mut().push(operand);
            } else {
                inst.operands_mut()[change.index] = operand;
            }
        }
        let operand = &mut inst.operands_mut()[change.index];
        if let Some(vas) = change.vas {
            operand.register_mut().properties_mut().set_vas_type(vas)?;
        }
        if let Some(shift) = change.shift_type {
            operand
                .register_mut()
                .properties_mut()
                .set_shift_type(shift)?;
        }
    }
    if let Some(condition) = patch.condition {
        inst.set_condition(condition);
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct Request {
    program: usize,
    seed: usize,
    mode: u64,
    entry: u64,
    hook: u64,
}

fn programs() -> Result<&'static Vec<Program>, String> {
    static PROGRAMS: OnceLock<Result<Vec<Program>, String>> = OnceLock::new();
    PROGRAMS
        .get_or_init(|| {
            serde_json::from_str(include_str!(
                "../../arm-instruction-forms-fixtures/programs.json"
            ))
            .map_err(|e| e.to_string())
        })
        .as_ref()
        .map_err(Clone::clone)
}

fn parse(request: &str) -> Option<Request> {
    let value: Value = serde_json::from_str(request).ok()?;
    if value.as_object()?.len() != 5 {
        return None;
    }
    let result = Request {
        program: usize::try_from(value.get("program")?.as_u64()?).ok()?,
        seed: usize::try_from(value.get("seed")?.as_u64()?).ok()?,
        mode: value.get("mode")?.as_u64()?,
        entry: value.get("entry")?.as_u64()?,
        hook: value.get("hook")?.as_u64()?,
    };
    (result.program < programs().ok()?.len()
        && result.seed < 8
        && result.mode < 8
        && result.entry < 6
        && result.hook < 8)
        .then_some(result)
}

// Retained instruction/effect observation helpers are inserted by prepare.py.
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

fn registers(arch: &str) -> Vec<String> {
    let mut names = if arch == "aarch64" {
        (0..31)
            .map(|i| format!("x{i}"))
            .chain((0..32).map(|i| format!("q{i}")))
            .collect::<Vec<_>>()
    } else {
        (0..13).map(|i| format!("r{i}")).collect::<Vec<_>>()
    };
    if arch == "aarch64" {
        names.push("sp".into());
    } else {
        names.extend(["sp".into(), "r14".into()]);
    }
    names.extend(["pc", "n", "z", "c", "v"].map(String::from));
    names
}

fn initial(name: &str, request: Request, arch: &str) -> Result<BigUint, String> {
    if let Some(index) = ["n", "z", "c", "v"].iter().position(|item| *item == name) {
        return Ok(((request.seed >> index) & 1).into());
    }
    if name == "pc" {
        return Ok(0x4000u32.into());
    }
    if matches!(name, "sp" | "x10" | "x11" | "r10" | "r11") {
        return Ok(0x1000u32.into());
    }
    let seed = SEEDS[request.seed];
    if name.starts_with('q') {
        return Ok(BigUint::from(seed) | (BigUint::from(seed ^ 0x0123456789abcdef) << 64));
    }
    let index = name[1..].parse::<u64>().map_err(|e| e.to_string())?;
    Ok(((seed ^ index)
        & if arch == "aarch64" {
            u64::MAX
        } else {
            u64::from(u32::MAX)
        })
    .into())
}

fn instructions(program: &Program, request: Request) -> Result<Vec<Instruction>, String> {
    let mut address = 0x4000;
    program
        .code
        .iter()
        .map(|hex| {
            let bytes = hex
                .as_bytes()
                .chunks(2)
                .map(|part| {
                    u8::from_str_radix(std::str::from_utf8(part).map_err(|e| e.to_string())?, 16)
                        .map_err(|e| e.to_string())
                })
                .collect::<Result<Vec<_>, _>>()?;
            let mut inst = Instruction::default();
            inst.set_opcode(&bytes)?;
            inst.set_address(address);
            inst.set_thread_id(request.seed as u32);
            address += bytes.len() as u64;
            Ok(inst)
        })
        .collect()
}

trait Runner {
    fn run(
        &mut self,
        program: &Program,
        request: Request,
        observations: &Rows,
        faults: &Faults,
    ) -> Result<(), String>;
}

macro_rules! runner {
    ($type:ty) => {
        impl Runner for $type {
            fn run(
                &mut self,
                program: &Program,
                request: Request,
                observations: &Rows,
                faults: &Faults,
            ) -> Result<(), String> {
                let values = instructions(program, request)?;
                let mut block = BasicBlock::from_instructions(&values);
                let mut items: Vec<InstructionHandle> = values
                    .into_iter()
                    .map(|inst| Rc::new(RefCell::new(inst)))
                    .collect();
                let result = (|| -> Result<(), String> {
                    if matches!(request.entry, 2 | 3 | 5) {
                        self.disassemble_block(&mut block, 0x4000)?;
                        if let Some(patch) = &program.prepared {
                            for inst in block.instructions_mut() {
                                prepare(inst, patch, |name| self.register(name))?;
                            }
                        }
                        items = block
                            .instructions()
                            .iter()
                            .cloned()
                            .map(|inst| Rc::new(RefCell::new(inst)))
                            .collect();
                    }
                    match request.entry {
                        1 | 4 => faults
                            .borrow_mut()
                            .push(self.processing_block(&mut block, 0x4000)? as u32),
                        3 | 5 => faults
                            .borrow_mut()
                            .push(self.build_semantics_block(&mut block)? as u32),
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
                let rows = if matches!(request.entry, 1 | 3 | 4 | 5) {
                    block
                        .instructions()
                        .iter()
                        .map(instruction)
                        .collect::<Result<Vec<_>, _>>()?
                } else {
                    items
                        .iter()
                        .map(|inst| instruction(&inst.borrow()))
                        .collect::<Result<Vec<_>, _>>()?
                };
                observations.borrow_mut().extend(rows);
                result
            }
        }
    };
}
runner!(ArmContext);
runner!(CallbackContext<'_>);

fn callback_stop(hook: u64, kind: u64, fired: &Cell<bool>) -> Result<(), String> {
    if hook == kind + 1 && !fired.replace(true) {
        return Err(format!("form-callback-stop-{kind}"));
    }
    Ok(())
}

fn callbacks(ctx: &mut ArmContext, hook: u64, trace: &Rows) {
    if hook == 0 {
        return;
    }
    let fired = Rc::new(Cell::new(false));
    let (rows, done) = (trace.clone(), fired.clone());
    ctx.on_register_read(CallbackId(1), move |_, reg| {
        rows.borrow_mut()
            .push(json!([1, reg.get_id().0, reg.get_bit_size()]));
        callback_stop(hook, 1, &done)
    });
    let (rows, done) = (trace.clone(), fired.clone());
    ctx.on_register_write(CallbackId(2), move |_, reg, value| {
        rows.borrow_mut().push(json!([
            2,
            reg.get_id().0,
            reg.get_bit_size(),
            value.to_string()
        ]));
        callback_stop(hook, 2, &done)
    });
    let (rows, done) = (trace.clone(), fired.clone());
    ctx.on_memory_read(CallbackId(3), move |_, mem| {
        rows.borrow_mut()
            .push(json!([3, mem.address().to_string(), mem.bit_size()]));
        callback_stop(hook, 3, &done)
    });
    let (rows, done) = (trace.clone(), fired.clone());
    ctx.on_memory_write(CallbackId(4), move |_, mem, value| {
        rows.borrow_mut().push(json!([
            4,
            mem.address().to_string(),
            mem.bit_size(),
            value.to_string()
        ]));
        callback_stop(hook, 4, &done)
    });
    let (rows, done) = (trace.clone(), fired);
    ctx.on_symbolic_simplification(CallbackId(5), move |owner, root| {
        let root = root.ok_or("Missing form callback root.")?;
        rows.borrow_mut().push(json!([5, node(root)?]));
        callback_stop(hook, 5, &done)?;
        if hook == 7 && !done.replace(true) {
            let reg = owner.register("z")?;
            owner.write_register(&reg, &1u32.into(), false)?;
            owner.set_register_taint(&reg, true)?;
        }
        Ok(Some(root.clone()))
    });
}

fn execute(request: Request) -> Result<Value, String> {
    let program = &programs()?[request.program];
    let mut ctx = ArmContext::new();
    ctx.set_architecture(if program.arch == "aarch64" {
        Architecture::Aarch64
    } else {
        Architecture::Arm32
    });
    ctx.set_thumb(program.arch == "thumb");
    for (mode, enabled) in [
        (Mode::OnlyOnSymbolized, request.mode == 3),
        (Mode::OnlyOnTainted, request.mode == 4),
        (Mode::PcTrackingSymbolic, request.mode != 5),
        (Mode::AstOptimizations, request.mode == 6),
        (Mode::AlignedMemory, request.mode == 7),
    ] {
        ctx.set_mode(mode, enabled);
    }
    let names = registers(&program.arch);
    for name in &names {
        let reg = ctx.register(name)?;
        let value = if let Some(value) = program.registers.get(name) {
            value.parse::<BigUint>().map_err(|e| e.to_string())?
        } else {
            initial(name, request, &program.arch)?
        };
        ctx.write_register(&reg, &value, false)?;
    }
    let bytes = (0..160)
        .map(|i| ((i * 37 + request.seed * 17 + 128) & 255) as u8)
        .collect::<Vec<_>>();
    ctx.write_memory_area(0xff0, &bytes, false)?;
    let symbolized: &[&str] = if program.arch == "aarch64" {
        &["x1", "x11", "q1", "c", "z"]
    } else {
        &["r1", "r11", "c", "z"]
    };
    if !matches!(request.mode, 0 | 5) {
        for name in symbolized {
            let reg = ctx.register(name)?;
            ctx.symbolize_register(&reg, (*name).into())?;
        }
        ctx.symbolize_memory(&mut MemoryAccess::new(0x1000, 8)?, "memory".into())?;
    }
    if matches!(request.mode, 2 | 4 | 7) {
        for name in symbolized {
            let reg = ctx.register(name)?;
            ctx.set_register_taint(&reg, true)?;
        }
        ctx.set_memory_taint(&MemoryAccess::new(0x1000, 8)?, true)?;
    }
    let observations = Rc::new(RefCell::new(Vec::new()));
    let trace = Rc::new(RefCell::new(Vec::new()));
    let faults = Rc::new(RefCell::new(Vec::new()));
    callbacks(&mut ctx, request.hook, &trace);
    let result = if matches!(request.entry, 4 | 5) {
        let (rows, results) = (observations.clone(), faults.clone());
        ctx.on_register_read(CallbackId(100), move |owner, _| {
            owner.run(&programs()?[request.program], request, &rows, &results)
        });
        let reg = ctx.register(if program.arch == "aarch64" {
            "x20"
        } else {
            "r12"
        })?;
        ctx.read_register(&reg, true)
            .and_then(|_| ctx.remove_callback(CallbackKind::RegisterRead, CallbackId(100)))
    } else {
        ctx.run(program, request, &observations, &faults)
    };
    let mut registers = serde_json::Map::new();
    for name in names {
        let reg = ctx.register(&name)?;
        let expression = ctx
            .symbolic_register(&reg)?
            .map(|e| Ok::<_, String>(json!([e.id(), node(&e.root()?)?, e.is_tainted()])))
            .transpose()?;
        registers.insert(
            name,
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
        .read_memory_area(0xff0, 160, false)?
        .iter()
        .map(|value| format!("{value:02x}"))
        .collect::<String>();
    let mut tainted_memory = ctx.tainted_memory()?.iter().copied().collect::<Vec<_>>();
    tainted_memory.sort_unstable();
    let symbolic_memory = ctx
        .symbolic_registry()?
        .symbolic_memory()
        .into_iter()
        .map(|(address, e)| {
            Ok::<_, String>(json!([
                address.to_string(),
                e.id(),
                node(&e.root()?)?,
                e.is_tainted()
            ]))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(
        json!({"faults":*faults.borrow(), "error":result.err(), "instructions":*observations.borrow(), "callbacks":*trace.borrow(), "registers":registers, "paths":paths, "predicate":predicate, "thumb":ctx.is_thumb(), "memory":memory, "tainted_memory":tainted_memory, "symbolic_memory":symbolic_memory}),
    )
}

/// Observe a validated form `request`, returning exact JSON state or an invalid-input sentinel.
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
    fn source_derived_form_transport_preserves_state_and_invalid_input_contracts() {
        assert_eq!(scenario("null".into()).unwrap(), INVALID);
        let value: Value = serde_json::from_str(
            &scenario(r#"{"program":0,"seed":7,"mode":2,"entry":0,"hook":0}"#.into()).unwrap(),
        )
        .unwrap();
        assert!(value["error"].is_null());
        assert_eq!(value["registers"]["pc"][0], "16388");
        assert_eq!(value["registers"].as_object().unwrap().len(), 69);
        assert!(
            !value["instructions"][0]["expressions"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }
}
