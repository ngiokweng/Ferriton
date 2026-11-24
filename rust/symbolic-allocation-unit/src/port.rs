//! The Rust port of `symbolic_allocation.py`.
//!
//! Replace each `unimplemented!` with the port of the source function. Return `Err` where
//! the source throws or raises: the caller gets an error there too. After changing a
//! signature, run `rust-anything refresh` to regenerate the bindings. `rust-anything diff` checks
//! behavior against what the source recorded.

#![forbid(unsafe_code)]

use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackId, CallbackKind, InstructionHandle,
};
use ferriton_ast_foundation_core::{AstContext, Instruction, NodeHandle, NodeType};
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const INVALID: &str = "\"invalid request\"";
#[derive(Clone, Default)]
struct Trace(Rc<RefCell<Vec<Value>>>);

impl Trace {
    fn row(&self, value: Value) {
        self.0.borrow_mut().push(value);
    }

    fn node(&self, label: &str, node: Option<&NodeHandle>, identity: u32) -> Result<(), String> {
        let Some(node) = node else {
            self.row(json!([label, identity, "null"]));
            return Ok(());
        };
        self.row(json!([
            label,
            identity,
            tag(node),
            node.bitvector_size(),
            number(node.evaluate())?,
            node.is_symbolized()
        ]));
        Ok(())
    }

    fn expression(
        &self,
        label: &str,
        expression: &ferriton_ast_foundation_core::ExpressionHandle,
    ) -> Result<(), String> {
        let node = expression.root()?;
        self.row(json!([
            label,
            expression.id(),
            expression.kind(),
            expression.comment(),
            expression.address(),
            expression.disassembly(),
            node.bitvector_size(),
            number(node.evaluate())?,
            tag(&node)
        ]));
        Ok(())
    }
}

fn number(value: num_bigint::BigUint) -> Result<Value, String> {
    serde_json::from_str(&value.to_string()).map_err(|error| error.to_string())
}

fn tag(node: &NodeHandle) -> &'static str {
    match node.node_type() {
        NodeType::BitVector => "bv",
        NodeType::Zx => "zx",
        NodeType::Sx => "sx",
        NodeType::Reference => "reference",
        _ => "other",
    }
}

fn instruction() -> InstructionHandle {
    let mut instruction = Instruction::default();
    instruction.set_address(0x400);
    instruction.set_disassembly("allocation fixture".into());
    Rc::new(RefCell::new(instruction))
}

