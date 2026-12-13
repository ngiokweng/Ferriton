//! Native symbolic evidence, source policies, guarded formulas and saved solving.

use crate::request::{RunSettings, SliceLimits};
use ferriton::ast::{AstContext, ExpressionHandle, NodeType, VariableHandle};
use ferriton::modes::Mode;
use ferriton::numeric::{BinaryOp, UnaryOp};
use ferriton::solver::{Model, SolverStatus};
use ferriton::{ArmContext, CallbackContext, InstructionHandle, MemoryAccess, NodeHandle};
use indexmap::IndexMap;
use num_bigint::BigUint;
use num_traits::{One, Zero};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

type Schedule = HashMap<String, Vec<(usize, RunSettings)>>;

#[derive(Default)]
struct Capture {
    index: usize,
    instruction: u64,
    root: Option<String>,
    value: Option<String>,
    bytes: Vec<Value>,
    observation_available: Option<bool>,
    conditions: usize,
    addresses: usize,
}

#[derive(Clone, Hash, PartialEq, Eq)]
enum AstKey {
    Constant(u32, BigUint),
    Operation(&'static str, u32, Vec<String>),
}

/// Retain one instruction interval's native SSA graph and explicit applicability guards.
#[derive(Clone)]
pub(super) struct SymbolicObserver {
    settings: RunSettings,
    pub(super) schedule: Rc<Schedule>,
    captures: Vec<Rc<Capture>>,
    missing_outputs: HashMap<String, String>,
    edges: usize,
    nodes: IndexMap<String, Rc<Value>>,
    structures: HashMap<Rc<AstKey>, String>,
    pending: Vec<Value>,
    variables: BTreeMap<String, VariableHandle>,
    conditions: Vec<Value>,
    addresses: Vec<Value>,
    native_conditions: Vec<(Value, NodeHandle, u64)>,
    native_addresses: Vec<(Value, NodeHandle, u64)>,
    loads: Vec<(NodeHandle, String)>,
    current: Value,
    root: Option<String>,
    target_ast: Option<NodeHandle>,
    value: Option<String>,
    target_bytes: Vec<Value>,
    unavailable_memory: HashSet<u64>,
    zero_initialized_memory: bool,
    initialized: bool,
    instructions: u64,
    ast_work: u64,
    scratch: u64,
    deadline: Instant,
    last_success: Option<String>,
    committed: usize,
    path_count: usize,
    advisory: bool,
}

fn text<'a>(value: &'a Value, field: &str) -> Result<&'a str, String> {
    value[field]
        .as_str()
        .ok_or_else(|| format!("invalid_formula: {field} requires text"))
}

fn number(value: &str, width: u32) -> Result<BigUint, String> {
    let (radix, digits) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
        .map_or((10, value), |digits| (16, digits));
    if digits.is_empty()
        || digits.len() > 1024
        || !digits.bytes().all(|byte| {
            if radix == 16 {
                byte.is_ascii_hexdigit()
            } else {
                byte.is_ascii_digit()
            }
        })
    {
        return Err("invalid_number: expected unsigned decimal or hexadecimal text".into());
    }
    let value = BigUint::parse_bytes(digits.as_bytes(), radix).ok_or("invalid_number")?;
    if width == 0 || width > 512 || value.bits() > u64::from(width) {
        return Err("number_overflow: value exceeds width".into());
    }
    Ok(value)
}

fn address(value: &Value) -> Result<u64, String> {
    let text = value
        .as_str()
        .ok_or("invalid_address: expected hexadecimal text")?;
    u64::from_str_radix(
        text.strip_prefix("0x")
            .ok_or("invalid_address: expected hexadecimal text")?,
        16,
    )
    .map_err(|_| "invalid_address: address exceeds u64".into())
}

fn position(row: &Value) -> Value {
    json!({"executionId":row["executionId"], "sourceLine":row["sourceLine"], "absoluteAddress":row["absoluteAddress"]})
}

fn positioned(mut value: Value, row: &Value) -> Value {
    value
        .as_object_mut()
        .unwrap()
        .extend(position(row).as_object().unwrap().clone());
    value
}

fn op_name(kind: NodeType) -> &'static str {
    match kind {
        NodeType::Assert => "ASSERT",
        NodeType::Bswap => "BSWAP",
        NodeType::Add => "BVADD",
        NodeType::And => "BVAND",
        NodeType::Ashr => "BVASHR",
        NodeType::Lshr => "BVLSHR",
        NodeType::Mul => "BVMUL",
        NodeType::Nand => "BVNAND",
        NodeType::Neg => "BVNEG",
        NodeType::Nor => "BVNOR",
        NodeType::Not => "BVNOT",
        NodeType::Or => "BVOR",
        NodeType::Rol => "BVROL",
        NodeType::Ror => "BVROR",
        NodeType::Sdiv => "BVSDIV",
        NodeType::Sge => "BVSGE",
        NodeType::Sgt => "BVSGT",
        NodeType::Shl => "BVSHL",
        NodeType::Sle => "BVSLE",
        NodeType::Slt => "BVSLT",
        NodeType::Smod => "BVSMOD",
        NodeType::Srem => "BVSREM",
        NodeType::Sub => "BVSUB",
        NodeType::Udiv => "BVUDIV",
        NodeType::Uge => "BVUGE",
        NodeType::Ugt => "BVUGT",
        NodeType::Ule => "BVULE",
        NodeType::Ult => "BVULT",
        NodeType::Urem => "BVUREM",
        NodeType::Xnor => "BVXNOR",
        NodeType::Xor => "BVXOR",
        NodeType::BitVector => "BV",
        NodeType::Compound => "COMPOUND",
        NodeType::Concat => "CONCAT",
        NodeType::Declare => "DECLARE",
        NodeType::Distinct => "DISTINCT",
        NodeType::Equal => "EQUAL",
        NodeType::Extract => "EXTRACT",
        NodeType::Forall => "FORALL",
        NodeType::Iff => "IFF",
        NodeType::Integer => "INTEGER",
        NodeType::Ite => "ITE",
        NodeType::Land => "LAND",
        NodeType::Let => "LET",
        NodeType::Lnot => "LNOT",
        NodeType::Lor => "LOR",
        NodeType::Lxor => "LXOR",
        NodeType::Reference => "REFERENCE",
        NodeType::String => "STRING",
        NodeType::Sx => "SX",
        NodeType::Variable => "VARIABLE",
        NodeType::Zx => "ZX",
        NodeType::Array => "ARRAY",
        NodeType::Select => "SELECT",
        NodeType::Store => "STORE",
    }
}

impl SymbolicObserver {
    /// Create an empty bounded observer for one immutable analysis request.
    pub(super) fn new(settings: &RunSettings) -> Self {
        let deadline = Instant::now()
            + Duration::from_millis(settings.limits.clone().unwrap_or_default().millis);
        let mut settings = settings.clone();
        let mut schedule = Schedule::new();
        for (index, target) in settings.targets.drain(..).enumerate() {
            schedule
                .entry(target.execution().into())
                .or_default()
                .push((index, target.settings()));
        }
        Self {
            settings,
            schedule: Rc::new(schedule),
            captures: Vec::new(),
            missing_outputs: HashMap::new(),
            edges: 0,
            nodes: IndexMap::new(),
            structures: HashMap::new(),
            pending: vec![],
            variables: BTreeMap::new(),
            conditions: vec![],
            addresses: vec![],
            native_conditions: vec![],
            native_addresses: vec![],
            loads: vec![],
            current: Value::Null,
            root: None,
            target_ast: None,
            value: None,
            target_bytes: vec![],
            unavailable_memory: HashSet::new(),
            zero_initialized_memory: true,
            initialized: false,
            instructions: 0,
            ast_work: 0,
            scratch: 0,
            deadline,
            last_success: None,
            committed: 0,
            path_count: 0,
            advisory: false,
        }
    }

    /// Charge all symbolic work to the caller's original cumulative deadline.
    pub(super) fn set_deadline(&mut self, deadline: Instant) {
        self.deadline = self.deadline.min(deadline);
    }

    /// Retain whether the replay starts at the virtual image's original entry.
    pub(super) fn set_initial_memory(&mut self, zero_initialized: bool) {
        self.zero_initialized_memory = zero_initialized;
    }

    /// Retain stopped replay evidence without attempting an unrelated derived operation.
    pub(super) fn suppress_derivation(&mut self) {
        self.settings.solving = None;
        self.settings.simplification = None;
        self.settings.synthesis = None;
    }

    /// Describe the already committed graph even when native replay failed before sealing.
    pub(super) fn retained_summary(&self) -> Result<Value, String> {
        self.summary()
    }

    fn limits(&self) -> SliceLimits {
        self.settings.limits.clone().unwrap_or_default()
    }
    fn formula(&self) -> bool {
        matches!(
            self.settings.analysis_kind.as_deref(),
            Some("registerFormula" | "pathFormula")
        )
    }
    fn guarded(&self) -> bool {
        self.settings.analysis_kind.as_deref() == Some("pathFormula")
    }
    fn full_branches(&self) -> bool {
        self.formula() || self.settings.branch_evidence.as_deref() == Some("full")
    }
    fn check(&self) -> Result<(), String> {
        if Instant::now() >= self.deadline {
            Err("slice_budget: time".into())
        } else {
            Ok(())
        }
    }
    fn key(&self, value: &str) -> String {
        self.settings
            .scope_context
            .as_ref()
            .and_then(|scope| scope["attempt"].as_u64())
            .map_or_else(|| value.to_owned(), |attempt| format!("a{attempt}:{value}"))
    }
    fn fresh(&self, prefix: &str) -> String {
        self.key(&format!("{prefix}{}", self.nodes.len()))
    }

    fn intern(&mut self, shape: AstKey) -> Result<String, String> {
        if let Some(key) = self.structures.get(&shape) {
            return Ok(key.clone());
        }
        let key = self.fresh("n");
        let node = match &shape {
            AstKey::Constant(width, value) => {
                json!({"id":key,"kind":"constant","bitWidth":width,"value":value.to_str_radix(10),"inputs":[]})
            }
            AstKey::Operation(op, width, inputs) => {
                json!({"id":key,"kind":"operation","op":op,"bitWidth":width,"inputs":inputs})
            }
        };
        let key = self.add(node)?;
        self.structures.insert(Rc::new(shape), key.clone());
        Ok(key)
    }

    fn add(&mut self, mut node: Value) -> Result<String, String> {
        self.check()?;
        let key = text(&node, "id")?.to_owned();
        if !self.nodes.contains_key(&key) {
            let limits = self.limits();
            if self.nodes.len() >= limits.nodes {
                return Err("slice_budget: nodes".into());
            }
            let edges = node["inputs"].as_array().map_or(0, Vec::len)
                + node["addressInputs"].as_array().map_or(0, Vec::len);
            if self.edges + edges > 32768 {
                return Err("slice_budget: edges".into());
            }
            self.edges += edges;
            if !node["inputs"].is_array() {
                node["inputs"] = json!([]);
            }
            self.pending.push(node.clone());
            self.nodes.insert(key.clone(), Rc::new(node));
        }
        Ok(key)
    }

    /// Initialize interval-entry register inputs and prepare a row before native execution.
    pub(super) fn prepare(
        &mut self,
        ctx: &mut ArmContext,
        row: &Value,
        known_registers: &HashSet<u32>,
    ) -> Result<(), String> {
        self.check()?;
        if self.instructions >= self.limits().executions {
            return Err("slice_budget: executions".into());
        }
        self.current = row.clone();
        self.loads.clear();
        self.missing_outputs.clear();
        if !self.initialized {
            ctx.set_mode(Mode::PcTrackingSymbolic, false);
            for register in ctx.parent_registers()? {
                if !known_registers.contains(&register.get_id().0)
                    || !register.is_mutable()
                    || register.get_name() == "pc"
                {
                    continue;
                }
                if ctx.symbolic_register(&register)?.is_some_and(|expression| {
                    self.nodes
                        .contains_key(&self.key(&format!("e{}", expression.id())))
                }) {
                    continue;
                }
                let value = ctx.read_register(&register, false)?;
                let name = register.get_name();
                let source_id = format!("entry:{name}");
                let variable = ctx.symbolize_register(&register, format!("entry_{name}"))?;
                let source = self.key(&format!("s{}", variable.borrow().get_id()));
                let mut node = json!({"id":source,"kind":"entryRegister","register":name,"bitOffset":0,
                    "bitWidth":register.get_bit_size(),"value":format!("0x{value:x}"),"inputs":[],"timing":"beforeExecution","executionId":self.settings.source_execution_id});
                if self.formula() {
                    node["sourceId"] = json!(source_id);
                    node["policy"] = json!(
                        self.settings
                            .source_policies
                            .get(&source_id)
                            .map(String::as_str)
                            .unwrap_or("parameter")
                    );
                    node["provenance"] = json!({"kind":"recordedIntervalEntry","register":name});
                }
                self.variables.insert(source_id, variable);
                self.add(node)?;
                if let Some(expression) = ctx.symbolic_register(&register)? {
                    self.add(json!({"id":self.key(&format!("e{}",expression.id())),"kind":"entryDefinition","bitWidth":register.get_bit_size(),"inputs":[source]}))?;
                }
            }
            if self.formula()
                && !self.guarded()
                && self
                    .settings
                    .source_policies
                    .keys()
                    .any(|key| !self.variables.contains_key(key))
            {
                return Err("invalid_source_policy: unobserved source".into());
            }
            self.initialized = true;
        }
        Ok(())
    }

