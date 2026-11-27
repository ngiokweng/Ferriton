//! Triton's greybox synthesis passes, shared result ownership and original oracle data.
//! Derived from Triton (Apache-2.0), pinned at 0ff0315021c416995e169334b25eb84f818caaeb.
#![forbid(unsafe_code)]

mod oracle_data;

use ferriton_ast_foundation_core::{
    AstContext, NodeHandle, NodeType, SymbolicRegistry, duplicate, search,
};
use ferriton_numeric_core::{BinaryOp, UnaryOp};
#[cfg(feature = "z3")]
use ferriton_solver_core::SolverEngine;
use ferriton_symbolic_variable_core::VariableKind;
use num_bigint::BigUint;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::{Arc, OnceLock, RwLock},
    time::Instant,
};

/// One native unary oracle sample; fields are width, input and expected output.
#[derive(Clone, Copy, Debug)]
pub struct UnaryEntry {
    pub bits: u32,
    pub x: u64,
    pub r: u64,
}

/// One native binary oracle sample; fields are width, two inputs and expected output.
#[derive(Clone, Copy, Debug)]
pub struct BinaryEntry {
    pub bits: u32,
    pub x: u64,
    pub y: u64,
    pub r: u64,
}

/// A constant candidate and the child position to replace with its solved value.
#[derive(Clone)]
pub struct ConstantEntry {
    pub position: u8,
    pub op: NodeHandle,
}

/// Operator/variable ordering metadata from the native oracle helper API.
#[derive(Clone, Debug)]
pub struct OpEncoding<const N: usize> {
    pub ops: [u32; N],
    pub vars: Vec<u8>,
}

impl<const N: usize> OpEncoding<N> {
    /// Construct an encoding; return an error unless there is one more variable than operator.
    pub fn new(ops: [u32; N], vars: Vec<u8>) -> Result<Self, String> {
        if vars.len() != N + 1 {
            return Err("OpEncoding requires N + 1 variable positions".into());
        }
        Ok(Self { ops, vars })
    }
    /// Compare object addresses, matching the native helper's identity-based comparator.
    pub fn identity_less_than(&self, other: &Self) -> bool {
        std::ptr::from_ref(self) < std::ptr::from_ref(other)
    }
}

/// Mutable native oracle maps, traversed in numeric AST-enum order, with forty samples per key.
#[derive(Clone)]
pub struct OracleTables {
    pub unary: BTreeMap<u32, [UnaryEntry; 40]>,
    pub binary: BTreeMap<u32, [BinaryEntry; 40]>,
}

impl Default for OracleTables {
    fn default() -> Self {
        oracle_data::tables()
    }
}

static ORACLES: OnceLock<Arc<RwLock<OracleTables>>> = OnceLock::new();

/// Return the process-wide mutable default tables shared by all synthesis engines.
pub fn oracle_tables() -> Arc<RwLock<OracleTables>> {
    Arc::clone(ORACLES.get_or_init(|| Arc::new(RwLock::new(OracleTables::default()))))
}

/// Native result state: copies retain shared AST owners and independent scalar fields.
#[derive(Clone, Default)]
pub struct SynthesisResult {
    input: Option<NodeHandle>,
    output: Option<NodeHandle>,
    success: bool,
    time: usize,
}

impl SynthesisResult {
    /// Return the retained input, or `None` for a default result.
    pub fn input(&self) -> Option<NodeHandle> {
        self.input.clone()
    }
    /// Return the retained output; failed synthesis leaves it `None`.
    pub fn output(&self) -> Option<NodeHandle> {
        self.output.clone()
    }
    /// Return whether at least one synthesis pass succeeded.
    pub fn successful(&self) -> bool {
        self.success
    }
    /// Return the actual synthesis duration in integer milliseconds.
    pub fn time(&self) -> usize {
        self.time
    }
    /// Retain `input` without changing the other result fields.
    pub fn set_input(&mut self, input: Option<NodeHandle>) {
        self.input = input;
    }
    /// Retain `output` without implicitly changing success.
    pub fn set_output(&mut self, output: Option<NodeHandle>) {
        self.output = output;
    }
    /// Set the independent success flag to `value`.
    pub fn set_success(&mut self, value: bool) {
        self.success = value;
    }
    /// Set the recorded integer millisecond duration to `ms`.
    pub fn set_time(&mut self, ms: usize) {
        self.time = ms;
    }
    fn found(&mut self, output: NodeHandle) {
        self.output = Some(output);
        self.success = true;
    }
}

