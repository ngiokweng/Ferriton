//! Z3 queries and bidirectional conversion of the existing Ferriton graph.

use crate::{Model, SolverInterface, SolverModel, SolverStatus, conversion::*};
use ferriton_ast_foundation_core::{
    AstContext, ComparisonOp, ContextHandle, LogicalOp, NodeHandle, NodeType, VariableHandle,
    extract_nodes,
};
use ferriton_numeric_core::{BinaryOp, UnaryOp};
use num_bigint::BigUint;
use std::{collections::HashMap, str::FromStr, time::Instant};
use z3::{
    DeclKind, Params, SatResult, Solver, Sort,
    ast::{Array, Ast, BV, Bool, Dynamic, Int, forall_const},
};

/// Z3 backend with per-instance fallback timeout and memory limit.
#[derive(Default)]
pub struct Z3Solver {
    timeout: u32,
    memory_limit: u32,
}

type RawModels = Vec<Vec<(String, BigUint)>>;

// Copy only conversion metadata so the safe binding can create a fresh native context.
// No Z3 object or shared Rc graph owner crosses its Send + Sync scope boundary.
struct Snapshot {
    id: usize,
    kind: NodeType,
    width: u32,
    concrete: BigUint,
    integer: Option<BigUint>,
    text: Option<Vec<u8>>,
    variable: Option<String>,
    children: Vec<usize>,
    reference: Option<usize>,
}
struct Graph {
    root: usize,
    nodes: Vec<Snapshot>,
}
impl Snapshot {
    fn identity(&self) -> usize {
        self.id
    }
    fn node_type(&self) -> NodeType {
        self.kind
    }
    fn bitvector_size(&self) -> u32 {
        self.width
    }
    fn evaluate(&self) -> BigUint {
        self.concrete.clone()
    }
    fn integer_value(&self) -> Result<BigUint, String> {
        self.integer
            .clone()
            .ok_or_else(|| "triton::ast::getInteger(): You must provide an INTEGER_NODE.".into())
    }
    fn string_value(&self) -> Result<Vec<u8>, String> {
        self.text.clone().ok_or_else(|| "not a string node".into())
    }
}
fn snapshot(root: &NodeHandle) -> Result<(Graph, HashMap<String, VariableHandle>), String> {
    let mut variables = HashMap::new();
    let mut nodes = Vec::new();
    for node in extract_nodes(root, true, true)? {
        let variable = node.symbolic_variable().map(|v| {
            let name = v.borrow().get_name().to_string();
            variables.insert(name.clone(), v);
            name
        });
        nodes.push(Snapshot {
            id: node.identity(),
            kind: node.node_type(),
            width: node.bitvector_size(),
            concrete: node.evaluate(),
            integer: node.integer_value().ok(),
            text: node.string_bytes().ok(),
            variable,
            children: children(&node)?.iter().map(NodeHandle::identity).collect(),
            reference: if node.node_type() == NodeType::Reference {
                Some(referenced_root(&node)?.identity())
            } else {
                None
            },
        });
    }
    Ok((
        Graph {
            root: root.identity(),
            nodes,
        },
        variables,
    ))
}

fn bv(value: &BigUint, size: u32) -> Result<BV, String> {
    BV::from_str(size, &value.to_string()).ok_or_else(|| "invalid bitvector numeral".into())
}

fn convert_graph(graph: &Graph, evaluate: bool) -> Result<Dynamic, String> {
    convert_graph_with_state(graph, evaluate, &mut HashMap::new(), &mut Vec::new())
}

