//! Native sparse memory characterization using the binding-free Context API.
#![forbid(unsafe_code)]

use ferriton_architecture_values_core::Register;
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackContext, CallbackId};
use ferriton_ast_foundation_core::{ExpressionHandle, MemoryAccess, NodeHandle, print_node};
use ferriton_modes_core::Mode;
use serde_json::{Value, json, value::RawValue};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

struct Request {
    arch: usize,
    base: usize,
    length: usize,
    state: usize,
    entry: usize,
    hook: usize,
}
fn parse(text: &str) -> Option<Request> {
    let fields: BTreeMap<String, Box<RawValue>> = serde_json::from_str(text).ok()?;
    if fields.len() != 6 {
        return None;
    }
    let number = |name: &str, bound| {
        let value = usize::try_from(fields.get(name)?.get().parse::<i64>().ok()?).ok()?;
        (value < bound).then_some(value)
    };
    Some(Request {
        arch: number("arch", 4)?,
        base: number("base", 3)?,
        length: number("length", 7)?,
        state: number("state", 5)?,
        entry: number("entry", 2)?,
        hook: number("hook", 3)?,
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
    fn is_memory_area_defined(&mut self, address:u64, size:usize) -> Result<bool,String>;
    fn clear_memory_area(&mut self, address:u64, size:usize) -> Result<(),String>;
    fn read_memory_area(&mut self, address:u64, size:usize, callbacks:bool) -> Result<Vec<u8>,String>;
    fn write_memory_area(&mut self, address:u64, bytes:&[u8], callbacks:bool) -> Result<(),String>;
    fn symbolic_memory(&mut self) -> Result<BTreeMap<u64,ExpressionHandle>,String>;
    fn is_memory_tainted(&mut self, memory:&MemoryAccess) -> Result<bool,String>;
    fn is_memory_exclusive(&mut self, memory:&MemoryAccess) -> Result<bool,String>;
}
trait Snapshot: Owner {
    fn memory_snapshot(&self) -> Result<BTreeMap<u64, u8>, String>;
}
impl Snapshot for ArmContext {
    fn memory_snapshot(&self) -> Result<BTreeMap<u64, u8>, String> {
        self.concrete_memory().cloned()
    }
}
impl Snapshot for CallbackContext<'_> {
    fn memory_snapshot(&self) -> Result<BTreeMap<u64, u8>, String> {
        self.concrete_memory().cloned()
    }
}
fn node(root: &NodeHandle) -> Result<Value, String> {
    Ok(json!([
        print_node(root)?,
        root.evaluate().to_string(),
        root.bitvector_size(),
        root.is_symbolized()
    ]))
}
fn capture(out: &mut Vec<Value>, name: &str, action: impl FnOnce() -> Result<Value, String>) {
    out.push(json!([
        name,
        action().unwrap_or_else(|error| json!({"error":error}))
    ]));
}
fn snapshot(
    owner: &mut impl Snapshot,
    out: &mut Vec<Value>,
    name: &str,
    arg: &Request,
    base: u64,
    length: usize,
) {
    capture(out, &format!("{name}:map"), || {
        Ok(json!(
            owner
                .memory_snapshot()?
                .into_iter()
                .map(|(a, b)| json!([a.to_string(), b]))
                .collect::<Vec<_>>()
        ))
    });
    capture(out, &format!("{name}:defined"), || {
        [
            (base, length),
            (base, 0),
            (base.wrapping_add(length as u64), 1),
            (base.wrapping_add(1), length.saturating_sub(2)),
        ]
        .into_iter()
        .map(|(a, n)| owner.is_memory_area_defined(a, n))
        .collect::<Result<Vec<_>, _>>()
        .map(|v| json!(v))
    });
    capture(out, &format!("{name}:read"), || {
        Ok(json!(owner.read_memory_area(
            base,
            (length + 2).min(8),
            false
        )?))
    });
    capture(out, &format!("{name}:symbolic"), || {
        owner
            .symbolic_memory()?
            .into_iter()
            .map(|(a, e)| Ok(json!([a.to_string(), e.id(), node(&e.root()?)?])))
            .collect::<Result<Vec<_>, String>>()
            .map(|v| json!(v))
    });
    capture(out, &format!("{name}:taint"), || {
        Ok(json!(
            owner.is_memory_tainted(&MemoryAccess::new(base, 1)?)?
        ))
    });
    if arg.arch != 0 {
        capture(out, &format!("{name}:exclusive"), || {
            Ok(json!(
                owner.is_memory_exclusive(&MemoryAccess::new(base, 1)?)?
            ))
        });
    }
}
fn actions(
    owner: &mut impl Snapshot,
    out: &mut Vec<Value>,
    arg: &Request,
    base: u64,
    payload: &[u8],
) {
    let length = payload.len();
    snapshot(owner, out, "before", arg, base, length);
    capture(out, "clear-hole", || {
        owner.clear_memory_area(base.wrapping_add(1), length.saturating_sub(2))?;
        Ok(Value::Null)
    });
    snapshot(owner, out, "hole", arg, base, length);
    capture(out, "clear-image", || {
        owner.clear_memory_area(base, length)?;
        Ok(Value::Null)
    });
    snapshot(owner, out, "cleared", arg, base, length);
    capture(out, "clear-empty", || {
        owner.clear_memory_area(base, 0)?;
        Ok(Value::Null)
    });
    capture(out, "reload", || {
        owner.write_memory_area(base, payload, true)?;
        Ok(Value::Null)
    });
    snapshot(owner, out, "reloaded", arg, base, length);
}

/// Run `request` against real Context state, returning observations or an invalid-input marker.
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
    let base = [0x4000, 0, u64::MAX - 2][arg.base];
    let length: usize = [0, 1, 3, 64, 65, 96, 129][arg.length];
    let payload: Vec<u8> = (0..length).map(|i| (i * 17) as u8).collect();
    if arg.arch != 0 {
        if matches!(arg.state, 2 | 3) {
            ctx.set_mode(
                if arg.state == 2 {
                    Mode::AlignedMemory
                } else {
                    Mode::MemoryArray
                },
                true,
            );
        }
        ctx.write_memory_area(base, &payload, false)?;
        if matches!(arg.state, 1..=3) {
            ctx.symbolize_memory(&mut MemoryAccess::new(base, 1)?, "image_byte".into())?;
            ctx.set_memory_taint(&MemoryAccess::new(base, 1)?, true)?;
        }
        ctx.set_memory_exclusive_tag(&MemoryAccess::new(base, 1)?, true)?;
        if arg.state == 4 {
            ctx.remove_engines();
        }
    }
    let events = Rc::new(RefCell::new(Vec::<Value>::new()));
    let outputs = Rc::new(RefCell::new(Vec::<Value>::new()));
    let hook = arg.hook;
    if arg.arch != 0 && hook != 0 {
        let trace = events.clone();
        ctx.on_memory_write(CallbackId(1), move |_, memory, value| {
            trace.borrow_mut().push(json!([
                "write",
                memory.address().to_string(),
                value.to_string()
            ]));
            if hook == 2 && memory.address() == base.wrapping_add(2) {
                return Err("image write stopped".into());
            }
            Ok(())
        });
    }
    if arg.arch != 0 && arg.entry != 0 {
        let register: Register = ctx.register(if arg.arch == 1 { "x7" } else { "r7" })?;
        let trace = events.clone();
        let result = outputs.clone();
        ctx.on_register_read(CallbackId(2), move |owner, register| {
            trace
                .borrow_mut()
                .push(json!(["enter", register.get_id().0]));
            actions(owner, &mut result.borrow_mut(), &arg, base, &payload);
            trace
                .borrow_mut()
                .push(json!(["leave", register.get_id().0]));
            Ok(())
        });
        let trigger = ctx
            .read_register(&register, true)
            .map(|v| json!(v.to_string()));
        capture(&mut outputs.borrow_mut(), "trigger", || trigger);
    } else {
        actions(&mut ctx, &mut outputs.borrow_mut(), &arg, base, &payload);
    }
    Ok(format!(
        "{{\"outputs\":{},\"events\":{}}}",
        json!(*outputs.borrow()),
        json!(*events.borrow())
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_integer_types_are_rejected() {
        for arch in ["true", "1.0", "-1", "4"] {
            let input = format!(
                "{{\"arch\":{arch},\"base\":0,\"length\":4,\"state\":1,\"entry\":0,\"hook\":0}}"
            );
            assert_eq!(scenario(input), Ok("\"invalid request\"".into()));
        }
    }
    #[test]
    fn wrapping_image_keeps_analysis_and_commits_only_successful_writes() {
        let value =
            scenario(r#"{"arch":1,"base":2,"length":4,"state":1,"entry":1,"hook":2}"#.into())
                .unwrap();
        let value: Value = serde_json::from_str(&value).unwrap();
        let outputs: BTreeMap<String, Value> = value["outputs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| (v[0].as_str().unwrap().into(), v[1].clone()))
            .collect();
        assert_eq!(outputs["cleared:map"], json!([]));
        assert_eq!(outputs["cleared:taint"], true);
        assert_eq!(outputs["cleared:exclusive"], true);
        assert_eq!(outputs["reload"]["error"], "image write stopped");
        assert_eq!(outputs["reloaded:map"].as_array().unwrap().len(), 2);
    }
}
