//! Differential adapter for fixed-address native array memory.
#![forbid(unsafe_code)]

use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::MemoryState;
use ferriton_arm32_core::Arm32Cpu;
use ferriton_ast_foundation_core::{
    AstContext, ContextHandle, ExpressionHandle, MemoryAccess, NodeHandle, SymbolicRegistry,
    VariableHandle, print_node,
};
use ferriton_modes_core::{Mode, Modes};
use num_bigint::BigUint;
use pyo3::exceptions::{PyKeyError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyBytes, PyDict, PyInt, PyList, PyString};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

fn invalid() -> PyErr {
    PyValueError::new_err("invalid request")
}

fn native(error: String) -> PyErr {
    // The CPU's legacy observer uses a C++ exception class prefix.
    let message = error
        .strip_prefix("Register:")
        .or_else(|| error.strip_prefix("Cpu:"))
        .or_else(|| {
            error
                .strip_prefix("MemoryAccess:")
                .filter(|s| s.starts_with("MemoryAccess::"))
        })
        .unwrap_or(&error);
    PyTypeError::new_err(message.to_owned())
}

fn unsigned(value: &Bound<'_, PyAny>, bits: u32) -> PyResult<BigUint> {
    let value = value.cast_exact::<PyInt>().map_err(|_| invalid())?;
    if bits <= 64 {
        let number = value.extract::<u64>().map_err(|_| invalid())?;
        if u64::BITS - number.leading_zeros() > bits {
            return Err(invalid());
        }
        return Ok(BigUint::from(number));
    }
    let number = value.extract::<BigUint>().map_err(|_| invalid())?;
    if number.bits() > u64::from(bits) {
        return Err(invalid());
    }
    Ok(number)
}

fn small(op: &Bound<'_, PyDict>, field: &str, bits: u32) -> PyResult<u64> {
    let value = op
        .get_item(field)?
        .ok_or_else(|| PyKeyError::new_err(field.to_owned()))?;
    let number = value
        .cast_exact::<PyInt>()
        .map_err(|_| invalid())?
        .extract::<u64>()
        .map_err(|_| invalid())?;
    if u64::BITS - number.leading_zeros() > bits {
        return Err(invalid());
    }
    Ok(number)
}

fn access(op: &Bound<'_, PyDict>) -> PyResult<MemoryAccess> {
    MemoryAccess::new(small(op, "addr", 64)?, small(op, "size", 32)? as u32).map_err(native)
}

fn byte_access(op: &Bound<'_, PyDict>) -> PyResult<MemoryAccess> {
    MemoryAccess::new(small(op, "addr", 64)?, 1).map_err(native)
}

fn hex(value: &BigUint) -> String {
    format!("0x{value:x}")
}

fn node_state(node: &NodeHandle) -> PyResult<Value> {
    Ok(json!({
        "kind": node.node_type() as u32, "width": node.bitvector_size(),
        "array": node.is_array(), "logical": node.is_logical(),
        "symbolized": node.is_symbolized(), "value": hex(&node.evaluate()),
        "hash": hex(&node.get_hash()), "level": node.level(),
        "text": print_node(node).map_err(native)?,
    }))
}

fn expression_state(expression: &ExpressionHandle) -> PyResult<Value> {
    let origin = expression.is_memory().then(|| {
        let memory = expression.origin_memory();
        (memory.address(), memory.size())
    });
    Ok(json!({
        "id": expression.id(), "kind": expression.kind(), "comment": expression.comment(),
        "origin": origin, "ast": node_state(&expression.root().map_err(native)?)?,
    }))
}

fn get<'py>(op: &Bound<'py, PyDict>, key: &str) -> PyResult<Bound<'py, PyAny>> {
    op.get_item(key)?
        .ok_or_else(|| PyKeyError::new_err(key.to_owned()))
}

fn label(op: &Bound<'_, PyDict>, key: &str) -> PyResult<String> {
    get(op, key)?.extract().map_err(|_| invalid())
}

struct Session<C> {
    cpu: C,
    context: ContextHandle,
    modes: Rc<RefCell<Modes>>,
    engine: SymbolicRegistry,
    variables: HashMap<String, VariableHandle>,
    expressions: HashMap<String, ExpressionHandle>,
    nodes: HashMap<String, NodeHandle>,
    // Mirror Python's loop locals: a later ID snapshot can see their live owners.
    observed_node: Option<NodeHandle>,
    observed_expression: Option<ExpressionHandle>,
}

impl<C: MemoryState> Session<C> {
    fn new(cpu: C) -> Self {
        let modes = AstContext::default_modes();
        let context = AstContext::shared(modes.clone());
        let engine = SymbolicRegistry::new(modes.clone(), context.clone());
        Self {
            cpu,
            context,
            modes,
            engine,
            variables: HashMap::new(),
            expressions: HashMap::new(),
            nodes: HashMap::new(),
            observed_node: None,
            observed_expression: None,
        }
    }