fn convert_graph_with_state(
    graph: &Graph,
    evaluate: bool,
    symbols: &mut HashMap<Vec<u8>, usize>,
    variables: &mut Vec<String>,
) -> Result<Dynamic, String> {
    let mut results: HashMap<usize, Dynamic> = HashMap::new();
    let lookup: HashMap<usize, &Snapshot> = graph.nodes.iter().map(|n| (n.id, n)).collect();
    for node in &graph.nodes {
        let nodes: Vec<&Snapshot> = node
            .children
            .iter()
            .map(|id| {
                lookup
                    .get(id)
                    .copied()
                    .ok_or_else(|| "missing snapshot child".to_string())
            })
            .collect::<Result<_, _>>()?;
        let c: Vec<Dynamic> = nodes
            .iter()
            .map(|n| {
                results
                    .get(&n.identity())
                    .cloned()
                    .ok_or_else(|| "solver conversion: missing child".into())
            })
            .collect::<Result<_, String>>()?;
        let b = |i: usize| {
            c.get(i)
                .and_then(Dynamic::as_bv)
                .ok_or_else(|| "Z3: expected bitvector".to_string())
        };
        let l = |i: usize| {
            c.get(i)
                .and_then(Dynamic::as_bool)
                .ok_or_else(|| "Z3: expected logical node".to_string())
        };
        let a = |i: usize| {
            c.get(i)
                .and_then(Dynamic::as_array)
                .ok_or_else(|| "Z3: expected array".to_string())
        };
        let i = |index: usize| -> Result<u32, String> {
            Ok(nodes[index]
                .integer_value()?
                .iter_u32_digits()
                .next()
                .unwrap_or(0))
        };
        let term: Dynamic = match node.node_type() {
            NodeType::Integer => Int::from_str(&node.integer_value()?.to_string())
                .map_err(|_| "invalid integer numeral")?
                .into(),
            NodeType::BitVector => bv(&nodes[0].integer_value()?, i(1)?)?.into(),
            NodeType::Variable => {
                let name = node.variable.clone().ok_or("missing symbolic variable")?;
                variables.push(name.clone());
                if evaluate {
                    bv(&node.evaluate(), node.bitvector_size())?.into()
                } else {
                    BV::new_const(name, node.bitvector_size()).into()
                }
            }
            NodeType::Array => {
                Array::const_array(&Sort::bitvector(i(0)?), &BV::from_u64(0, 8)).into()
            }
            NodeType::Bswap => {
                let width = node.bitvector_size();
                let mask = BV::from_u64(255, width);
                let shift = BV::from_u64(8, width);
                let mut out = b(0)?.bvand(&mask);
                for index in (8..width).step_by(8) {
                    out = out
                        .bvshl(&shift)
                        .bvor(b(0)?.bvlshr(BV::from_u64(index.into(), width)).bvand(&mask));
                }
                out.into()
            }
            NodeType::Add => b(0)?.bvadd(b(1)?).into(),
            NodeType::And => b(0)?.bvand(b(1)?).into(),
            NodeType::Ashr => b(0)?.bvashr(b(1)?).into(),
            NodeType::Lshr => b(0)?.bvlshr(b(1)?).into(),
            NodeType::Mul => b(0)?.bvmul(b(1)?).into(),
            NodeType::Nand => b(0)?.bvnand(b(1)?).into(),
            NodeType::Neg => b(0)?.bvneg().into(),
            NodeType::Nor => b(0)?.bvnor(b(1)?).into(),
            NodeType::Not => b(0)?.bvnot().into(),
            NodeType::Or => b(0)?.bvor(b(1)?).into(),
            NodeType::Rol | NodeType::Ror => {
                indexed_rotate(&b(0)?, i(1)?, node.node_type() == NodeType::Rol)?.into()
            }
            NodeType::Sdiv => b(0)?.bvsdiv(b(1)?).into(),
            NodeType::Sge => b(0)?.bvsge(b(1)?).into(),
            NodeType::Sgt => b(0)?.bvsgt(b(1)?).into(),
            NodeType::Shl => b(0)?.bvshl(b(1)?).into(),
            NodeType::Sle => b(0)?.bvsle(b(1)?).into(),
            NodeType::Slt => b(0)?.bvslt(b(1)?).into(),
            NodeType::Smod => b(0)?.bvsmod(b(1)?).into(),
            NodeType::Srem => b(0)?.bvsrem(b(1)?).into(),
            NodeType::Sub => b(0)?.bvsub(b(1)?).into(),
            NodeType::Udiv => b(0)?.bvudiv(b(1)?).into(),
            NodeType::Uge => b(0)?.bvuge(b(1)?).into(),
            NodeType::Ugt => b(0)?.bvugt(b(1)?).into(),
            NodeType::Ule => b(0)?.bvule(b(1)?).into(),
            NodeType::Ult => b(0)?.bvult(b(1)?).into(),
            NodeType::Urem => b(0)?.bvurem(b(1)?).into(),
            NodeType::Xnor => b(0)?.bvxnor(b(1)?).into(),
            NodeType::Xor => b(0)?.bvxor(b(1)?).into(),
            NodeType::Concat => {
                let mut out = b(0)?;
                for idx in 1..c.len() {
                    out = out.concat(b(idx)?);
                }
                out.into()
            }
            NodeType::Distinct => Dynamic::distinct(&[&c[0], &c[1]]).into(),
            NodeType::Equal => c[0].eq(&c[1]).into(),
            NodeType::Extract => b(2)?.extract(i(0)?, i(1)?).into(),
            NodeType::Forall => {
                if evaluate {
                    return Err("Z3Solver::evaluate(): invalid argument".into());
                }
                let bounds: Vec<&dyn Ast> =
                    c[..c.len() - 1].iter().map(|n| n as &dyn Ast).collect();
                forall_const(&bounds, &[], &l(c.len() - 1)?).into()
            }
            NodeType::Iff => l(0)?.iff(l(1)?).into(),
            NodeType::Ite => l(0)?.ite(&c[1], &c[2]),
            NodeType::Land | NodeType::Lor | NodeType::Lxor => {
                let mut out = l(0)?;
                for idx in 1..c.len() {
                    out = match node.node_type() {
                        NodeType::Land => Bool::and(&[out, l(idx)?]),
                        NodeType::Lor => Bool::or(&[out, l(idx)?]),
                        _ => out.xor(l(idx)?),
                    };
                }
                out.into()
            }
            NodeType::Lnot => l(0)?.not().into(),
            NodeType::Let => {
                symbols.insert(nodes[0].string_value()?, nodes[1].identity());
                c[2].clone()
            }
            NodeType::Reference => results
                .get(&node.reference.ok_or("missing referenced root")?)
                .cloned()
                .ok_or("missing referenced solver term")?,
            NodeType::String => {
                let key = symbols
                    .get(&node.string_value()?)
                    .ok_or("TritonToZ3::do_convert(): [STRING_NODE] Symbols not found.")?;
                results.get(key).cloned().ok_or("unordered_map::at")?
            }
            NodeType::Select => a(0)?.select(&c[1]),
            NodeType::Store => a(0)?.store(&c[1], &c[2]).into(),
            NodeType::Sx => b(1)?.sign_ext(i(0)?).into(),
            NodeType::Zx => b(1)?.zero_ext(i(0)?).into(),
            _ => return Err("TritonToZ3::do_convert(): Invalid kind of node.".into()),
        };
        results.entry(node.identity()).or_insert(term);
    }
    results
        .remove(&graph.root)
        .ok_or_else(|| "missing root solver term".into())
}

