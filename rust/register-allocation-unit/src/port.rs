//! Differential observations of callback-aware register allocation in the binding-free cores.
#![forbid(unsafe_code)]

use ferriton_architecture_values_core::Register;
use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackId, CallbackKind, InstructionHandle,
};
use ferriton_ast_foundation_core::{
    AstContext, ExpressionHandle, Instruction, OperandWrapper, SymbolicRegistry,
};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;
use serde_json::{Value, json, value::RawValue};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::Rc,
};

const INVALID: &str = "\"invalid request\"";
const MODES: [&str; 15] = [
    "plain",
    "replace",
    "nested_volatile",
    "nested_register",
    "symbolic_failure",
    "wrong_width",
    "metadata",
    "null_return",
    "read_failure",
    "write_failure",
    "dropped_nested",
    "write_nested",
    "write_ast_mutation",
    "read_nested",
    "read_nested_failure",
];

fn number(value: BigUint) -> Result<Value, String> {
    serde_json::from_str(&value.to_string()).map_err(|error| error.to_string())
}

#[derive(Clone, Default)]
struct Trace(Rc<RefCell<Vec<Value>>>);

impl Trace {
    fn row(&self, row: Value) {
        self.0.borrow_mut().push(row);
    }
    fn expression(&self, label: &str, expression: Option<&ExpressionHandle>) -> Result<(), String> {
        let Some(expression) = expression else {
            self.row(json!([label, -1]));
            return Ok(());
        };
        let node = expression.root()?;
        self.row(json!([
            label,
            expression.id(),
            expression.kind(),
            expression.origin_register().get_name(),
            expression.comment(),
            expression.address(),
            expression.disassembly(),
            node.bitvector_size(),
            number(node.evaluate())?
        ]));
        Ok(())
    }
    fn snapshot(
        &self,
        label: &str,
        owner: Option<ExpressionHandle>,
        physical: BigUint,
        instruction: &InstructionHandle,
        registry: &SymbolicRegistry,
    ) -> Result<(), String> {
        let instruction = instruction
            .try_borrow()
            .map_err(|error| error.to_string())?;
        let id = owner
            .as_ref()
            .map_or(-1i64, |expression| expression.id() as i64);
        self.row(json!([
            label,
            id,
            number(physical)?,
            instruction.writes().len(),
            instruction.expressions().len()
        ]));
        let mut visible = vec![json!("visible")];
        visible.extend((0..6).map(|id| json!(registry.expression_exists(id))));
        self.row(Value::Array(visible));
        Ok(())
    }
}

// Both scoped and owning Context APIs expose these reads without dispatching user code.
macro_rules! snapshot {
    ($trace:expr, $label:expr, $owner:expr, $parent:expr, $instruction:expr) => {{
        let current = $owner.symbolic_register($parent)?;
        let physical = $owner.read_register($parent, false)?;
        $trace.snapshot(
            $label,
            current,
            physical,
            $instruction,
            $owner.symbolic_registry()?,
        )
    }};
}

struct Fixture {
    context: ArmContext,
    instruction: InstructionHandle,
    register: Register,
    parent: Register,
    trace: Trace,
    retained: Rc<RefCell<Vec<ExpressionHandle>>>,
}

impl Fixture {
    fn new(architecture: Architecture, target: usize) -> Result<Self, String> {
        let mut context = ArmContext::new();
        context.set_architecture(architecture);
        let name = match architecture {
            Architecture::Arm32 => ["r0", "r0", "r0", "c", "r0"][target],
            Architecture::Aarch64 => ["x0", "w0", "b0", "c", "xzr"][target],
        };
        let mut register = context.register(name)?;
        if architecture == Architecture::Arm32 && matches!(target, 1 | 2) {
            register = Register::new(
                register.get_id(),
                if target == 1 { "low-word" } else { "low-byte" }.into(),
                register.get_parent(),
                if target == 1 { 15 } else { 7 },
                0,
                true,
            )?;
        }
        let parent = context.register_by_id(register.get_parent())?;
        context.write_register(
            &parent,
            &if parent.get_bit_size() == 1 {
                0u32.into()
            } else {
                0x12345678u32.into()
            },
            false,
        )?;
        let mut instruction = Instruction::default();
        instruction.set_address(0x400);
        instruction.set_disassembly("register allocation".into());
        Ok(Self {
            context,
            instruction: Rc::new(RefCell::new(instruction)),
            register,
            parent,
            trace: Trace::default(),
            retained: Rc::default(),
        })
    }

