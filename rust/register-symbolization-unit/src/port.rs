//! Differential observations of callback-aware register symbolization in the binding-free cores.
#![forbid(unsafe_code)]

use ferriton_architecture_values_core::Register;
use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackContext, CallbackId, CallbackKind,
};
use ferriton_ast_foundation_core::{
    AstContext, ExpressionHandle, SymbolicRegistry, VariableHandle,
};
use ferriton_modes_core::Mode;
use ferriton_symbolic_variable_core::VariableKind;
use num_bigint::BigUint;
use serde_json::{Value, json, value::RawValue};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::Rc,
};

const INVALID: &str = "\"invalid request\"";
const MODES: [&str; 19] = [
    "plain",
    "replace",
    "nested_volatile",
    "nested_symbolize",
    "symbolic_failure",
    "wrong_width",
    "null_return",
    "read_failure",
    "read_nested",
    "read_nested_failure",
    "variable_write_failure",
    "assignment_write_failure",
    "write_nested",
    "write_nested_failure",
    "variable_mutation",
    "assignment_ast_mutation",
    "preservation_read_failure",
    "preservation_read_nested",
    "preservation_read_nested_failure",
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

    fn variable(
        &self,
        label: &str,
        variable: &VariableHandle,
        registry: &SymbolicRegistry,
    ) -> Result<(), String> {
        let value = match registry.concrete_variable_value(variable) {
            Ok(value) => number(value)?,
            Err(error) => json!(format!("error: {error}")),
        };
        let variable = variable.try_borrow().map_err(|error| error.to_string())?;
        self.row(json!([
            label,
            variable.get_id(),
            variable.get_type() as u32,
            variable.get_origin(),
            variable.get_size(),
            variable.get_alias(),
            value
        ]));
        Ok(())
    }
}

// The owning and scoped Contexts share these reads; no user code runs inside a snapshot.
macro_rules! snapshot {
    ($trace:expr, $label:expr, $owner:expr, $parent:expr) => {{
        let current = $owner.symbolic_register($parent)?;
        let physical = $owner.read_register($parent, false)?;
        let registry = $owner.symbolic_registry_mut()?;
        let mut expressions = registry.expressions().into_keys().collect::<Vec<_>>();
        expressions.sort_unstable();
        let variables = registry.variables().into_keys().collect::<Vec<_>>();
        $trace.row(json!([
            $label,
            number(physical)?,
            current.as_ref().map_or(-1i64, |expr| expr.id() as i64),
            expressions,
            variables
        ]));
    }};
}

macro_rules! variables {
    ($trace:expr, $label:expr, $owner:expr) => {{
        let vars = $owner.symbolic_registry_mut()?.variables();
        for variable in vars.values() {
            $trace.variable($label, variable, $owner.symbolic_registry()?)?;
        }
    }};
}

#[derive(Default)]
struct State {
    depth: Cell<u32>,
    reads: Cell<u32>,
    writes: Cell<u32>,
    read_fired: Cell<bool>,
    write_fired: Cell<bool>,
    symbolic_fired: Cell<bool>,
    kept_variables: RefCell<Vec<VariableHandle>>,
    kept_expressions: RefCell<Vec<ExpressionHandle>>,
}

fn nested(
    owner: &mut CallbackContext<'_>,
    parent: &Register,
    state: &State,
    trace: &Trace,
    label: &str,
) -> Result<(), String> {
    state.depth.set(state.depth.get() + 1);
    let variable = owner.symbolize_register(parent, "nested".into())?;
    state.kept_variables.borrow_mut().push(variable.clone());
    trace.variable(label, &variable, owner.symbolic_registry()?)?;
    state.depth.set(state.depth.get() - 1);
    Ok(())
}

struct Fixture {
    context: ArmContext,
    register: Register,
    parent: Register,
    trace: Trace,
    state: Rc<State>,
}

impl Fixture {
    fn new(architecture: Architecture, target: usize, seed: u32) -> Result<Self, String> {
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
        let initial = if parent.get_bit_size() == 1 {
            seed.into()
        } else if seed == 0 {
            3u32.into()
        } else if architecture == Architecture::Arm32 {
            0x12345678u32.into()
        } else {
            0x123456789abcdef0u64.into()
        };
        context.write_register(&parent, &initial, false)?;
        Ok(Self {
            context,
            register,
            parent,
            trace: Trace::default(),
            state: Rc::default(),
        })
    }

