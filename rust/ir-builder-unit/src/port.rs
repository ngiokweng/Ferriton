//! Whole-module IR-builder characterization through the binding-free ARM core.
#![forbid(unsafe_code)]

use ferriton_architecture_values_core::{Immediate, Register};
use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackContext, CallbackId, CallbackKind, ExecutionFault,
    InstructionHandle, IrBuilder,
};
use ferriton_ast_foundation_core::{
    AstContext, BasicBlock, EffectSet, EffectValue, ExpressionHandle, Instruction, MemoryAccess,
    NodeHandle, OperandType, OperandWrapper, print_node,
};
use ferriton_modes_core::Mode;
use ferriton_numeric_core::BinaryOp;
use num_bigint::BigUint;
use serde_json::{Value, json, value::RawValue};
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, HashMap},
    rc::Rc,
};

#[derive(Clone, Copy)]
struct Request {
    arch: usize,
    mode: usize,
    seed: usize,
    path: usize,
    entry: usize,
    hook: usize,
    shape: usize,
}
fn parse(text: &str) -> Option<Request> {
    let fields: BTreeMap<String, Box<RawValue>> = serde_json::from_str(text).ok()?;
    if fields.len() != 7 {
        return None;
    }
    let field = |name: &str, bound| {
        let n = usize::try_from(fields.get(name)?.get().parse::<i64>().ok()?).ok()?;
        (n < bound).then_some(n)
    };
    Some(Request {
        arch: field("arch", 3)?,
        mode: field("mode", 4)?,
        seed: field("seed", 3)?,
        path: field("path", 8)?,
        entry: field("entry", 3)?,
        hook: field("hook", 5)?,
        shape: field("shape", 3)?,
    })
}
macro_rules! owners {
    ($(fn $name:ident(&mut self $(, $arg:ident: $ty:ty)*) -> $ret:ty;)+) => {
        trait Owner { $(fn $name(&mut self $(,$arg:$ty)*) -> $ret;)+ }
        impl Owner for ArmContext { $(fn $name(&mut self $(,$arg:$ty)*) -> $ret { ArmContext::$name(self $(,$arg)*) })+ }
        impl Owner for CallbackContext<'_> { $(fn $name(&mut self $(,$arg:$ty)*) -> $ret { CallbackContext::$name(self $(,$arg)*) })+ }
    }
}
owners! {
    fn ir_builder(&mut self) -> Result<IrBuilder<'_>, String>;
    fn pre_ir_init(&mut self, inst:&InstructionHandle) -> Result<(),String>;
    fn post_ir_init(&mut self, inst:&InstructionHandle) -> Result<(),String>;
    fn build_semantics(&mut self, inst:&InstructionHandle) -> Result<ExecutionFault,String>;
    fn build_semantics_block(&mut self, block:&mut BasicBlock) -> Result<ExecutionFault,String>;
    fn processing(&mut self, inst:&InstructionHandle) -> Result<ExecutionFault,String>;
    fn disassemble(&mut self, inst:&mut Instruction) -> Result<(),String>;
    fn remove_engines(&mut self) -> ();
    fn read_register(&mut self, reg:&Register, callbacks:bool) -> Result<BigUint,String>;
    fn read_memory(&mut self, mem:&MemoryAccess, callbacks:bool) -> Result<BigUint,String>;
    fn symbolic_expressions(&mut self) -> Result<HashMap<u64,ExpressionHandle>,String>;
    fn create_register_expression(&mut self, inst:&InstructionHandle, node:&NodeHandle, reg:&Register, comment:String) -> Result<ExpressionHandle,String>;
    fn create_memory_expression(&mut self, inst:&InstructionHandle, node:&NodeHandle, mem:&MemoryAccess, comment:String) -> Result<ExpressionHandle,String>;
}
type Rows = Rc<RefCell<Vec<Value>>>;
struct Fixture {
    arg: Request,
    inst: InstructionHandle,
    regs: Vec<Register>,
    pc: Register,
    memory: MemoryAccess,
    source: NodeHandle,
    constant: NodeHandle,
    kept: RefCell<Vec<ExpressionHandle>>,
    outputs: Rows,
}
fn node(n: &NodeHandle) -> Result<Value, String> {
    Ok(json!([
        print_node(n)?,
        n.evaluate().to_string(),
        n.bitvector_size(),
        n.is_symbolized()
    ]))
}
fn effects<T: EffectValue>(
    set: &EffectSet<T>,
    key: impl Fn(&T) -> (String, u32),
) -> Result<Value, String> {
    set.groups()
        .flat_map(|g| g.members())
        .map(|e| {
            let (id, bits) = key(e.value());
            Ok(json!([id, bits, e.node().map(node).transpose()?]))
        })
        .collect()
}
fn snapshot(i: &Instruction) -> Result<Value, String> {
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
    let leas = i
        .operands()
        .iter()
        .filter(|o| o.kind() == OperandType::Memory)
        .map(|o| o.memory().lea().as_ref().map(node).transpose())
        .collect::<Result<Vec<_>, _>>()?;
    Ok(
        json!({"address":i.address().to_string(),"size":i.size(),"type":i.instruction_type(),"text":i.to_string(),"tainted":i.is_tainted(),"symbolized":i.is_symbolized(),"update_flags":i.is_update_flag(),"writeback":i.is_write_back(),"reads":effects(i.reads(),|r|(r.get_id().0.to_string(),r.get_bit_size()))?,"writes":effects(i.writes(),|r|(r.get_id().0.to_string(),r.get_bit_size()))?,"loads":effects(i.loads(),|m|(m.address().to_string(),m.bit_size()))?,"stores":effects(i.stores(),|m|(m.address().to_string(),m.bit_size()))?,"immediates":effects(i.immediates(),|v|(v.get_value().to_string(),v.get_bit_size()))?,"expressions":expressions,"taken":i.is_condition_taken(),"undefined":i.undefined_registers().map(|r|r.get_id().0).collect::<Vec<_>>(),"leas":leas}),
    )
}
fn capture(rows: &Rows, name: &str, action: impl FnOnce() -> Result<Value, String>) {
    let result = action().unwrap_or_else(|error| json!({"error":error}));
    rows.borrow_mut().push(json!([name, result]));
}
fn observer(error: String) -> String {
    if error.starts_with("Python callback: ") {
        "exception info is stored in python state".into()
    } else {
        error
    }
}
fn python(error: String) -> String {
    error
        .strip_prefix("Python callback: ")
        .unwrap_or(&error)
        .to_owned()
}
fn pre(owner: &mut impl Owner, f: &Fixture) -> Result<(), String> {
    if f.arg.entry == 1 {
        owner.ir_builder()?.pre_ir_init(&f.inst)
    } else {
        owner.pre_ir_init(&f.inst)
    }
    .map_err(observer)
}
fn post(owner: &mut impl Owner, f: &Fixture) -> Result<(), String> {
    if f.arg.entry == 1 {
        owner.ir_builder()?.post_ir_init(&f.inst)
    } else {
        owner.post_ir_init(&f.inst)
    }
    .map_err(observer)
}
fn custom(owner: &mut impl Owner, f: &Fixture) -> Result<Value, String> {
    let root = AstContext::binary(&f.source.context(), BinaryOp::Add, &f.source, &f.constant)?;
    let reg = owner
        .create_register_expression(&f.inst, &root, &f.regs[1], "custom register".into())
        .map_err(python)?;
    reg.set_tainted(f.arg.shape == 2);
    f.kept.borrow_mut().push(reg);
    let mem = owner
        .create_memory_expression(&f.inst, &root, &f.memory, "custom store".into())
        .map_err(python)?;
    mem.set_tainted(f.arg.shape == 2);
    f.kept.borrow_mut().push(mem);
    Ok(json!(root.evaluate().to_string()))
}
fn consume(owner: &mut impl Owner, f: &Fixture) -> Result<Value, String> {
    let code: u32 = match f.arg.arch {
        0 => 0x91000422,
        2 => 0x1c4a,
        _ => 0xe2812001,
    };
    let bytes = code.to_le_bytes();
    let inst = Rc::new(RefCell::new(Instruction::at(
        0x8000,
        &bytes[..if f.arg.arch == 2 { 2 } else { 4 }],
    )?));
    let fault = owner.processing(&inst).map_err(python)?;
    f.kept
        .borrow_mut()
        .extend_from_slice(inst.borrow().expressions());
    Ok(json!([
        fault as u32,
        owner.read_register(&f.regs[2], false)?.to_string(),
        snapshot(&inst.borrow())?
    ]))
}
fn builds(owner: &mut impl Owner, f: &Fixture) -> Result<(), String> {
    let (nop, branch): (u32, u32) = match f.arg.arch {
        0 => (0xd503201f, 0x14000002),
        2 => (0xbf00, 0xe000),
        _ => (0xe320f000, 0xea000000),
    };
    let codes = match f.arg.shape {
        0 => Vec::new(),
        1 => vec![nop, nop],
        _ => vec![branch, nop],
    };
    let width = if f.arg.arch == 2 { 2 } else { 4 };
    let mut block = BasicBlock::new();
    for (index, code) in codes.iter().enumerate() {
        let mut inst = Instruction::at(
            0xa000 + (index * width) as u64,
            &code.to_le_bytes()[..width],
        )?;
        owner.disassemble(&mut inst).map_err(python)?;
        block.add(&inst);
    }
    if f.arg.path == 4 {
        let mut inst = Instruction::default();
        inst.set_address(0xa000);
        if f.arg.shape == 1 {
            inst.set_opcode(&nop.to_le_bytes()[..width])?;
            owner.disassemble(&mut inst).map_err(python)?;
        }
        let inst = Rc::new(RefCell::new(inst));
        capture(&f.outputs, "build", || {
            let fault = if f.arg.entry == 1 {
                owner.ir_builder()?.build_semantics(&inst)
            } else {
                owner.build_semantics(&inst)
            }
            .map_err(observer)?;
            Ok(json!(fault as u32))
        });
        capture(&f.outputs, "built", || snapshot(&inst.borrow()));
        f.kept
            .borrow_mut()
            .extend_from_slice(inst.borrow().expressions());
    } else {
        capture(&f.outputs, "block", || {
            let fault = if f.arg.entry == 1 {
                owner.ir_builder()?.build_semantics_block(&mut block)
            } else {
                owner.build_semantics_block(&mut block)
            }
            .map_err(observer)?;
            Ok(json!(fault as u32))
        });
        capture(&f.outputs, "built", || {
            block.instructions().iter().map(snapshot).collect()
        });
        for inst in block.instructions() {
            f.kept.borrow_mut().extend_from_slice(inst.expressions());
        }
    }
    Ok(())
}
fn work(owner: &mut impl Owner, f: &Fixture) -> Result<(), String> {
    if matches!(f.arg.path, 4 | 5) {
        builds(owner, f)?;
    } else if f.arg.path == 7 {
        capture(&f.outputs, "consumer", || consume(owner, f));
    } else {
        if f.arg.path == 6 {
            owner.remove_engines();
        }
        if f.arg.path != 1 {
            capture(&f.outputs, "pre", || {
                pre(owner, f)?;
                Ok(Value::Null)
            });
            capture(&f.outputs, "after-pre", || snapshot(&f.inst.borrow()));
        }
        if f.arg.path == 3 {
            capture(&f.outputs, "pre-again", || {
                pre(owner, f)?;
                Ok(Value::Null)
            });
        }
        if matches!(f.arg.path, 1..=3) {
            capture(&f.outputs, "custom", || custom(owner, f));
        }
        if f.arg.path != 0 {
            capture(&f.outputs, "post", || {
                post(owner, f)?;
                Ok(Value::Null)
            });
            capture(&f.outputs, "after-post", || snapshot(&f.inst.borrow()));
        }
        if f.arg.path == 3 {
            capture(&f.outputs, "post-again", || {
                post(owner, f)?;
                Ok(Value::Null)
            });
        }
        if f.arg.path == 2 {
            capture(&f.outputs, "consumer", || consume(owner, f));
        }
    }
    capture(&f.outputs, "instruction", || snapshot(&f.inst.borrow()));
    capture(&f.outputs, "physical", || {
        let mut values = f
            .regs
            .iter()
            .map(|r| owner.read_register(r, false).map(|v| v.to_string()))
            .collect::<Result<Vec<_>, _>>()?;
        values.push(owner.read_register(&f.pc, false)?.to_string());
        values.push(owner.read_memory(&f.memory, false)?.to_string());
        Ok(json!(values))
    });
    capture(&f.outputs, "registry", || {
        let mut ids = owner
            .symbolic_expressions()?
            .into_keys()
            .collect::<Vec<_>>();
        ids.sort_unstable();
        Ok(json!(ids))
    });
    Ok(())
}