/// Convert shared AST nodes into directly composable Z3 expressions.
///
/// Expressions retain the safe binding's active thread-local context. Construct and
/// use this converter in that context; its maps survive conversions and failures.
/// Construction selects native C++ SMT-LIB2 printing for that shared backend context.
pub struct TritonToZ3 {
    evaluate: bool,
    context: z3::Context,
    /// Native let bindings; callers may inspect or replace shared graph nodes.
    pub symbols: HashMap<String, NodeHandle>,
    invalid_symbols: HashMap<Vec<u8>, NodeHandle>,
    /// Encountered variables keyed by their original symbolic name, including eval mode.
    pub variables: HashMap<String, VariableHandle>,
}

impl Default for TritonToZ3 {
    fn default() -> Self {
        Self::new(true)
    }
}

impl TritonToZ3 {
    /// Create a converter; `evaluate` substitutes current concrete variable values.
    pub fn new(evaluate: bool) -> Self {
        let context = z3::Context::thread_local();
        crate::z3_print::native_printing(&context);
        Self {
            evaluate,
            context,
            symbols: HashMap::new(),
            invalid_symbols: HashMap::new(),
            variables: HashMap::new(),
        }
    }

    /// Snapshot all native let names as exact bytes, including invalid UTF-8.
    pub fn symbols_bytes(&self) -> HashMap<Vec<u8>, NodeHandle> {
        self.symbols
            .iter()
            .map(|(name, node)| (name.as_bytes().to_vec(), node.clone()))
            .chain(
                self.invalid_symbols
                    .iter()
                    .map(|(name, node)| (name.clone(), node.clone())),
            )
            .collect()
    }