    fn install(&mut self, mode: usize) {
        let (trace, parent, state) = (self.trace.clone(), self.parent.clone(), self.state.clone());
        self.context
            .on_register_read(CallbackId(0), move |owner, register| {
                state.reads.set(state.reads.get() + 1);
                trace.row(json!(["read", state.reads.get(), register.get_name()]));
                snapshot!(trace, "read-state", owner, &parent);
                variables!(trace, "read-variable", owner);
                if mode == 7 {
                    return Err("symbolization read failure".into());
                }
                if !state.read_fired.get() && matches!(mode, 8 | 9) {
                    state.read_fired.set(true);
                    if parent.is_mutable() {
                        nested(owner, &parent, &state, &trace, "read-nested")?;
                    }
                    if mode == 9 {
                        return Err("symbolization read failure".into());
                    }
                }
                if state.depth.get() == 0
                    && state.reads.get() == 2
                    && !state.read_fired.get()
                    && mode >= 16
                {
                    state.read_fired.set(true);
                    if mode != 16 {
                        nested(owner, &parent, &state, &trace, "preservation-nested")?;
                    }
                    if mode != 17 {
                        return Err("symbolization preservation read failure".into());
                    }
                }
                Ok(())
            });
        let (trace, parent, state) = (self.trace.clone(), self.parent.clone(), self.state.clone());
        self.context
            .on_register_write(CallbackId(0), move |owner, register, value| {
                state.writes.set(state.writes.get() + 1);
                trace.row(json!([
                    "write",
                    state.writes.get(),
                    register.get_name(),
                    number(value.clone())?
                ]));
                snapshot!(trace, "write-state", owner, &parent);
                variables!(trace, "write-variable", owner);
                if state.depth.get() == 0 && mode == 10 {
                    return Err("symbolization variable write failure".into());
                }
                if state.depth.get() == 0 && mode == 11 && state.writes.get() == 2 {
                    return Err("symbolization assignment write failure".into());
                }
                if state.depth.get() == 0 && !state.write_fired.get() && matches!(mode, 12 | 13) {
                    state.write_fired.set(true);
                    nested(owner, &parent, &state, &trace, "write-nested")?;
                    if mode == 13 {
                        return Err("symbolization nested write failure".into());
                    }
                }
                if state.depth.get() == 0 && !state.write_fired.get() && mode == 14 {
                    state.write_fired.set(true);
                    let vars = owner.symbolic_registry_mut()?.variables();
                    let (id, variable) = vars
                        .last_key_value()
                        .ok_or("Missing variable during mutation")?;
                    owner.set_concrete_register_variable(
                        variable,
                        if register.get_bit_size() == 1 {
                            0u32.into()
                        } else {
                            1u32.into()
                        },
                    )?;
                    trace.row(json!([
                        "variable-mutated",
                        id,
                        number(
                            owner
                                .symbolic_registry()?
                                .concrete_variable_value(variable)?
                        )?
                    ]));
                }
                if state.depth.get() == 0 && mode == 15 && state.writes.get() == 2 {
                    let expression = owner
                        .symbolic_register(&parent)?
                        .ok_or("Missing installed owner")?;
                    let root = AstContext::bitvector(
                        &owner.ast_context(),
                        0u32.into(),
                        parent.get_bit_size(),
                    )?;
                    expression.set_root(&root)?;
                    trace.row(json!(["owner-mutated", expression.id()]));
                    variables!(trace, "mutation-variable", owner);
                }
                Ok(())
            });
        let (trace, parent, state) = (self.trace.clone(), self.parent.clone(), self.state.clone());
        self.context
            .on_symbolic_simplification(CallbackId(0), move |owner, node| {
                let node = node.ok_or("Missing symbolic callback node")?;
                trace.row(json!([
                    "visit",
                    state.depth.get(),
                    node.node_type() as u32,
                    node.bitvector_size(),
                    number(node.evaluate())?
                ]));
                snapshot!(trace, "visit-state", owner, &parent);
                if state.depth.get() != 0 || state.symbolic_fired.replace(true) {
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
                    return Ok(None);
                }
                if mode == 3 {
                    nested(owner, &parent, &state, &trace, "symbolic-nested")?;
                }
                if matches!(mode, 2 | 4) {
                    state.depth.set(state.depth.get() + 1);
                    let root = AstContext::bitvector(&ast, 5u32.into(), 8)?;
                    let expression = owner.new_expression(Some(&root), "nested volatile".into())?;
                    state.kept_expressions.borrow_mut().push(expression.clone());
                    trace.row(json!(["nested-expression", expression.id()]));
                    state.depth.set(state.depth.get() - 1);
                    if mode == 4 {
                        return Err("symbolization symbolic failure".into());
                    }
                }
                Ok(Some(node.clone()))
            });
    }