    fn literal(&self, op: &Bound<'_, PyDict>) -> PyResult<NodeHandle> {
        let value = unsigned(&get(op, "value")?, 512)?;
        let width = small(op, "width", 32)? as u32;
        AstContext::bitvector(&self.context, value, width).map_err(native)
    }

    fn execute(&mut self, op: &Bound<'_, PyDict>) -> PyResult<Value> {
        let operation = label(op, "op")?;
        match operation.as_str() {
            "mode" => {
                let mode = match label(op, "name")?.as_str() {
                    "ALIGNED_MEMORY" => Mode::AlignedMemory,
                    "ONLY_ON_SYMBOLIZED" => Mode::OnlyOnSymbolized,
                    "AST_OPTIMIZATIONS" => Mode::AstOptimizations,
                    "MEMORY_ARRAY" => Mode::MemoryArray,
                    "SYMBOLIZE_LOAD" => Mode::SymbolizeLoad,
                    "SYMBOLIZE_STORE" => Mode::SymbolizeStore,
                    _ => return Err(invalid()),
                };
                let flag = get(op, "enable")?;
                let enable = flag.cast_exact::<PyBool>().map_err(|_| {
                    PyTypeError::new_err(
                        "TritonContext::setMode(): Expects an boolean flag as second argument.",
                    )
                })?;
                self.modes.borrow_mut().set_mode(mode, enable.is_true());
            }
            "representation" => {
                let value = match label(op, "name")?.as_str() {
                    "SMT" => 0,
                    "PYTHON" => 1,
                    "PCODE" => 2,
                    _ => return Err(invalid()),
                };
                self.context
                    .borrow_mut()
                    .set_representation(value)
                    .map_err(native)?;
            }
            "write" | "write_byte" => {
                let (memory, bits) = if operation == "write" {
                    (access(op)?, 512)
                } else {
                    (byte_access(op)?, 8)
                };
                let value = unsigned(&get(op, "value")?, bits)?;
                self.engine
                    .write_concrete_memory(&mut self.cpu, &memory, &value)
                    .map_err(native)?;
            }
            "write_area" => {
                let addr = small(op, "addr", 64)?;
                let bytes = op
                    .py()
                    .get_type::<PyBytes>()
                    .call_method1("fromhex", (get(op, "data")?,))?;
                let bytes = bytes.cast::<PyBytes>()?.as_bytes();
                self.engine
                    .write_concrete_memory_area(&mut self.cpu, addr, bytes)
                    .map_err(native)?;
            }
            "read" => {
                let mem = access(op)?;
                let value = self
                    .cpu
                    .read_concrete_memory_value(mem.address(), mem.size() as usize)
                    .map_err(native)?;
                return Ok(json!(hex(&value)));
            }
            "read_area" => {
                let size = small(op, "size", 8)? as usize;
                if size > 128 {
                    return Err(invalid());
                }
                let bytes = self
                    .cpu
                    .read_concrete_memory_area(small(op, "addr", 64)?, size);
                let data = PyBytes::new(op.py(), &bytes)
                    .call_method0("hex")?
                    .extract::<String>()?;
                return Ok(json!(data));
            }
            "defined" => {
                let mem = access(op)?;
                return Ok(json!(
                    self.cpu
                        .is_concrete_memory_defined(mem.address(), mem.size() as usize)
                ));
            }
            "clear_concrete" => {
                let mem = access(op)?;
                self.cpu
                    .clear_concrete_memory(mem.address(), mem.size() as usize);
            }
            "symbolize" => {
                let mem = access(op)?;
                let alias = match op.get_item("alias")? {
                    Some(value) => value.cast_exact::<PyString>().map_err(|_| PyTypeError::new_err(
                        "TritonContext::symbolizeMemory(): Expects a sting as second argument."
                    ))?.extract::<String>()?.split('\0').next().unwrap_or_default().to_owned(),
                    None => String::new(),
                };
                let variable = self
                    .engine
                    .symbolize_memory(&mut self.cpu, &mem, alias)
                    .map_err(native)?;
                let value = self
                    .engine
                    .concrete_variable_value(&variable)
                    .map_err(native)?;
                self.variables.insert(label(op, "as")?, variable.clone());
                let variable = variable.borrow();
                return Ok(json!({
                    "id": variable.get_id(), "name": variable.get_name(),
                    "kind": variable.get_type() as u32, "origin": variable.get_origin(),
                    "width": variable.get_size(), "alias": variable.get_alias(),
                    "value": hex(&value),
                }));
            }
            "set_variable" => {
                let variable = self.variables.get(&label(op, "var")?).ok_or_else(invalid)?;
                let value = unsigned(&get(op, "value")?, 512)?;
                self.engine
                    .set_concrete_memory_variable(&mut self.cpu, variable, value)
                    .map_err(native)?;
            }
            "new_expr" => {
                let root = if op.contains("node")? {
                    self.nodes
                        .get(&label(op, "node")?)
                        .ok_or_else(invalid)?
                        .clone()
                } else {
                    self.literal(op)?
                };
                self.observed_node.replace(root.clone());
                let expression = self
                    .engine
                    .new_expression(Some(&root), 2, String::new())
                    .map_err(native)?;
                self.observed_expression.replace(expression.clone());
                self.expressions
                    .insert(label(op, "as")?, expression.clone());
                return expression_state(&expression);
            }
            "assign" | "replace_expr_ast" | "expr" => {
                let expression = self
                    .expressions
                    .get(&label(op, "expr")?)
                    .ok_or_else(invalid)?;
                match operation.as_str() {
                    "assign" => self
                        .engine
                        .assign_memory_expression(&mut self.cpu, expression, &access(op)?)
                        .map_err(native)?,
                    "replace_expr_ast" => {
                        self.observed_expression.replace(expression.clone());
                        expression.set_root(&self.literal(op)?).map_err(native)?;
                        return expression_state(expression);
                    }
                    _ => return expression_state(expression),
                }
            }
            "cell" => {
                let expression = self.engine.symbolic_memory_byte(small(op, "addr", 64)?);
                self.observed_expression.clone_from(&expression);
                if let Some(expression) = expression {
                    if op.contains("as")? {
                        self.expressions
                            .insert(label(op, "as")?, expression.clone());
                    }
                    return expression_state(&expression);
                }
            }
            "map" => {
                let rows = self
                    .engine
                    .symbolic_memory()
                    .iter()
                    .map(|(address, expression)| {
                        Ok(json!([address, expression_state(expression)?]))
                    })
                    .collect::<PyResult<Vec<_>>>()?;
                return Ok(json!(rows));
            }
            "expression_ids" => {
                let mut ids: Vec<_> = self.engine.expressions().into_keys().collect();
                ids.sort_unstable();
                return Ok(json!(ids));
            }
            "memory_ast" => {
                let node = self
                    .engine
                    .memory_ast(&self.cpu, &access(op)?)
                    .map_err(native)?;
                self.observed_node.replace(node.clone());
                if op.contains("as")? {
                    self.nodes.insert(label(op, "as")?, node.clone());
                }
                return node_state(&node);
            }
            "saved_ast" => {
                return node_state(self.nodes.get(&label(op, "node")?).ok_or_else(invalid)?);
            }
            "value" => {
                let value = self
                    .engine
                    .symbolic_memory_value(&self.cpu, &access(op)?)
                    .map_err(native)?;
                return Ok(json!(hex(&value)));
            }
            "value_byte" => {
                let value = self
                    .engine
                    .symbolic_memory_byte_value(&self.cpu, small(op, "addr", 64)?)
                    .map_err(native)?;
                return Ok(json!(format!("0x{value:x}")));
            }
            "symbolized" => return Ok(json!(self.engine.is_memory_symbolized(&access(op)?))),
            "concretize" => self
                .engine
                .concretize_memory(&self.cpu, &access(op)?)
                .map_err(native)?,
            "concretize_byte" => self
                .engine
                .concretize_memory_byte(&self.cpu, small(op, "addr", 64)?)
                .map_err(native)?,
            "concretize_all" => self.engine.concretize_all_memory(),
            _ => return Err(invalid()),
        }
        Ok(Value::Null)
    }

