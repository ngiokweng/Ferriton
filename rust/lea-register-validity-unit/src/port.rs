//! Native LEA register-validity scenarios executed through the binding-free ARM Context.
#![forbid(unsafe_code)]

use ferriton_architecture_values_core::{Immediate, Register};
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId};
use ferriton_ast_foundation_core::{
    AstContext, MemoryAccess, NodeHandle, NodeType, VariableHandle, print_node,
};
use num_bigint::BigUint;
use pyo3::{
    prelude::*,
    types::{PyBool, PyDict, PyInt},
};
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const INVALID: &str = "\"invalid request\"";

#[derive(Clone, Copy)]
struct Request {
    arch: Architecture,
    shape: u32,
    entry: u32,
    flags: u32,
    address: u32,
    effect: u32,
    symbolic: u32,
}

fn parse(text: &str) -> Option<Request> {
    // Verification uses the original JSON parser's duplicate-key, token and recursion rules.
    Python::initialize();
    Python::attach(|py| {
        let value = py
            .import("json")
            .ok()?
            .call_method1("loads", (text,))
            .ok()?;
        let fields = value.cast::<PyDict>().ok()?;
        if fields.len() != 7 {
            return None;
        }
        let arch = match fields
            .get_item("arch")
            .ok()??
            .extract::<String>()
            .ok()?
            .as_str()
        {
            "arm32" => Architecture::Arm32,
            "aarch64" => Architecture::Aarch64,
            _ => return None,
        };
        let integer = |key: &str| {
            let value = fields.get_item(key).ok()??;
            if value.is_instance_of::<PyBool>() {
                return None;
            }
            value.cast::<PyInt>().ok()?.extract::<u32>().ok()
        };
        let request = Request {
            arch,
            shape: integer("shape")?,
            entry: integer("entry")?,
            flags: integer("flags")?,
            address: integer("address")?,
            effect: integer("effect")?,
            symbolic: integer("symbolic")?,
        };
        (11 <= request.shape && request.shape <= 24).then_some(())?;
        (request.entry < 6
            && request.flags < 8
            && request.address < 3
            && request.effect < 6
            && request.symbolic < 2)
            .then_some(())?;
        if request.shape == 19 && request.entry >= 4
            || !matches!(request.shape, 20..=24) && request.symbolic != 0
        {
            return None;
        }
        Some(request)
    })
}

#[derive(Clone, Default)]
struct Trace(Rc<RefCell<Vec<Value>>>);

impl Trace {
    fn row(&self, row: Value) {
        self.0.borrow_mut().push(row);
    }
}

struct Fixture {
    ctx: ArmContext,
    request: Request,
    base: Register,
    index: Register,
    segment: Register,
    memory: MemoryAccess,
    sentinel: NodeHandle,
    held: Option<NodeHandle>,
    variable: Option<VariableHandle>,
    _variable_anchor: Option<NodeHandle>,
    trace: Trace,
}

impl Fixture {
    fn new(request: Request) -> Result<Self, String> {
        let mut ctx = ArmContext::new();
        ctx.set_architecture(request.arch);
        let arm32 = request.arch == Architecture::Arm32;
        let mut base = ctx.register(if arm32 {
            "r0"
        } else if request.shape == 18 {
            "w0"
        } else {
            "x0"
        })?;
        let mut index = ctx.register(if arm32 {
            "r1"
        } else if request.shape == 17 {
            "w1"
        } else {
            "x1"
        })?;
        let mut segment = ctx.register(if arm32 { "r2" } else { "x2" })?;
        let value = if request.flags & 1 != 0 {
            (BigUint::from(1u32) << base.get_bit_size()) - BigUint::from(32u32)
        } else {
            BigUint::from(19u32)
        };
        ctx.write_register(&base, &value, false)?;
        ctx.write_register(&index, &3u32.into(), false)?;
        ctx.write_register(&segment, &48u32.into(), false)?;
        let mut foreign = ArmContext::new();
        foreign.set_architecture(if arm32 {
            Architecture::Aarch64
        } else {
            Architecture::Arm32
        });
        if matches!(request.shape, 11 | 13 | 14 | 17 | 19 | 20 | 22 | 23) {
            base = foreign.register(if arm32 { "x0" } else { "r0" })?;
        }
        if matches!(request.shape, 12 | 13 | 15 | 18 | 19 | 21 | 22 | 24) {
            index = foreign.register(if arm32 { "x1" } else { "r1" })?;
        }
        if matches!(request.shape, 15 | 16) {
            base = Register::default();
        }
        if matches!(request.shape, 14 | 16) {
            index = Register::default();
        }
        if !matches!(request.shape, 20..=22) {
            segment = Register::default();
        }
        let variable = if request.symbolic != 0 {
            let target = match request.shape {
                23 => &index,
                24 => &base,
                _ => &segment,
            };
            Some(ctx.symbolize_register(target, "validity".into())?)
        } else {
            None
        };
        let variable_anchor = variable
            .as_ref()
            .map(|variable| AstContext::variable(&ctx.ast_context(), variable.clone()))
            .transpose()?;
        let mut memory = MemoryAccess::new(
            match request.address {
                0 => 0,
                1 => 8192,
                _ => u64::MAX,
            },
            4,
        )?;
        *memory.base_mut() = base.clone();
        *memory.index_mut() = index.clone();
        memory
            .index_mut()
            .properties_mut()
            .set_subtracted(request.flags & 4 != 0);
        *memory.segment_mut() = segment.clone();
        *memory.scale_mut() = Immediate::new(2, 1)?;
        if request.shape != 16 {
            *memory.displacement_mut() =
                Immediate::new(if request.flags & 1 != 0 { 240 } else { 16 }, 1)?;
        }
        if request.flags & 2 != 0 {
            memory.set_pc_relative(1024);
        }
        if request.shape == 19 {
            memory.range_mut().set_bits(request.flags % 7, 0)?;
        }
        let sentinel = AstContext::bitvector(&ctx.ast_context(), 9u32.into(), 8)?;
        memory.set_lea(Some(&sentinel));
        let mut fixture = Self {
            ctx,
            request,
            base,
            index,
            segment,
            memory,
            sentinel,
            held: None,
            variable,
            _variable_anchor: variable_anchor,
            trace: Trace::default(),
        };
        fixture.install();
        Ok(fixture)
    }