    fn run(&mut self, request: &Request) -> Result<(), String> {
        if request.prepopulate != 0 {
            let target = if self.parent.is_mutable() {
                self.parent.clone()
            } else {
                self.context.register("x1")?
            };
            self.context.symbolize_register(&target, "prior".into())?;
        }
        self.trace.row(json!([
            "target",
            self.register.get_name(),
            self.register.get_id().0,
            self.register.get_bit_size(),
            self.parent.get_name(),
            self.parent.get_id().0,
            self.parent.get_bit_size(),
            self.register.is_mutable()
        ]));
        self.context
            .set_mode(Mode::AstOptimizations, request.optimized != 0);
        self.install(request.mode);
        snapshot!(self.trace, "before", self.context, &self.parent);
        let result = match self
            .context
            .symbolize_register(&self.register, "outer 雪".into())
        {
            Ok(variable) => {
                self.trace
                    .variable("result", &variable, self.context.symbolic_registry()?)?;
                Some(variable)
            }
            Err(error) => {
                self.trace.row(json!(["error", error]));
                None
            }
        };
        snapshot!(self.trace, "after", self.context, &self.parent);
        let owner = self.context.symbolic_register(&self.parent)?;
        if let Some(expression) = &owner {
            let root = expression.root()?;
            self.trace.row(json!([
                "owner",
                expression.id(),
                expression.kind(),
                expression.origin_register().get_name(),
                root.bitvector_size(),
                number(root.evaluate())?,
                root.is_symbolized()
            ]));
        } else {
            self.trace.row(json!(["owner", -1]));
        }
        variables!(self.trace, "live-variable", self.context);
        drop(result);
        drop(owner);
        snapshot!(self.trace, "released", self.context, &self.parent);
        self.context
            .remove_callback(CallbackKind::SymbolicSimplification, CallbackId(0))?;
        if matches!(request.mode, 7 | 9)
            || (matches!(request.mode, 16 | 18) && self.state.read_fired.get())
        {
            self.trace.row(json!([
                "retry-read",
                number(self.context.read_register(&self.parent, true)?)?
            ]));
        }
        if (request.mode == 10 && self.state.writes.get() != 0)
            || (request.mode == 11 && self.state.writes.get() >= 2)
            || (request.mode == 13 && self.state.write_fired.get())
        {
            self.context.write_register(
                &self.parent,
                &if self.parent.get_bit_size() == 1 {
                    0u32.into()
                } else {
                    3u32.into()
                },
                true,
            )?;
            self.trace.row(json!([
                "retry-write",
                number(self.context.read_register(&self.parent, false)?)?
            ]));
        }
        let root = AstContext::bitvector(&self.context.ast_context(), 0u32.into(), 8)?;
        let expression = self.context.new_expression(Some(&root), String::new())?;
        let variable = self.context.symbolic_registry_mut()?.new_variable(
            VariableKind::Undefined,
            0,
            8,
            "next variable".into(),
        )?;
        self.trace.row(json!([
            "next-ids",
            expression.id(),
            variable.borrow().get_id()
        ]));
        Ok(())
    }
}

struct Request {
    arch: Architecture,
    target: usize,
    mode: usize,
    optimized: u32,
    prepopulate: u32,
    seed: u32,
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
    let target_text = string("target")?;
    let target = ["parent", "subregister", "byte", "flag", "immutable"]
        .iter()
        .position(|value| *value == target_text)?;
    let mode_text = string("mode")?;
    let mode = MODES.iter().position(|value| *value == mode_text)?;
    let (optimized, prepopulate, seed) = (
        integer("optimized")?,
        integer("prepopulate")?,
        integer("seed")?,
    );
    (optimized < 2 && prepopulate < 2 && seed < 2 && !(arch == Architecture::Arm32 && target == 4))
        .then_some(Request {
            arch,
            target,
            mode,
            optimized,
            prepopulate,
            seed,
        })
}

/// Return ordered native-compatible observations for `request`, or invalid-request JSON text.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(request) = parse(&request) else {
        return Ok(INVALID.into());
    };
    let mut fixture = Fixture::new(request.arch, request.target, request.seed)?;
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
    fn selector_flags_retain_integer_and_duplicate_key_rules() {
        let base = r#"{"arch":"arm32","target":"parent","mode":"plain","optimized":0,"prepopulate":0,"seed":0}"#;
        assert!(parse(&base.replace("\"seed\":0", "\"seed\":-0")).is_some());
        assert!(parse(&base.replace("\"seed\":0", "\"seed\":999,\"seed\":0")).is_some());
        for token in ["true", "0.0", "0e0", "null", "-1", "2"] {
            assert!(parse(&base.replace("\"seed\":0", &format!("\"seed\":{token}"))).is_none());
        }
    }

    #[test]
    fn returned_variable_can_outlive_its_replaced_ast_value() -> Result<(), String> {
        let text = scenario(r#"{"arch":"aarch64","target":"parent","mode":"replace","optimized":0,"prepopulate":0,"seed":0}"#.into())?;
        let rows: Vec<Value> = serde_json::from_str(&text).map_err(|error| error.to_string())?;
        assert!(rows.contains(&json!(["owner", 0, 1, "x0", 64, 2, false])));
        assert!(rows.iter().any(|row| row[0] == "result"
            && row[6] == "error: AstContext::getVariableValue(): This symbolic variable is dead."));
        Ok(())
    }
}