    /// Symbolize a newly evidenced memory byte without recursively invoking read callbacks.
    pub(super) fn memory_read(
        &mut self,
        ctx: &mut CallbackContext<'_>,
        location: u64,
        value: u8,
        event_index: Option<usize>,
    ) -> Result<(), String> {
        if ctx.symbolic_memory_byte(location)?.is_some() {
            return Ok(());
        }
        let mut memory = MemoryAccess::new(location, 1)?;
        let variable = ctx.symbolize_memory(&mut memory, String::new())?;
        let source = self.key(&format!("s{}", variable.borrow().get_id()));
        let source_id = format!("memory:0x{location:x}");
        let frontier = self.formula() && !self.guarded();
        let mut node = positioned(
            json!({"id":source,"kind":if frontier {"memoryFrontier"} else {"entryMemory"},"bitWidth":8,
            "value":format!("0x{value:x}"),"address":format!("0x{location:x}"),"eventIndex":event_index,"inputs":[],
            "timing":"beforeExecution"}),
            &self.current,
        );
        if frontier {
            node["reason"] = json!("memoryProducerNotExpanded");
        }
        if self.guarded() {
            node["sourceId"] = json!(source_id);
            node["policy"] = json!(
                self.settings
                    .source_policies
                    .get(&source_id)
                    .map(String::as_str)
                    .unwrap_or("parameter")
            );
            node["provenance"] = json!({"kind":if event_index.is_some(){"recordedFirstRead"}else{"virtualMemoryDefault"},"address":format!("0x{location:x}"),"eventIndex":event_index});
        }
        self.variables.insert(source_id, variable);
        self.add(node)?;
        if let Some(expression) = ctx.symbolic_memory_byte(location)? {
            self.add(json!({"id":self.key(&format!("e{}",expression.id())),"kind":"entryDefinition","bitWidth":8,"inputs":[source]}))?;
        }
        Ok(())
    }

    fn ast(&mut self, root: &NodeHandle) -> Result<String, String> {
        let mut stack = vec![(root.clone(), false)];
        let mut results = Vec::<String>::new();
        while let Some((node, visited)) = stack.pop() {
            self.check()?;
            self.ast_work += 1;
            if self.ast_work > self.limits().ast_work {
                return Err("slice_budget: astWork".into());
            }
            if let Some((_, key)) = self
                .loads
                .iter()
                .rev()
                .find(|(value, _)| node.equal_to(value))
            {
                results.push(key.clone());
                continue;
            }
            match node.node_type() {
                NodeType::Reference => {
                    let expression = node
                        .referenced_expression()
                        .ok_or("invalid_formula: expired SSA reference")?;
                    let key = self.key(&format!("e{}", expression.id()));
                    if self.nodes.contains_key(&key) {
                        results.push(key);
                    } else if visited {
                        let input = results.pop().ok_or("invalid_formula: missing SSA input")?;
                        results.push(self.add(json!({"id":key,"kind":"producer","bitWidth":node.bitvector_size(),"inputs":[input],"value":format!("0x{:x}",node.evaluate())}))?);
                    } else {
                        stack.push((node, true));
                        stack.push((expression.root()?, false));
                    }
                }
                NodeType::Variable => {
                    let variable = node
                        .symbolic_variable()
                        .ok_or("invalid_formula: missing source")?;
                    let key = self.key(&format!("s{}", variable.borrow().get_id()));
                    if !self.nodes.contains_key(&key) {
                        return Err("invalid_formula: untracked symbolic source".into());
                    }
                    results.push(key);
                }
                NodeType::BitVector | NodeType::Integer => {
                    let value = if node.node_type() == NodeType::Integer {
                        node.integer_value()?
                    } else {
                        node.evaluate()
                    };
                    results.push(self.intern(AstKey::Constant(node.bitvector_size(), value))?);
                }
                _ => {
                    let children = node
                        .children()
                        .into_iter()
                        .collect::<Option<Vec<_>>>()
                        .ok_or("invalid_formula: null AST child")?;
                    if !visited {
                        stack.push((node, true));
                        stack.extend(children.into_iter().rev().map(|node| (node, false)));
                    } else {
                        let inputs = results.split_off(
                            results
                                .len()
                                .checked_sub(children.len())
                                .ok_or("invalid_formula: AST stack")?,
                        );
                        results.push(self.intern(AstKey::Operation(
                            op_name(node.node_type()),
                            node.bitvector_size(),
                            inputs,
                        ))?);
                    }
                }
            }
        }
        if results.len() != 1 {
            return Err("invalid_formula: AST roots".into());
        }
        Ok(results.remove(0))
    }

    fn expression(&mut self, expression: &ExpressionHandle, row: &Value) -> Result<(), String> {
        let root = expression.root()?;
        let input = self.ast(&root)?;
        let mut node = positioned(
            json!({"id":self.key(&format!("e{}",expression.id())),"kind":"producer","bitWidth":root.bitvector_size(),"inputs":[input],"value":format!("0x{:x}",root.evaluate())}),
            row,
        );
        if expression.is_register() {
            let reg = expression.origin_register();
            node["register"] = json!(reg.get_name());
            node["bitOffset"] = json!(reg.get_low());
        } else if expression.is_memory() {
            let memory = expression.origin_memory();
            node["memoryAccess"] =
                json!({"address":format!("0x{:x}",memory.address()),"size":memory.size()});
            node["eventIndices"] = json!(event_indices(row, &memory, "Write"));
            if memory.size() == 1 {
                node["address"] = json!(format!("0x{:x}", memory.address()));
            }
        }
        self.add(node)?;
        Ok(())
    }

    /// Record validated native definitions, memory dependencies and branch/address guards.
    pub(super) fn record(
        &mut self,
        ctx: &mut ArmContext,
        instruction: &InstructionHandle,
        row: &Value,
    ) -> Result<Value, String> {
        let destination = if instruction.borrow().is_branch() {
            let pc = ctx.register("pc")?;
            Some(ctx.read_register(&pc, false)?)
        } else {
            None
        };
        self.record_with_branch_destination(ctx, instruction, row, destination)
    }

    /// Record definitions and guards with a separately captured branch target.
    pub(super) fn record_with_branch_destination(
        &mut self,
        ctx: &mut ArmContext,
        instruction: &InstructionHandle,
        row: &Value,
        destination: Option<BigUint>,
    ) -> Result<Value, String> {
        let inst = instruction.borrow();
        for entry in inst.loads().entries_by_address() {
            let memory = entry.value();
            let value = entry.node().ok_or("invalid_formula: absent load AST")?;
            let data = self.ast(value)?;
            let lea = memory.lea().ok_or("memory_address_mismatch: absent LEA")?;
            if lea.evaluate() != BigUint::from(memory.address()) {
                return Err("memory_address_mismatch: LEA disagrees with evidence".into());
            }
            let pointer = self.ast(&lea)?;
            let key = self.fresh("a");
            let key=self.add(positioned(json!({"id":key,"kind":"memoryRead","bitWidth":value.bitvector_size(),"inputs":[data],"addressInputs":[pointer],
                "address":format!("0x{:x}",memory.address()),"size":memory.size().to_string(),"direction":"Read","eventIndices":event_indices(row,memory,"Read")}),row))?;
            self.loads.push((value.clone(), key));
        }
        let mut row_guards = vec![];
        if self.guarded() {
            for (direction, accesses) in [("Read", inst.loads()), ("Write", inst.stores())] {
                for entry in accesses.entries_by_address() {
                    let memory = entry.value();
                    let lea = memory.lea().ok_or("memory_address_mismatch: absent LEA")?;
                    if lea.evaluate() != BigUint::from(memory.address()) {
                        return Err("memory_address_mismatch".into());
                    }
                    let pointer = self.ast(&lea)?;
                    let ast = ctx.ast_context();
                    let predicate = AstContext::equal(
                        &ast,
                        &lea,
                        &AstContext::bitvector(&ast, memory.address().into(), 64)?,
                    )?;
                    let predicate_root = self.ast(&predicate)?;
                    let key = self.key(&format!("g{}", self.addresses.len()));
                    let key=self.add(positioned(json!({"id":key,"kind":"producer","bitWidth":1,"conditionKind":"recordedAddress","inputs":[predicate_root],"value":"0x1"}),row))?;
                    let descriptor = positioned(
                        json!({"root":key,"addressRoot":pointer,"kind":"recordedAddress","observed":true,
                        "address":format!("0x{:x}",memory.address()),"size":memory.size().to_string(),"direction":direction,"eventIndices":event_indices(row,memory,direction)}),
                        row,
                    );
                    self.addresses.push(descriptor.clone());
                    self.native_addresses
                        .push((descriptor.clone(), predicate, self.instructions));
                    row_guards.push(descriptor);
                }
            }
        }
        for expression in inst.expressions() {
            // Ferriton also emits an aggregate store expression for a one-byte store.
            // The byte expression retained by memory is the canonical last definition.
            if expression.is_memory()
                && expression.origin_memory().size() == 1
                && ctx
                    .symbolic_memory_byte(expression.origin_memory().address())?
                    .is_some_and(|current| current.id() != expression.id())
            {
                continue;
            }
            if !self.full_branches()
                && inst.is_branch()
                && self.settings.target_register.as_deref() != Some("pc")
                && expression.is_register()
                && expression.origin_register().get_name() == "pc"
            {
                continue;
            }
            if expression.id() + 1 > self.limits().native_states {
                return Err("slice_budget: nativeStates".into());
            }
            self.expression(expression, row)?;
        }
        let mut condition = None;
        if inst.is_branch() {
            let paths = ctx.path_constraints()?;
            let path = if paths.len() > self.path_count {
                paths.last().cloned()
            } else {
                None
            };
            self.path_count = paths.len();
            if self.formula() {
                if let Some(path) = path {
                    let predicate = path.taken_predicate()?;
                    let root = self.ast(&predicate)?;
                    let key = self.key(&format!("b{}", self.conditions.len()));
                    let key=self.add(positioned(json!({"id":key,"kind":"producer","bitWidth":1,"conditionKind":"takenBranch","inputs":[root],
                        "value":format!("0x{:x}",predicate.evaluate()),"conditional":path.is_multiple_branches()?,"taken":inst.is_condition_taken()}),row))?;
                    let descriptor = positioned(
                        json!({"root":key,"kind":"takenBranch","observed":!predicate.evaluate().is_zero(),"conditional":path.is_multiple_branches()?,"taken":inst.is_condition_taken()}),
                        row,
                    );
                    self.conditions.push(descriptor.clone());
                    self.native_conditions
                        .push((descriptor.clone(), predicate, self.instructions));
                    condition = Some(descriptor);
                }
            } else {
                let inputs = if self.full_branches() {
                    path.as_ref()
                        .map(|path| self.ast(&path.taken_predicate()?))
                        .transpose()?
                        .into_iter()
                        .collect::<Vec<_>>()
                } else {
                    vec![]
                };
                let predicate = path
                    .as_ref()
                    .map(|path| {
                        path.taken_predicate()
                            .map(|p| format!("0x{:x}", p.evaluate()))
                    })
                    .transpose()?;
                let conditional = path
                    .as_ref()
                    .map(|path| path.is_multiple_branches())
                    .transpose()?
                    .unwrap_or(false);
                let key = self.fresh("b");
                self.add(positioned(json!({"id":key,"kind":"recordedBranch","bitWidth":1,"inputs":inputs,"predicateValue":predicate,
                    "conditionStatus":if path.is_some(){"nativePredicate"}else{"noNativePredicate"},"conditional":conditional,
                    "taken":if conditional{inst.is_condition_taken()}else{true},"destination":destination.as_ref().map(|value|format!("0x{value:x}"))}),row))?;
            }
        }
        self.capture(ctx, row)?;
        let reads=inst.reads().entries_by_address().into_iter().map(|entry| {
            let reg=entry.value();Ok(json!({"register":reg.get_name(),"parent":ctx.parent_register(reg)?.get_name(),"bitOffset":reg.get_low(),"bitWidth":reg.get_bit_size()}))
        }).collect::<Result<Vec<_>,String>>()?;
        let mut result = positioned(
            json!({"type":"sliceEvidence","nodes":self.pending,"registerTransitions":row["registerTransitions"],"memoryEvents":row["memoryEvents"],"reads":reads}),
            row,
        );
        if self.formula() {
            result["conditions"] = json!(condition.into_iter().collect::<Vec<_>>());
        }
        if self.guarded() {
            result["addressGuards"] = json!(row_guards);
        }
        let size = result.to_string().len() as u64;
        if self.scratch + self.settings.scratch_reserved.unwrap_or(0) + size
            > self.limits().scratch_bytes
        {
            return Err("slice_budget: scratch".into());
        }
        self.scratch += size;
        self.pending.clear();
        self.instructions += 1;
        self.last_success = row["executionId"].as_str().map(str::to_owned);
        self.committed = self.nodes.len();
        Ok(result)
    }

    /// Retain unavailable external/failed bytes separately from the initial zero image.
    pub(super) fn memory_availability(&mut self, address: u64, available: bool) {
        if available {
            self.unavailable_memory.remove(&address);
        } else {
            self.unavailable_memory.insert(address);
        }
    }

    // Target-only gaps must never create native definitions that a later instruction can read.
    pub(super) fn missing_output(
        &mut self,
        register: &ferriton::values::Register,
        row: &Value,
    ) -> Result<(), String> {
        let name = register.get_name();
        if !self.missing_outputs.contains_key(&name) {
            let key = self.fresh("u");
            let id = self.add(positioned(json!({"id":key,"kind":"unknownSource","bitWidth":register.get_bit_size(),
                "register":name,"sourceId":format!("missing:{name}:{key}"),"value":null,"timing":"afterExecution","inputs":[],
                "provenance":{"kind":"observationGap","reason":"unobservedOutput"}}),row))?;
            self.missing_outputs.insert(name, id);
        }
        Ok(())
    }