/// A direct engine borrowing its symbolic allocator; its substitution maps survive calls.
pub struct Synthesizer<'a> {
    symbolic: &'a mut SymbolicRegistry,
    hash_to_variable: BTreeMap<BigUint, NodeHandle>,
    variable_to_expression: HashMap<usize, NodeHandle>,
    tables: Arc<RwLock<OracleTables>>,
    #[cfg(feature = "z3")]
    solver: SolverEngine,
}

impl<'a> Synthesizer<'a> {
    /// Borrow `symbolic` and construct an independent solver with the shared default oracles.
    pub fn new(symbolic: &'a mut SymbolicRegistry) -> Self {
        Self::with_tables(symbolic, oracle_tables())
    }
    /// Borrow `symbolic` with explicitly shared `tables`, allowing isolated oracle customization.
    pub fn with_tables(
        symbolic: &'a mut SymbolicRegistry,
        tables: Arc<RwLock<OracleTables>>,
    ) -> Self {
        Self {
            symbolic,
            hash_to_variable: BTreeMap::new(),
            variable_to_expression: HashMap::new(),
            tables,
            #[cfg(feature = "z3")]
            solver: SolverEngine::new(),
        }
    }
    /// Synthesize `input` using the native defaults: constants/children on and opaque constants off.
    pub fn synthesize(&mut self, input: &NodeHandle) -> Result<SynthesisResult, String> {
        self.synthesize_with(input, true, true, false)
    }
    /// Synthesize `input` with explicit constant, children and opaque switches; return native failures.
    pub fn synthesize_with(
        &mut self,
        input: &NodeHandle,
        constant: bool,
        subexpr: bool,
        opaque: bool,
    ) -> Result<SynthesisResult, String> {
        let start = Instant::now();
        let mut result = SynthesisResult::default();
        result.set_input(Some(input.clone()));
        let node = duplicate(input, true)?;
        if !self.do_synthesize(&node, constant, opaque, &mut result)? && subexpr {
            while self.children(&node, constant, opaque, &mut result)? {}
        }
        if !self.variable_to_expression.is_empty()
            && let Some(output) = result.output()
        {
            self.substitute(&output)?;
        }
        result.set_time(start.elapsed().as_millis() as usize);
        Ok(result)
    }
    fn do_synthesize(
        &mut self,
        node: &NodeHandle,
        constant: bool,
        opaque: bool,
        result: &mut SynthesisResult,
    ) -> Result<bool, String> {
        let vars = search(node, Some(NodeType::Variable))?;
        if node.level() <= 2 {
            return Ok(false);
        }
        let mut found = match vars.len() {
            1 => {
                self.operators(&vars, node, result)?
                    || (constant && self.constant(&vars, node, result)?)
            }
            2 => self.operators(&vars, node, result)?,
            _ => false,
        };
        if !vars.is_empty() && !found && opaque {
            found = self.opaque(&vars, node, result)?;
        }
        Ok(found)
    }
    fn operators(
        &mut self,
        vars: &[NodeHandle],
        node: &NodeHandle,
        result: &mut SynthesisResult,
    ) -> Result<bool, String> {
        let context = node.context();
        let mut saved = Vec::new();
        for var in vars {
            let variable = var
                .symbolic_variable()
                .ok_or("Synthesis expected a variable node")?;
            let name = variable.borrow().get_name().to_string();
            let value = context.borrow().variable_value(&name)?;
            saved.push((name, value, variable.borrow().get_size()));
        }
        let bits = saved[0].2;
        if !matches!(bits, 8 | 16 | 32 | 64) || saved.iter().any(|v| v.2 != bits) {
            return Ok(false);
        }
        let tables = self
            .tables
            .read()
            .map_err(|_| "Synthesis oracle table lock is poisoned")?;
        let keys: Vec<u32> = if vars.len() == 1 {
            tables.unary.keys().copied().collect()
        } else {
            tables.binary.keys().copied().collect()
        };
        for key in keys {
            if vars.len() == 1 && bits == 8 && key == NodeType::Bswap as u32 {
                continue;
            }
            let mut found = true;
            for index in 0..40 {
                let (width, x, y, expected) = if vars.len() == 1 {
                    let entry = tables.unary[&key][index];
                    (entry.bits, entry.x, 0, entry.r)
                } else {
                    let entry = tables.binary[&key][index];
                    (entry.bits, entry.x, entry.y, entry.r)
                };
                if width != bits {
                    continue;
                }
                AstContext::update_variable(&context, &saved[0].0, x.into())?;
                if vars.len() == 2 {
                    AstContext::update_variable(&context, &saved[1].0, y.into())?;
                }
                if node.evaluate() != BigUint::from(expected) {
                    found = false;
                    break;
                }
            }
            if found {
                let mut output =
                    if vars.len() == 1 {
                        match key {
                            5 => AstContext::bswap(&context, &vars[0])?,
                            31 => AstContext::unary(&context, UnaryOp::Neg, &vars[0])?,
                            41 => AstContext::unary(&context, UnaryOp::Not, &vars[0])?,
                            _ => return Err(
                                "Synthesizer::unaryOperatorSynthesis(): Invalid type of operator."
                                    .into(),
                            ),
                        }
                    } else {
                        binary_node(&context, key, &vars[0], &vars[1])?
                    };
                if node.bitvector_size() > output.bitvector_size() {
                    output = AstContext::zx(
                        &context,
                        node.bitvector_size() - output.bitvector_size(),
                        &output,
                    )?;
                }
                result.found(output);
                break;
            }
        }
        // Native restores only after normal completion; failures preserve injected partial state.
        for (name, value, _) in saved {
            AstContext::update_variable(&context, &name, value)?;
        }
        Ok(result.successful())
    }
    #[cfg(not(feature = "z3"))]
    fn constant(
        &mut self,
        _: &[NodeHandle],
        _: &NodeHandle,
        _: &mut SynthesisResult,
    ) -> Result<bool, String> {
        Ok(false)
    }
    #[cfg(not(feature = "z3"))]
    fn opaque(
        &mut self,
        _: &[NodeHandle],
        _: &NodeHandle,
        _: &mut SynthesisResult,
    ) -> Result<bool, String> {
        Ok(false)
    }
    #[cfg(feature = "z3")]
    fn constant(
        &mut self,
        vars: &[NodeHandle],
        node: &NodeHandle,
        result: &mut SynthesisResult,
    ) -> Result<bool, String> {
        let bits = vars[0].bitvector_size();
        if !matches!(bits, 8 | 16 | 32 | 64) || node.bitvector_size() != bits {
            return Ok(false);
        }
        let context = node.context();
        let var_c = self
            .symbolic
            .new_variable(VariableKind::Undefined, 0, bits, String::new())?;
        let c = AstContext::variable(&context, var_c.clone())?;
        let candidates = [
            (BinaryOp::Add, false),
            (BinaryOp::And, false),
            (BinaryOp::Mul, false),
            (BinaryOp::Sub, true),
            (BinaryOp::Sub, false),
            (BinaryOp::Xor, false),
        ];
        // Construct every candidate before querying, retaining native parent/lifetime effects.
        let entries = candidates
            .into_iter()
            .map(|(op, reverse)| {
                let (left, right) = if reverse {
                    (&c, &vars[0])
                } else {
                    (&vars[0], &c)
                };
                Ok(ConstantEntry {
                    position: u8::from(!reverse),
                    op: AstContext::binary(&context, op, left, right)?,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        for entry in &entries {
            let body = AstContext::equal(&context, &entry.op, node)?;
            let query = AstContext::forall(&context, &vars[..1], &body)?;
            let model = self.solver.get_model(Some(&query), None, 0, None)?;
            if !model.is_empty() {
                let value = model
                    .get(&var_c.borrow().get_id())
                    .ok_or("Synthesis constant model is missing its variable")?;
                let output = duplicate(&entry.op, false)?;
                let literal =
                    AstContext::bitvector(&context, value.value().clone(), value.size()?)?;
                output.set_child(u32::from(entry.position), Some(&literal))?;
                result.found(output);
                return Ok(true);
            }
        }
        Ok(false)
    }
    #[cfg(feature = "z3")]
    fn opaque(
        &mut self,
        vars: &[NodeHandle],
        node: &NodeHandle,
        result: &mut SynthesisResult,
    ) -> Result<bool, String> {
        let context = node.context();
        let var_c = self.symbolic.new_variable(
            VariableKind::Undefined,
            0,
            node.bitvector_size(),
            String::new(),
        )?;
        let c = AstContext::variable(&context, var_c.clone())?;
        let body = AstContext::equal(&context, node, &c)?;
        let query = AstContext::forall(&context, vars, &body)?;
        let model = self.solver.get_model(Some(&query), None, 0, None)?;
        if model.is_empty() {
            return Ok(false);
        }
        let value = model
            .get(&var_c.borrow().get_id())
            .ok_or("Synthesis opaque model is missing its variable")?;
        result.found(AstContext::bitvector(
            &context,
            value.value().clone(),
            value.size()?,
        )?);
        Ok(true)
    }
    fn children(
        &mut self,
        node: &NodeHandle,
        constant: bool,
        opaque: bool,
        result: &mut SynthesisResult,
    ) -> Result<bool, String> {
        let mut pending = vec![node.clone()];
        let mut visited = HashSet::new();
        let mut changed = false;
        while let Some(current) = pending.pop() {
            if !visited.insert(current.identity()) {
                continue;
            }
            if let Some(reference) = current.referenced_expression() {
                pending.push(reference.root()?);
                continue;
            }
            for (index, child) in current.children().into_iter().enumerate() {
                let child = child.ok_or("Synthesis encountered a null AST child")?;
                let mut tmp = SynthesisResult::default();
                if self.do_synthesize(&child, constant, opaque, &mut tmp)? {
                    let output = tmp
                        .output()
                        .ok_or("Synthesis succeeded without an output")?;
                    let hash = output.get_hash();
                    let variable = if let Some(existing) = self.hash_to_variable.get(&hash) {
                        existing.clone()
                    } else {
                        let var = self.symbolic.new_variable(
                            VariableKind::Undefined,
                            0,
                            child.bitvector_size(),
                            String::new(),
                        )?;
                        let subvar = AstContext::variable(&child.context(), var)?;
                        self.variable_to_expression
                            .insert(subvar.identity(), output);
                        self.hash_to_variable.insert(hash, subvar.clone());
                        subvar
                    };
                    current.set_child(index as u32, Some(&variable))?;
                    result.set_success(true);
                    changed = true;
                } else {
                    pending.push(child);
                }
            }
        }
        if result.successful() {
            result.set_output(Some(node.clone()));
        }
        Ok(changed)
    }
    fn substitute(&self, node: &NodeHandle) -> Result<(), String> {
        let mut pending = vec![node.clone()];
        let mut visited = HashSet::new();
        while let Some(current) = pending.pop() {
            if !visited.insert(current.identity()) {
                continue;
            }
            if let Some(reference) = current.referenced_expression() {
                pending.push(reference.root()?);
                continue;
            }
            for (index, child) in current.children().into_iter().enumerate() {
                let child = child.ok_or("Synthesis encountered a null AST child")?;
                if child.node_type() == NodeType::Variable {
                    if let Some(output) = self.variable_to_expression.get(&child.identity()) {
                        current.set_child(index as u32, Some(output))?;
                        pending.push(output.clone());
                    }
                } else {
                    pending.push(child);
                }
            }
        }
        Ok(())
    }
}

fn binary_node(
    context: &ferriton_ast_foundation_core::ContextHandle,
    key: u32,
    x: &NodeHandle,
    y: &NodeHandle,
) -> Result<NodeHandle, String> {
    let op = match key {
        7 => BinaryOp::Add,
        13 => BinaryOp::And,
        23 => BinaryOp::Mul,
        29 => BinaryOp::Nand,
        37 => BinaryOp::Nor,
        43 => BinaryOp::Or,
        59 => BinaryOp::Sdiv,
        83 => BinaryOp::Smod,
        89 => BinaryOp::Srem,
        97 => BinaryOp::Sub,
        101 => BinaryOp::Udiv,
        127 => BinaryOp::Urem,
        131 => BinaryOp::Xnor,
        137 => BinaryOp::Xor,
        47 => return AstContext::bvrol_node(context, x, y),
        53 => return AstContext::bvror_node(context, x, y),
        _ => {
            return Err("Synthesizer::binaryOperatorSynthesis(): Invalid type of operator.".into());
        }
    };
    AstContext::binary(context, op, x, y)
}
