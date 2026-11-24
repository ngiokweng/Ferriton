//! Direct simplification observations through the binding-free ARM Context.
#![forbid(unsafe_code)]

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, CallbackKind};
use ferriton_ast_foundation_core::{
    AstContext, ContextHandle, LogicalOp, NodeHandle, NodeType, print_node,
};
use ferriton_numeric_core::BinaryOp;
use ferriton_symbolic_variable_core::VariableKind;
use num_bigint::BigUint;
use serde_json::{Value, json, value::RawValue};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::Rc,
};

const INVALID: &str = "\"invalid request\"";
const SS: CallbackKind = CallbackKind::SymbolicSimplification;

struct NativeJson;
impl serde_json::ser::Formatter for NativeJson {
    fn write_char_escape<W: std::io::Write + ?Sized>(
        &mut self,
        writer: &mut W,
        escape: serde_json::ser::CharEscape,
    ) -> std::io::Result<()> {
        use serde_json::ser::CharEscape;
        // Native observation strings spell every control byte with a Unicode escape.
        match escape {
            CharEscape::LineFeed => writer.write_all(b"\\u000a"),
            CharEscape::CarriageReturn => writer.write_all(b"\\u000d"),
            CharEscape::Tab => writer.write_all(b"\\u0009"),
            CharEscape::Backspace => writer.write_all(b"\\u0008"),
            CharEscape::FormFeed => writer.write_all(b"\\u000c"),
            other => serde_json::ser::CompactFormatter.write_char_escape(writer, other),
        }
    }
}

fn native_json(value: &Value) -> Result<String, String> {
    let mut bytes = Vec::new();
    let mut serializer = serde_json::Serializer::with_formatter(&mut bytes, NativeJson);
    serde::Serialize::serialize(value, &mut serializer).map_err(|error| error.to_string())?;
    String::from_utf8(bytes).map_err(|error| error.to_string())
}

fn number(value: BigUint) -> Result<Value, String> {
    serde_json::from_str(&value.to_string()).map_err(|error| error.to_string())
}

fn tag(node: &NodeHandle) -> &'static str {
    match node.node_type() {
        NodeType::BitVector => "bv",
        NodeType::Add => "add",
        NodeType::Xor => "xor",
        NodeType::Concat => "concat",
        NodeType::Zx => "zx",
        NodeType::Extract => "extract",
        NodeType::Equal => "equal",
        NodeType::Land => "land",
        NodeType::Reference => "reference",
        NodeType::Array => "array",
        NodeType::Store => "store",
        NodeType::Select => "select",
        NodeType::Integer => "integer",
        NodeType::Variable => "variable",
        NodeType::String => "string",
        _ => "other",
    }
}

#[derive(Clone, Default)]
struct Trace {
    rows: Rc<RefCell<Vec<Value>>>,
    owners: Rc<RefCell<[Option<NodeHandle>; 3]>>,
}

impl Trace {
    fn row(&self, row: Value) {
        self.rows.borrow_mut().push(row);
    }
    fn same(&self, node: &NodeHandle, slot: usize) -> bool {
        self.owners.borrow()[slot]
            .as_ref()
            .is_some_and(|owner| owner.ptr_eq(node))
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
            node.is_symbolized(),
            self.same(node, 0),
            self.same(node, 1),
            self.same(node, 2)
        ]));
        Ok(())
    }
    fn attempt(
        &self,
        ast: &ContextHandle,
        label: &str,
        result: Result<Option<NodeHandle>, String>,
        print: bool,
    ) -> Result<(), String> {
        match result {
            Err(error) => self.row(json!(["error", label, error])),
            Ok(result) => {
                self.node(label, result.as_ref(), 0)?;
                if let Some(node) = result.filter(|_| print) {
                    for representation in 0..3 {
                        ast.borrow_mut().set_representation(representation)?;
                        self.row(json!(["print", label, representation, print_node(&node)?]));
                    }
                    ast.borrow_mut().set_representation(0)?;
                }
            }
        }
        Ok(())
    }
}

struct Fixture {
    ctx: ArmContext,
    trace: Trace,
    calls: Rc<Cell<u32>>,
    input: NodeHandle,
    shared: NodeHandle,
    leaf: NodeHandle,
}