    fn install(&mut self, mode: usize) {
        let (trace, instruction) = (self.trace.clone(), self.instruction.clone());
        self.context
            .on_register_read(CallbackId(0), move |owner, register| {
                trace.row(json!(["read", register.get_name()]));
                if matches!(mode, 13 | 14) {
                    let node = AstContext::bitvector(&owner.ast_context(), 13u32.into(), 8)?;
                    let nested = owner.create_volatile_expression(
                        &instruction,
                        Some(&node),
                        "read nested".into(),
                    )?;
                    trace.expression("read-nested", Some(&nested))?;
                }
                if matches!(mode, 8 | 14) {
                    return Err("register read failure".into());
                }
                Ok(())
            });
        let (trace, instruction, parent, retained) = (
            self.trace.clone(),
            self.instruction.clone(),
            self.parent.clone(),
            self.retained.clone(),
        );
        self.context
            .on_register_write(CallbackId(0), move |owner, register, value| {
                trace.row(json!([
                    "write",
                    register.get_name(),
                    number(value.clone())?
                ]));
                snapshot!(trace, "write-state", owner, &parent, &instruction)?;
                if mode == 9 {
                    return Err("register write failure".into());
                }
                if mode == 12 {
                    let current = owner
                        .symbolic_register(&parent)?
                        .ok_or("Missing register owner during write")?;
                    let node = AstContext::bitvector(
                        &owner.ast_context(),
                        0u32.into(),
                        parent.get_bit_size(),
                    )?;
                    current.set_root(&node)?;
                }
                if mode == 11 {
                    let node = AstContext::bitvector(&owner.ast_context(), 11u32.into(), 8)?;
                    let nested = owner.create_volatile_expression(
                        &instruction,
                        Some(&node),
                        "write nested".into(),
                    )?;
                    retained.borrow_mut().push(nested.clone());
                    trace.expression("write-nested", Some(&nested))?;
                }
                Ok(())
            });
        let (trace, instruction, parent) = (
            self.trace.clone(),
            self.instruction.clone(),
            self.parent.clone(),
        );
        let (depth, fired) = (Cell::new(0u32), Cell::new(false));
        self.context
            .on_symbolic_simplification(CallbackId(0), move |owner, node| {
                let node = node.ok_or("Missing symbolic callback node")?;
                trace.row(json!([
                    "visit",
                    depth.get(),
                    node.node_type() as u32,
                    node.bitvector_size(),
                    number(node.evaluate())?
                ]));
                snapshot!(trace, "visit-state", owner, &parent, &instruction)?;
                if depth.get() != 0 || fired.replace(true) {
                    return Ok(Some(node.clone()));
                }
                let ast = owner.ast_context();
                if mode == 1 {
                    return Ok(Some(AstContext::bitvector(
                        &ast,
                        if node.bitvector_size() == 1 {
                            0u32.into()
                        } else {
                            2u32.into()
                        },
                        node.bitvector_size(),
                    )?));
                }
                if mode == 5 {
                    return Ok(Some(AstContext::bitvector(
                        &ast,
                        1u32.into(),
                        if node.bitvector_size() == 1 { 8 } else { 1 },
                    )?));
                }
                if mode == 6 {
                    let mut instruction = instruction
                        .try_borrow_mut()
                        .map_err(|error| error.to_string())?;
                    instruction.set_address(0x500);
                    instruction.set_disassembly("callback register allocation".into());
                }
                if matches!(mode, 2 | 3 | 4 | 10) {
                    depth.set(depth.get() + 1);
                    let node = AstContext::bitvector(&ast, 1u32.into(), parent.get_bit_size())?;
                    let nested = match mode {
                        3 => owner.create_register_expression(
                            &instruction,
                            &node,
                            &parent,
                            "nested register".into(),
                        ),
                        10 => owner.new_expression(Some(&node), "dropped nested".into()),
                        _ => owner.create_volatile_expression(
                            &instruction,
                            Some(&node),
                            "nested volatile".into(),
                        ),
                    }?;
                    trace.expression("nested", Some(&nested))?;
                    drop(nested);
                    depth.set(depth.get() - 1);
                    if mode == 4 {
                        return Err("register symbolic failure".into());
                    }
                }
                Ok((mode != 7).then(|| node.clone()))
            });
    }

