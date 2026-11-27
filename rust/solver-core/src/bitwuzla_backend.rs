//! Bitwuzla queries over temporary terms backed by the shared Ferriton AST.

use crate::{Model, SolverInterface, SolverModel, SolverStatus, conversion::*};
use bitwuzla::{Bitwuzla, Kind, Opt, Options, SatResult, Sort, Term, TermManager};
use ferriton_ast_foundation_core::{NodeHandle, NodeType, VariableHandle, extract_nodes};
use num_bigint::BigUint;
use std::{
    cell::Cell,
    collections::{BTreeMap, HashMap},
    rc::Rc,
    time::Instant,
};

/// Optional Bitwuzla backend, retaining native timeout and platform-specific memory limits.
#[derive(Default)]
pub struct BitwuzlaSolver {
    timeout: u32,
    memory_limit: u32,
}

struct Converted {
    root: Term,
    variables: Vec<(Term, VariableHandle)>,
}

/// Stateful direct conversion using a single externally composable term manager.
///
/// The manager is borrowed so every returned term and sort belongs to the same
/// backend universe. Cached graph owners prevent pointer identities being reused.
pub struct TritonToBitwuzla<'tm> {
    manager: &'tm TermManager,
    evaluate: bool,
    results: HashMap<usize, Option<Term>>,
    variables: Vec<(Term, VariableHandle)>,
    symbols: HashMap<Vec<u8>, usize>,
    sorts: BTreeMap<u32, Sort>,
    owners: HashMap<usize, NodeHandle>,
}

impl<'tm> TritonToBitwuzla<'tm> {
    /// Bind to `manager`; `evaluate` substitutes current concrete variable values.
    pub fn new(manager: &'tm TermManager, evaluate: bool) -> Self {
        Self {
            manager,
            evaluate,
            results: HashMap::new(),
            variables: Vec::new(),
            symbols: HashMap::new(),
            sorts: BTreeMap::new(),
            owners: HashMap::new(),
        }
    }