    fn capture(&mut self, ctx: &mut ArmContext, row: &Value) -> Result<(), String> {
        if !self.schedule.is_empty() {
            let schedule = self.schedule.clone();
            if let Some(outputs) = schedule.get(text(row, "executionId")?) {
                for (index, target) in outputs {
                    self.check()?;
                    self.capture_target(ctx, row, target)?;
                    self.captures.push(Rc::new(Capture {
                        index: *index,
                        instruction: self.instructions,
                        root: self.root.take(),
                        value: self.value.take(),
                        bytes: std::mem::take(&mut self.target_bytes),
                        observation_available: target
                            .target_observed
                            .as_ref()
                            .map(|mask| mask.iter().all(|observed| *observed)),
                        conditions: self.conditions.len(),
                        addresses: self.addresses.len(),
                    }));
                    self.target_ast = None;
                }
            }
            return Ok(());
        }
        if self.settings.analysis_kind.as_deref() == Some("influence")
            || row["executionId"] != self.settings.end_execution_id
        {
            return Ok(());
        }
        self.capture_target(ctx, row, &self.settings.clone())?;
        // Observation availability follows the selected bits, independently of the
        // wider operands retained to reconstruct a guarded formula.
        let observed =
            crate::graph::select(&self.graph_nodes(), self.root.as_deref(), &[], &[], false)?;
        if observed.keys().any(|id| {
            matches!(
                self.nodes[id]["kind"].as_str(),
                Some("unknownSource" | "memoryFrontier")
            ) && self.nodes[id]["value"].is_null()
        }) {
            self.value = None;
        }
        if self.formula()
            && self
                .settings
                .source_policies
                .keys()
                .any(|key| !self.variables.contains_key(key))
            // A target dependency can lead to this source in the next automatic interval.
            && !self.unresolved_scope(&self.selection()?)
        {
            return Err("invalid_source_policy: unobserved source".into());
        }
        Ok(())
    }

    fn capture_target(
        &mut self,
        ctx: &mut ArmContext,
        row: &Value,
        target: &RunSettings,
    ) -> Result<(), String> {
        let ast = ctx.ast_context();
        if let Some(range) = &target.target_memory {
            let (start, size) = range.bounds()?;
            let size = size as u64;
            let mut parts = vec![];
            let mut roots = vec![];
            let mut bytes = vec![];
            for offset in 0..size {
                let location = start
                    .checked_add(offset)
                    .ok_or("invalid_target: wrapping memory")?;

                let available = !self.unavailable_memory.contains(&location);
                let observed = target
                    .target_observed
                    .as_ref()
                    .and_then(|mask| mask.get(offset as usize))
                    .copied()
                    .unwrap_or(available);
                let (key, virtual_value) = if let Some(expression) =
                    ctx.symbolic_memory_byte(location)?
                    && (available || self.schedule.is_empty())
                {
                    let key = self.key(&format!("e{}", expression.id()));
                    if !self.nodes.contains_key(&key) {
                        self.expression(&expression, row)?;
                    }
                    parts.push(expression.root()?);
                    (
                        key,
                        Some(format!("0x{:02x}", expression.root()?.evaluate())),
                    )
                } else if available {
                    let value = ctx.read_byte(location, false)?;
                    let node = AstContext::bitvector(&ast, value.into(), 8)?;
                    let key = self.ast(&node)?;
                    parts.push(node);
                    (key, Some(format!("0x{value:02x}")))
                } else {
                    let key = if self.schedule.is_empty() {
                        self.fresh("u")
                    } else {
                        self.key(&format!("u{}_{location:x}", self.instructions))
                    };
                    (self.add(positioned(json!({"id":key,"kind":"memoryFrontier","bitWidth":8,"address":format!("0x{location:x}"),"value":null,"reason":"missingTargetByte","inputs":[]}),row))?,None)
                };
                if let (Some(expected), Some(value)) = (
                    target
                        .target_bytes
                        .as_ref()
                        .and_then(|bytes| bytes.get(offset as usize))
                        .and_then(Option::as_ref),
                    virtual_value.as_ref(),
                ) && &value[2..] != expected
                {
                    return Err("target_value_mismatch: captured memory target differs".into());
                }
                roots.push(key.clone());
                bytes.push(json!({"address":format!("0x{location:x}"),"root":key,"observed":observed,"value":if observed { virtual_value.clone() } else { None },"virtualValue":virtual_value}));
            }
            roots.reverse();
            parts.reverse();
            self.root = if roots.len() == 1 {
                Some(roots[0].clone())
            } else {
                Some(self.intern(AstKey::Operation("CONCAT", (size * 8) as u32, roots))?)
            };
            if parts.len() == size as usize {
                let root = AstContext::concat_many(&ast, &parts)?;
                self.value = Some(format!(
                    "0x{:0width$x}",
                    root.evaluate(),
                    width = (size * 2) as usize
                ));
                self.target_ast = Some(root);
            }
            self.target_bytes = bytes;
        } else {
            let name = target
                .target_register
                .as_deref()
                .ok_or("invalid_target: missing register")?;
            let low = target.target_bit_offset.unwrap_or(0);
            let (mut root, concrete, bits) = if matches!(name, "nzcv" | "pstate" | "cpsr") {
                let mut parts = vec![];
                let mut concrete = BigUint::zero();
                for (name, bit) in [("n", 31), ("z", 30), ("c", 29), ("v", 28)] {
                    let reg = ctx.register(name)?;

                    let value = ctx.read_register(&reg, false)?;
                    concrete |= &value << bit;
                    parts.push(ctx.register_ast(&reg)?);
                }
                parts.push(AstContext::bitvector(&ast, 0u8.into(), 28)?);
                (AstContext::concat_many(&ast, &parts)?, concrete, 32)
            } else {
                let normalized = normalize_register(name);
                let reg = ctx.register(&normalized)?;

                (
                    ctx.register_ast(&reg)?,
                    ctx.read_register(&reg, false)?,
                    reg.get_bit_size(),
                )
            };
            let width = target.target_bit_width.unwrap_or(bits - low);
            if low >= bits || width == 0 || width > bits - low {
                return Err("invalid_target: register slice exceeds alias".into());
            }
            if low != 0 || width != bits {
                root = AstContext::extract(&ast, low + width - 1, low, &root)?;
            }
            let value = (concrete >> low) & ((BigUint::one() << width) - 1u8);
            if let Some(expected) = target.target_value.as_deref()
                && value != number(expected, width)?
            {
                return Err("target_value_mismatch: captured register target differs".into());
            }
            self.root = Some(if self.missing_outputs.is_empty() {
                self.ast(&root)?
            } else {
                self.output_with_gaps(ctx, name, &root, low, width)?
            });
            self.value = Some(format!(
                "0x{value:0digits$x}",
                digits = width.div_ceil(4) as usize
            ));
            self.target_ast = Some(root);
        }
        Ok(())
    }

    fn output_with_gaps(
        &mut self,
        ctx: &mut ArmContext,
        name: &str,
        root: &NodeHandle,
        low: u32,
        width: u32,
    ) -> Result<String, String> {
        let (input, offset, bits) = if matches!(name, "nzcv" | "cpsr" | "pstate") {
            let mut inputs = Vec::new();
            for flag in ["n", "z", "c", "v"] {
                inputs.push(match self.missing_outputs.get(flag) {
                    Some(key) => key.clone(),
                    None => self.ast(&ctx.register_ast(&ctx.register(flag)?)?)?,
                });
            }
            inputs.push(self.ast(&AstContext::bitvector(&ctx.ast_context(), 0u8.into(), 28)?)?);
            let id = self.intern(AstKey::Operation("CONCAT", 32, inputs))?;
            (id, low, 32)
        } else {
            let alias = ctx.register(&normalize_register(name))?;
            let parent = ctx.parent_register(&alias)?;
            let Some(key) = self.missing_outputs.get(&parent.get_name()) else {
                return self.ast(root);
            };
            (key.clone(), low + alias.get_low(), parent.get_bit_size())
        };
        if width == bits {
            return Ok(input);
        }
        let mut inputs = Vec::new();
        for bit in [offset + width - 1, offset] {
            inputs.push(self.intern(AstKey::Constant(0, bit.into()))?);
        }
        inputs.push(input);
        self.intern(AstKey::Operation("EXTRACT", width, inputs))
    }

    /// Retain an observed implementation-defined system input without inventing an MSR.
    pub(super) fn system_observation(
        &mut self,
        ctx: &mut ArmContext,
        register: &ferriton::values::Register,
        row: &Value,
    ) -> Result<(), String> {
        let value = ctx.read_register(register, false)?;
        let variable = ctx.symbolize_register_without_callbacks(register, String::new())?;
        let source = self.key(&format!("s{}", variable.borrow().get_id()));
        let source_id = format!(
            "system:{}:{}",
            row["executionId"].as_str().unwrap_or(""),
            register.get_name()
        );
        self.add(positioned(json!({"id":source,"kind":"entryRegister","register":register.get_name(),
            "sourceId":source_id,"bitWidth":register.get_bit_size(),"value":format!("0x{value:x}"),
            "policy":"frozen","timing":"beforeExecution","inputs":[],"provenance":{"kind":"recordedSystemRead"}}),row))?;
        self.variables.insert(source_id, variable);
        if let Some(expression) = ctx.symbolic_register(register)? {
            self.add(json!({"id":self.key(&format!("e{}",expression.id())),"kind":"entryDefinition","bitWidth":register.get_bit_size(),"inputs":[source]}))?;
        }
        Ok(())
    }

    /// Retain an unobserved register as a gap; the engine's placeholder is never an observation.
    pub(super) fn unobserved_register(
        &mut self,
        ctx: &mut ArmContext,
        register: &ferriton::values::Register,
        row: &Value,
    ) -> Result<(), String> {
        ctx.concretize_register(register)?;
        let variable = ctx.symbolize_register_without_callbacks(register, String::new())?;
        let source = self.key(&format!("s{}", variable.borrow().get_id()));
        self.add(positioned(json!({"id":source,"kind":"unknownSource","bitWidth":register.get_bit_size(),"register":register.get_name(),"sourceId":format!("missing:{}:{}",register.get_name(),variable.borrow().get_id()),"value":null,"timing":"afterExecution","inputs":[],"provenance":{"kind":"observationGap","reason":"unobservedOutput"}}),row))?;
        let expression = ctx
            .symbolic_register(register)?
            .ok_or("missing unknown register owner")?;
        self.add(json!({"id":self.key(&format!("e{}",expression.id())),"kind":"entryDefinition","bitWidth":register.get_bit_size(),"inputs":[source]}))?;
        Ok(())
    }

    /// Attach an observed opaque write even when its value equals the previous byte.
    pub(super) fn opaque_write(
        &mut self,
        ctx: &mut ArmContext,
        location: u64,
        value: u8,
        row: &Value,
        boundary: &Value,
    ) -> Result<(), String> {
        let variable = ctx
            .symbolize_memory_without_callbacks(&MemoryAccess::new(location, 1)?, String::new())?;
        let source_id = format!(
            "external:memory:{location:x}:{}",
            variable.borrow().get_id()
        );
        let source = self.key(&format!("s{}", variable.borrow().get_id()));
        self.variables.insert(source_id.clone(), variable);
        self.add(positioned(json!({"id":source,"kind":"unknownSource","bitWidth":8,"address":format!("0x{location:x}"),"sourceId":source_id,"value":format!("0x{value:02x}"),"policy":"frozen","timing":"beforeExecution","inputs":[],"provenance":{"kind":"OpaqueCall","boundary":boundary}}),row))?;
        let expression = ctx
            .symbolic_memory_byte(location)?
            .ok_or("missing opaque memory owner")?;
        self.add(json!({"id":self.key(&format!("e{}",expression.id())),"kind":"entryDefinition","bitWidth":8,"inputs":[source]}))?;
        Ok(())
    }

    /// Detach a repaired register from stale native SSA and retain its recorded provenance.
    pub(super) fn recorded_register(
        &mut self,
        ctx: &mut ArmContext,
        register: &ferriton::values::Register,
        row: &Value,
        timing: &str,
        provenance: Value,
    ) -> Result<(), String> {
        let parent = ctx.parent_register(register)?;
        if parent.get_id() != register.get_id() && ctx.symbolic_register(&parent)?.is_none() {
            self.unobserved_register(ctx, &parent, row)?;
        }
        let value = ctx.read_register(register, false)?;
        let variable = ctx.symbolize_register_without_callbacks(register, String::new())?;
        let source = self.key(&format!("s{}", variable.borrow().get_id()));
        self.add(positioned(json!({"id":source,"kind":"unknownSource","bitWidth":register.get_bit_size(),"register":register.get_name(),
            "sourceId":format!("unknown:register:{}:{}",register.get_name(),variable.borrow().get_id()),"value":format!("0x{value:x}"),
            "timing":timing,"inputs":[],"provenance":provenance}),row))?;
        if provenance_kind_is_external(&self.nodes[&source]) {
            Rc::make_mut(self.nodes.get_mut(&source).unwrap())["policy"] = json!("frozen");
            if let Some(pending) = self.pending.iter_mut().find(|node| node["id"] == source) {
                pending["policy"] = json!("frozen");
            }
            self.variables.insert(
                format!(
                    "unknown:register:{}:{}",
                    register.get_name(),
                    variable.borrow().get_id()
                ),
                variable.clone(),
            );
        }
        let expression = ctx
            .symbolic_register(register)?
            .ok_or("invalid_formula: repaired register missing SSA")?;
        let input = if parent.get_id() == register.get_id() {
            source
        } else {
            self.ast(&expression.root()?)?
        };
        self.add(json!({"id":self.key(&format!("e{}",expression.id())),"kind":"entryDefinition","bitWidth":parent.get_bit_size(),"inputs":[input]}))?;
        Ok(())
    }