impl Fixture {
    fn new(arch: Architecture) -> Result<Self, String> {
        let mut ctx = ArmContext::new();
        ctx.set_architecture(arch);
        let a = ctx.ast_context();
        let leaf = AstContext::bitvector(&a, 3u32.into(), 8)?;
        let shared = AstContext::binary(
            &a,
            BinaryOp::Add,
            &leaf,
            &AstContext::bitvector(&a, 5u32.into(), 8)?,
        )?;
        Ok(Self {
            ctx,
            trace: Trace::default(),
            calls: Rc::new(Cell::new(0)),
            input: leaf.clone(),
            shared,
            leaf,
        })
    }
    fn remember(&self) {
        *self.trace.owners.borrow_mut() = [
            Some(self.input.clone()),
            Some(self.shared.clone()),
            Some(self.leaf.clone()),
        ];
    }
    fn graph(&mut self, shape: usize) -> Result<(), String> {
        let a = self.ctx.ast_context();
        self.input = match shape {
            0 => self.leaf.clone(),
            1 => self.shared.clone(),
            2 => AstContext::binary(&a, BinaryOp::Xor, &self.shared, &self.shared)?,
            3 => AstContext::concat(
                &a,
                &AstContext::zx(&a, 8, &self.leaf)?,
                &AstContext::extract(&a, 3, 0, &AstContext::bitvector(&a, 5u32.into(), 8)?)?,
            )?,
            4 => AstContext::logical_many(
                &a,
                LogicalOp::And,
                &[
                    AstContext::equal(
                        &a,
                        &self.shared,
                        &AstContext::bitvector(&a, 8u32.into(), 8)?,
                    )?,
                    AstContext::equal(&a, &self.leaf, &self.leaf)?,
                ],
            )?,
            5 => {
                let expression = self
                    .ctx
                    .new_expression_without_callbacks(&self.shared, String::new())?;
                AstContext::reference(&a, expression)?
            }
            6 | 10 => {
                let array = AstContext::array(&a, 8);
                let store = AstContext::store(&a, &array, 2u32.into(), &self.leaf)?;
                if shape == 6 {
                    AstContext::select(&a, &store, 2u32.into())?
                } else {
                    store
                }
            }
            7 => AstContext::array(&a, 8),
            8 => AstContext::integer(&a, 7u32.into()),
            9 => {
                let variable = self.ctx.symbolic_registry_mut()?.new_variable(
                    VariableKind::Undefined,
                    0,
                    8,
                    "source".into(),
                )?;
                let node = AstContext::variable(&a, variable)?;
                AstContext::update_variable(&a, "SymVar_0", 3u32.into())?;
                AstContext::binary(&a, BinaryOp::Add, &node, &self.leaf)?
            }
            11 => AstContext::string(&a, "metadata".into()),
            12 => {
                let mut root = self.leaf.clone();
                for _ in 0..64 {
                    root = AstContext::binary(
                        &a,
                        BinaryOp::Add,
                        &root,
                        &AstContext::bitvector(&a, 1u32.into(), 8)?,
                    )?;
                }
                root
            }
            _ => return Err("invalid graph selector".into()),
        };
        self.remember();
        Ok(())
    }
    fn caches(&self) -> Result<(), String> {
        for (label, node) in [
            ("input", &self.input),
            ("shared", &self.shared),
            ("leaf", &self.leaf),
        ] {
            self.trace.row(json!([
                "cache",
                label,
                number(node.get_hash())?,
                node.level(),
                node.is_logical(),
                node.parent_count()
            ]));
            for (index, child) in node.children().into_iter().enumerate() {
                let child = child.ok_or("missing fixture child")?;
                self.trace.row(json!([
                    "edge",
                    label,
                    index,
                    tag(&child),
                    child.bitvector_size(),
                    number(child.evaluate())?,
                    child.ptr_eq(&self.leaf),
                    child.ptr_eq(&self.shared)
                ]));
            }
        }
        Ok(())
    }
    fn invoke(&mut self, path: usize) -> Result<Option<NodeHandle>, String> {
        if path != 0 {
            self.ctx.process_ast_callbacks(SS, Some(&self.input))
        } else {
            self.ctx.simplify(Some(&self.input)).map(Some)
        }
    }
    fn add(&mut self, identity: u32, rule: usize) {
        let trace = self.trace.clone();
        let calls = self.calls.clone();
        self.ctx
            .on_symbolic_simplification(CallbackId(u64::from(identity)), move |owner, node| {
                calls.set(calls.get() + 1);
                trace.node("visit", node, identity)?;
                let Some(node) = node else { return Ok(None) };
                let a = owner.ast_context();
                if node.node_type() == NodeType::BitVector && matches!(rule, 1 | 4 | 5) {
                    let value = node.evaluate();
                    let value = match rule {
                        1 => value + 1u32,
                        4 => value * 2u32,
                        _ => value,
                    };
                    return AstContext::bitvector(&a, value, node.bitvector_size()).map(Some);
                }
                if rule == 2 && node.node_type() == NodeType::Xor {
                    let children = node.children();
                    if let (Some(Some(left)), Some(Some(right))) =
                        (children.first(), children.get(1))
                        && left.ptr_eq(right)
                    {
                        return AstContext::bitvector(&a, 0u32.into(), node.bitvector_size())
                            .map(Some);
                    }
                }
                if rule == 3 && trace.same(node, 0) {
                    return Ok(trace.owners.borrow()[2].clone());
                }
                Ok(Some(node.clone()))
            });
    }
    fn walk(&mut self, shape: usize, rule: usize, path: usize) -> Result<(), String> {
        self.graph(shape)?;
        if rule == 4 {
            self.add(0, 1);
            self.add(1, 4);
        } else {
            self.add(0, rule);
        }
        let result = self.invoke(path);
        self.trace
            .attempt(&self.ctx.ast_context(), "result", result, true)?;
        for (label, node) in [
            ("input", &self.input),
            ("shared", &self.shared),
            ("leaf", &self.leaf),
        ] {
            self.trace.node(label, Some(node), 0)?;
        }
        self.trace.row(json!(["calls", self.calls.get()]));
        self.caches()
    }
    fn failure(&mut self, kind: usize, target: usize, path: usize) -> Result<(), String> {
        self.graph(1)?;
        let a = self.ctx.ast_context();
        self.input = AstContext::binary(
            &a,
            BinaryOp::Add,
            &self.shared,
            &AstContext::bitvector(&a, 7u32.into(), 8)?,
        )?;
        self.remember();
        let can_fail = Rc::new(Cell::new(true));
        let (trace, calls, fail) = (self.trace.clone(), self.calls.clone(), can_fail.clone());
        self.ctx
            .on_symbolic_simplification(CallbackId(0), move |owner, node| {
                trace.node("visit", node, 0)?;
                let ordinal = calls.get();
                calls.set(ordinal + 1);
                if fail.get() && ordinal as usize == target {
                    match kind {
                        0 => return Err("fixture callback failure".into()),
                        1 => return Ok(None),
                        _ => {
                            return AstContext::bitvector(&owner.ast_context(), 9u32.into(), 16)
                                .map(Some);
                        }
                    }
                }
                let node = node.ok_or("missing fixture node")?;
                if node.node_type() == NodeType::BitVector {
                    return AstContext::bitvector(
                        &owner.ast_context(),
                        node.evaluate() + 1u32,
                        node.bitvector_size(),
                    )
                    .map(Some);
                }
                Ok(Some(node.clone()))
            });
        let result = self.invoke(path);
        self.trace.attempt(&a, "result", result, false)?;
        for (label, node) in [
            ("input", &self.input),
            ("shared", &self.shared),
            ("leaf", &self.leaf),
        ] {
            self.trace.node(label, Some(node), 0)?;
        }
        self.trace.row(json!(["calls", self.calls.get()]));
        can_fail.set(false);
        self.trace.attempt(
            &a,
            "retry",
            self.ctx.process_ast_callbacks(SS, Some(&self.leaf)),
            false,
        )?;
        self.caches()
    }
    fn nested(&mut self, kind: usize, path: usize) -> Result<(), String> {
        self.graph(1)?;
        let (trace, calls, active) = (self.trace.clone(), self.calls.clone(), Cell::new(false));
        self.ctx
            .on_symbolic_simplification(CallbackId(0), move |owner, node| {
                calls.set(calls.get() + 1);
                trace.node("visit", node, u32::from(active.get()))?;
                if !active.get() && node.is_some_and(|node| trace.same(node, 0)) {
                    active.set(true);
                    let a = owner.ast_context();
                    let child = AstContext::bitvector(&a, 9u32.into(), 8)?;
                    let result = if kind == 0 {
                        owner.process_ast_callbacks(SS, Some(&child))
                    } else {
                        owner.simplify(Some(&child)).map(Some)
                    };
                    trace.attempt(&a, "nested", result, false)?;
                    active.set(false);
                }
                Ok(node.cloned())
            });
        let result = self.invoke(path);
        self.trace
            .attempt(&self.ctx.ast_context(), "result", result, true)?;
        self.trace.row(json!(["calls", self.calls.get()]));
        Ok(())
    }
    fn management(&mut self, kind: usize, path: usize) -> Result<(), String> {
        self.graph(0)?;
        self.add(0, 1);
        self.add(0, 1);
        self.add(1, 4);
        if kind == 1 {
            self.ctx.remove_callback(SS, CallbackId(0))?;
        }
        if kind == 2 {
            self.ctx.clear_callbacks();
        }
        let result = self.invoke(path);
        self.trace
            .attempt(&self.ctx.ast_context(), "result", result, true)?;
        self.trace.row(json!(["calls", self.calls.get()]));
        if let Err(error) = self.ctx.remove_callback(SS, CallbackId(3)) {
            self.trace.row(json!(["remove-error", error]));
        }
        Ok(())
    }
    fn boundary(&mut self, kind: usize) -> Result<(), String> {
        self.graph(0)?;
        let a = self.ctx.ast_context();
        let result = match kind {
            0 => self.ctx.simplify(None).map(Some),
            1 => self.ctx.process_ast_callbacks(SS, None),
            2 => {
                self.add(0, 0);
                self.ctx.process_ast_callbacks(SS, None)
            }
            3 => self
                .ctx
                .process_ast_callbacks(CallbackKind::MemoryRead, Some(&self.leaf)),
            4 => {
                self.add(0, 0);
                self.ctx
                    .process_ast_callbacks(CallbackKind::MemoryRead, Some(&self.leaf))
            }
            5 => ArmContext::new().simplify(None).map(Some),
            6 => self
                .ctx
                .symbolic_registry_mut()?
                .simplify(Some(&self.leaf))
                .map(Some),
            7 => {
                let mut empty = ArmContext::new();
                let trace = self.trace.clone();
                empty.on_symbolic_simplification(CallbackId(0), move |_, node| {
                    trace.node("visit", node, 0)?;
                    Ok(node.cloned())
                });
                empty.process_ast_callbacks(SS, Some(&self.leaf))
            }
            8 | 9 => {
                self.ctx.on_register_read(CallbackId(0), |_, _| Ok(()));
                self.ctx.process_ast_callbacks(
                    if kind == 8 {
                        CallbackKind::MemoryRead
                    } else {
                        SS
                    },
                    if kind == 8 { Some(&self.leaf) } else { None },
                )
            }
            _ => return Err("invalid boundary selector".into()),
        };
        self.trace.attempt(&a, "result", result, true)?;
        if kind == 6 {
            self.trace.attempt(
                &a,
                "null",
                self.ctx.symbolic_registry_mut()?.simplify(None).map(Some),
                true,
            )?;
        }
        self.trace.row(json!(["calls", self.calls.get()]));
        Ok(())
    }
}