    /// Insert a native byte name; valid UTF-8 names also use the existing public inventory.
    pub fn set_symbol_bytes(&mut self, name: Vec<u8>, node: NodeHandle) {
        match String::from_utf8(name) {
            Ok(name) => {
                self.symbols.insert(name, node);
            }
            Err(error) => {
                self.invalid_symbols.insert(error.into_bytes(), node);
            }
        }
    }

    /// Remove an exact native byte name from its matching inventory.
    pub fn remove_symbol_bytes(&mut self, name: &[u8]) -> Option<NodeHandle> {
        match std::str::from_utf8(name) {
            Ok(name) => self.symbols.remove(name),
            Err(_) => self.invalid_symbols.remove(name),
        }
    }

    /// Borrow the Z3 context retained by this converter and its returned terms.
    pub fn context(&self) -> &z3::Context {
        &self.context
    }

    /// Translate `node`, retaining inventories and the native error/partial-state behavior.
    pub fn convert(&mut self, node: &NodeHandle) -> Result<Dynamic, String> {
        if self.context.get_z3_context() != z3::Context::thread_local().get_z3_context() {
            return Err("TritonToZ3::convert(): the converter's Z3 context is not active.".into());
        }
        let (graph, variables) = snapshot(node)?;
        let owners: HashMap<_, _> = extract_nodes(node, true, true)?
            .into_iter()
            .map(|n| (n.identity(), n))
            .collect();
        let mut symbols: HashMap<_, _> = self
            .symbols
            .iter()
            .map(|(name, node)| (name.as_bytes().to_vec(), node.identity()))
            .chain(
                self.invalid_symbols
                    .iter()
                    .map(|(name, node)| (name.clone(), node.identity())),
            )
            .collect();
        let mut encountered = Vec::new();
        let result =
            convert_graph_with_state(&graph, self.evaluate, &mut symbols, &mut encountered);
        for name in encountered {
            if let Some(variable) = variables.get(&name) {
                self.variables.insert(name, variable.clone());
            }
        }
        for (name, identity) in symbols {
            if let Some(owner) = owners.get(&identity) {
                self.set_symbol_bytes(name, owner.clone());
            }
        }
        result.map_err(|error| {
            if error == "Z3Solver::evaluate(): invalid argument" {
                "invalid argument".into()
            } else {
                error
            }
        })
    }
}

/// Rebuild directly supplied Z3 expressions in one retained Ferriton AST context.
pub struct Z3ToTriton {
    context: ContextHandle,
}

impl Z3ToTriton {
    /// Retain `context`; known symbolic names resolve to its existing variable nodes.
    pub fn new(context: ContextHandle) -> Self {
        Self { context }
    }

    /// Borrow the shared context that owns reconstructed graph nodes.
    pub fn context(&self) -> &ContextHandle {
        &self.context
    }

    /// Convert a backend expression; unsupported applications return the native diagnostic.
    pub fn convert(&self, expression: &Dynamic) -> Result<NodeHandle, String> {
        reverse(expression, &self.context)
    }
}

// TODO: use the binding's indexed rotate constructor when it exposes one. The
// parser builds only an operator template; substitution preserves the operand
// object without printing/parsing user symbols or a potentially large expression.
fn indexed_rotate(node: &BV, amount: u32, left: bool) -> Result<BV, String> {
    let solver = Solver::new();
    let name = "__ferriton_indexed_rotate_operand";
    let operation = if left { "rotate_left" } else { "rotate_right" };
    solver.load_smtlib2(format!("(declare-const {name} (_ BitVec {})) (assert (= ((_ {operation} {amount}) {name}) {name}))", node.get_size())).map_err(|e| e.to_string())?;
    let template = solver
        .get_assertions()
        .first()
        .and_then(|n| n.nth_child(0))
        .ok_or("missing indexed rotate template")?;
    let placeholder: Dynamic = BV::new_const(name, node.get_size()).into();
    template
        .substitute(&[(&placeholder, &Dynamic::from_ast(node))])
        .as_bv()
        .ok_or_else(|| "missing indexed rotate result".into())
}