    /// Attach a later byte observation without losing its opaque or failed-write origin.
    pub(super) fn recorded_memory(
        &mut self,
        ctx: &mut CallbackContext<'_>,
        location: u64,
        value: Option<u8>,
        event_index: Option<usize>,
        provenance: Value,
    ) -> Result<(), String> {
        let mut memory = MemoryAccess::new(location, 1)?;
        let variable = ctx.symbolize_memory(&mut memory, String::new())?;
        let source = self.key(&format!("s{}", variable.borrow().get_id()));
        let mut node = positioned(
            json!({"id":source,"kind":"unknownSource","bitWidth":8,"address":format!("0x{location:x}"),"eventIndex":event_index,
            "sourceId":format!("unknown:memory:{location:x}:{}",variable.borrow().get_id()),"value":value.map(|value|format!("0x{value:x}")),"timing":"beforeExecution",
            "inputs":[],"provenance":provenance}),
            &self.current,
        );
        if value.is_some() && provenance_kind_is_external(&node) {
            node["policy"] = json!("frozen");
        }
        self.add(node)?;
        self.variables.insert(
            format!("unknown:memory:{location:x}:{}", variable.borrow().get_id()),
            variable.clone(),
        );
        let expression = ctx
            .symbolic_memory_byte(location)?
            .ok_or("invalid_formula: repaired memory missing SSA")?;
        self.add(json!({"id":self.key(&format!("e{}",expression.id())),"kind":"entryDefinition","bitWidth":8,"inputs":[source]}))?;
        Ok(())
    }

    /// Record unknown outputs, retaining any independently validated native memory effects.
    pub(super) fn unknown_instruction(
        &mut self,
        ctx: &mut ArmContext,
        row: &Value,
        effects: Vec<Value>,
        recovered: Option<&InstructionHandle>,
    ) -> Result<Value, String> {
        for effect in &effects {
            let (Some(variable_id), Some(expression_id)) = (
                effect["variableId"].as_u64(),
                effect["expressionId"].as_u64(),
            ) else {
                continue;
            };
            let source = self.key(&format!("s{variable_id}"));
            let mut node = positioned(
                json!({"id":source,"kind":"unknownSource","bitWidth":effect["bitWidth"],"value":effect["value"],"sourceId":effect["sourceId"],
                "provenance":{"kind":effect["provenanceKind"].as_str().unwrap_or("unmodeledInstruction"),"policy":effect["policy"],"executionId":row["executionId"],"absoluteAddress":row["absoluteAddress"],"instructionBytes":row["instructionBytes"]},
                "timing":effect["timing"].as_str().unwrap_or("afterExecution"),"inputs":[]}),
                row,
            );
            if let Some(provenance) = effect.get("provenance") {
                node["provenance"] = provenance.clone();
            }
            if effect["kind"] == "register" {
                node["register"] = effect["register"].clone();
            } else {
                node["address"] = effect["address"].clone();
            }
            self.add(node)?;
            self.add(json!({"id":self.key(&format!("e{expression_id}")),"kind":"entryDefinition","bitWidth":effect["bitWidth"],"inputs":[source]}))?;
        }
        if let Some(instruction) = recovered {
            let mut result = self.record(ctx, instruction, row)?;
            result["unknownPolicy"] = json!("unknownEffect");
            result["modeledMemoryEffect"] = json!("dcZva");
            return Ok(result);
        }
        self.capture(ctx, row)?;
        let mut result = positioned(
            json!({"type":"sliceEvidence","nodes":self.pending,"registerTransitions":row["registerTransitions"],"memoryEvents":row["memoryEvents"],"reads":[],"unknownPolicy":"unknownEffect"}),
            row,
        );
        if self.formula() {
            result["conditions"] = json!([]);
        }
        if self.guarded() {
            result["addressGuards"] = json!([]);
        }
        let size = result.to_string().len() as u64;
        if self.scratch + self.settings.scratch_reserved.unwrap_or(0) + size
            > self.limits().scratch_bytes
        {
            return Err("slice_budget: scratch".into());
        }
        self.scratch += size;
        self.pending.clear();
        self.instructions += 1;
        self.last_success = row["executionId"].as_str().map(str::to_owned);
        self.committed = self.nodes.len();
        Ok(result)
    }

    fn graph_nodes(&self) -> Vec<Value> {
        self.nodes
            .values()
            .map(|node| node.as_ref().clone())
            .collect()
    }

    fn selection(&self) -> Result<crate::graph::DependencySelection, String> {
        crate::graph::select(
            &self.graph_nodes(),
            self.root.as_deref(),
            &self.conditions,
            &self.addresses,
            self.formula(),
        )
    }

    fn unresolved_scope(&self, selection: &crate::graph::DependencySelection) -> bool {
        self.settings
            .scope_context
            .as_ref()
            .is_some_and(|scope| scope["boundary"] != "traceEntry")
            && selection.iter().any(|(key, ranges)| {
                matches!(
                    self.nodes[key]["kind"].as_str(),
                    Some("entryRegister" | "entryMemory")
                ) && ranges
                    .iter()
                    .any(|(_, _, dependency)| *dependency != "recordedBranch")
            })
    }

    fn summary(&self) -> Result<Value, String> {
        let selection = self.selection()?;
        let capture = Capture {
            root: self.root.clone(),
            value: self.value.clone(),
            bytes: self.target_bytes.clone(),
            observation_available: self
                .settings
                .target_observed
                .as_ref()
                .map(|mask| mask.iter().all(|observed| *observed)),
            conditions: self.conditions.len(),
            addresses: self.addresses.len(),
            ..Default::default()
        };
        let mut result = self.output_summary(&capture, &selection, self.formula())?;
        result
            .as_object_mut()
            .unwrap()
            .append(self.graph_summary().as_object_mut().unwrap());
        Ok(result)
    }

    fn graph_summary(&self) -> Value {
        let branches = self
            .nodes
            .values()
            .take(self.committed)
            .filter(|node| node["kind"] == "recordedBranch")
            .map(Rc::as_ref)
            .collect::<Vec<_>>();
        let committed = self
            .nodes
            .values()
            .take(self.committed)
            .map(Rc::as_ref)
            .collect::<Vec<_>>();
        let edge_count: usize = committed
            .iter()
            .map(|node| {
                node["inputs"].as_array().map_or(0, Vec::len)
                    + node["addressInputs"].as_array().map_or(0, Vec::len)
            })
            .sum();
        json!({
            "branches":branches.iter().take(64).collect::<Vec<_>>(),"branchCount":branches.len(),
            "nodeCount":committed.len(),"edgeCount":edge_count,"graphSha256":crate::wire::settings_digest(&json!(committed)),
            "resourceUsage":{"nativeStateUnits":self.nodes.keys().filter_map(|key|key.rsplit(':').next()?.strip_prefix('e')?.parse::<u64>().ok()).max().map_or(0,|id|id+1),
                "astWork":self.ast_work,"graphNodes":committed.len(),"graphEdges":edge_count,"encodedGraphBytes":committed.iter().map(|node|node.to_string().len()).sum::<usize>(),"resultEvidenceBytes":self.scratch}})
    }

    fn output_summary(
        &self,
        capture: &Capture,
        selection: &crate::graph::DependencySelection,
        formula: bool,
    ) -> Result<Value, String> {
        let conditions = &self.conditions[..capture.conditions];
        let addresses = &self.addresses[..capture.addresses];
        let seen = selection.keys().collect::<Vec<_>>();
        let selected = seen
            .iter()
            .filter_map(|key| self.nodes.get(*key).map(Rc::as_ref))
            .collect::<Vec<_>>();
        let target_dependency = |node: &&Value| {
            selection[node["id"].as_str().unwrap()]
                .iter()
                .any(|(_, _, dependency)| *dependency != "recordedBranch")
        };
        let frontier = selected
            .iter()
            .filter(|node| node["kind"] == "memoryFrontier" && target_dependency(node))
            .copied()
            .collect::<Vec<_>>();
        let branch_frontiers = selected
            .iter()
            .filter(|node| {
                node["kind"] == "memoryFrontier"
                    && selection[node["id"].as_str().unwrap()]
                        .iter()
                        .any(|(_, _, dependency)| *dependency == "recordedBranch")
            })
            .count();
        let unknown = selected
            .iter()
            .filter(|node| node["kind"] == "unknownSource")
            .copied()
            .collect::<Vec<_>>();
        let sources = selected
            .iter()
            .filter(|node| {
                (matches!(node["kind"].as_str(), Some("entryRegister" | "entryMemory"))
                    || provenance_kind_is_external(node))
            })
            .copied()
            .collect::<Vec<_>>();
        let scope_unresolved = self.unresolved_scope(selection);
        let gaps = unknown
            .iter()
            .filter(|node| !provenance_kind_is_external(node))
            .cloned()
            .collect::<Vec<_>>();
        let closed =
            capture.root.is_some() && frontier.is_empty() && gaps.is_empty() && !scope_unresolved;
        let mut result = json!({"schemaVersion":1,"kind":self.settings.analysis_kind,"targetId":self.settings.target_id,"root":capture.root,"value":capture.value,
            "nodeIds":seen,"closure":if closed{"closed"}else{"unresolved"},"frontier":frontier.iter().take(64).collect::<Vec<_>>(),"frontierCount":frontier.len(),
            "unknownSources":gaps.iter().take(64).collect::<Vec<_>>(),"unknownSourceCount":gaps.len(),"externalSources":unknown.iter().filter(|node|provenance_kind_is_external(node)).collect::<Vec<_>>(),"targetDependsOnUnknown":!gaps.is_empty(),
            "branchFrontierCount":branch_frontiers,
            "conditionScope":{"branches":"successfulReplayPrefix","valueConditions":"nativeValueAst","completeControlDependencies":false},
        });
        if !capture.bytes.is_empty() {
            result["bytes"] = json!(capture.bytes);
        }
        if let Some(context) = self.settings.scope_context.as_ref() {
            let scope_sources = sources
                .iter()
                .filter(|node| target_dependency(node))
                .copied()
                .collect::<Vec<_>>();
            let mut scope = context.clone();
            scope["validated"] = json!({"startExecutionId":if self.instructions>0{Some(&self.settings.source_execution_id)}else{None},"endExecutionId":self.last_success,"count":self.instructions});
            scope["totalReplayed"] =
                json!(context["previousReplayed"].as_u64().unwrap_or(0) + self.instructions);
            scope["totalExported"] = json!(
                context["previousExported"].as_u64().unwrap_or(0)
                    + context["exported"]["count"].as_u64().unwrap_or(0)
            );
            scope["stopReason"] = if scope_unresolved {
                context["expansionLimit"].clone()
            } else {
                Value::Null
            };
            let mut attempts = context["attempts"].as_array().cloned().unwrap_or_default();
            let mut settings = crate::wire::settings(&self.settings)?;
            for field in ["solving", "simplification", "synthesis"] {
                settings.as_object_mut().unwrap().remove(field);
            }
            attempts.push(json!({"attempt":context["attempt"],"scanned":context["scanned"],"exported":context["exported"],"validated":scope["validated"],"settingsSha256":crate::wire::settings_digest(&settings)}));
            scope["attempts"] = json!(attempts);
            result["scope"] = scope;
            result["scopeFrontier"] = json!(if scope_unresolved {
                scope_sources.iter().take(64).cloned().collect::<Vec<_>>()
            } else {
                vec![]
            });
            result["scopeFrontierCount"] = json!(if scope_unresolved {
                scope_sources.len()
            } else {
                0
            });
        }
        if formula {
            let mut limitations = if self.guarded() {
                vec![
                    "recordedAddressesAndAliases",
                    if self.zero_initialized_memory {
                        "zeroInitializedVirtualMemory"
                    } else {
                        "observedInitialMemory"
                    },
                ]
            } else {
                vec!["registerOnly"]
            };
            limitations.extend([
                "defaultSystemState",
                "observedIntervalEntry",
                "noEquivalenceProof",
            ]);
            if !frontier.is_empty() {
                limitations.push("memoryProducerNotExpanded");
            }
            if !unknown.is_empty() {
                limitations.push("unknownEffects");
            }
            result["sources"] = json!(if self.guarded() {
                sources.iter().take(64).cloned().collect::<Vec<_>>()
            } else {
                sources.clone()
            });
            result["sourceCount"] = json!(sources.len());
            result["conditions"] = json!(conditions.iter().take(64).collect::<Vec<_>>());
            result["conditionCount"] = json!(conditions.len());
            result["proofStatus"] = json!("notProven");
            result["observationStatus"] = json!(if capture
                .observation_available
                .unwrap_or(capture.value.is_some())
            {
                "matched"
            } else {
                "unavailable"
            });
            result["formulaStatus"] = json!(if capture.root.is_none() {
                "unavailable"
            } else if closed {
                "complete"
            } else {
                "partial"
            });
            result["limitations"] = json!(limitations);
        } else {
            result["branchEvidence"] = json!(
                self.settings
                    .branch_evidence
                    .as_deref()
                    .unwrap_or("conditions")
            );
            result["limitations"] = json!(if self.advisory {
                vec!["unmodeledExternalBoundary"]
            } else {
                vec![]
            });
        }
        if formula && self.guarded() {
            result["addressGuards"] = json!(addresses.iter().take(64).collect::<Vec<_>>());
            result["addressGuardCount"] = json!(addresses.len());
            result["memoryModel"] = json!("recordedAddressesAndAliases");
        }
        Ok(result)
    }