    /// Borrow the manager for composing converted terms with application formulas.
    pub fn term_manager(&self) -> &'tm TermManager {
        self.manager
    }

    /// Borrow native term-to-variable entries accumulated across all conversions.
    pub fn variables(&self) -> &[(Term, VariableHandle)] {
        &self.variables
    }

    /// Borrow cached sorts for bitvector literals and variables, ordered by width.
    pub fn bitvector_sorts(&self) -> &BTreeMap<u32, Sort> {
        &self.sorts
    }

    /// Translate `root`; integer metadata yields `None`, matching a native null term.
    pub fn convert(&mut self, root: &NodeHandle) -> Result<Option<Term>, String> {
        let tm = self.manager;
        let evaluate = self.evaluate;
        let results = &mut self.results;
        let variables = &mut self.variables;
        let symbols = &mut self.symbols;
        let sorts = &mut self.sorts;
        for node in extract_nodes(root, true, true)? {
            self.owners.insert(node.identity(), node.clone());
            let nodes = children(&node)?;
            let c: Vec<Option<Term>> = nodes
                .iter()
                .map(|n| {
                    results
                        .get(&n.identity())
                        .cloned()
                        .ok_or_else(|| "solver conversion: missing child".into())
                })
                .collect::<Result<_, String>>()?;
            let term = |i: usize| {
                c.get(i)
                    .and_then(Option::as_ref)
                    .ok_or_else(|| "Bitwuzla: expected term".to_string())
            };
            let i = |index: usize| integer(&nodes[index]);
            let mk = |kind, args: &[&Term], indices: &[u64]| tm.mk_term(kind, args, indices);
            let simple = match node.node_type() {
                NodeType::Add => Some(Kind::BvAdd),
                NodeType::And => Some(Kind::BvAnd),
                NodeType::Ashr => Some(Kind::BvAshr),
                NodeType::Lshr => Some(Kind::BvShr),
                NodeType::Mul => Some(Kind::BvMul),
                NodeType::Nand => Some(Kind::BvNand),
                NodeType::Neg => Some(Kind::BvNeg),
                NodeType::Nor => Some(Kind::BvNor),
                NodeType::Not => Some(Kind::BvNot),
                NodeType::Or => Some(Kind::BvOr),
                NodeType::Sdiv => Some(Kind::BvSdiv),
                NodeType::Sge => Some(Kind::BvSge),
                NodeType::Sgt => Some(Kind::BvSgt),
                NodeType::Shl => Some(Kind::BvShl),
                NodeType::Sle => Some(Kind::BvSle),
                NodeType::Slt => Some(Kind::BvSlt),
                NodeType::Smod => Some(Kind::BvSmod),
                NodeType::Srem => Some(Kind::BvSrem),
                NodeType::Sub => Some(Kind::BvSub),
                NodeType::Udiv => Some(Kind::BvUdiv),
                NodeType::Uge => Some(Kind::BvUge),
                NodeType::Ugt => Some(Kind::BvUgt),
                NodeType::Ule => Some(Kind::BvUle),
                NodeType::Ult => Some(Kind::BvUlt),
                NodeType::Urem => Some(Kind::BvUrem),
                NodeType::Xnor => Some(Kind::BvXnor),
                NodeType::Xor => Some(Kind::BvXor),
                NodeType::Concat => Some(Kind::BvConcat),
                NodeType::Distinct => Some(Kind::Distinct),
                NodeType::Equal => Some(Kind::Equal),
                NodeType::Iff => Some(Kind::Iff),
                NodeType::Ite => Some(Kind::Ite),
                NodeType::Land => Some(Kind::And),
                NodeType::Lnot => Some(Kind::Not),
                NodeType::Lor => Some(Kind::Or),
                NodeType::Lxor => Some(Kind::Xor),
                NodeType::Select => Some(Kind::ArraySelect),
                NodeType::Store => Some(Kind::ArrayStore),
                _ => None,
            };
            let out = if let Some(kind) = simple {
                let terms: Vec<&Term> = (0..c.len()).map(term).collect::<Result<_, _>>()?;
                Some(mk(kind, &terms, &[]))
            } else {
                match node.node_type() {
            NodeType::Integer => None,
            NodeType::BitVector => {
                let width = i(1)?;
                let sort = sorts.entry(width).or_insert_with(|| tm.mk_bv_sort(width.into()));
                Some(tm.mk_bv_value(sort,&nodes[0].integer_value()?.to_string(),10).map_err(|e| e.to_string())?)
            },
            NodeType::Array => {
                let sort = tm.mk_array_sort(&tm.mk_bv_sort(i(0)?.into()),&tm.mk_bv_sort(8));
                Some(tm.mk_const_array(&sort,&tm.mk_bv_zero(&tm.mk_bv_sort(8))))
            }
            NodeType::Variable => {
                let variable = node.symbolic_variable().ok_or("missing symbolic variable")?;
                let width = variable.borrow().get_size();
                let sort = sorts.entry(width).or_insert_with(|| tm.mk_bv_sort(width.into()));
                if evaluate { Some(tm.mk_bv_value(sort,&node.evaluate().to_string(),10).map_err(|e| e.to_string())?) }
                else if let Some((term,_)) = variables.iter().find(|(_,v)| Rc::ptr_eq(v,&variable)) { Some(term.clone()) }
                else {
                    let term = tm.mk_const(sort,variable.borrow().get_name());
                    variables.push((term.clone(),variable));
                    Some(term)
                }
            }
            NodeType::Bswap => {
                let sort = tm.mk_bv_sort(node.bitvector_size().into());
                let mask = tm.mk_bv_value_u64(&sort,255);
                let mut out = mk(Kind::BvAnd,&[term(0)?,&mask],&[]);
                for index in (8..node.bitvector_size()).step_by(8) {
                    let shifted = mk(Kind::BvShl,&[&out,&tm.mk_bv_value_u64(&sort,8)],&[]);
                    let byte = mk(Kind::BvAnd,&[&mk(Kind::BvShr,&[term(0)?,&tm.mk_bv_value_u64(&sort,index.into())],&[]),&mask],&[]);
                    out = mk(Kind::BvOr,&[&shifted,&byte],&[]);
                }
                Some(out)
            }
            NodeType::Extract => Some(mk(Kind::BvExtract,&[term(2)?],&[i(0)?.into(),i(1)?.into()])),
            NodeType::Rol | NodeType::Ror => Some(mk(if node.node_type() == NodeType::Rol { Kind::BvRoli } else { Kind::BvRori },&[term(0)?],&[i(1)?.into()])),
            NodeType::Sx | NodeType::Zx => Some(mk(if node.node_type() == NodeType::Sx { Kind::BvSignExtend } else { Kind::BvZeroExtend },&[term(1)?],&[i(0)?.into()])),
            NodeType::Forall => return Err("TritonToBitwuzla::translate(): FORALL node can't be converted due to a Bitwuzla issue (see #1062).".into()),
            NodeType::Reference => results.get(&referenced_root(&node)?.identity()).cloned().ok_or("missing referenced solver term")?,
            NodeType::Let => { symbols.insert(nodes[0].string_bytes()?,nodes[1].identity()); c[2].clone() }
            NodeType::String => {
                let key = symbols.get(&node.string_bytes()?).ok_or("TritonToBitwuzla::translate(): [STRING_NODE] Symbols not found.")?;
                results.get(key).cloned().ok_or("missing bound solver term")?
            }
            _ => return Err("TritonToBitwuzla::translate(): Invalid kind of node.".into()),
        }
            };
            results.insert(node.identity(), out);
        }
        results
            .get(&root.identity())
            .cloned()
            .ok_or_else(|| "unordered_map::at".into())
    }
}