fn status(solver: &Solver, result: SatResult) -> SolverStatus {
    match result {
        SatResult::Sat => SolverStatus::Sat,
        SatResult::Unsat => SolverStatus::Unsat,
        SatResult::Unknown => match solver.get_reason_unknown().as_deref() {
            Some("timeout") => SolverStatus::Timeout,
            Some("max. memory exceeded") => SolverStatus::OutOfMemory,
            _ => SolverStatus::Unknown,
        },
    }
}

impl Z3Solver {
    fn solver(&self, root: &Dynamic, timeout: u32) -> Result<Solver, String> {
        let solver = Solver::new();
        solver.assert(root.as_bool().ok_or("Z3: expected logical node")?);
        let mut parameters = Params::new();
        let timeout = if timeout != 0 { timeout } else { self.timeout };
        if timeout != 0 {
            parameters.set_u32(":timeout", timeout);
        }
        if self.memory_limit != 0 {
            parameters.set_u32(":max_memory", self.memory_limit);
        }
        solver.set_params(&parameters).map_err(|e| e.to_string())?;
        Ok(solver)
    }

    /// Concretize shared variables and evaluate with Z3, returning an unsigned 512-bit value.
    pub fn evaluate(&self, node: Option<&NodeHandle>) -> Result<BigUint, String> {
        let node = node.ok_or("Z3Solver::simplify(): node cannot be null.")?;
        let (graph, _) = snapshot(node)?;
        z3::with_z3_config(&z3::Config::new(), || {
            let expression = convert_graph(&graph, true)?.simplify();
            if let Some(logical) = expression.as_bool() {
                return Ok(BigUint::from(logical.as_bool() == Some(true)));
            }
            // Native uint512 parsing of Z3's non-numeral array sentinel yields zero.
            if expression.as_array().is_some() {
                return Ok(0u8.into());
            }
            decimal(&expression.to_string())
                .map_err(|_| "Z3Solver::evaluate(): invalid argument".into())
        })
    }

    fn query(
        &self,
        graph: &Graph,
        mut limit: u32,
        timeout: u32,
    ) -> Result<(RawModels, SolverStatus, u32), String> {
        z3::with_z3_config(&z3::Config::new(), || {
            let root = convert_graph(graph, false)?;
            let solver = self.solver(&root, timeout)?;
            let start = Instant::now();
            let mut result = solver.check();
            let first_status = status(&solver, result);
            let mut models = Vec::new();
            while result == SatResult::Sat && limit >= 1 {
                let model = solver
                    .get_model()
                    .ok_or("Z3Solver::getModels(): model unavailable")?;
                let mut entries = Vec::new();
                let mut blocked = Vec::new();
                for declaration in &model {
                    let name = declaration.name();
                    let term = declaration
                        .apply(&[])
                        .as_bv()
                        .ok_or("Z3Solver::getModels(): invalid argument")?;
                    let value = model
                        .get_const_interp(&term)
                        .ok_or("Z3Solver::getModels(): value unavailable")?;
                    entries.push((name, decimal(&value.to_string())?));
                    blocked.push(BV::distinct(&[&term, &value]));
                }
                if entries.is_empty() {
                    break;
                }
                models.push(entries);
                limit -= 1;
                if limit != 0 {
                    if !blocked.is_empty() {
                        solver.assert(Bool::or(&blocked));
                    }
                    result = solver.check();
                }
            }
            Ok((models, first_status, start.elapsed().as_millis() as u32))
        })
    }

    /// Simplify symbolic terms and reconstruct the result within the original graph context.
    pub fn simplify(&self, node: Option<&NodeHandle>) -> Result<NodeHandle, String> {
        let node = node.ok_or("Z3Solver::simplify(): node cannot be null.")?;
        let (graph, _) = snapshot(node)?;
        // This operation retains no backend terms or conversion cache. Keep its
        // conversion, simplification and reconstruction in the current context,
        // as the public converters do, instead of translating the result into a
        // second context. Query-only limits remain on the fresh solver context.
        let simplified = convert_graph(&graph, false)?.simplify();
        reverse(&simplified, &node.context())
    }
}