    fn install(&mut self) {
        let (base, index, segment) = (self.base.clone(), self.index.clone(), self.segment.clone());
        let segment_valid = self.ctx.register_by_id(segment.get_id()).is_ok();
        let base_valid = self.ctx.register_by_id(base.get_id()).is_ok();
        let effect = self.request.effect;
        let armed = Cell::new(true);
        let trace = self.trace.clone();
        self.ctx
            .on_register_read(CallbackId(0), move |owner, register| {
                let physical = owner.read_register(register, false)?;
                let number: Value = serde_json::from_str(&physical.to_string())
                    .map_err(|error| error.to_string())?;
                trace.row(json!(["read", register.get_name(), number]));
                let at_segment = segment_valid && register.get_id() == segment.get_id();
                if at_segment && effect == 1 {
                    owner.write_register(&segment, &80u32.into(), false)?;
                }
                if at_segment && effect == 3 && base_valid {
                    owner.write_register(&base, &64u32.into(), false)?;
                }
                let fail = (effect == 2 && at_segment)
                    || (effect == 4 && register.get_id() == base.get_id())
                    || (effect == 5 && register.get_id() == index.get_id());
                if armed.get() && fail {
                    armed.set(false);
                    if segment_valid {
                        owner.write_register(&segment, &80u32.into(), false)?;
                    }
                    return Err("validity register failure".into());
                }
                Ok(())
            });
        if self.request.entry >= 4 {
            for slot in 0..self.request.entry - 3 {
                let trace = self.trace.clone();
                self.ctx
                    .on_memory_read(CallbackId(u64::from(slot + 1)), move |_, _| {
                        trace.row(json!(["memory", slot]));
                        Ok(())
                    });
            }
        }
    }

    fn state(&mut self, label: &str) -> Result<(), String> {
        let node = self.memory.lea().ok_or("Missing observed LEA")?;
        let mut extension = "-".to_owned();
        if node.node_type() == NodeType::Add {
            let children = node.children();
            if let Some(Some(right)) = children.get(1)
                && right.node_type() == NodeType::Sx
            {
                extension = right
                    .children()
                    .first()
                    .and_then(Option::as_ref)
                    .ok_or("Missing SX integer")?
                    .integer_value()?
                    .to_string();
            }
        }
        let physical = |owner: &mut ArmContext, register: &Register| -> Result<String, String> {
            if owner.register_by_id(register.get_id()).is_ok() {
                Ok(owner.read_register(register, false)?.to_string())
            } else {
                Ok("0".into())
            }
        };
        let base = physical(&mut self.ctx, &self.base)?;
        let index = physical(&mut self.ctx, &self.index)?;
        let segment = physical(&mut self.ctx, &self.segment)?;
        let target = match self.request.shape {
            23 => &self.index,
            24 => &self.base,
            _ => &self.segment,
        };
        let symbolic = self.variable.is_some() && self.ctx.symbolic_register(target)?.is_some();
        let variable = self
            .variable
            .as_ref()
            .map(|variable| {
                self.ctx
                    .symbolic_registry()?
                    .concrete_variable_value(variable)
            })
            .transpose()?
            .unwrap_or_default();
        self.trace.row(json!([
            "state",
            label,
            self.memory.address(),
            node.evaluate().to_string(),
            node.bitvector_size(),
            node.is_symbolized(),
            node.ptr_eq(&self.sentinel),
            extension,
            base,
            index,
            segment,
            symbolic,
            variable.to_string(),
            self.held
                .as_ref()
                .map_or_else(|| "0".into(), |held| held.evaluate().to_string()),
            self.held.as_ref().is_some_and(NodeHandle::is_symbolized),
            self.held.as_ref().is_some_and(|held| held.ptr_eq(&node)),
            print_node(&node)?,
            node.get_hash().to_string(),
            node.level()
        ]));
        Ok(())
    }

