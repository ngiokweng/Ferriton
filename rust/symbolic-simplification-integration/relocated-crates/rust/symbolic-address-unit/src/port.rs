//! Differential adapter for direct ARM LEA construction and symbolic array reads.
#![forbid(unsafe_code)]

use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::{
    Immediate, MemoryState, Register, RegisterId, RegisterSource, RegisterState,
};
use ferriton_arm32_core::Arm32Cpu;
use ferriton_ast_foundation_core::{
    AstContext, MemoryAccess, NodeHandle, SymbolicRegistry, VariableHandle, print_node,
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
    let message = error
        .strip_prefix("Cpu:")
        .or_else(|| error.strip_prefix("Register:"))
        .unwrap_or(&error);
    PyTypeError::new_err(message.to_owned())
}

fn get<'py>(op: &Bound<'py, PyDict>, key: &str) -> PyResult<Bound<'py, PyAny>> {
    op.get_item(key)?
        .ok_or_else(|| PyKeyError::new_err(key.to_owned()))
}

fn label(op: &Bound<'_, PyDict>, key: &str) -> PyResult<String> {
    get(op, key)?.extract().map_err(|_| invalid())
}

fn small(op: &Bound<'_, PyDict>, key: &str, bits: u32) -> PyResult<u64> {
    let field = get(op, key)?;
    let value = if let Ok(integer) = field.cast_exact::<PyInt>() {
        integer.extract::<u64>().map_err(|_| invalid())?
    } else if let Ok(string) = field.cast_exact::<PyString>() {
        let string = string.extract::<String>().map_err(|_| invalid())?;
        if let Some(hex) = string.strip_prefix("0x") {
            u64::from_str_radix(hex, 16).map_err(|_| invalid())?
        } else {
            string.parse::<u64>().map_err(|_| invalid())?
        }
    } else {
        return Err(invalid());
    };
    if u64::BITS - value.leading_zeros() > bits {
        return Err(invalid());
    }
    Ok(value)
}

fn hex(value: &BigUint) -> String {
    format!("0x{value:x}")
}

fn register_state(register: &Register) -> Value {
    json!({
        "id": register.get_id().0, "name": register.get_name(), "bits": register.get_bit_size(),
        "size": register.get_size(), "mutable": register.is_mutable(),
    })
}