    fn finish_batch(&self, cancelled: &AtomicBool, deadline: Instant) -> Result<Value, String> {
        let nodes = self.graph_nodes();
        let graph = crate::graph::GraphIndex::new(&nodes)?;
        let mut outputs = vec![Value::Null; self.schedule.values().map(Vec::len).sum()];
        let mut scratch = self.scratch + self.settings.scratch_reserved.unwrap_or(0);
        if self
            .settings
            .source_policies
            .keys()
            .any(|key| !self.variables.contains_key(key))
        {
            return Err("invalid_source_policy: unobserved source".into());
        }
        let captured = self
            .captures
            .iter()
            .filter(|c| c.instruction < self.instructions)
            .map(|c| (c.index, c.as_ref()))
            .collect::<HashMap<_, _>>();
        for (execution, scheduled) in self.schedule.iter() {
            for (index, target) in scheduled {
                check_control(cancelled, deadline)?;
                let missing = Capture::default();
                let capture = captured.get(index).copied().unwrap_or(&missing);
                let root = capture.root.as_deref();
                let slice = graph.select(root, &[], &[], false)?;
                let formula = graph.select(
                    root,
                    &self.conditions[..capture.conditions],
                    &self.addresses[..capture.addresses],
                    true,
                )?;
                let unavailable = capture.observation_available == Some(false)
                    || slice.keys().any(|id| {
                        matches!(
                            self.nodes[id]["kind"].as_str(),
                            Some("unknownSource" | "memoryFrontier")
                        ) && self.nodes[id]["value"].is_null()
                    });
                let mut output = json!({"executionId":execution, "targetId":format!("output:{index}"),
                    "formula": self.output_summary(capture, &formula, true)?,
                    "slice": self.output_summary(capture, &slice, false)?});
                output["slice"]["kind"] = json!(if target.target_memory.is_some() {
                    "memorySlice"
                } else {
                    "registerSlice"
                });
                output["slice"]["ranges"] = json!(slice);
                for field in ["formula", "slice"] {
                    output[field]["targetId"] = output["targetId"].clone();
                    if unavailable {
                        output[field]["value"] = Value::Null;
                    }
                }
                if unavailable {
                    output["formula"]["observationStatus"] = json!("unavailable");
                }
                scratch += output.to_string().len() as u64;
                if scratch > self.limits().scratch_bytes {
                    return Err("slice_budget: scratch".into());
                }
                outputs[*index] = output;
            }
        }
        let mut result = json!({"graph":self.graph_summary()});
        result["outputs"] = Value::Array(outputs);
        Ok(result)
    }

    /// Seal the graph summary and run any requested bounded derived analysis.
    pub(super) fn finish(
        &mut self,
        ctx: &mut ArmContext,
        cancelled: &AtomicBool,
        deadline: Instant,
    ) -> Result<Value, String> {
        // Failed instructions may have emitted native SSA before evidence validation stopped.
        // Retain only the graph whose complete evidence row was published successfully.
        self.nodes.truncate(self.committed);
        self.native_conditions
            .retain(|(_, _, position)| *position < self.instructions);
        self.native_addresses
            .retain(|(_, _, position)| *position < self.instructions);
        self.conditions.truncate(self.native_conditions.len());
        self.addresses.truncate(self.native_addresses.len());
        if !self.schedule.is_empty() {
            return self.finish_batch(cancelled, deadline);
        }
        if self.last_success.as_deref() != Some(self.settings.end_execution_id.as_str()) {
            self.root = None;
            self.value = None;
            self.target_ast = None;
            self.target_bytes.clear();
        }
        let summary = self.summary()?;
        let mut result = json!({});
        let field = if self.formula() { "formula" } else { "slice" };
        result[field] = summary.clone();
        result["explanation"] = crate::presentation::explain(&self.graph_nodes(), &summary);
        if self.root.is_some()
            && (self.settings.solving.is_some()
                || self.settings.simplification.is_some()
                || self.settings.synthesis.is_some())
        {
            let root = self
                .target_ast
                .clone()
                .ok_or("incomplete_formula: target unavailable")?;
            let environment = FormulaEnvironment {
                formula: summary,
                nodes: self.graph_nodes(),
                variables: self.variables.clone(),
                root,
                values: HashMap::new(),
                conditions: self.native_conditions.clone(),
                addresses: self.native_addresses.clone(),
            };
            if let Some(options) = self.settings.solving.as_ref() {
                result["solving"] = solve_output(
                    ctx,
                    &environment,
                    &serde_json::to_value(options).map_err(|e| e.to_string())?,
                    cancelled,
                    deadline,
                )?;
            }
            if let Some(options) = self.settings.simplification.as_ref() {
                result["simplification"] = simplify(
                    ctx,
                    &environment,
                    &serde_json::to_value(options).map_err(|e| e.to_string())?,
                    false,
                    cancelled,
                    deadline,
                )?;
            }
            if let Some(options) = self.settings.synthesis.as_ref() {
                let mut proof = simplify(
                    ctx,
                    &environment,
                    &serde_json::to_value(options).map_err(|e| e.to_string())?,
                    true,
                    cancelled,
                    deadline,
                )?;
                if let Some(error) = proof.as_object_mut().unwrap().remove("_error") {
                    let error = error.as_str().unwrap();
                    let (code, message) =
                        error.split_once(": ").unwrap_or(("synthesis_error", error));
                    result["status"] = json!(if matches!(
                        code,
                        "synthesis_budget" | "synthesis_timeout"
                    ) {
                        "stopped"
                    } else {
                        "error"
                    });
                    result["diagnostic"] = json!({"code":code,"message":message});
                }
                result["synthesis"] = proof;
            }
        }
        Ok(result)
    }
}

fn normalize_register(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    match lower.as_str() {
        "lr" => "x30".into(),
        "fp" => "x29".into(),
        _ if lower.starts_with('v') && lower[1..].parse::<u32>().is_ok() => {
            format!("q{}", &lower[1..])
        }
        _ => lower,
    }
}

fn event_indices(row: &Value, memory: &MemoryAccess, direction: &str) -> Vec<usize> {
    row["memoryEvents"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(index, event)| {
            let start = address(&event["address"]).ok()?;
            let size = event["declaredSize"].as_u64()?;
            (event["direction"] == direction
                && u128::from(start) < u128::from(memory.address()) + u128::from(memory.size())
                && u128::from(memory.address()) < u128::from(start) + u128::from(size))
            .then_some(index)
        })
        .collect()
}

struct FormulaEnvironment {
    formula: Value,
    nodes: Vec<Value>,
    variables: BTreeMap<String, VariableHandle>,
    root: NodeHandle,
    conditions: Vec<(Value, NodeHandle, u64)>,
    addresses: Vec<(Value, NodeHandle, u64)>,
    values: HashMap<String, NodeHandle>,
}

pub(crate) fn check_control(cancelled: &AtomicBool, deadline: Instant) -> Result<(), String> {
    if cancelled.load(Ordering::Acquire) {
        Err("cancelled: native analysis stopped".into())
    } else if Instant::now() >= deadline {
        Err("time_limit: native analysis deadline reached".into())
    } else {
        Ok(())
    }
}

fn logical(ctx: &ArmContext, node: &NodeHandle) -> Result<NodeHandle, String> {
    if node.is_logical() {
        Ok(node.clone())
    } else {
        let ast = ctx.ast_context();
        AstContext::equal(&ast, node, &AstContext::bitvector(&ast, 1u8.into(), 1)?)
    }
}

fn conjunction(ctx: &ArmContext, nodes: &[NodeHandle]) -> Result<NodeHandle, String> {
    let ast = ctx.ast_context();
    match nodes {
        [] => {
            let one = AstContext::bitvector(&ast, 1u8.into(), 1)?;
            AstContext::equal(&ast, &one, &one)
        }
        [only] => Ok(only.clone()),
        _ => AstContext::land_many(&ast, nodes),
    }
}

fn relation(
    ctx: &ArmContext,
    op: &str,
    left: &NodeHandle,
    right: &NodeHandle,
) -> Result<NodeHandle, String> {
    let ast = ctx.ast_context();
    match op {
        "eq" => AstContext::equal(&ast, left, right),
        "ne" => AstContext::distinct(&ast, left, right),
        "ult" => AstContext::bvult(&ast, left, right),
        "ule" => AstContext::bvule(&ast, left, right),
        "ugt" => AstContext::bvugt(&ast, left, right),
        "uge" => AstContext::bvuge(&ast, left, right),
        "slt" => AstContext::bvslt(&ast, left, right),
        "sle" => AstContext::bvsle(&ast, left, right),
        "sgt" => AstContext::bvsgt(&ast, left, right),
        "sge" => AstContext::bvsge(&ast, left, right),
        _ => Err("invalid_condition: unsupported relation".into()),
    }
}