    fn run(&mut self, request: &Request) -> Result<(), String> {
        let ast = self.context.ast_context();
        if request.prepopulate != 0 {
            let node = AstContext::bitvector(&ast, 3u32.into(), 8)?;
            let prior = self.context.create_volatile_expression(
                &self.instruction,
                Some(&node),
                "prior".into(),
            )?;
            self.retained.borrow_mut().push(prior);
        }
        self.trace.row(json!([
            "target",
            self.register.get_name(),
            self.register.get_bit_size(),
            self.parent.get_name(),
            self.parent.get_bit_size(),
            self.parent.is_mutable()
        ]));
        self.context
            .set_mode(Mode::AstOptimizations, request.optimized != 0);
        let input = AstContext::bitvector(&ast, 1u32.into(), self.register.get_bit_size())?;
        self.install(request.mode);
        snapshot!(
            self.trace,
            "before",
            self.context,
            &self.parent,
            &self.instruction
        )?;
        let result = if request.wrapper {
            self.context.create_expression(
                &self.instruction,
                &input,
                &OperandWrapper::from_register(&self.register),
                "outer register".into(),
            )
        } else {
            self.context.create_register_expression(
                &self.instruction,
                &input,
                &self.register,
                "outer register".into(),
            )
        };
        let _result_owner = match result {
            Ok(expression) => {
                self.trace.expression("result", Some(&expression))?;
                Some(expression)
            }
            Err(error) => {
                self.trace.row(json!(["error", error]));
                None
            }
        };
        snapshot!(
            self.trace,
            "after",
            self.context,
            &self.parent,
            &self.instruction
        )?;
        self.trace.expression(
            "owner",
            self.context.symbolic_register(&self.parent)?.as_ref(),
        )?;
        {
            let instruction = self
                .instruction
                .try_borrow()
                .map_err(|error| error.to_string())?;
            for expression in instruction.expressions() {
                self.trace.expression("attached", Some(expression))?;
            }
            for group in instruction.writes().groups() {
                let mut members = group.members().collect::<Vec<_>>();
                // Match only the approved pointer-tie normalization in the native observer.
                members.sort_by_key(|entry| entry.node().is_some_and(|node| node.ptr_eq(&input)));
                for entry in members {
                    let node = entry.node().ok_or("Missing written effect node")?;
                    self.trace.row(json!([
                        "written",
                        entry.value().get_name(),
                        node.ptr_eq(&input),
                        node.bitvector_size(),
                        number(node.evaluate())?
                    ]));
                }
            }
        }
        let live = self.context.symbolic_expressions()?;
        let mut ids = live.keys().copied().collect::<Vec<_>>();
        ids.sort_unstable();
        for id in ids {
            self.trace.row(json!(["live", id]));
        }
        if request.mode == 8 && matches!(self.register.get_size(), 1 | 2) {
            self.trace.row(json!([
                "retry-read",
                number(self.context.read_register(&self.parent, true)?)?
            ]));
        }
        if request.mode == 9 && self.parent.is_mutable() {
            let value = if self.parent.get_bit_size() == 1 {
                0u32.into()
            } else {
                3u32.into()
            };
            self.context.write_register(&self.parent, &value, true)?;
            self.trace.row(json!([
                "retry-write",
                number(self.context.read_register(&self.parent, false)?)?
            ]));
        }
        self.context
            .remove_callback(CallbackKind::SymbolicSimplification, CallbackId(0))?;
        let node = AstContext::bitvector(&ast, 0u32.into(), 8)?;
        let probe = self
            .context
            .new_expression(Some(&node), "next ID probe".into())?;
        self.trace.row(json!(["next-id", probe.id()]));
        Ok(())
    }
}