fn convert(root: &NodeHandle, tm: &TermManager, evaluate: bool) -> Result<Converted, String> {
    let mut converter = TritonToBitwuzla::new(tm, evaluate);
    let root = converter.convert(root)?.ok_or("Bitwuzla: expected term")?;
    Ok(Converted {
        root,
        variables: converter.variables,
    })
}

fn solver(tm: &TermManager) -> Result<Bitwuzla, String> {
    let mut options = Options::new();
    options
        .set(Opt::ProduceModels, true)
        .map_err(|e| e.to_string())?;
    Bitwuzla::new(tm, &options).map_err(|e| e.to_string())
}

impl BitwuzlaSolver {
    /// Evaluate with concrete variable values after establishing the native empty SAT state.
    pub fn evaluate(&self, node: Option<&NodeHandle>) -> Result<BigUint, String> {
        let node = node.ok_or("BitwuzlaSolver::evaluate(): node cannot be null.")?;
        let tm = TermManager::new();
        let mut solver = solver(&tm)?;
        if solver.check_sat().map_err(|e| e.to_string())? != SatResult::Sat {
            return Err("BitwuzlaSolver::evaluate(): empty solver didn't return SAT.".into());
        }
        let root = convert(node, &tm, true).map_err(|error| {
            if error == "Bitwuzla: expected term" {
                "bitwuzla: error:  invalid call to 'bitwuzla_term_t* bitwuzla_get_value(Bitwuzla*, BitwuzlaTerm)', invalid term\n".into()
            } else { error }
        })?.root;
        let value = solver.get_value(&root);
        if value.is_bool() {
            Ok(BigUint::from(value.value_bool()))
        } else if value.is_bv_value() {
            decimal(&value.value_str(10))
        } else {
            Err("bitwuzla: error:  invalid call to 'T bitwuzla::Term::value(uint8_t) const [with T = std::__cxx11::basic_string<char>; uint8_t = unsigned char]', expected value term\n".into())
        }
    }
}