struct Request {
    arch: Architecture,
    family: String,
    a: usize,
    b: usize,
    c: usize,
}

fn parse(request: &str) -> Option<Request> {
    let fields: BTreeMap<String, &RawValue> = serde_json::from_str(request).ok()?;
    if fields.len() != 5 {
        return None;
    }
    let text = |key: &str| serde_json::from_str::<String>(fields.get(key)?.get()).ok();
    let integer = |key: &str| match fields.get(key)?.get() {
        "-0" => Some(0),
        value => serde_json::from_str::<usize>(value).ok(),
    };
    let arch = match text("arch")?.as_str() {
        "arm32" => Architecture::Arm32,
        "aarch64" => Architecture::Aarch64,
        _ => return None,
    };
    let (family, a, b, c) = (text("family")?, integer("a")?, integer("b")?, integer("c")?);
    let shape = match family.as_str() {
        "walk" => (13, 6, 2),
        "failure" => (3, 4, 2),
        "nested" => (2, 2, 1),
        "management" => (3, 2, 1),
        "boundary" => (10, 1, 1),
        _ => return None,
    };
    (a < shape.0 && b < shape.1 && c < shape.2).then_some(Request {
        arch,
        family,
        a,
        b,
        c,
    })
}

/// Return exact observation text for the bounded `request`, or invalid-request JSON text.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(r) = parse(&request) else {
        return Ok(INVALID.into());
    };
    let mut f = Fixture::new(r.arch)?;
    let result = match r.family.as_str() {
        "walk" => f.walk(r.a, r.b, r.c),
        "failure" => f.failure(r.a, r.b, r.c),
        "nested" => f.nested(r.a, r.b),
        "management" => f.management(r.a, r.b),
        _ => f.boundary(r.a),
    };
    if let Err(error) = result {
        return native_json(&json!([["fixture-error", error]]));
    }
    native_json(&Value::Array(f.trace.rows.borrow().clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn json_integer_tokens_and_last_duplicate_key_match_python() -> Result<(), String> {
        assert!(parse(r#"{"arch":"arm32","family":"walk","a":99,"a":0,"b":0,"c":-0}"#).is_some());
        for token in [
            "true",
            "0.0",
            "0e0",
            "null",
            "-1",
            "999999999999999999999999",
        ] {
            assert_eq!(
                scenario(format!(
                    r#"{{"arch":"arm32","family":"walk","a":{token},"b":0,"c":0}}"#
                ))?,
                INVALID
            );
        }
        Ok(())
    }
    #[test]
    fn child_failure_leaves_prior_replacement_and_retry_observable() -> Result<(), String> {
        let result = scenario(r#"{"arch":"aarch64","family":"failure","a":0,"b":3,"c":0}"#.into())?;
        let rows: Vec<Value> = serde_json::from_str(&result).map_err(|error| error.to_string())?;
        assert!(rows.contains(&json!(["error", "result", "fixture callback failure"])));
        assert!(rows.contains(&json!([
            "input", 0, "add", 8, 16, false, true, false, false
        ])));
        assert!(rows.contains(&json!(["retry", 0, "bv", 8, 4, false, false, false, false])));
        Ok(())
    }
}