fn scenario_inner(
    arch: Architecture,
    operation: u64,
    mode: u64,
    prepopulate: u64,
) -> Result<String, String> {
    let mut context = ArmContext::new();
    context.set_architecture(arch);
    let ast = context.ast_context();
    let instruction = instruction();
    let trace = Trace::default();
    let mut first_id = 0;
    let mut retained = Vec::new();

    if mode == 7 {
        let mut empty = ArmContext::new();
        let root = AstContext::bitvector(&empty.ast_context(), 7u32.into(), 8)?;
        let error = if operation == 0 {
            empty.new_expression(Some(&root), "missing engine".into())
        } else {
            empty.create_volatile_expression(&instruction, Some(&root), "missing engine".into())
        };
        let error = match error {
            Ok(_) => return Err("unconfigured Context unexpectedly allocated an expression".into()),
            Err(error) => error,
        };
        trace.row(json!(["error", error]));
        trace.row(json!(["next-id", -1]));
        return render(trace);
    }

    if prepopulate != 0 {
        let root = AstContext::bitvector(&ast, 3u32.into(), 8)?;
        let prior = if operation == 0 {
            context.new_expression_without_callbacks(&root, "prior allocation".into())?
        } else {
            context.create_volatile_expression(
                &instruction,
                Some(&root),
                "prior allocation".into(),
            )?
        };
        retained.push(prior);
        first_id = context.symbolic_registry()?.next_expression_id();
    }
    trace.row(json!(["start", first_id]));
    if prepopulate != 0 {
        trace.row(json!(["prepopulate", retained[0].id()]));
    }

    let callback_instruction = instruction.clone();
    let callback_trace = trace.clone();
    let nested_active = Rc::new(Cell::new(false));
    let callback_active = nested_active.clone();
    context.on_symbolic_simplification(CallbackId(0), move |owner, node| {
        callback_trace.node("visit", node, 0)?;
        if mode == 2 && !callback_active.get() {
            match owner
                .symbolic_registry_mut()
                .and_then(|registry| registry.expression(first_id))
            {
                Ok(_) => callback_trace.row(json!(["lookup", first_id, true])),
                Err(error) => callback_trace.row(json!(["lookup-error", error])),
            }
        }
        if mode == 8 && !callback_active.get() {
            let mut instruction = callback_instruction.borrow_mut();
            instruction.set_address(0x500);
            instruction.set_disassembly("callback allocation".into());
        }
        if !callback_active.get() && matches!(mode, 1..=3) {
            callback_active.set(true);
            let nested_node = AstContext::bitvector(&owner.ast_context(), 9u32.into(), 8)?;
            let nested_result = if operation == 0 {
                owner.new_expression(Some(&nested_node), "nested allocation".into())
            } else {
                owner.create_volatile_expression(
                    &callback_instruction,
                    Some(&nested_node),
                    "nested allocation".into(),
                )
            };
            callback_active.set(false);
            match nested_result {
                Ok(expression) => callback_trace.expression("nested-result", &expression)?,
                Err(error) => callback_trace.row(json!(["nested-error", error])),
            }
        }
        if mode == 3 && !callback_active.get() {
            return Err("allocation callback failure".into());
        }
        Ok(node.cloned())
    });

    let root = if mode == 6 {
        None
    } else if mode == 4 || mode == 5 {
        context.set_mode(ferriton_modes_core::Mode::AstOptimizations, true);
        let child = AstContext::bitvector(&ast, 7u32.into(), 8)?;
        Some(if mode == 4 {
            AstContext::zx(&ast, 8, &child)?
        } else {
            AstContext::sx(&ast, 8, &child)?
        })
    } else {
        Some(AstContext::bitvector(&ast, 7u32.into(), 8)?)
    };
    trace.node("input", root.as_ref(), 0)?;

    let result = if operation == 0 {
        context.new_expression(root.as_ref(), "outer allocation".into())
    } else {
        context.create_volatile_expression(&instruction, root.as_ref(), "outer allocation".into())
    };
    let _result_owner = match result {
        Ok(expression) => {
            trace.expression("result", &expression)?;
            Some(expression)
        }
        Err(error) => {
            trace.row(json!(["error", error]));
            None
        }
    };

    if operation != 0 {
        let expressions = instruction.borrow().expressions().to_vec();
        for expression in &expressions {
            trace.expression("attached", expression)?;
        }
        trace.row(json!([
            "returned",
            expressions.last().map_or(u64::MAX, |item| item.id())
        ]));
    }
    if matches!(mode, 1..=3) {
        let nested_id = first_id.wrapping_add(1);
        trace.row(json!([
            "nested-live",
            context.symbolic_registry()?.expression_exists(nested_id)
        ]));
    }
    context.remove_callback(CallbackKind::SymbolicSimplification, CallbackId(0))?;
    let live = context.symbolic_expressions()?;
    let mut ids = live.keys().copied().collect::<Vec<_>>();
    ids.sort_unstable();
    for id in ids {
        trace.row(json!(["live", id]));
    }
    let probe = AstContext::bitvector(&ast, 0u32.into(), 8)?;
    let next = context.new_expression_without_callbacks(&probe, "next ID probe".into())?;
    trace.row(json!(["next-id", next.id()]));
    render(trace)
}

fn render(trace: Trace) -> Result<String, String> {
    serde_json::to_string(&Value::Array(trace.0.borrow().clone()))
        .map_err(|error| error.to_string())
}

/// Port of `scenario` (`symbolic_allocation.py:25`).
pub fn scenario(request: String) -> Result<String, String> {
    let value: Value = match serde_json::from_str(&request) {
        Ok(value) => value,
        Err(_) => return Ok(INVALID.into()),
    };
    let Some(object) = value.as_object() else {
        return Ok(INVALID.into());
    };
    if object.len() != 4
        || ["arch", "operation", "mode", "prepopulate"]
            .iter()
            .any(|key| !object.contains_key(*key))
    {
        return Ok(INVALID.into());
    }
    let arch = match object.get("arch").and_then(Value::as_str) {
        Some("arm32") => Architecture::Arm32,
        Some("aarch64") => Architecture::Aarch64,
        _ => return Ok(INVALID.into()),
    };
    let operation = match object.get("operation").and_then(Value::as_str) {
        Some("direct") => 0,
        Some("instruction") => 1,
        _ => return Ok(INVALID.into()),
    };
    let mode = match object.get("mode").and_then(Value::as_str) {
        Some("plain") => 0,
        Some("nested") => 1,
        Some("reserved") => 2,
        Some("failure") => 3,
        Some("zero_extend") => 4,
        Some("sign_extend") => 5,
        Some("null") => 6,
        Some("missing_engine") => 7,
        Some("metadata") => 8,
        _ => return Ok(INVALID.into()),
    };
    let Some(prepopulate) = object.get("prepopulate").and_then(Value::as_u64) else {
        return Ok(INVALID.into());
    };
    if prepopulate > 1 {
        return Ok(INVALID.into());
    }
    scenario_inner(arch, operation, mode, prepopulate)
}