/// Execute a validated module `request`, returning exact native-shaped JSON observations.
/// Invalid inputs return the native sentinel; internal characterization failures return errors.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(arg) = parse(&request) else {
        return Ok("\"invalid request\"".into());
    };
    let mut ctx = ArmContext::new();
    ctx.set_architecture(if arg.arch == 0 {
        Architecture::Aarch64
    } else {
        Architecture::Arm32
    });
    ctx.set_thumb(arg.arch == 2);
    let size = if arg.arch == 0 { 8 } else { 4 };
    let regs = (0..4)
        .map(|i| ctx.register(&format!("{}{i}", if arg.arch == 0 { "x" } else { "r" })))
        .collect::<Result<Vec<_>, _>>()?;
    let value = if arg.seed < 2 {
        37
    } else if arg.arch == 0 {
        u64::MAX
    } else {
        u64::from(u32::MAX)
    };
    ctx.write_register(&regs[0], &value.into(), false)?;
    ctx.write_register(&regs[3], &0x1000u32.into(), false)?;
    let pc = ctx.register("pc")?;
    ctx.write_register(&pc, &0x4000u32.into(), false)?;
    let _variable = if arg.seed != 0 {
        Some(ctx.symbolize_register(&regs[0], "input".into())?)
    } else {
        None
    };
    let ast = ctx.ast_context();
    let source = ctx.register_ast(&regs[0])?;
    let constant = AstContext::bitvector(&ast, 5u32.into(), size * 8)?;
    let mut inst = Instruction::at(
        if arg.shape == 1 { 0x5000 } else { 0 },
        &vec![0; if arg.arch == 2 { 2 } else { 4 }],
    )?;
    let memory = MemoryAccess::new(0x1000, size)?;
    inst.reads_mut().insert(&regs[0], Some(&source));
    inst.writes_mut().insert(&regs[0], Some(&constant));
    inst.immediates_mut()
        .insert(&Immediate::new(5, size)?, Some(&constant));
    inst.loads_mut().insert(&memory, Some(&source));
    inst.stores_mut()
        .insert(&MemoryAccess::new(0x1080, size)?, Some(&constant));
    inst.set_undefined_register(&regs[0]);
    for (index, root) in [Some(&constant), Some(&source), None]
        .into_iter()
        .enumerate()
    {
        let mut mem = MemoryAccess::new(0x1000 + (index as u64) * 16, size)?;
        mem.set_lea(root);
        inst.operands_mut().push(OperandWrapper::from_memory(&mem));
    }
    if arg.shape == 2 {
        inst.reads_mut().insert(&Register::default(), None);
    }
    inst.set_condition_taken(true);
    inst.set_taint(arg.shape == 1);
    let inst = Rc::new(RefCell::new(inst));
    let old = ctx.create_volatile_expression(&inst, Some(&constant), "old".into())?;
    old.set_tainted(arg.shape == 2);
    ctx.set_mode(Mode::OnlyOnSymbolized, matches!(arg.mode, 1 | 3));
    ctx.set_mode(Mode::OnlyOnTainted, matches!(arg.mode, 2 | 3));
    let outputs = Rc::new(RefCell::new(Vec::new()));
    let events: Rows = Rc::new(RefCell::new(Vec::new()));
    let fixture = Rc::new(Fixture {
        arg,
        inst: inst.clone(),
        regs,
        pc: pc.clone(),
        memory,
        source,
        constant,
        kept: RefCell::new(vec![old]),
        outputs: outputs.clone(),
    });
    let fired = Rc::new(Cell::new(false));
    if arg.hook != 0 {
        let (read_events, read_fired, read_inst, read_pc) =
            (events.clone(), fired.clone(), inst.clone(), pc.clone());
        ctx.on_register_read(CallbackId(1), move |owner, reg| {
            read_events.borrow_mut().push(json!([
                "read",
                reg.get_id().0,
                read_inst.borrow().expressions().len(),
                read_inst.borrow().address().to_string()
            ]));
            if reg.get_id() == read_pc.get_id() && !read_fired.replace(true) {
                if arg.hook == 1 {
                    owner.write_register(reg, &0x6000u32.into(), false)?;
                }
                if arg.hook == 2 {
                    return Err("Python callback: builder-pc-stop".into());
                }
            }
            Ok(())
        });
        let (events, fired) = (events.clone(), fired.clone());
        ctx.on_symbolic_simplification(CallbackId(2), move |owner, root| {
            let root = root.ok_or("null fixture root")?;
            let mut event = vec![json!("simplify")];
            event.extend(node(root)?.as_array().ok_or("invalid node row")?.clone());
            events.borrow_mut().push(json!(event));
            if !fired.get() && matches!(arg.hook, 3 | 4) {
                fired.set(true);
                if arg.hook == 4 {
                    return Err("Python callback: builder-simplify-stop".into());
                }
                let mut nested = Instruction::default();
                nested.set_address(0x9000);
                let nested = Rc::new(RefCell::new(nested));
                owner.ir_builder()?.pre_ir_init(&nested).map_err(observer)?;
                owner
                    .ir_builder()?
                    .post_ir_init(&nested)
                    .map_err(observer)?;
                events.borrow_mut().push(json!([
                    "nested",
                    nested.borrow().address().to_string(),
                    nested.borrow().expressions().len()
                ]));
            }
            Ok(Some(root.clone()))
        });
    }
    if arg.entry == 2 {
        let (fixture, events) = (fixture.clone(), events.clone());
        let entered = Cell::new(false);
        ctx.on_symbolic_simplification(CallbackId(3), move |owner, root| {
            if !entered.replace(true) {
                events.borrow_mut().push(json!(["enter"]));
                work(owner, &fixture)?;
                events.borrow_mut().push(json!(["leave"]));
            }
            Ok(root.cloned())
        });
        let trigger = AstContext::bitvector(&ast, 1u32.into(), 8)?;
        capture(&outputs, "trigger", || {
            ctx.process_ast_callbacks(CallbackKind::SymbolicSimplification, Some(&trigger))
                .map_err(observer)?;
            Ok(Value::Null)
        });
    } else {
        work(&mut ctx, &fixture)?;
    }
    Ok(json!({"outputs":*outputs.borrow(),"events":*events.borrow()}).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn custom_results_feed_all_arm_consumers() {
        for arch in 0..3 {
            let result = scenario(
                json!({"arch":arch,"mode":0,"seed":0,"path":2,"entry":1,"hook":0,"shape":0})
                    .to_string(),
            )
            .unwrap();
            let result: Value = serde_json::from_str(&result).unwrap();
            let rows = result["outputs"].as_array().unwrap();
            assert!(
                rows.iter()
                    .any(|r| r[0] == "consumer" && r[1][0] == 0 && r[1][1] == "43")
            );
        }
    }
    #[test]
    fn invalid_requests_preserve_the_integer_domain() {
        for text in [
            "null",
            "{}",
            r#"{"arch":true,"mode":0,"seed":0,"path":0,"entry":0,"hook":0,"shape":0}"#,
        ] {
            assert_eq!(scenario(text.into()).unwrap(), "\"invalid request\"");
        }
    }
}
