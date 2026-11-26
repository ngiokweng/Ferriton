//! Native architecture inspection and executable NOP characterization transport.
#![forbid(unsafe_code)]
use ferriton_architecture_values_core::{Endianness, Register, RegisterId};
use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackContext, CallbackId, ExecutionFault, InstructionHandle,
};
use ferriton_ast_foundation_core::Instruction;
use num_bigint::BigUint;
use serde_json::{Value, json, value::RawValue};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
struct Request {
    arch: usize,
    kind: usize,
    id: u32,
    entry: usize,
}
fn parse(request: &str) -> Option<Request> {
    let fields: BTreeMap<String, Box<RawValue>> = serde_json::from_str(request).ok()?;
    if fields.len() != 4 {
        return None;
    }
    let integer = |key: &str, bound| {
        let number = usize::try_from(fields.get(key)?.get().parse::<i64>().ok()?).ok()?;
        (number < bound).then_some(number)
    };
    Some(Request {
        arch: integer("arch", 4)?,
        kind: integer("kind", 4)?,
        id: integer("id", 2001)? as u32,
        entry: integer("entry", 2)?,
    })
}
macro_rules! owners {
    ($(fn $name:ident(&mut self $(, $arg:ident: $ty:ty)*) -> $ret:ty;)+) => {
        trait Owner { $(fn $name(&mut self $(, $arg:$ty)*) -> $ret;)+ }
        impl Owner for ArmContext { $(fn $name(&mut self $(, $arg:$ty)*) -> $ret { ArmContext::$name(self $(,$arg)*) })+ }
        impl Owner for CallbackContext<'_> { $(fn $name(&mut self $(, $arg:$ty)*) -> $ret { CallbackContext::$name(self $(,$arg)*) })+ }
    }
}
owners! {
    fn is_architecture_valid(&mut self) -> bool;
    fn architecture(&mut self) -> Option<Architecture>;
    fn gpr_bit_size(&mut self) -> Result<u32,String>;
    fn gpr_size(&mut self) -> u32;
    fn register_count(&mut self) -> usize;
    fn is_thumb(&mut self) -> bool;
    fn set_thumb(&mut self, thumb: bool) -> ();
    fn endianness(&mut self) -> Result<Endianness,String>;
    fn all_registers(&mut self) -> Result<Vec<Register>,String>;
    fn parent_registers(&mut self) -> Result<Vec<Register>,String>;
    fn nop_instruction(&mut self) -> Result<Instruction,String>;
    fn register_by_id(&mut self, id: RegisterId) -> Result<Register,String>;
    fn parent_register_by_id(&mut self, id: RegisterId) -> Result<Register,String>;
    fn parent_register(&mut self, reg: &Register) -> Result<Register,String>;
    fn is_flag_id(&mut self, id: RegisterId) -> bool;
    fn is_register_id(&mut self, id: RegisterId) -> bool;
    fn is_register_valid_id(&mut self, id: RegisterId) -> bool;
    fn is_flag(&mut self, reg: &Register) -> bool;
    fn is_register(&mut self, reg: &Register) -> bool;
    fn is_register_valid(&mut self, reg: &Register) -> bool;
    fn register(&mut self, name: &str) -> Result<Register,String>;
    fn write_register(&mut self, reg: &Register, value: &BigUint, callbacks: bool) -> Result<(),String>;
    fn read_register(&mut self, reg: &Register, callbacks: bool) -> Result<BigUint,String>;
    fn processing(&mut self, instruction: &InstructionHandle) -> Result<ExecutionFault,String>;
    fn set_architecture(&mut self, architecture: Architecture) -> ();
}
fn reg(value: &Register) -> Value {
    json!([
        value.get_id().0,
        value.get_name(),
        value.get_parent().0,
        value.get_bit_size(),
        value.get_size(),
        value.get_high(),
        value.get_low(),
        u32::from(value.is_mutable())
    ])
}
fn instruction(value: &Instruction) -> Value {
    let code: String = value.opcode_buffer()[..value.size() as usize]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    json!([
        code,
        value.address(),
        value.size(),
        value.instruction_type(),
        if value.disassembly().is_empty() {
            Value::Null
        } else {
            json!(value.disassembly())
        },
        value.is_thumb(),
        value.condition(),
        value.is_branch(),
        value.is_control_flow(),
        value.expressions().len()
    ])
}
fn capture(out: &mut Vec<Value>, name: &str, operation: impl FnOnce() -> Result<Value, String>) {
    let result = operation().unwrap_or_else(|error| json!({"error":error}));
    out.push(json!([name, result]));
}
fn queries(owner: &mut impl Owner, arg: &Request, out: &mut Vec<Value>) -> Result<(), String> {
    if arg.kind == 0 {
        capture(out, "summary", || {
            Ok(json!([
                owner.is_architecture_valid(),
                owner.architecture().map_or(0, |a| a as u32),
                owner.gpr_bit_size()?,
                owner.gpr_size(),
                owner.register_count(),
                owner.is_thumb()
            ]))
        });
        capture(out, "endian", || {
            Ok(json!(match owner.endianness()? {
                Endianness::Little => 0,
                Endianness::Big => 1,
            }))
        });
        capture(out, "all", || {
            Ok(json!(
                owner.all_registers()?.iter().map(reg).collect::<Vec<_>>()
            ))
        });
        capture(out, "parents", || {
            Ok(json!(
                owner
                    .parent_registers()?
                    .iter()
                    .map(reg)
                    .collect::<Vec<_>>()
            ))
        });
        capture(out, "nop", || Ok(instruction(&owner.nop_instruction()?)));
    } else if arg.kind == 1 {
        let id = RegisterId(arg.id);
        let value = Register::new(id, "forged".into(), RegisterId(arg.id ^ 1), 7, 0, true)?;
        capture(out, "classify", || {
            Ok(json!([
                u32::from(owner.is_flag_id(id)),
                u32::from(owner.is_register_id(id)),
                u32::from(owner.is_register_valid_id(id)),
                u32::from(owner.is_flag(&value)),
                u32::from(owner.is_register(&value)),
                u32::from(owner.is_register_valid(&value))
            ]))
        });
        capture(out, "register", || Ok(reg(&owner.register_by_id(id)?)));
        capture(out, "parent", || Ok(reg(&owner.parent_register_by_id(id)?)));
        capture(out, "parent_value", || {
            Ok(reg(&owner.parent_register(&value)?))
        });
    } else {
        capture(out, "raw", || Ok(instruction(&owner.nop_instruction()?)));
        if arg.arch == 0 {
            return Ok(());
        }
        let name = if owner.architecture() == Some(Architecture::Aarch64) {
            "x0"
        } else {
            "r0"
        };
        let register = owner.register(name)?;
        let value = match arg.id % 4 {
            0 => BigUint::from(0u32),
            1 => BigUint::from(1u32),
            2 => BigUint::from(37u32),
            _ => (BigUint::from(1u32) << owner.gpr_bit_size()?) - BigUint::from(1u32),
        };
        owner.write_register(&register, &value, false)?;
        let mut patch = owner.nop_instruction()?;
        patch.set_address(0x1000);
        let patch = Rc::new(RefCell::new(patch));
        capture(out, "execute", || {
            Ok(json!(owner.processing(&patch)? as u32))
        });
        capture(out, "decoded", || Ok(instruction(&patch.borrow())));
        capture(out, "state", || {
            let pc = owner.register("pc")?;
            Ok(json!([
                owner.read_register(&register, false)?.to_string(),
                owner.read_register(&pc, false)?.to_string(),
                owner.is_thumb()
            ]))
        });
        if arg.kind == 3 && arg.entry == 0 {
            let thumb = owner.is_thumb();
            owner.set_thumb(!thumb);
            capture(out, "toggle", || Ok(instruction(&owner.nop_instruction()?)));
            owner.set_architecture(if arg.arch == 1 {
                Architecture::Arm32
            } else {
                Architecture::Aarch64
            });
            capture(out, "switched", || {
                Ok(json!([
                    owner.architecture().map_or(0, |a| a as u32),
                    owner.gpr_bit_size()?,
                    owner.gpr_size(),
                    owner.register_count(),
                    instruction(&owner.nop_instruction()?)
                ]))
            });
        }
    }
    Ok(())
}
/// Return native-equivalent metadata, errors and NOP results for a bounded JSON request.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(arg) = parse(&request) else {
        return Ok("\"invalid request\"".into());
    };
    let mut context = ArmContext::new();
    if arg.arch > 0 {
        context.set_architecture(if arg.arch == 1 {
            Architecture::Aarch64
        } else {
            Architecture::Arm32
        });
    }
    context.set_thumb(arg.arch == 3);
    let out = Rc::new(RefCell::new(Vec::new()));
    let events = Rc::new(RefCell::new(Vec::new()));
    if arg.entry > 0 && arg.arch > 0 {
        let shared_out = out.clone();
        let shared_events = events.clone();
        context.on_memory_read(CallbackId(1), move |owner, memory| {
            shared_events
                .borrow_mut()
                .push(json!([memory.address(), memory.size()]));
            queries(owner, &arg, &mut shared_out.borrow_mut())
        });
        let mut trigger = Vec::new();
        capture(&mut trigger, "trigger", || {
            Ok(json!(context.read_byte(0x1234, true)?.to_string()))
        });
        out.borrow_mut().extend(trigger);
    } else {
        queries(&mut context, &arg, &mut out.borrow_mut())?;
    }
    Ok(format!(
        "{{\"outputs\":{},\"events\":{}}}",
        json!(*out.borrow()),
        json!(*events.borrow())
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn integer_transport_rejects_floats_and_accepts_negative_zero() {
        assert!(parse(r#"{"arch":0.0,"kind":0,"id":0,"entry":0}"#).is_none());
        assert_eq!(
            parse(r#"{"arch":2,"arch":-0,"kind":0,"id":0,"entry":0}"#).map(|r| r.arch),
            Some(0)
        );
    }
    #[test]
    fn unconfigured_queries_keep_distinct_native_guards() {
        let output = scenario(r#"{"arch":0,"kind":0,"id":0,"entry":0}"#.into()).unwrap();
        assert!(output.contains("[false,0,0,0,0,false]"));
        assert!(
            output.contains("Architecture::getNopInstruction(): You must define an architecture.")
        );
        assert!(output.contains("Context::checkArchitecture(): You must define an architecture."));
    }
}