fn source_nodes(environment: &FormulaEnvironment) -> Vec<Value> {
    let selected = environment.formula["nodeIds"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect::<HashSet<_>>();
    let mut result = environment
        .nodes
        .iter()
        .filter(|node| {
            selected.contains(node["id"].as_str().unwrap_or(""))
                && (matches!(node["kind"].as_str(), Some("entryRegister" | "entryMemory"))
                    || provenance_kind_is_external(node))
        })
        .cloned()
        .collect::<Vec<_>>();
    result.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    result
}

fn frozen_guards(
    ctx: &ArmContext,
    environment: &FormulaEnvironment,
    sources: &[Value],
    assumptions: Option<&Value>,
) -> Result<Vec<NodeHandle>, String> {
    let ast = ctx.ast_context();
    let mut result = vec![];
    let selected = sources
        .iter()
        .filter_map(|source| source["sourceId"].as_str())
        .collect::<HashSet<_>>();
    if assumptions
        .and_then(Value::as_object)
        .is_some_and(|items| items.keys().any(|key| !selected.contains(key.as_str())))
    {
        return Err("invalid_assumption: source identity absent".into());
    }
    for source in sources {
        let key = text(source, "sourceId")?;
        let variable = environment
            .variables
            .get(key)
            .ok_or("invalid_source: source variable missing")?;
        let node = AstContext::variable(&ast, variable.clone())?;
        let width = node.bitvector_size();
        if source["policy"] == "frozen" {
            result.push(AstContext::equal(
                &ast,
                &node,
                &AstContext::bitvector(&ast, number(text(source, "value")?, width)?, width)?,
            )?);
        }
        if let Some(value) = assumptions.and_then(|items| items.get(key)) {
            result.push(AstContext::equal(
                &ast,
                &node,
                &AstContext::bitvector(
                    &ast,
                    number(value.as_str().ok_or("invalid_assumption")?, width)?,
                    width,
                )?,
            )?);
        }
    }
    Ok(result)
}

fn query(
    ctx: &ArmContext,
    node: &NodeHandle,
    budget: u64,
    cancelled: &AtomicBool,
    deadline: Instant,
) -> Result<(Model, &'static str, u32), String> {
    #[cfg(any(test, feature = "native-test-hooks"))]
    {
        let mut state = json!({});
        super::test_hook("solver", &mut state, cancelled, deadline)?;
        match state["state"].as_str() {
            Some("UNKNOWN") => return Ok((Model::new(), "UNKNOWN", 0)),
            Some("TIMEOUT") => return Ok((Model::new(), "TIMEOUT", 0)),
            Some("OUTOFMEM") => return Ok((Model::new(), "OUTOFMEM", 0)),
            _ => {}
        }
    }
    if !cfg!(any(feature = "z3", feature = "bitwuzla")) {
        return Err("capability_not_enabled: enable z3 or bitwuzla for solving".into());
    }
    check_control(cancelled, deadline)?;
    let remaining = deadline
        .saturating_duration_since(Instant::now())
        .as_millis()
        .min(u128::from(u32::MAX)) as u32;
    let mut status = SolverStatus::Unknown;
    let mut elapsed = 0;
    let model = ctx.get_model(
        Some(node),
        Some(&mut status),
        (budget.min(u64::from(remaining)).max(1)) as u32,
        Some(&mut elapsed),
    )?;
    check_control(cancelled, deadline)?;
    let status = match status {
        SolverStatus::Sat => "SAT",
        SolverStatus::Unsat => "UNSAT",
        SolverStatus::Timeout => "TIMEOUT",
        SolverStatus::OutOfMemory => "OUTOFMEM",
        SolverStatus::Unknown => "UNKNOWN",
    };
    Ok((model, status, elapsed))
}

fn substitute(
    ctx: &mut ArmContext,
    environment: &FormulaEnvironment,
    sources: &[Value],
    model: &Model,
) -> Result<Value, String> {
    let mut assignments = serde_json::Map::new();
    for source in sources {
        let key = text(source, "sourceId")?;
        let variable = environment.variables.get(key).ok_or("invalid_source")?;
        let value = model
            .get(&variable.borrow().get_id())
            .map(|model| model.value().clone())
            .map_or_else(|| ctx.concrete_variable_value(variable), Ok)?;
        ctx.set_concrete_variable_value(variable, value.clone())?;
        assignments.insert(key.into(), json!(format!("0x{value:x}")));
    }
    Ok(Value::Object(assignments))
}

fn validate_parent(environment: &FormulaEnvironment, options: &Value) -> Result<(), String> {
    if environment.formula["formulaStatus"] != "complete"
        || environment.formula["closure"] != "closed"
    {
        return Err("incomplete_formula: complete source closure required".into());
    }
    if environment.formula["graphSha256"] != options["parentGraphSha256"] {
        return Err("parent_formula_mismatch: graph identity changed".into());
    }
    if source_nodes(environment).len() > 256 {
        return Err(
            "source_capacity: derived operations support at most 256 original sources".into(),
        );
    }
    Ok(())
}

fn solve_output(
    ctx: &mut ArmContext,
    environment: &FormulaEnvironment,
    options: &Value,
    cancelled: &AtomicBool,
    deadline: Instant,
) -> Result<Value, String> {
    validate_parent(environment, options)?;
    let ast = ctx.ast_context();
    let sources = source_nodes(environment);
    if sources.len() > 256 {
        return Err("solving_budget: source limit".into());
    }
    let budget = options["solverMillis"].as_u64().unwrap_or(2000).min(30000);
    let branch = options.get("branch").filter(|branch| !branch.is_null());
    let mut guards = vec![];
    let mut selected = None;
    let mut excluded = vec![];
    let mut excluded_addresses = 0;
    if let Some(branch) = branch {
        let matches = environment
            .conditions
            .iter()
            .filter(|(descriptor, _, _)| descriptor["executionId"] == branch["executionId"])
            .collect::<Vec<_>>();
        if matches.len() != 1 || matches[0].0["conditional"] != true {
            return Err("invalid_branch: select one conditional dynamic branch".into());
        }
        let (descriptor, predicate, position) = matches[0];
        selected = Some((descriptor.clone(), predicate.clone()));
        for (descriptor, predicate, index) in &environment.conditions {
            if index < position {
                guards.push(predicate.clone());
            } else {
                excluded.push(descriptor.clone());
            }
        }
        for (_, predicate, index) in &environment.addresses {
            if index < position {
                guards.push(predicate.clone());
            } else {
                excluded_addresses += 1;
            }
        }
    } else {
        guards.extend(
            environment
                .conditions
                .iter()
                .chain(&environment.addresses)
                .map(|(_, predicate, _)| predicate.clone()),
        );
    }
    guards.extend(frozen_guards(ctx, environment, &sources, None)?);
    let mut constraints = vec![];
    for item in options["conditions"]
        .as_array()
        .ok_or("invalid_condition: conditions array required")?
    {
        let subject = &item["subject"];
        let node = if subject["kind"] == "formula" && branch.is_none() {
            environment.root.clone()
        } else if subject["kind"] == "source" {
            if !sources
                .iter()
                .any(|source| source["sourceId"] == subject["sourceId"])
            {
                return Err("invalid_condition: original source absent".into());
            }
            let variable = environment
                .variables
                .get(text(subject, "sourceId")?)
                .ok_or("invalid_condition: original source absent")?;
            AstContext::variable(&ast, variable.clone())?
        } else {
            return Err("invalid_condition: invalid subject".into());
        };
        let width = item["bitWidth"]
            .as_u64()
            .ok_or("invalid_condition: width")? as u32;
        if node.bitvector_size() != width {
            return Err("invalid_condition: width differs from subject".into());
        }
        let condition = relation(
            ctx,
            text(item, "relation")?,
            &node,
            &AstContext::bitvector(&ast, number(text(item, "value")?, width)?, width)?,
        )?;
        if branch.is_some() {
            guards.push(condition);
        } else {
            constraints.push(condition);
        }
    }
    let requested = if let Some((descriptor, predicate)) = selected.as_ref() {
        Some(if descriptor["taken"] == branch.unwrap()["taken"] {
            predicate.clone()
        } else {
            AstContext::lnot(&ast, predicate)?
        })
    } else {
        None
    };
    let environment_node = conjunction(ctx, &guards)?;
    let mut query_parts = guards.clone();
    query_parts.extend(constraints);
    query_parts.extend(requested.clone());
    let query_node = conjunction(ctx, &query_parts)?;
    let mut result = json!({"schemaVersion":1,"kind":if branch.is_some(){"branchSolving"}else{"outputSolving"},"parentRunId":options["parentRunId"],"parentGraphSha256":options["parentGraphSha256"],
        "originalRoot":environment.formula["root"],"bitWidth":if branch.is_some(){1}else{environment.root.bitvector_size()},"sources":sources,"conditions":environment.formula["conditions"],"conditionCount":environment.formula["conditionCount"],
        "requestedConditions":options["conditions"],"solverMillis":budget,"solvingMillis":0,"model":null,"assumptionState":"NOT_RUN","queryState":"NOT_RUN","solverState":"UNKNOWN","proofStatus":"inconclusive",
        "limitations":if branch.is_some(){vec!["conditionalOnRecordedPrefix","unexecutedPathUnknown","suffixEffectsExcluded"]}else{vec!["conditionalOnRecordedEnvironment","recordedPathOnly"]}});
    if let Some((mut descriptor, _)) = selected.clone() {
        descriptor["recordedTaken"] = descriptor["taken"].clone();
        descriptor["requestedTaken"] = branch.unwrap()["taken"].clone();
        result["branch"] = descriptor;
        let position = environment
            .conditions
            .iter()
            .find(|(descriptor, _, _)| descriptor["executionId"] == branch.unwrap()["executionId"])
            .unwrap()
            .2;
        let prefix = environment
            .conditions
            .iter()
            .filter(|(_, _, index)| *index < position)
            .map(|(descriptor, _, _)| descriptor.clone())
            .collect::<Vec<_>>();
        let addresses = environment
            .addresses
            .iter()
            .filter(|(_, _, index)| *index < position)
            .map(|(descriptor, _, _)| descriptor.clone())
            .collect::<Vec<_>>();
        result["prefixConditions"] = json!(prefix.iter().take(64).collect::<Vec<_>>());
        result["prefixConditionCount"] = json!(prefix.len());
        result["prefixAddressGuards"] = json!(addresses.iter().take(64).collect::<Vec<_>>());
        result["prefixAddressGuardCount"] = json!(addresses.len());
        result["excludedConditions"] = json!(excluded.iter().take(64).collect::<Vec<_>>());
        result["excludedConditionCount"] = json!(excluded.len());
        result["excludedAddressGuardCount"] = json!(excluded_addresses);
        result["newPathValidated"] = json!(false);
    }
    let (_, assumption, elapsed) = query(ctx, &environment_node, budget, cancelled, deadline)?;
    result["assumptionState"] = json!(assumption);
    result["solverState"] = json!(assumption);
    result["solvingMillis"] = json!(elapsed);
    if assumption == "UNSAT" {
        result["proofStatus"] = json!("unsatisfiableAssumptions");
    } else if assumption == "SAT" {
        let (model, state, time) = query(ctx, &query_node, budget, cancelled, deadline)?;
        result["queryState"] = json!(state);
        result["solverState"] = json!(state);
        result["solvingMillis"] = json!(elapsed + time);
        result["proofStatus"] = json!(match state {
            "SAT" => "modelValidated",
            "UNSAT" => "unsatisfiableConditions",
            _ => "inconclusive",
        });
        if state == "SAT" {
            let assignments = substitute(ctx, environment, &sources, &model)?;
            if environment_node.evaluate().is_zero() || query_node.evaluate().is_zero() {
                return Err(
                    "model_mismatch: solver assignment does not satisfy guarded query".into(),
                );
            }
            result["model"] = json!({"assignments":assignments,"outputValue":if branch.is_none(){Some(format!("0x{:x}",environment.root.evaluate()))}else{None},"guardsSatisfied":true,"conditionsSatisfied":true});
            if let Some((_, predicate)) = selected {
                result["model"]["branchSatisfied"] = json!(true);
                result["model"]["recordedPredicateValue"] = json!(!predicate.evaluate().is_zero());
            }
        }
    }
    Ok(result)
}

fn simplify(
    ctx: &mut ArmContext,
    environment: &FormulaEnvironment,
    options: &Value,
    synthesis: bool,
    cancelled: &AtomicBool,
    deadline: Instant,
) -> Result<Value, String> {
    validate_parent(environment, options)?;
    check_control(cancelled, deadline)?;
    let ast = ctx.ast_context();
    let sources = source_nodes(environment);
    let width = environment.root.bitvector_size();
    let solver = options["solverMillis"].as_u64().unwrap_or(2000);
    let llvm = !synthesis && options["backend"] == "llvm";
    if llvm && options["candidateValue"].is_string() {
        return Err("invalid_argument: LLVM simplification cannot take a constant proposal".into());
    }
    if llvm && !cfg!(feature = "llvm") {
        return Err("capability_not_enabled: enable llvm for LLVM simplification".into());
    }
    if llvm && !cfg!(any(feature = "z3", feature = "bitwuzla")) {
        return Err("capability_not_enabled: enable z3 or bitwuzla for verification".into());
    }
    let mut result = json!({"schemaVersion":1,"kind":if synthesis{"verifiedSynthesis"}else{"verifiedSimplification"},"parentRunId":options["parentRunId"],"parentGraphSha256":options["parentGraphSha256"],
        "originalRoot":environment.formula["root"],"bitWidth":width,"sources":sources,"conditions":environment.formula["conditions"],"conditionCount":environment.formula["conditionCount"],
        "assumptions":options["assumptions"],"candidate":null,"solverMillis":solver,"solvingMillis":0,"observationStatus":"unavailable","assumptionState":"NOT_RUN","differenceState":"NOT_RUN","proofStatus":"inconclusive","counterexample":null,
        "limitations":["conditionalEquivalence","recordedPathOnly"]});
    if synthesis {
        result["searchStatus"] = json!("error");
        result["searchMillis"] = options["searchMillis"].clone();
        result["searchElapsedMillis"] = json!(0);
    }
    // Validate caller equalities even when native search returns no candidate.
    let source_guards = match frozen_guards(ctx, environment, &sources, options.get("assumptions"))
    {
        Ok(guards) => guards,
        Err(error) if synthesis => {
            result["_error"] = json!(error);
            return Ok(result);
        }
        Err(error) => return Err(error),
    };
    let search_started = Instant::now();
    #[cfg(any(test, feature = "native-test-hooks"))]
    let mut search_state = json!({});
    #[cfg(not(any(test, feature = "native-test-hooks")))]
    let search_state = json!({});
    let search = (|| -> Result<(&str, Option<NodeHandle>), String> {
        #[cfg(any(test, feature = "native-test-hooks"))]
        if synthesis {
            super::test_hook("synthesis-search", &mut search_state, cancelled, deadline)?;
        }
        check_control(cancelled, deadline)?;
        ctx.set_solver_timeout(
            options[if synthesis {
                "searchMillis"
            } else {
                "solverMillis"
            }]
            .as_u64()
            .unwrap_or(2000)
            .min(
                deadline
                    .saturating_duration_since(Instant::now())
                    .as_millis()
                    .clamp(1, u32::MAX as u128) as u64,
            ) as u32,
        )?;
        if let Some(value) = options["candidateValue"].as_str() {
            Ok((
                "constantProposal",
                Some(AstContext::bitvector(&ast, number(value, width)?, width)?),
            ))
        } else if synthesis {
            Ok((
                "nativeSynthesis",
                ctx.synthesize(&environment.root, true, true, false)?
                    .output(),
            ))
        } else if llvm {
            let candidate = ctx
                .simplify_ast_via_llvm(Some(&environment.root))?
                .ok_or("llvm_error: no AST for optimized result")?;
            Ok(("llvmOptimizer", Some(candidate)))
        } else {
            Ok((
                "nativeSimplify",
                Some(ctx.simplify_ast_via_solver(Some(&environment.root))?),
            ))
        }
    })();
    let elapsed = search_started.elapsed().as_millis() as u64;
    if synthesis {
        result["searchElapsedMillis"] = json!(elapsed);
    }
    check_control(cancelled, deadline)?;
    let (origin, candidate) = match search {
        Ok(candidate) => candidate,
        Err(error) => {
            if !synthesis {
                return Err(error);
            }
            result["_error"] = json!(format!("synthesis_error: {error}"));
            return Ok(result);
        }
    };
    if synthesis && elapsed > options["searchMillis"].as_u64().unwrap_or(2000) {
        result["searchStatus"] = json!("timeout");
        result["_error"] = json!("synthesis_timeout: native search budget reached");
        return Ok(result);
    }
    if synthesis {
        result["searchStatus"] = json!(if candidate.is_some() {
            "candidate"
        } else {
            "noCandidate"
        });
    }
    let Some(candidate) = candidate else {
        return Ok(result);
    };
    let (root, nodes) = match candidate_graph(
        &candidate,
        environment,
        options["candidateNodes"].as_u64().unwrap_or(128) as usize,
        cancelled,
        deadline,
    ) {
        Ok(graph) => graph,
        Err(error) => {
            if !synthesis {
                return Err(error);
            }
            check_control(cancelled, deadline)?;
            result["searchStatus"] = json!("budget");
            result["_error"] = json!(format!("synthesis_budget: {error}"));
            return Ok(result);
        }
    };
    result["candidate"] = json!({"root":root,"nodes":nodes,"origin":origin});
    result["observationStatus"] = json!(if environment.root.evaluate() == candidate.evaluate() {
        "matched"
    } else {
        "different"
    });
    if matches!(
        search_state["state"].as_str(),
        Some("UNKNOWN" | "TIMEOUT" | "OUTOFMEM")
    ) {
        result["assumptionState"] = search_state["state"].clone();
        return Ok(result);
    }
    let mut guards = environment
        .conditions
        .iter()
        .chain(&environment.addresses)
        .map(|(_, predicate, _)| predicate.clone())
        .collect::<Vec<_>>();
    guards.extend(source_guards);
    let environment_node = conjunction(ctx, &guards)?;
    let difference = AstContext::distinct(&ast, &environment.root, &candidate)?;
    guards.push(difference);
    let difference = conjunction(ctx, &guards)?;
    let (_, assumption, elapsed) = query(ctx, &environment_node, solver, cancelled, deadline)?;
    result["assumptionState"] = json!(assumption);
    result["solvingMillis"] = json!(elapsed);
    if assumption == "UNSAT" {
        result["proofStatus"] = json!("unsatisfiableAssumptions");
    } else if assumption == "SAT" {
        let (model, state, time) = query(ctx, &difference, solver, cancelled, deadline)?;
        result["differenceState"] = json!(state);
        result["solvingMillis"] = json!(elapsed + time);
        result["proofStatus"] = json!(match state {
            "UNSAT" => "provenEquivalent",
            "SAT" => "counterexample",
            _ => "inconclusive",
        });
        if state == "SAT" {
            let assignments = substitute(ctx, environment, &sources, &model)?;
            if environment_node.evaluate().is_zero()
                || environment.root.evaluate() == candidate.evaluate()
            {
                return Err("counterexample_mismatch".into());
            }
            result["counterexample"] = json!({"assignments":assignments,"originalValue":format!("0x{:x}",environment.root.evaluate()),"candidateValue":format!("0x{:x}",candidate.evaluate()),"guardsSatisfied":true});
        }
    }
    Ok(result)
}

fn candidate_graph(
    root: &NodeHandle,
    environment: &FormulaEnvironment,
    limit: usize,
    cancelled: &AtomicBool,
    deadline: Instant,
) -> Result<(String, Vec<Value>), String> {
    let sources = source_nodes(environment);
    let variable_sources = sources
        .iter()
        .filter_map(|source| {
            environment
                .variables
                .get(source["sourceId"].as_str()?)
                .map(|variable| (variable.borrow().get_id(), source.clone()))
        })
        .collect::<HashMap<_, _>>();
    let mut nodes = vec![];
    let mut structures = HashMap::<String, String>::new();
    let mut results = Vec::<String>::new();
    let mut stack = vec![(root.clone(), false)];
    let mut work = 0;
    while let Some((node, visited)) = stack.pop() {
        check_control(cancelled, deadline)?;
        work += 1;
        if work > 32768 {
            return Err("simplification_budget: candidate AST work".into());
        }
        if node.node_type() == NodeType::Reference {
            stack.push((
                node.referenced_expression()
                    .ok_or("candidate_source")?
                    .root()?,
                false,
            ));
            continue;
        }
        let mut item = match node.node_type() {
            NodeType::Variable => variable_sources
                .get(
                    &node
                        .symbolic_variable()
                        .ok_or("candidate_source")?
                        .borrow()
                        .get_id(),
                )
                .cloned()
                .ok_or("candidate_source: unknown source")?,
            NodeType::BitVector | NodeType::Integer => {
                json!({"kind":"constant","bitWidth":node.bitvector_size(),"inputs":[],"value":if node.node_type()==NodeType::Integer{node.integer_value()?}else{node.evaluate()}.to_str_radix(10)})
            }
            _ => {
                let children = node
                    .children()
                    .into_iter()
                    .collect::<Option<Vec<_>>>()
                    .ok_or("invalid_formula")?;
                if !visited {
                    stack.push((node, true));
                    stack.extend(children.into_iter().rev().map(|node| (node, false)));
                    continue;
                }
                let inputs = results.split_off(
                    results
                        .len()
                        .checked_sub(children.len())
                        .ok_or("invalid_formula")?,
                );
                json!({"kind":"operation","op":op_name(node.node_type()),"bitWidth":node.bitvector_size(),"inputs":inputs})
            }
        };
        let signature = item.to_string();
        let key = if let Some(key) = structures.get(&signature) {
            key.clone()
        } else {
            let key = item["id"]
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| format!("c{}", nodes.len()));
            item["id"] = json!(key);
            nodes.push(item);
            structures.insert(signature, key.clone());
            key
        };
        results.push(key);
        if nodes.len() > limit
            || serde_json::to_vec(&nodes).map_err(|e| e.to_string())?.len() > 65536
        {
            return Err("simplification_budget: candidate graph size".into());
        }
    }
    if results.len() != 1 {
        return Err("invalid_formula: candidate roots".into());
    }
    Ok((results.remove(0), nodes))
}