    fn attempt(&mut self, label: &str) -> Result<(), String> {
        let result = match self.request.entry {
            0 | 1 => self
                .ctx
                .init_lea_ast(&mut self.memory, self.request.entry & 1 != 0),
            2 | 3 => self
                .ctx
                .init_lea_ast_engine(&mut self.memory, self.request.entry & 1 != 0),
            _ => self
                .ctx
                .read_memory_with_lea(&mut self.memory, true)
                .map(|value| {
                    self.trace.row(json!([
                        "value",
                        value.to_u64_digits().first().copied().unwrap_or_default()
                    ]));
                }),
        };
        self.trace.row(json!([
            "status",
            label,
            result.err().unwrap_or_else(|| "ok".into())
        ]));
        self.state(label)
    }

    fn run(mut self) -> Result<String, String> {
        self.state("before")?;
        self.attempt("first")?;
        self.held = self.memory.lea();
        if let Some(variable) = &self.variable {
            self.ctx
                .set_concrete_register_variable(variable, 97u32.into())?;
        }
        self.state("updated")?;
        self.attempt("retry")?;
        serde_json::to_string(&*self.trace.0.borrow()).map_err(|error| error.to_string())
    }
}

/// Execute strict JSON `request` through the real ARM Context and return ordered native-shaped rows.
/// Invalid transport returns the original invalid-result string; internal failures return an error.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(request) = parse(&request) else {
        return Ok(INVALID.into());
    };
    Fixture::new(request)?.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(shape: u32, entry: u32, effect: u32, symbolic: u32) -> Result<Vec<Vec<Value>>, String> {
        serde_json::from_str(&scenario(
            json!({"arch":"aarch64","shape":shape,"entry":entry,
            "flags":1,"address":1,"effect":effect,"symbolic":symbolic})
            .to_string(),
        )?)
        .map_err(|error| error.to_string())
    }

    #[test]
    fn parser_preserves_duplicate_and_strict_numeric_rules() -> Result<(), String> {
        assert_eq!(scenario("{}".into())?, INVALID);
        let base = r#"{"arch":"arm32","shape":11,"entry":0,"flags":0,"address":0,"effect":0,"symbolic":0}"#;
        assert!(parse(&base.replace("\"flags\":0", "\"flags\":NaN,\"flags\":-0")).is_some());
        assert!(parse(&base.replace("\"flags\":0", "\"flags\":false")).is_none());
        Ok(())
    }

    #[test]
    fn foreign_base_uses_narrow_index_width_without_reading_base() -> Result<(), String> {
        let rows = rows(17, 2, 4, 0)?;
        let first = rows
            .iter()
            .find(|row| row[0] == "state" && row[1] == "first")
            .ok_or("Missing state")?;
        assert_eq!(first[2], 8192);
        assert_eq!(first[3], "246");
        assert_eq!(first[4], 32);
        assert_eq!(rows.iter().filter(|row| row[0] == "read").count(), 2);
        assert!(
            rows.iter()
                .filter(|row| row[0] == "read")
                .all(|row| row[1] == "w1")
        );
        Ok(())
    }

    #[test]
    fn refresh_error_retains_operand_and_suppresses_retry() -> Result<(), String> {
        let rows = rows(20, 4, 2, 1)?;
        assert_eq!(rows.iter().filter(|row| row[0] == "memory").count(), 1);
        let retry = rows
            .iter()
            .find(|row| row[0] == "state" && row[1] == "retry")
            .ok_or("Missing retry")?;
        assert_eq!(retry[2], 8192);
        assert_eq!(retry[3], "9");
        assert_eq!(retry[10], "97");
        assert_eq!(retry[11], false);
        assert_eq!(retry[12], "97");
        Ok(())
    }
}