impl SolverInterface for Z3Solver {
    fn name(&self) -> &str {
        "z3"
    }
    fn set_timeout(&mut self, milliseconds: u32) {
        self.timeout = milliseconds;
    }
    fn set_memory_limit(&mut self, megabytes: u32) {
        self.memory_limit = megabytes;
    }
    fn get_model(
        &self,
        node: Option<&NodeHandle>,
        st: Option<&mut SolverStatus>,
        timeout: u32,
        time: Option<&mut u32>,
    ) -> Result<Model, String> {
        Ok(self
            .get_models(node, 1, st, timeout, time)?
            .into_iter()
            .next()
            .unwrap_or_default())
    }
    fn get_models(
        &self,
        node: Option<&NodeHandle>,
        limit: u32,
        st: Option<&mut SolverStatus>,
        timeout: u32,
        time: Option<&mut u32>,
    ) -> Result<Vec<Model>, String> {
        let mut node = node
            .ok_or("Z3Solver::getModels(): node cannot be null.")?
            .clone();
        if node.node_type() == NodeType::Assert {
            node = children(&node)?[0].clone();
        }
        if !node.is_logical() {
            return Err("Z3Solver::getModels(): Must be a logical node.".into());
        }
        let (graph, variables) = snapshot(&node)?;
        let (raw, first_status, elapsed) = self.query(&graph, limit, timeout)?;
        if let Some(st) = st {
            *st = first_status;
        }
        if let Some(time) = time {
            *time = elapsed;
        }
        raw.into_iter()
            .map(|entries| {
                entries
                    .into_iter()
                    .map(|(name, value)| {
                        let variable = variables
                            .get(&name)
                            .ok_or("Z3Solver::getModels(): variable unavailable")?;
                        let entry = SolverModel::new(variable.clone(), value);
                        Ok((entry.id()?, entry))
                    })
                    .collect()
            })
            .collect()
    }

    fn is_sat(
        &self,
        node: Option<&NodeHandle>,
        st: Option<&mut SolverStatus>,
        timeout: u32,
        time: Option<&mut u32>,
    ) -> Result<bool, String> {
        let node = node.ok_or("Z3Solver::isSat(): node cannot be null.")?;
        if !node.is_logical() {
            return Err("Z3Solver::isSat(): Must be a logical node.".into());
        }
        let (graph, _) = snapshot(node)?;
        let (_, first_status, elapsed) = self.query(&graph, 0, timeout)?;
        if let Some(time) = time {
            *time = elapsed;
        }
        if let Some(st) = st {
            *st = first_status;
        }
        Ok(first_status == SolverStatus::Sat)
    }
}

// The safe binding omits indexed declaration parameters. Read their documented SMT-LIB
// representation, limiting parsing to the numeric head; never parse or rebuild operands.
fn indices(expression: &Dynamic) -> Vec<u32> {
    expression
        .to_string()
        .split(')')
        .next()
        .unwrap_or("")
        .split_whitespace()
        .filter_map(|s| s.parse().ok())
        .collect()
}