mod comparison;

fn reconstruct(
    document: &Value,
    cancelled: &AtomicBool,
    deadline: Instant,
) -> Result<(ArmContext, FormulaEnvironment), String> {
    let mut ctx = super::new_context();
    ctx.set_mode(Mode::PcTrackingSymbolic, false);
    let environment = reconstruct_in(&mut ctx, document, cancelled, deadline)?;
    Ok((ctx, environment))
}

fn reconstruct_in(
    ctx: &mut ArmContext,
    document: &Value,
    cancelled: &AtomicBool,
    deadline: Instant,
) -> Result<FormulaEnvironment, String> {
    if document["schemaVersion"] != 1
        || document["formula"]["formulaStatus"] != "complete"
        || document["formula"]["closure"] != "closed"
    {
        return Err("incomplete_formula: saved native formula required".into());
    }
    let nodes = document["nodes"]
        .as_array()
        .ok_or("invalid_formula: nodes required")?;
    if nodes.len() > 8192 || document.to_string().len() > 16 * 1024 * 1024 {
        return Err("solving_budget: saved graph size".into());
    }
    let formula = &document["formula"];
    if crate::wire::settings_digest(&json!(nodes)) != formula["graphSha256"] {
        return Err("parent_formula_mismatch: saved graph digest".into());
    }
    let ast = ctx.ast_context();
    let selected = formula["nodeIds"]
        .as_array()
        .ok_or("invalid_formula: selected graph required")?
        .iter()
        .filter_map(Value::as_str)
        .collect::<HashSet<_>>();
    let mut values = HashMap::<String, NodeHandle>::new();
    let mut integers = HashMap::<String, u32>::new();
    let mut variables = BTreeMap::new();
    for node in nodes {
        check_control(cancelled, deadline)?;
        let key = text(node, "id")?;
        if !selected.contains(key) {
            continue;
        }
        if values.contains_key(key) || integers.contains_key(key) {
            return Err("invalid_formula: duplicate node".into());
        }
        let width = node["bitWidth"]
            .as_u64()
            .filter(|width| *width <= 512)
            .ok_or("invalid_formula: width")? as u32;
        let ids = node["inputs"]
            .as_array()
            .ok_or("invalid_formula: inputs")?
            .iter()
            .map(|id| id.as_str().ok_or("invalid_formula"))
            .collect::<Result<Vec<_>, _>>()?;
        let children = ids
            .iter()
            .filter_map(|id| values.get(*id).cloned())
            .collect::<Vec<_>>();
        let kind = text(node, "kind")?;
        let value = match kind {
            "entryRegister" | "entryMemory" | "unknownSource"
                if kind != "unknownSource"
                    || provenance_kind_is_external(node) && node["policy"] == "frozen" =>
            {
                let source = text(node, "sourceId")?;
                if variables.contains_key(source)
                    || !matches!(node["policy"].as_str(), Some("frozen" | "parameter"))
                {
                    return Err("invalid_source".into());
                }
                let variable = ctx.new_symbolic_variable(width, source.into())?;
                let value = AstContext::variable(&ast, variable.clone())?;
                ctx.set_concrete_variable_value(&variable, number(text(node, "value")?, width)?)?;
                variables.insert(source.into(), variable);
                value
            }
            "recordedBranch" => continue,
            "constant" => {
                if width == 0 {
                    let value = number(text(node, "value")?, 64)?.to_u32_digits();
                    if value.len() > 1 {
                        return Err("invalid_formula: integer operand exceeds u32".into());
                    }
                    integers.insert(key.into(), value.first().copied().unwrap_or(0));
                    continue;
                }
                AstContext::bitvector(&ast, number(text(node, "value")?, width)?, width)?
            }
            "producer" | "entryDefinition" | "memoryRead" | "modeledDefinition" => {
                if children.len() != 1 || ids.len() != 1 {
                    return Err("invalid_formula: producer inputs".into());
                }
                children[0].clone()
            }
            "operation" => {
                let operation = text(node, "op")?;
                let valid_arity = match operation {
                    "CONCAT" | "LAND" | "LOR" | "LXOR" | "DISTINCT" | "IFF" => {
                        (2..=128).contains(&ids.len())
                    }
                    "EXTRACT" | "ITE" => ids.len() == 3,
                    "LNOT" | "BVNEG" | "BVNOT" | "BSWAP" => ids.len() == 1,
                    _ => ids.len() == 2,
                };
                if !valid_arity {
                    return Err("invalid_formula: operator arity".into());
                }
                let arg = |index: usize| -> Result<&NodeHandle, String> {
                    ids.get(index)
                        .and_then(|key| values.get(*key))
                        .ok_or_else(|| "invalid_formula: missing dependency".into())
                };
                let integer = |index: usize| -> Result<u32, String> {
                    ids.get(index)
                        .and_then(|key| integers.get(*key))
                        .copied()
                        .ok_or_else(|| "invalid_formula: missing integer metadata".into())
                };
                match operation {
                    "EXTRACT" => AstContext::extract(&ast, integer(0)?, integer(1)?, arg(2)?)?,
                    "SX" => AstContext::sx(&ast, integer(0)?, arg(1)?)?,
                    "ZX" => AstContext::zx(&ast, integer(0)?, arg(1)?)?,
                    "CONCAT" => AstContext::concat_many(&ast, &children)?,
                    "ITE" => AstContext::ite(&ast, &logical(ctx, arg(0)?)?, arg(1)?, arg(2)?)?,
                    "LNOT" => AstContext::lnot(&ast, &logical(ctx, arg(0)?)?)?,
                    "LAND" | "LOR" | "LXOR" => {
                        let children = children
                            .iter()
                            .map(|node| logical(ctx, node))
                            .collect::<Result<Vec<_>, _>>()?;
                        match operation {
                            "LAND" => AstContext::land_many(&ast, &children)?,
                            "LOR" => AstContext::lor_many(&ast, &children)?,
                            _ => AstContext::lxor_many(&ast, &children)?,
                        }
                    }
                    "IFF" => {
                        let first = logical(ctx, arg(0)?)?;
                        let equalities = children
                            .iter()
                            .skip(1)
                            .map(|child| AstContext::iff(&ast, &first, &logical(ctx, child)?))
                            .collect::<Result<Vec<_>, String>>()?;
                        conjunction(ctx, &equalities)?
                    }
                    "EQUAL" => AstContext::equal(&ast, arg(0)?, arg(1)?)?,
                    "DISTINCT" => {
                        let mut pairs = Vec::new();
                        for (index, left) in children.iter().enumerate() {
                            for right in &children[index + 1..] {
                                pairs.push(AstContext::distinct(&ast, left, right)?);
                            }
                        }
                        conjunction(ctx, &pairs)?
                    }
                    "BVROL" => {
                        if ids.first().is_some_and(|key| integers.contains_key(*key)) {
                            AstContext::bvrol(&ast, arg(1)?, integer(0)?)?
                        } else {
                            AstContext::bvrol_node(&ast, arg(0)?, arg(1)?)?
                        }
                    }
                    "BVROR" => {
                        if ids.first().is_some_and(|key| integers.contains_key(*key)) {
                            AstContext::bvror(&ast, arg(1)?, integer(0)?)?
                        } else {
                            AstContext::bvror_node(&ast, arg(0)?, arg(1)?)?
                        }
                    }
                    "BVNEG" => AstContext::unary(&ast, UnaryOp::Neg, arg(0)?)?,
                    "BVNOT" => AstContext::unary(&ast, UnaryOp::Not, arg(0)?)?,
                    "BSWAP" => AstContext::bswap(&ast, arg(0)?)?,
                    "BVULT" | "BVULE" | "BVUGT" | "BVUGE" | "BVSLT" | "BVSLE" | "BVSGT"
                    | "BVSGE" => {
                        relation(ctx, &operation[2..].to_ascii_lowercase(), arg(0)?, arg(1)?)?
                    }
                    _ => {
                        let op = match operation {
                            "BVADD" => BinaryOp::Add,
                            "BVSUB" => BinaryOp::Sub,
                            "BVMUL" => BinaryOp::Mul,
                            "BVAND" => BinaryOp::And,
                            "BVOR" => BinaryOp::Or,
                            "BVXOR" => BinaryOp::Xor,
                            "BVNAND" => BinaryOp::Nand,
                            "BVNOR" => BinaryOp::Nor,
                            "BVXNOR" => BinaryOp::Xnor,
                            "BVSHL" => BinaryOp::Shl,
                            "BVLSHR" => BinaryOp::Lshr,
                            "BVASHR" => BinaryOp::Ashr,
                            "BVUDIV" => BinaryOp::Udiv,
                            "BVUREM" => BinaryOp::Urem,
                            "BVSDIV" => BinaryOp::Sdiv,
                            "BVSREM" => BinaryOp::Srem,
                            "BVSMOD" => BinaryOp::Smod,
                            _ => return Err("invalid_formula: unsupported native operator".into()),
                        };
                        AstContext::binary(&ast, op, arg(0)?, arg(1)?)?
                    }
                }
            }
            _ => return Err("incomplete_formula: unknown saved dependency".into()),
        };
        let value = if width > 0 && value.is_logical() {
            AstContext::ite(
                &ast,
                &value,
                &AstContext::bitvector(&ast, 1u8.into(), 1)?,
                &AstContext::bitvector(&ast, 0u8.into(), 1)?,
            )?
        } else {
            value
        };
        if value.bitvector_size() != width {
            return Err("invalid_formula: width mismatch".into());
        }
        values.insert(key.into(), value);
    }
    if variables.len() > 256 {
        return Err(
            "source_capacity: derived operations support at most 256 original sources".into(),
        );
    }
    if values.len() + integers.len() != selected.len() {
        return Err("invalid_formula: saved graph source closure".into());
    }
    let mut conditions = vec![];
    let mut addresses = vec![];
    let mut positions = HashMap::<String, u64>::new();
    for node in nodes {
        if let Some(execution) = node["executionId"].as_str() {
            let position = positions.len() as u64;
            positions.entry(execution.into()).or_insert(position);
        }
    }
    for (field, target, count) in [
        ("conditions", &mut conditions, "conditionCount"),
        ("addressGuards", &mut addresses, "addressGuardCount"),
    ] {
        let descriptors = document[field]
            .as_array()
            .ok_or("invalid_formula: guard array missing")?;
        if descriptors.len() as u64 != formula[count].as_u64().unwrap_or(0) {
            return Err("invalid_formula: guard count mismatch".into());
        }
        for descriptor in descriptors {
            let key = text(descriptor, "root")?;
            let predicate = logical(
                ctx,
                values.get(key).ok_or("invalid_formula: missing guard")?,
            )?;
            let position = descriptor["executionId"]
                .as_str()
                .and_then(|value| positions.get(value).copied())
                .unwrap_or(
                    nodes
                        .iter()
                        .position(|node| node["id"] == key)
                        .ok_or("invalid_formula")? as u64,
                );
            target.push((descriptor.clone(), predicate, position));
        }
    }
    let root = values
        .get(text(formula, "root")?)
        .cloned()
        .ok_or("invalid_formula: missing output root")?;
    Ok(FormulaEnvironment {
        formula: formula.clone(),
        nodes: nodes.clone(),
        variables,
        root,
        conditions,
        addresses,
        values,
    })
}