struct Request {
    arch: Architecture,
    wrapper: bool,
    target: usize,
    mode: usize,
    optimized: u32,
    prepopulate: u32,
}

fn parse(text: &str) -> Option<Request> {
    let fields: BTreeMap<String, &RawValue> = serde_json::from_str(text).ok()?;
    if fields.len() != 6 {
        return None;
    }
    let string = |key: &str| serde_json::from_str::<String>(fields.get(key)?.get()).ok();
    let integer = |key: &str| match fields.get(key)?.get() {
        "-0" => Some(0),
        token => serde_json::from_str::<u32>(token).ok(),
    };
    let arch = match string("arch")?.as_str() {
        "arm32" => Architecture::Arm32,
        "aarch64" => Architecture::Aarch64,
        _ => return None,
    };
    let wrapper = match string("operation")?.as_str() {
        "direct" => false,
        "wrapper" => true,
        _ => return None,
    };
    let target_text = string("target")?;
    let target = ["parent", "subregister", "byte", "flag", "immutable"]
        .iter()
        .position(|value| *value == target_text)?;
    let mode_text = string("mode")?;
    let mode = MODES.iter().position(|value| *value == mode_text)?;
    let (optimized, prepopulate) = (integer("optimized")?, integer("prepopulate")?);
    (optimized < 2 && prepopulate < 2 && !(arch == Architecture::Arm32 && target == 4)).then_some(
        Request {
            arch,
            wrapper,
            target,
            mode,
            optimized,
            prepopulate,
        },
    )
}

/// Return ordered native-compatible observations, or stable invalid-request JSON text.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(request) = parse(&request) else {
        return Ok(INVALID.into());
    };
    let mut fixture = Fixture::new(request.arch, request.target)?;
    if let Err(error) = fixture.run(&request) {
        return serde_json::to_string(&json!([["fixture-error", error]]))
            .map_err(|error| error.to_string());
    }
    serde_json::to_string(&Value::Array(fixture.trace.0.borrow().clone()))
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn json_selector_tokens_preserve_integer_and_duplicate_key_rules() {
        let base = r#"{"arch":"arm32","operation":"direct","target":"parent","mode":"plain","optimized":0,"prepopulate":0}"#;
        assert!(parse(&base.replace("\"optimized\":0", "\"optimized\":-0")).is_some());
        assert!(
            parse(&base.replace("\"optimized\":0", "\"optimized\":999,\"optimized\":0")).is_some()
        );
        for value in ["true", "0.0", "0e0", "null", "-1", "2"] {
            assert!(
                parse(&base.replace("\"optimized\":0", &format!("\"optimized\":{value}")))
                    .is_none()
            );
        }
    }
    #[test]
    fn writes_keep_original_input_when_callbacks_replace_the_register_root() -> Result<(), String> {
        let text = scenario(r#"{"arch":"aarch64","operation":"wrapper","target":"parent","mode":"replace","optimized":0,"prepopulate":0}"#.into())?;
        let rows: Vec<Value> = serde_json::from_str(&text).map_err(|error| error.to_string())?;
        assert!(rows.contains(&json!(["written", "x0", true, 64, 1])));
        assert!(rows.contains(&json!(["after", 0, 2, 1, 1])));
        Ok(())
    }
}