    fn observe(&mut self, ops: &Bound<'_, PyList>) -> PyResult<Vec<Value>> {
        ops.iter()
            .map(
                |op| match self.execute(op.cast_exact::<PyDict>().map_err(|_| invalid())?) {
                    Ok(value) => Ok(json!({"ok": value})),
                    Err(error) if error.is_instance_of::<PyTypeError>(op.py()) => {
                        Ok(json!({"error": error.value(op.py()).str()?.extract::<String>()?}))
                    }
                    Err(error) => Err(error),
                },
            )
            .collect()
    }
}

fn run(py: Python<'_>, request: &str) -> PyResult<Vec<Value>> {
    let data = py.import("json")?.call_method1("loads", (request,))?;
    let data = data.cast_exact::<PyDict>().map_err(|_| invalid())?;
    let ops = get(data, "ops")?;
    let ops = ops.cast_exact::<PyList>().map_err(|_| invalid())?;
    if ops.len() > 256 || ops.iter().any(|op| op.cast_exact::<PyDict>().is_err()) {
        return Err(invalid());
    }
    match label(data, "arch")?.as_str() {
        "arm32" => Session::new(Arm32Cpu::new()).observe(ops),
        "aarch64" => Session::new(Aarch64Cpu::new()).observe(ops),
        _ => Err(invalid()),
    }
}

/// Run the recorded memory scenarios with the requested Rust ARM CPU.
pub fn scenario(request: String) -> Result<String, String> {
    Python::initialize();
    let rows = Python::attach(|py| run(py, &request).ok());
    match rows {
        Some(rows) => serde_json::to_string(&rows).map_err(|error| format!("ValueError: {error}")),
        None => Ok("\"invalid request\"".into()),
    }
}