fn immediate_state(value: &Immediate) -> Value {
    json!({
        "value": format!("0x{:x}", value.get_value()),
        "bits": value.get_bit_size(), "size": value.get_size(),
    })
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

fn memory_state(memory: &MemoryAccess) -> PyResult<Value> {
    Ok(json!({
        "address": format!("0x{:x}", memory.address()), "size": memory.size(),
        "bits": memory.bit_size(), "base": register_state(memory.base()),
        "index": register_state(memory.index()), "segment": register_state(memory.segment()),
        "displacement": immediate_state(memory.displacement()),
        "scale": immediate_state(memory.scale()),
        "lea": memory.lea().as_ref().map(node_state).transpose()?,
    }))
}

trait NamedCpu: MemoryState + RegisterState + RegisterSource {
    fn named_register(&self, name: &str) -> Result<Register, String>;
}

impl NamedCpu for Arm32Cpu {
    fn named_register(&self, name: &str) -> Result<Register, String> {
        let id = self
            .register(name)
            .map_err(|_| {
                "Cpu:Arm32Cpu::getRegister(): Invalid register for this architecture.".to_owned()
            })?
            .id();
        Register::from_cpu(self, RegisterId(id))
    }
}

impl NamedCpu for Aarch64Cpu {
    fn named_register(&self, name: &str) -> Result<Register, String> {
        let id = self
            .register(name)
            .map_err(|_| {
                "Cpu:AArch64Cpu::getRegister(): Invalid register for this architecture.".to_owned()
            })?
            .id();
        Register::from_cpu(self, RegisterId(id))
    }
}

struct Session<C: NamedCpu> {
    cpu: C,
    modes: Rc<RefCell<Modes>>,
    engine: SymbolicRegistry,
    variables: HashMap<String, VariableHandle>,
    memories: HashMap<String, MemoryAccess>,
}

impl<C: NamedCpu> Session<C> {
    fn new(cpu: C) -> Self {
        let modes = AstContext::default_modes();
        let context = AstContext::shared(modes.clone());
        let engine = SymbolicRegistry::new(modes.clone(), context.clone());
        Self {
            cpu,
            modes,
            engine,
            variables: HashMap::new(),
            memories: HashMap::new(),
        }
    }

    fn execute(&mut self, op: &Bound<'_, PyDict>) -> PyResult<Value> {
        match label(op, "op")?.as_str() {
            "write_reg" => {
                let register = self
                    .cpu
                    .named_register(&label(op, "name")?)
                    .map_err(native)?;
                let value = BigUint::from(small(op, "value", register.get_bit_size())?);
                self.cpu
                    .write_concrete_register_value(register.get_id(), &value)
                    .map_err(native)?;
            }
            "symbolize_reg" => {
                let register = self
                    .cpu
                    .named_register(&label(op, "name")?)
                    .map_err(native)?;
                let alias = op
                    .get_item("alias")?
                    .and_then(|value| value.extract::<String>().ok())
                    .unwrap_or_default();
                let variable = self
                    .engine
                    .symbolize_register(&mut self.cpu, &register, alias)
                    .map_err(native)?;
                let value = self
                    .engine
                    .concrete_variable_value(&variable)
                    .map_err(native)?;
                let key = label(op, "as_").or_else(|_| label(op, "as"))?;
                self.variables.insert(key, variable.clone());
                let variable = variable.borrow();
                return Ok(json!({
                    "id": variable.get_id(), "name": variable.get_name(),
                    "kind": variable.get_type() as u32, "origin": variable.get_origin(),
                    "width": variable.get_size(), "alias": variable.get_alias(),
                    "value": hex(&value),
                }));
            }
            "set_var" => {
                let variable = self
                    .variables
                    .get(&label(op, "var")?)
                    .ok_or_else(invalid)?
                    .clone();
                let value = BigUint::from(small(op, "value", 64)?);
                self.engine
                    .set_concrete_register_variable(&mut self.cpu, &variable, value)
                    .map_err(native)?;
            }
            "mode" => {
                let mode = match label(op, "name")?.as_str() {
                    "MEMORY_ARRAY" => Mode::MemoryArray,
                    "SYMBOLIZE_LOAD" => Mode::SymbolizeLoad,
                    _ => return Err(invalid()),
                };
                let enable = get(op, "enable")?
                    .cast_exact::<PyBool>()
                    .map_err(|_| {
                        PyTypeError::new_err(
                            "TritonContext::setMode(): Expects an boolean flag as second argument.",
                        )
                    })?
                    .is_true();
                self.modes.borrow_mut().set_mode(mode, enable);
            }
            "write_area" => {
                let address = small(op, "addr", 64)?;
                let bytes = op
                    .py()
                    .get_type::<PyBytes>()
                    .call_method1("fromhex", (get(op, "data")?,))?;
                let bytes = bytes.cast::<PyBytes>()?.as_bytes().to_vec();
                self.engine
                    .write_concrete_memory_area(&mut self.cpu, address, &bytes)
                    .map_err(native)?;
            }
            "new_mem" => {
                let address = small(op, "addr", 64)?;
                let size = small(op, "size", 32)? as u32;
                let mut memory = MemoryAccess::new(address, size).map_err(native)?;
                if let Some(name) = op.get_item("base")? {
                    let name = name.extract::<String>().map_err(|_| invalid())?;
                    *memory.base_mut() = self.cpu.named_register(&name).map_err(native)?;
                }
                if let Some(name) = op.get_item("index")? {
                    let name = name.extract::<String>().map_err(|_| invalid())?;
                    *memory.index_mut() = self.cpu.named_register(&name).map_err(native)?;
                }
                if op.contains("displacement")? {
                    *memory.displacement_mut() =
                        Immediate::new(small(op, "displacement", 64)?, 4).map_err(native)?;
                }
                if op.contains("scale")? {
                    *memory.scale_mut() =
                        Immediate::new(small(op, "scale", 64)?, 4).map_err(native)?;
                }
                self.memories.insert(label(op, "key")?, memory);
            }
            "init_lea" => {
                let key = label(op, "memory")?;
                let memory = self.memories.get_mut(&key).ok_or_else(invalid)?;
                self.engine
                    .init_lea_ast(&mut self.cpu, memory)
                    .map_err(native)?;
                return memory_state(memory);
            }
            "memory_state" => {
                return memory_state(
                    self.memories
                        .get(&label(op, "memory")?)
                        .ok_or_else(invalid)?,
                );
            }
            "memory_ast" => {
                let memory = self
                    .memories
                    .get(&label(op, "memory")?)
                    .ok_or_else(invalid)?
                    .clone();
                let node = self.engine.memory_ast(&self.cpu, &memory).map_err(native)?;
                return node_state(&node);
            }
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
    let parsed = py.import("json")?.call_method1("loads", (request,))?;
    let data = parsed.cast_exact::<PyDict>().map_err(|_| invalid())?;
    let ops_field = get(data, "ops")?;
    let ops = ops_field.cast_exact::<PyList>().map_err(|_| invalid())?;
    if ops.len() > 256 || ops.iter().any(|op| op.cast_exact::<PyDict>().is_err()) {
        return Err(invalid());
    }
    match label(data, "arch")?.as_str() {
        "arm32" => Session::new(Arm32Cpu::new()).observe(ops),
        "aarch64" => Session::new(Aarch64Cpu::new()).observe(ops),
        _ => Err(invalid()),
    }
}

pub fn scenario(request: String) -> Result<String, String> {
    Python::initialize();
    let rows = Python::attach(|py| run(py, &request).ok());
    rows.map_or_else(
        || Ok("\"invalid request\"".into()),
        |rows| serde_json::to_string(&rows).map_err(|error| format!("ValueError: {error}")),
    )
}
