//! Native reusable-session characterization through the binding-free Context API.
#![forbid(unsafe_code)]
use ferriton_architecture_values_core::{Register, RegisterId};
use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackContext, CallbackId, ExecutionFault, InstructionHandle,
};
use ferriton_ast_foundation_core::{
    AstContext, BasicBlock, ContextHandle, ExpressionHandle, Instruction, MemoryAccess, NodeHandle,
    VariableHandle, print_node,
};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;
use serde_json::{Value, json, value::RawValue};
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    rc::Rc,
};

#[derive(Clone)]
struct Request {
    arch: usize,
    action: usize,
    representation: u32,
    seed: usize,
    entry: usize,
    mode: usize,
}
fn parse(request: &str) -> Option<Request> {
    let fields: BTreeMap<String, Box<RawValue>> = serde_json::from_str(request).ok()?;
    if fields.len() != 6 {
        return None;
    }
    let int = |key: &str, bound| {
        let value = usize::try_from(fields.get(key)?.get().parse::<i64>().ok()?).ok()?;
        (value < bound).then_some(value)
    };
    Some(Request {
        arch: int("arch", 4)?,
        action: int("action", 6)?,
        representation: int("representation", 4)? as u32,
        seed: int("seed", 3)?,
        entry: int("entry", 2)?,
        mode: int("mode", 3)?,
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
    fn is_architecture_valid(&mut self) -> bool;
    fn architecture(&mut self) -> Option<Architecture>;
    fn is_thumb(&mut self) -> bool;
    fn ast_context(&mut self) -> ContextHandle;
    fn ast_representation_mode(&mut self) -> u32;
    fn set_ast_representation_mode(&mut self, mode:u32) -> Result<(),String>;
    fn is_mode_enabled(&mut self, mode:Mode) -> bool;
    fn remove_engines(&mut self) -> ();
    fn init_engines(&mut self) -> Result<(),String>;
    fn reset(&mut self) -> ();
    fn clear_architecture(&mut self) -> Result<(),String>;
    fn register(&mut self, name:&str) -> Result<Register,String>;
    fn read_register(&mut self, reg:&Register, callbacks:bool) -> Result<BigUint,String>;
    fn write_register(&mut self, reg:&Register, value:&BigUint, callbacks:bool) -> Result<(),String>;
    fn read_byte(&mut self, address:u64, callbacks:bool) -> Result<u8,String>;
    fn write_byte(&mut self, address:u64, value:u8, callbacks:bool) -> Result<(),String>;
    fn read_memory_area(&mut self, address:u64, size:usize, callbacks:bool) -> Result<Vec<u8>,String>;
    fn write_memory_area(&mut self, address:u64, bytes:&[u8], callbacks:bool) -> Result<(),String>;
    fn is_memory_defined(&mut self, memory:&MemoryAccess) -> Result<bool,String>;
    fn is_register_tainted(&mut self, reg:&Register) -> Result<bool,String>;
    fn symbolic_registers(&mut self) -> Result<BTreeMap<RegisterId,ExpressionHandle>,String>;
    fn symbolic_memory(&mut self) -> Result<BTreeMap<u64,ExpressionHandle>,String>;
    fn symbolic_expressions(&mut self) -> Result<HashMap<u64,ExpressionHandle>,String>;
    fn symbolic_variables(&mut self) -> Result<BTreeMap<usize,VariableHandle>,String>;
    fn path_constraint_count(&mut self) -> Result<usize,String>;
    fn build_semantics_block(&mut self, block:&mut BasicBlock) -> Result<ExecutionFault,String>;
    fn new_expression(&mut self, root:Option<&NodeHandle>, comment:String) -> Result<ExpressionHandle,String>;
    fn lift_to_python(&mut self, expression:Option<&ExpressionHandle>, comments:bool) -> Result<String,String>;
    fn new_symbolic_variable(&mut self, bits:u32, alias:String) -> Result<VariableHandle,String>;
    fn set_concrete_variable_value(&mut self, variable:&VariableHandle, value:BigUint) -> Result<(),String>;
    fn symbolize_register(&mut self, reg:&Register, alias:String) -> Result<VariableHandle,String>;
    fn processing(&mut self, instruction:&InstructionHandle) -> Result<ExecutionFault,String>;
    fn symbolic_register(&mut self, reg:&Register) -> Result<Option<ExpressionHandle>,String>;
}
fn node(root: &NodeHandle) -> Result<Value, String> {
    Ok(json!([
        print_node(root)?,
        root.evaluate().to_string(),
        root.bitvector_size(),
        root.is_symbolized()
    ]))
}
fn capture(out: &mut Vec<Value>, name: &str, operation: impl FnOnce() -> Result<Value, String>) {
    out.push(json!([
        name,
        operation().unwrap_or_else(|error| json!({"error":error}))
    ]));
}
fn unit(value: Result<(), String>) -> Result<Value, String> {
    value.map(|()| Value::Null)
}
struct Fixture {
    arg: Request,
    width: u32,
    source: Option<Register>,
    result: Option<Register>,
    root: Option<NodeHandle>,
    expression: Option<ExpressionHandle>,
    code: Vec<u8>,
    variables: Vec<VariableHandle>,
    nodes: Vec<NodeHandle>,
    instructions: Vec<InstructionHandle>,
}
impl Fixture {
    fn snapshot(&self, owner: &mut impl Owner, label: &str, out: &mut Vec<Value>) {
        capture(out, &format!("{label}:summary"), || {
            Ok(json!([
                owner.is_architecture_valid(),
                owner.architecture().map_or(0, |a| a as u32),
                owner.is_thumb(),
                owner.ast_representation_mode(),
                owner.is_mode_enabled(Mode::PcTrackingSymbolic),
                owner.is_mode_enabled(Mode::AlignedMemory),
                owner.is_mode_enabled(Mode::MemoryArray)
            ]))
        });
        if let (Some(source), Some(result), Some(root), Some(expr)) =
            (&self.source, &self.result, &self.root, &self.expression)
        {
            capture(out, &format!("{label}:physical"), || {
                Ok(json!([
                    owner.read_register(source, false)?.to_string(),
                    owner.read_register(result, false)?.to_string(),
                    owner.read_byte(0x1000, false)?,
                    owner.read_memory_area(0x1000, 3, false)?,
                    owner.is_memory_defined(&MemoryAccess::new(0x1000, 1)?)?,
                    owner.register(&source.get_name())?.get_id().0
                ]))
            });
            capture(out, &format!("{label}:taint"), || {
                Ok(json!(owner.is_register_tainted(source)?))
            });
            capture(out, &format!("{label}:symbolic"), || {
                Ok(json!([
                    owner.symbolic_registers()?.len(),
                    owner.symbolic_memory()?.len(),
                    owner.symbolic_expressions()?.len(),
                    owner.symbolic_variables()?.len(),
                    owner.path_constraint_count()?
                ]))
            });
            capture(out, &format!("{label}:retained"), || {
                Ok(json!([node(root)?, node(&expr.root()?)?]))
            });
        }
        capture(out, &format!("{label}:build"), || {
            Ok(json!(
                owner.build_semantics_block(&mut BasicBlock::new())? as u32
            ))
        });
        capture(out, &format!("{label}:new-expression"), || {
            let root = AstContext::bitvector(&owner.ast_context(), 7u32.into(), 8)?;
            Ok(json!(
                owner.new_expression(Some(&root), "probe".into())?.id()
            ))
        });
        if let Some(expr) = &self.expression {
            capture(out, &format!("{label}:lift"), || {
                Ok(json!(owner.lift_to_python(Some(expr), false)?))
            });
        }
    }
    fn fresh(&mut self, owner: &mut impl Owner) -> Result<Value, String> {
        let var = owner.new_symbolic_variable(
            if self.arg.seed == 2 { 8 } else { self.width },
            "fresh".into(),
        )?;
        self.variables.push(var.clone());
        let root = AstContext::variable(&owner.ast_context(), var.clone())?;
        self.nodes.push(root.clone());
        owner.set_concrete_variable_value(&var, 9u32.into())?;
        Ok(json!([
            var.borrow().get_id(),
            node(&root)?,
            node(self.root.as_ref().ok_or("Missing retained root")?)?
        ]))
    }
    fn execute(&mut self, owner: &mut impl Owner) -> Result<Value, String> {
        let source = self.source.as_ref().ok_or("Missing source register")?;
        let result = self.result.as_ref().ok_or("Missing result register")?;
        let current = owner.register(&source.get_name())?;
        let var = owner.symbolize_register(&current, "second_input".into())?;
        self.variables.push(var.clone());
        let instruction = Rc::new(RefCell::new(Instruction::at(0x5000, &self.code)?));
        let fault = owner.processing(&instruction)?;
        self.instructions.push(instruction);
        let register = owner.register(&result.get_name())?;
        let expr = owner
            .symbolic_register(&register)?
            .ok_or("Missing result expression")?;
        Ok(json!([
            fault as u32,
            owner.read_register(result, false)?.to_string(),
            node(&expr.root()?)?,
            var.borrow().get_id()
        ]))
    }
    fn actions(&mut self, owner: &mut impl Owner, out: &mut Vec<Value>) {
        let action = self.arg.action;
        if action == 1 {
            capture(out, "init-live", || unit(owner.init_engines()));
        } else if action == 5 {
            owner.reset();
            capture(out, "reset", || Ok(Value::Null));
        } else {
            owner.remove_engines();
            capture(out, "remove", || Ok(Value::Null));
            if action == 2 {
                owner.remove_engines();
                capture(out, "remove-again", || Ok(Value::Null));
            }
            self.snapshot(owner, "removed", out);
            if let Some(source) = &self.source {
                capture(out, "write-register", || {
                    unit(owner.write_register(source, &13u32.into(), false))
                });
                capture(out, "write-byte", || {
                    unit(owner.write_byte(0x1000, 17, false))
                });
                capture(out, "write-area", || {
                    unit(owner.write_memory_area(0x1000, &[21, 22, 23], false))
                });
                capture(out, "empty-area", || {
                    unit(owner.write_memory_area(0x1000, &[], false))
                });
                if action == 3 {
                    capture(out, "clear", || unit(owner.clear_architecture()));
                }
            }
            capture(out, "detached-mode", || {
                unit(owner.set_ast_representation_mode((self.arg.representation + 1) % 3))
            });
            self.snapshot(owner, "written", out);
            if action == 4 {
                owner.reset();
                capture(out, "reset-detached", || Ok(Value::Null));
            } else {
                capture(out, "init", || unit(owner.init_engines()));
            }
        }
        self.snapshot(owner, "restarted", out);
        if self.source.is_some() {
            capture(out, "fresh", || self.fresh(owner));
            capture(out, "execute", || self.execute(owner));
        }
        self.snapshot(owner, "after", out);
    }
}
/// Execute a recorded lifecycle request; return its native observations or transport error.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(arg) = parse(&request) else {
        return Ok("\"invalid request\"".into());
    };
    let mut ctx = ArmContext::new();
    if arg.arch != 0 {
        ctx.set_architecture(if arg.arch == 1 {
            Architecture::Aarch64
        } else {
            Architecture::Arm32
        });
    }
    ctx.set_thumb(arg.arch == 3);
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
    let mut outputs = Vec::new();
    capture(&mut outputs, "set-mode", || {
        unit(ctx.set_ast_representation_mode(arg.representation))
    });
    let width = if arg.arch == 1 { 64 } else { 32 };
    let value = match arg.seed {
        0 => BigUint::from(0u32),
        1 => 37u32.into(),
        _ => (BigUint::from(1u32) << width) - BigUint::from(1u32),
    };
    let code = match arg.arch {
        1 => 0x91001401u32.to_le_bytes().to_vec(),
        2 => 0xe2801005u32.to_le_bytes().to_vec(),
        _ => 0x1d41u16.to_le_bytes().to_vec(),
    };
    let mut fixture = Fixture {
        arg: arg.clone(),
        width,
        source: None,
        result: None,
        root: None,
        expression: None,
        code,
        variables: vec![],
        nodes: vec![],
        instructions: vec![],
    };
    if arg.arch != 0 {
        let source = ctx.register(if arg.arch == 1 { "x0" } else { "r0" })?;
        let result = ctx.register(if arg.arch == 1 { "x1" } else { "r1" })?;
        ctx.write_register(&source, &value, false)?;
        ctx.write_byte(0x1000, 5, false)?;
        let var = ctx.symbolize_register(&source, "old_input".into())?;
        fixture.root = Some(AstContext::variable(&ctx.ast_context(), var.clone())?);
        fixture.variables.push(var);
        let inst = Rc::new(RefCell::new(Instruction::at(0x4000, &fixture.code)?));
        ctx.processing(&inst)?;
        fixture.expression = ctx.symbolic_register(&result)?;
        fixture.instructions.push(inst);
        fixture.source = Some(source);
        fixture.result = Some(result);
    }
    fixture.snapshot(&mut ctx, "before", &mut outputs);
    let events = Rc::new(RefCell::new(Vec::<Value>::new()));
    if arg.entry != 0 && fixture.source.is_some() && !matches!(arg.action, 4 | 5) {
        let source = fixture.source.clone().ok_or("Missing callback source")?;
        let saved = Rc::new(RefCell::new((fixture, outputs)));
        let hook_saved = saved.clone();
        let hook_events = events.clone();
        ctx.on_register_read(CallbackId(901), move |owner, reg| {
            hook_events
                .borrow_mut()
                .push(json!(["enter", reg.get_id().0]));
            let mut saved = hook_saved.borrow_mut();
            let (fixture, out) = &mut *saved;
            fixture.actions(owner, out);
            hook_events
                .borrow_mut()
                .push(json!(["leave", reg.get_id().0]));
            Ok(())
        });
        let trigger = ctx
            .read_register(&source, true)
            .map(|v| json!(v.to_string()));
        capture(&mut saved.borrow_mut().1, "trigger", || trigger);
        return Ok(format!(
            "{{\"outputs\":{},\"events\":{}}}",
            json!(saved.borrow().1),
            json!(*events.borrow())
        ));
    }
    fixture.actions(&mut ctx, &mut outputs);
    Ok(format!(
        "{{\"outputs\":{},\"events\":{}}}",
        json!(outputs),
        json!(*events.borrow())
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transport_rejects_wrong_types_and_out_of_domain_modes() {
        for input in [
            "null",
            "{}",
            r#"{"arch":true,"action":0,"representation":0,"seed":0,"entry":0,"mode":0}"#,
        ] {
            assert_eq!(scenario(input.into()).unwrap(), "\"invalid request\"");
        }
    }
    #[test]
    fn lifecycle_fixture_exposes_partial_writes_and_restarts() {
        let output = scenario(
            r#"{"arch":1,"action":0,"representation":0,"seed":1,"entry":0,"mode":0}"#.into(),
        )
        .unwrap();
        let result: Value = serde_json::from_str(&output).unwrap();
        assert!(
            result["outputs"]
                .as_array()
                .unwrap()
                .iter()
                .any(|row| row[0] == "written:physical"
                    && row[1][0] == "13"
                    && row[1][3] == json!([21, 22, 23]))
        );
        assert!(output.contains("Symbolic engine is undefined"));
    }
}