impl SolverInterface for BitwuzlaSolver {
    fn name(&self) -> &str {
        "Bitwuzla"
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
        status: Option<&mut SolverStatus>,
        timeout: u32,
        time: Option<&mut u32>,
    ) -> Result<Model, String> {
        Ok(self
            .get_models(node, 1, status, timeout, time)?
            .into_iter()
            .next()
            .unwrap_or_default())
    }
    fn is_sat(
        &self,
        node: Option<&NodeHandle>,
        status: Option<&mut SolverStatus>,
        timeout: u32,
        time: Option<&mut u32>,
    ) -> Result<bool, String> {
        let mut st = SolverStatus::Unknown;
        self.get_models(node, 0, Some(&mut st), timeout, time)?;
        if let Some(status) = status {
            *status = st;
        }
        Ok(st == SolverStatus::Sat)
    }
    fn get_models(
        &self,
        node: Option<&NodeHandle>,
        mut limit: u32,
        status: Option<&mut SolverStatus>,
        timeout: u32,
        time: Option<&mut u32>,
    ) -> Result<Vec<Model>, String> {
        let node = node.ok_or("BitwuzlaSolver::getModels(): Node cannot be null.")?;
        if !node.is_logical() {
            return Err("BitwuzlaSolver::getModels(): Must be a logical node.".into());
        }
        let tm = TermManager::new();
        let mut solver = solver(&tm)?;
        let converted = convert(node, &tm, false)?;
        solver.assert_formula(&converted.root);
        let timeout = if timeout != 0 { timeout } else { self.timeout };
        let termination_status = Rc::new(Cell::new(SolverStatus::Unknown));
        if timeout != 0 || self.memory_limit != 0 {
            let reason = termination_status.clone();
            let start = Instant::now();
            #[cfg(unix)]
            let memory = self.memory_limit;
            #[cfg(unix)]
            let mut last_memory_check = 0;
            solver
                .configure_terminator(move || {
                    let elapsed = start.elapsed().as_millis();
                    if timeout != 0 && elapsed > u128::from(timeout) {
                        reason.set(SolverStatus::Timeout);
                        return true;
                    }
                    #[cfg(unix)]
                    if memory != 0 && elapsed > 100 && elapsed / 1000 > last_memory_check {
                        last_memory_check = elapsed / 1000;
                        let rss =
                            std::fs::read_to_string("/proc/self/status")
                                .ok()
                                .and_then(|text| {
                                    text.lines()
                                        .find(|line| line.starts_with("VmRSS:"))
                                        .and_then(|line| line.split_whitespace().nth(1))
                                        .and_then(|value| value.parse::<u64>().ok())
                                });
                        if rss.is_some_and(|kb| kb / 1024 > u64::from(memory)) {
                            reason.set(SolverStatus::OutOfMemory);
                            return true;
                        }
                    }
                    false
                })
                .map_err(|e| e.to_string())?;
        }
        let start = Instant::now();
        let mut result = solver.check_sat().map_err(|e| e.to_string())?;
        if let Some(status) = status {
            *status = match result {
                SatResult::Sat => SolverStatus::Sat,
                SatResult::Unsat => SolverStatus::Unsat,
                _ => termination_status.get(),
            };
        }
        let mut output = Vec::new();
        while result == SatResult::Sat && limit >= 1 {
            let mut model = Model::new();
            let mut blocked = Vec::new();
            for (term, variable) in &converted.variables {
                let value = solver.get_value(term);
                let entry = SolverModel::new(variable.clone(), decimal(&value.value_str(10))?);
                model.insert(entry.id()?, entry);
                let equal = tm.mk_term(Kind::Equal, &[term, &value], &[]);
                blocked.push(tm.mk_term(Kind::Not, &[equal], &[]));
            }
            if model.is_empty() {
                break;
            }
            output.push(model);
            limit -= 1;
            if limit != 0 {
                let clause = if blocked.len() == 1 {
                    blocked.remove(0)
                } else {
                    tm.mk_term(Kind::Or, &blocked, &[])
                };
                solver.assert_formula(&clause);
                result = solver.check_sat().map_err(|e| e.to_string())?;
            }
        }
        if let Some(time) = time {
            *time = start.elapsed().as_millis() as u32;
        }
        Ok(output)
    }
}