/// Reconstruct a verified saved formula and solve it using the native Ferriton engine.
pub(super) fn solve_saved(
    document: &Value,
    cancelled: &AtomicBool,
    deadline: Instant,
    identity: &Value,
) -> Result<Value, String> {
    check_control(cancelled, deadline)?;
    if [
        "execution",
        "engine",
        "ferritonVersion",
        "sourceRevision",
        "memoryModel",
        "coreSha256",
    ]
    .iter()
    .any(|field| document["runtime"][field] != identity["runtime"][field])
        || document["runtime"]["memoryModel"] != super::MEMORY_MODEL
    {
        return Err(
            "incompatible_runtime: saved formula was produced by another native engine".into(),
        );
    }
    let (mut ctx, environment) = reconstruct(document, cancelled, deadline)?;
    Ok(
        json!({"schemaVersion":1,"replayedInstructions":0,"identity":identity,"solving":solve_output(&mut ctx,&environment,&document["options"],cancelled,deadline)?}),
    )
}

/// Evaluate the frozen path model with recorded source values and validate each observation.
pub(super) fn check_model(
    document: &Value,
    cancelled: &AtomicBool,
    deadline: Instant,
) -> Result<Value, String> {
    check_control(cancelled, deadline)?;
    let mut ctx = super::new_context();
    ctx.set_mode(Mode::PcTrackingSymbolic, false);
    Ok(checked_model(&mut ctx, document, cancelled, deadline)?.0)
}

fn saved_model(document: &Value, nodes: &[Value], guards: &[Value]) -> Value {
    let conditions = guards
        .iter()
        .filter(|guard| guard["kind"] != "recordedAddress")
        .cloned()
        .collect::<Vec<_>>();
    let addresses = guards
        .iter()
        .filter(|guard| guard["kind"] == "recordedAddress")
        .cloned()
        .collect::<Vec<_>>();
    json!({"schemaVersion":1,"formula":{"formulaStatus":document["formulaStatus"],"closure":document["closure"],"root":document["root"],"graphSha256":crate::wire::settings_digest(&json!(nodes)),
        "nodeIds":nodes.iter().map(|node|node["id"].clone()).collect::<Vec<_>>(),"conditionCount":conditions.len(),"addressGuardCount":addresses.len()},"nodes":nodes,"conditions":conditions,"addressGuards":addresses})
}

fn checked_model(
    ctx: &mut ArmContext,
    document: &Value,
    cancelled: &AtomicBool,
    deadline: Instant,
) -> Result<(Value, Option<FormulaEnvironment>), String> {
    let base = json!({"modelId":document["modelId"],"proofStatus":document["proofStatus"]});
    let nodes = document["nodes"]
        .as_array()
        .ok_or("invalid_model: missing typed nodes")?;
    let guards = document["guards"]
        .as_array()
        .ok_or("invalid_model: missing guards")?;
    let fail =
        |code: &str, node: Option<&Value>, expected: Option<&Value>, actual: Option<Value>| {
            let mut report = base.clone();
            report["observationStatus"] = json!("failed");
            let mut error = json!({"code":code});
            if let Some(node) = node {
                error["nodeId"] = node["id"].clone();
                for field in [
                    "executionId",
                    "sourceLine",
                    "absoluteAddress",
                    "instanceId",
                    "register",
                ] {
                    if let Some(value) = node.get(field) {
                        error[field] = value.clone();
                    }
                }
            }
            if let Some(value) = expected {
                error["expected"] = value.clone();
            }
            if let Some(value) = actual {
                error["actual"] = value;
            }
            report["error"] = error;
            (report, None)
        };
    if document["formulaStatus"] != "complete" || document["closure"] != "closed" {
        return Ok(fail("unknown_data", None, None, None));
    }
    if document["observationStatus"] == "unavailable" {
        return Ok(fail("unknown_data", None, None, None));
    }
    let saved = saved_model(document, nodes, guards);
    let environment = match reconstruct_in(ctx, &saved, cancelled, deadline) {
        Ok(value) => value,
        Err(error) => {
            check_control(cancelled, deadline)?;
            return Ok(fail(
                if error.starts_with("incomplete_formula") {
                    "unknown_data"
                } else {
                    "invalid_model_or_input"
                },
                None,
                None,
                None,
            ));
        }
    };
    let mut checked = 0;
    for node in nodes {
        check_control(cancelled, deadline)?;
        if matches!(
            node["kind"].as_str(),
            Some(
                "producer"
                    | "entryDefinition"
                    | "entryRegister"
                    | "entryMemory"
                    | "memoryRead"
                    | "modeledDefinition"
                    | "unknownSource"
            )
        ) && !node["value"].is_null()
        {
            checked += 1;
            let value = environment
                .values
                .get(text(node, "id")?)
                .ok_or("invalid_model: missing node value")?
                .evaluate();
            let width = node["bitWidth"].as_u64().unwrap_or(512) as u32;
            if value != number(text(node, "value")?, width)? {
                return Ok(fail(
                    "mismatch",
                    Some(node),
                    Some(&node["value"]),
                    Some(json!(format!("0x{value:x}"))),
                ));
            }
        }
    }
    for guard in guards {
        check_control(cancelled, deadline)?;
        let key = text(guard, "root")?;
        if environment
            .values
            .get(key)
            .is_none_or(|node| node.evaluate() != BigUint::one())
        {
            let node = nodes.iter().find(|node| node["id"] == key);
            return Ok(fail(
                if guard["kind"] == "recordedAddress" {
                    "address_guard_failed"
                } else {
                    "guard_failed"
                },
                node,
                None,
                None,
            ));
        }
    }
    let output = environment.root.evaluate();
    if let Some(expected) = document["value"].as_str()
        && output != number(expected, environment.root.bitvector_size())?
    {
        return Ok(fail(
            "mismatch",
            nodes.iter().find(|node| node["id"] == document["root"]),
            Some(&document["value"]),
            Some(json!(format!("0x{output:x}"))),
        ));
    }
    let mut report = base;
    report["observationStatus"] = json!("matched");
    report["output"] = json!(format!("0x{output:x}"));
    report["checkedNodes"] = json!(checked);
    report["evaluatedNodes"] = json!(nodes.len());
    report["guardCount"] = json!(guards.len());
    Ok((report, Some(environment)))
}

pub(crate) fn provenance_kind_is_external(node: &Value) -> bool {
    node["provenance"]["kind"] == "OpaqueCall"
}

/// Apply a saved immutable derivation using the same reconstructed environment as solving.
pub(crate) fn derive_saved(
    document: &Value,
    operation: crate::FormulaOperation,
    control: crate::FormulaControl<'_>,
) -> Result<Value, String> {
    let mut work = FormulaWork::default();
    work.derive(document, operation, control)
}

#[derive(Default)]
pub(crate) struct FormulaWork {
    native: Option<(ArmContext, FormulaEnvironment)>,
}

impl FormulaWork {
    pub(crate) fn derive(
        &mut self,
        document: &Value,
        operation: crate::FormulaOperation,
        control: crate::FormulaControl<'_>,
    ) -> Result<Value, String> {
        use crate::FormulaOperation as Op;
        let (cancelled, deadline) = (control.cancelled, control.deadline);
        control.check()?;
        if matches!(operation, Op::Explain) {
            return Ok(crate::presentation::explain(
                document["nodes"].as_array().unwrap(),
                &document["formula"],
            ));
        }
        if self.native.is_none() {
            self.native = Some(reconstruct(document, cancelled, deadline)?);
        }
        // Lifting can create expressions and change aliases. Discard that
        // context after export so subsequent operations start with clean IDs.
        if let Op::Export(format) = operation {
            let (mut ctx, env) = self.native.take().unwrap();
            return export_formula(&mut ctx, &env, format, control);
        }
        let (ctx, env) = self.native.as_mut().unwrap();
        let original = env
            .variables
            .values()
            .map(|var| Ok((var, ctx.concrete_variable_value(var)?)))
            .collect::<Result<Vec<_>, String>>()?;
        let result = derive_native(ctx, env, operation, control)?;
        for (var, value) in original {
            control.check()?;
            if ctx.concrete_variable_value(var)? != value {
                ctx.set_concrete_variable_value(var, value)?;
            }
        }
        Ok(result)
    }
}

fn derive_native(
    ctx: &mut ArmContext,
    env: &FormulaEnvironment,
    operation: crate::FormulaOperation,
    control: crate::FormulaControl<'_>,
) -> Result<Value, String> {
    use crate::FormulaOperation as Op;
    let (cancelled, deadline) = (control.cancelled, control.deadline);
    control.check()?;
    let mut options = match operation {
        Op::Evaluate(assignments) => {
            let sources = source_nodes(env);
            for (key, input) in assignments {
                control.check()?;
                let source = sources
                    .iter()
                    .find(|s| s["sourceId"] == key)
                    .ok_or("invalid_source: unknown input")?;
                if source["policy"] != "parameter" {
                    return Err("invalid_source: frozen input".into());
                }
                let variable = env.variables.get(&key).ok_or("invalid_source")?;
                let value = number(
                    &input,
                    source["bitWidth"].as_u64().ok_or("invalid_source")? as u32,
                )?;
                ctx.set_concrete_variable_value(variable, value)?;
            }
            let mut failed = vec![];
            for (guard, predicate, _) in env.conditions.iter().chain(&env.addresses) {
                control.check()?;
                if predicate.evaluate() != BigUint::one() {
                    failed.push(guard)
                }
            }
            return Ok(
                json!({"output":if failed.is_empty(){Some(format!("0x{:x}",env.root.evaluate()))}else{None},
                "guardsSatisfied":failed.is_empty(),"failedGuards":failed}),
            );
        }
        Op::Export(_) | Op::Explain => unreachable!(),
        Op::Solve(ref o) => json!(o),
        Op::Simplify(ref o) => json!(o),
        Op::Synthesize(ref o) => json!(o),
        Op::VerifyEquivalent(ref o) => {
            if o.candidate_value.is_none() {
                return Err("invalid_argument: candidateValue required".into());
            }
            json!(o)
        }
    };
    let digest = &env.formula["graphSha256"];
    if options["parentGraphSha256"] != "" && options["parentGraphSha256"] != *digest {
        return Err("parent_formula_mismatch: graph identity changed".into());
    }
    options["parentGraphSha256"] = digest.clone();
    #[cfg(any(feature = "z3", feature = "bitwuzla"))]
    ctx.set_solver_memory_limit(control.solver_memory_mib)?;
    if matches!(operation, Op::Solve(_)) {
        solve_output(ctx, env, &options, cancelled, deadline)
    } else {
        simplify(
            ctx,
            env,
            &options,
            matches!(operation, Op::Synthesize(_)),
            cancelled,
            deadline,
        )
    }
}

fn export_formula(
    ctx: &mut ArmContext,
    env: &FormulaEnvironment,
    format: crate::FormulaFormat,
    control: crate::FormulaControl<'_>,
) -> Result<Value, String> {
    use crate::FormulaFormat::*;
    let mut names = BTreeMap::new();
    for (source, var) in &env.variables {
        let name = var.borrow().get_name().to_owned();
        var.borrow_mut().set_alias(String::new());
        names.insert(source, name);
    }
    let mut remaining = control.output_bytes;
    let mut lift = |node: &NodeHandle, name: &str| -> Result<String, String> {
        control.check()?;
        let text = match format {
            Dot => ctx.lift_to_dot(Some(node)),
            Llvm => ctx.lift_to_llvm(Some(node), name, false),
            Python | Smt => {
                let expr = ctx.new_expression(Some(node), String::new())?;
                if matches!(format, Python) {
                    ctx.lift_to_python(Some(&expr), false)
                } else {
                    ctx.lift_to_smt(Some(&expr), false, false)
                }
            }
        }?;
        remaining = remaining
            .checked_sub(text.len())
            .ok_or("formula_budget: export bytes")?;
        Ok(text)
    };
    let output = lift(&env.root, "formula")?;
    let mut guards = vec![];
    for (index, (descriptor, node, _)) in env.conditions.iter().chain(&env.addresses).enumerate() {
        guards.push(json!({"descriptor":descriptor,"text":lift(node,&format!("guard_{index}"))?}));
    }
    Ok(
        json!({"text":output,"guards":guards,"sources":source_nodes(env),"variables":names,"graphSha256":env.formula["graphSha256"]}),
    )
}

#[cfg(all(test, feature = "z3"))]
#[path = "symbolic_tests.rs"]
mod tests;