fn reverse(expression: &Dynamic, context: &ContextHandle) -> Result<NodeHandle, String> {
    if expression.kind() == z3::AstKind::Quantifier {
        return Err("Z3ToTriton::visit(): Quantifier not supported yet.".into());
    }
    if !expression.is_app() {
        return Err("Z3ToTriton::visit(): At this moment only application are supported.".into());
    }
    let declaration = expression.decl();
    let kind = declaration.kind();
    let arity = match kind {
        DeclKind::Eq => Some(("EQ", 2, false)),
        DeclKind::Distinct => Some(("DISTINCT", 2, true)),
        DeclKind::Iff => Some(("IFF", 2, false)),
        DeclKind::Ite => Some(("ITE", 3, false)),
        DeclKind::And => Some(("AND", 2, true)),
        DeclKind::Or => Some(("OR", 2, true)),
        DeclKind::Xor => Some(("XOR", 2, false)),
        DeclKind::Not => Some(("NOT", 1, false)),
        DeclKind::Bneg => Some(("BNEG", 1, false)),
        DeclKind::Badd => Some(("BADD", 2, true)),
        DeclKind::Bsub => Some(("BSUB", 2, true)),
        DeclKind::Bmul => Some(("BMUL", 2, true)),
        DeclKind::Bsdiv | DeclKind::BsdivI => Some(("BSDIV", 2, true)),
        DeclKind::Budiv | DeclKind::BudivI => Some(("BUDIV", 2, true)),
        DeclKind::Bsrem | DeclKind::BsremI => Some(("BSREM", 2, true)),
        DeclKind::Burem | DeclKind::BuremI => Some(("BUREM", 2, true)),
        DeclKind::Bsmod | DeclKind::BsmodI => Some(("BSMOD", 2, true)),
        DeclKind::Uleq => Some(("ULEQ", 2, true)),
        DeclKind::Sleq => Some(("SLEQ", 2, true)),
        DeclKind::Ugeq => Some(("UGEQ", 2, true)),
        DeclKind::Sgeq => Some(("SGEQ", 2, true)),
        DeclKind::Ult => Some(("ULT", 2, true)),
        DeclKind::Slt => Some(("SLT", 2, true)),
        DeclKind::Ugt => Some(("UGT", 2, true)),
        DeclKind::Sgt => Some(("SGT", 2, true)),
        DeclKind::Band => Some(("BAND", 2, true)),
        DeclKind::Bor => Some(("BOR", 2, true)),
        DeclKind::Bnot => Some(("BNOT", 1, false)),
        DeclKind::Bxor => Some(("BXOR", 2, true)),
        DeclKind::Bnand => Some(("BNAND", 2, true)),
        DeclKind::Bnor => Some(("BNOR", 2, true)),
        DeclKind::Bxnor => Some(("BXNOR", 2, true)),
        DeclKind::Concat => Some(("CONCAT", 2, true)),
        DeclKind::SignExt => Some(("SIGN_EXT", 1, false)),
        DeclKind::ZeroExt => Some(("ZERO_EXT", 1, false)),
        DeclKind::Extract => Some(("EXTRACT", 1, false)),
        DeclKind::Bshl => Some(("BSHL", 2, true)),
        DeclKind::Blshr => Some(("BLSHR", 2, true)),
        DeclKind::Bashr => Some(("BASHR", 2, true)),
        DeclKind::RotateLeft => Some(("ROTATE_LEFT", 1, false)),
        DeclKind::RotateRight => Some(("ROTATE_RIGHT", 1, false)),
        _ => None,
    };
    if let Some((name, count, minimum)) = arity {
        let actual = expression.num_children();
        if (minimum && actual < count) || (!minimum && actual != count) {
            let amount = match count {
                1 => "one argument",
                2 => "two arguments",
                _ => "three arguments",
            };
            return Err(format!(
                "Z3ToTriton::visit(): Z3_OP_{name} must contain {}{amount}.",
                if minimum { "at least " } else { "" }
            ));
        }
    }
    let child = |i| {
        expression
            .nth_child(i)
            .ok_or_else(|| "missing Z3 child".to_string())
    };
    let n = |i| reverse(&child(i)?, context);
    let binary = match kind {
        DeclKind::Badd => Some(BinaryOp::Add),
        DeclKind::Bsub => Some(BinaryOp::Sub),
        DeclKind::Bmul => Some(BinaryOp::Mul),
        DeclKind::Bsdiv | DeclKind::BsdivI => Some(BinaryOp::Sdiv),
        DeclKind::Budiv | DeclKind::BudivI => Some(BinaryOp::Udiv),
        DeclKind::Bsrem | DeclKind::BsremI => Some(BinaryOp::Srem),
        DeclKind::Burem | DeclKind::BuremI => Some(BinaryOp::Urem),
        DeclKind::Bsmod | DeclKind::BsmodI => Some(BinaryOp::Smod),
        DeclKind::Band => Some(BinaryOp::And),
        DeclKind::Bor => Some(BinaryOp::Or),
        DeclKind::Bxor => Some(BinaryOp::Xor),
        DeclKind::Bnand => Some(BinaryOp::Nand),
        DeclKind::Bnor => Some(BinaryOp::Nor),
        DeclKind::Bxnor => Some(BinaryOp::Xnor),
        DeclKind::Bshl => Some(BinaryOp::Shl),
        DeclKind::Blshr => Some(BinaryOp::Lshr),
        DeclKind::Bashr => Some(BinaryOp::Ashr),
        _ => None,
    };
    if let Some(operation) = binary {
        let mut node = AstContext::binary(context, operation, &n(0)?, &n(1)?)?;
        for i in 2..expression.num_children() {
            node = AstContext::binary(context, operation, &node, &n(i)?)?;
        }
        return Ok(node);
    }
    let comparison = match kind {
        DeclKind::Eq => Some(ComparisonOp::Equal),
        DeclKind::Distinct => Some(ComparisonOp::Distinct),
        DeclKind::Uleq => Some(ComparisonOp::Ule),
        DeclKind::Sleq => Some(ComparisonOp::Sle),
        DeclKind::Ugeq => Some(ComparisonOp::Uge),
        DeclKind::Sgeq => Some(ComparisonOp::Sge),
        DeclKind::Ult => Some(ComparisonOp::Ult),
        DeclKind::Slt => Some(ComparisonOp::Slt),
        DeclKind::Ugt => Some(ComparisonOp::Ugt),
        DeclKind::Sgt => Some(ComparisonOp::Sgt),
        _ => None,
    };
    if let Some(operation) = comparison {
        let mut node = AstContext::comparison(context, operation, &n(0)?, &n(1)?)?;
        for i in 2..expression.num_children() {
            node = AstContext::comparison(context, operation, &node, &n(i)?)?;
        }
        return Ok(node);
    }
    match kind {
        DeclKind::Bnum => AstContext::bitvector(
            context,
            decimal(&expression.to_string())?,
            expression
                .as_bv()
                .ok_or("missing bitvector sort")?
                .get_size(),
        ),
        DeclKind::True | DeclKind::False => AstContext::equal(
            context,
            &AstContext::bitvector(context, 1u8.into(), 1)?,
            &AstContext::bitvector(context, u8::from(kind == DeclKind::True).into(), 1)?,
        ),
        DeclKind::Uninterpreted => {
            let existing = context.borrow().variable_node(&declaration.name())?;
            Ok(existing.unwrap_or_else(|| AstContext::string(context, declaration.name())))
        }
        DeclKind::Bneg | DeclKind::Bnot => AstContext::unary(
            context,
            if kind == DeclKind::Bneg {
                UnaryOp::Neg
            } else {
                UnaryOp::Not
            },
            &n(0)?,
        ),
        DeclKind::Iff => AstContext::iff(context, &n(0)?, &n(1)?),
        DeclKind::Ite => AstContext::ite(context, &n(0)?, &n(1)?, &n(2)?),
        DeclKind::Not => AstContext::lnot(context, &n(0)?),
        DeclKind::And | DeclKind::Or | DeclKind::Xor | DeclKind::Concat => {
            let nodes: Vec<_> = (0..expression.num_children())
                .map(n)
                .collect::<Result<_, _>>()?;
            if kind == DeclKind::Concat {
                AstContext::concat_many(context, &nodes)
            } else {
                AstContext::logical_many(
                    context,
                    match kind {
                        DeclKind::And => LogicalOp::And,
                        DeclKind::Or => LogicalOp::Or,
                        _ => LogicalOp::Xor,
                    },
                    &nodes,
                )
            }
        }
        DeclKind::SignExt
        | DeclKind::ZeroExt
        | DeclKind::Extract
        | DeclKind::RotateLeft
        | DeclKind::RotateRight => {
            let parameters = indices(expression);
            let first = *parameters.first().ok_or("missing Z3 indexed parameter")?;
            let node = n(0)?;
            match kind {
                DeclKind::SignExt => AstContext::sx(context, first, &node),
                DeclKind::ZeroExt => AstContext::zx(context, first, &node),
                DeclKind::Extract => AstContext::extract(
                    context,
                    first,
                    *parameters.get(1).ok_or("missing extract low index")?,
                    &node,
                ),
                DeclKind::RotateLeft => AstContext::bvrol(context, &node, first),
                _ => AstContext::bvror(context, &node, first),
            }
        }
        DeclKind::Select => AstContext::select_node(context, &n(0)?, &n(1)?),
        DeclKind::Store => AstContext::store_node(context, &n(0)?, &n(1)?, &n(2)?),
        DeclKind::ConstArray => {
            let index = expression
                .get_sort()
                .to_string()
                .split_whitespace()
                .find_map(|s| s.trim_end_matches(')').parse::<u32>().ok())
                .ok_or("missing array index size")?;
            Ok(AstContext::array(context, index))
        }
        _ => Err(format!(
            "Z3ToTriton::visit(): '{}' AST node not supported yet",
            declaration.name()
        )),
    }
}
