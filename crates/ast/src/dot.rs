//! Stateful Graphviz export preserving AST identity, reference edges and SSA metadata.

use super::{
    ByteOutput, ExpressionHandle, NodeHandle, NodeType, SymbolicRegistry, extract_nodes,
    metadata_utf8, print_node_bytes,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

/// A reusable DOT lifter. Calls accumulate graph definitions, edges and expression metadata.
/// IDs identify live allocations within this process; compare different runs by graph identity.
/// Retained handles keep the native persistent metadata safe after the caller releases owners.
#[derive(Default)]
pub struct DotLifter {
    unique_id: usize,
    nodes: BTreeSet<(usize, Vec<u8>)>,
    edges: BTreeSet<(usize, usize)>,
    information: BTreeMap<usize, ExpressionHandle>,
    expressions: BTreeMap<u64, ExpressionHandle>,
    retained: BTreeMap<usize, NodeHandle>,
}

impl DotLifter {
    /// Create an empty persistent lifter with its synthetic variable counter set to zero.
    pub fn new() -> Self {
        Self::default()
    }

    /// Export `expression` and its SSA slice, retaining earlier graphs and cluster metadata.
    /// Return native null-expression or missing-AST errors without changing presentation mode.
    pub fn lift_expression(
        &mut self,
        expression: Option<&ExpressionHandle>,
    ) -> Result<String, String> {
        metadata_utf8(self.lift_expression_bytes(expression)?)
    }

    /// Export the persistent SSA graph with exact native metadata bytes.
    pub fn lift_expression_bytes(
        &mut self,
        expression: Option<&ExpressionHandle>,
    ) -> Result<Vec<u8>, String> {
        self.expressions = SymbolicRegistry::slice_expressions(expression)?
            .into_iter()
            .collect();
        let expression = expression
            .ok_or_else(|| "SymbolicEngine::sliceExpressions(): expr cannot be null.".to_owned())?;
        let mut ordered = vec![expression.clone()];
        let mut seen = std::collections::HashSet::from([expression.id()]);
        for node in extract_nodes(&expression.root()?, true, false)? {
            if let Some(target) = node.referenced_expression()
                && seen.insert(target.id())
            {
                ordered.push(target);
            }
        }
        // Assigning an existing ID updates its value without moving its native map slot.
        let ordered: Vec<_> = ordered
            .into_iter()
            .filter_map(|entry| self.expressions.get(&entry.id()).cloned())
            .collect();
        // Metadata collisions expose the oracle's MSVC unordered-map iteration order.
        // Reproduce its integer-key bucket order instead of selecting by SSA ID or address.
        for index in native_slice_order(&ordered) {
            let expression = &ordered[index];
            let root = expression.root()?;
            self.information.insert(root.identity(), expression.clone());
            self.retained.insert(root.identity(), root);
        }
        self.lift_ast_bytes(Some(&expression.root()?))
    }

    /// Export `root`, unrolling references and retaining prior expression legend and graph state.
    /// A null root reports the native traversal error; all text uses the nodes' current mode.
    pub fn lift_ast(&mut self, root: Option<&NodeHandle>) -> Result<String, String> {
        metadata_utf8(self.lift_ast_bytes(root)?)
    }

    /// Export a persistent AST graph as bytes, preserving invalid UTF-8 labels.
    pub fn lift_ast_bytes(&mut self, root: Option<&NodeHandle>) -> Result<Vec<u8>, String> {
        let root =
            root.ok_or_else(|| "triton::ast::nodesExtraction(): Node cannot be null.".to_owned())?;
        let mut output = ByteOutput::from("digraph triton {\nordering=\"out\";\nfontname=mono;\n");
        if !self.expressions.is_empty() {
            output.push_str("legend [fontname=mono style=filled fillcolor=lightyellow color=black shape=box label=\"Instructions involved in the expression\n\n");
            for expression in self.expressions.values() {
                output.push_bytes(&expression.disassembly_bytes());
                output.push_str("\\l");
            }
            output.push_str("\n\"];\n");
        }
        for (identity, expression) in &self.information {
            // Graphviz escaping is intentionally unchanged: native prints metadata verbatim.
            let _ = write!(
                output,
                "subgraph cluster_{identity} {{\n  rank=max;\n  bgcolor=lightgrey;\n  node [style=filled, color=black, fillcolor=white];\n  label=\""
            );
            output.push_bytes(&expression.disassembly_bytes());
            let _ = writeln!(output, "\";\n  {identity};\n}}");
        }
        self.iterate(root)?;
        for (identity, label) in &self.nodes {
            let _ = write!(output, "{identity} ");
            output.push_bytes(label);
            output.push('\n');
        }
        for (parent, child) in &self.edges {
            let _ = writeln!(output, "{parent} -> {child}");
        }
        if !self.expressions.is_empty() {
            let _ = writeln!(output, "legend -> {} [style=dotted];", root.identity());
        }
        output.push_str("}\n");
        Ok(output.0)
    }

    fn label(&mut self, node: &NodeHandle, label: String) {
        self.label_bytes(node, label.into_bytes());
    }

    fn label_bytes(&mut self, node: &NodeHandle, label: Vec<u8>) {
        self.nodes.insert((node.identity(), label));
    }

    fn iterate(&mut self, root: &NodeHandle) -> Result<(), String> {
        for node in extract_nodes(root, true, false)? {
            let children = node.children().into_iter().flatten().collect::<Vec<_>>();
            self.retained.insert(node.identity(), node.clone());
            match node.node_type() {
                NodeType::BitVector => {
                    if let [value, size, ..] = children.as_slice() {
                        self.label(&node, format!("[label=\"0x{:x} : {}-bit\" style=filled, color=black, fillcolor=lightblue];", value.integer_value()?, size.integer_value()?));
                    }
                    continue;
                }
                NodeType::Array => {
                    self.label(&node, "[label=\"MEMORY\"];".into());
                    continue;
                }
                NodeType::Integer | NodeType::Variable => (),
                NodeType::String => self.label_bytes(&node, byte_label(&node, false)?),
                NodeType::Reference => {
                    let mut current = node.clone();
                    while current.node_type() == NodeType::Reference {
                        let expression = current.referenced_expression().ok_or_else(|| {
                            "SymbolicExpression::getAst(): No AST defined.".to_owned()
                        })?;
                        let next = expression.root()?;
                        self.label(&current, format!("[label=\"Ref #{}\"];", expression.id()));
                        self.edges.insert((current.identity(), next.identity()));
                        current = next;
                    }
                }
                kind => {
                    self.label(&node, format!("[label=\"{}\"];", operation_label(kind)));
                    match kind {
                        NodeType::Extract => {
                            if let [hi, lo, ..] = children.as_slice() {
                                self.label(hi, format!("[label=\"hi:{}\"];", hi.integer_value()?));
                                self.label(lo, format!("[label=\"lo:{}\"];", lo.integer_value()?));
                            }
                        }
                        NodeType::Rol | NodeType::Ror => {
                            if let Some(amount) = children.get(1) {
                                self.label(
                                    amount,
                                    format!("[label=\"{}-bit\"];", amount.integer_value()?),
                                );
                            }
                        }
                        NodeType::Sx | NodeType::Zx => {
                            if let Some(amount) = children.first() {
                                self.label(
                                    amount,
                                    format!("[label=\"{}-bit\"];", amount.integer_value()?),
                                );
                            }
                        }
                        _ => (),
                    }
                }
            }
            for child in children {
                if child.node_type() == NodeType::Variable {
                    self.unique_id = self.unique_id.wrapping_add(1);
                    self.nodes
                        .insert((self.unique_id, byte_label(&child, true)?));
                    self.edges.insert((node.identity(), self.unique_id));
                } else {
                    self.edges.insert((node.identity(), child.identity()));
                }
            }
        }
        Ok(())
    }
}

fn native_slice_order(expressions: &[ExpressionHandle]) -> Vec<usize> {
    fn hash(id: u64) -> u64 {
        id.to_le_bytes()
            .into_iter()
            .fold(14_695_981_039_346_656_037u64, |state, byte| {
                (state ^ u64::from(byte)).wrapping_mul(1_099_511_628_211)
            })
    }
    fn insert(order: &mut Vec<usize>, index: usize, mask: usize, expressions: &[ExpressionHandle]) {
        let bucket = hash(expressions[index].id()) as usize & mask;
        let position = order
            .iter()
            .position(|&other| hash(expressions[other].id()) as usize & mask == bucket)
            .unwrap_or(order.len());
        order.insert(position, index);
    }
    let mut buckets = 8usize;
    let mut order = Vec::with_capacity(expressions.len());
    for index in 0..expressions.len() {
        if index + 1 > buckets {
            buckets = if buckets < 512 {
                buckets * 8
            } else {
                (index + 1).next_power_of_two()
            };
            let previous = std::mem::take(&mut order);
            for existing in previous {
                insert(&mut order, existing, buckets - 1, expressions);
            }
        }
        insert(&mut order, index, buckets - 1, expressions);
    }
    order
}

fn operation_label(kind: NodeType) -> &'static str {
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
        NodeType::Compound => "COMPOUND",
        NodeType::Concat => "CONCAT",
        NodeType::Declare => "DECLARE",
        NodeType::Distinct => "!=",
        NodeType::Equal => "==",
        NodeType::Extract => "EXTRACT",
        NodeType::Forall => "FORALL",
        NodeType::Iff => "IFF",
        NodeType::Ite => "ITE",
        NodeType::Land => "LAND",
        NodeType::Let => "LET",
        NodeType::Lnot => "LNOT",
        NodeType::Lor => "LOR",
        NodeType::Lxor => "LXOR",
        NodeType::Select => "SELECT",
        NodeType::Store => "STORE",
        NodeType::Sx => "SX",
        NodeType::Zx => "ZX",
        NodeType::Array
        | NodeType::BitVector
        | NodeType::Integer
        | NodeType::Variable
        | NodeType::Reference
        | NodeType::String => "",
    }
}

/// Export `root` with a fresh DOT lifter, returning native text or a traversal error.
pub fn lift_to_dot(root: Option<&NodeHandle>) -> Result<String, String> {
    DotLifter::new().lift_ast(root)
}

/// Export `expression` and its dependencies with a fresh DOT lifter, or return its native error.
pub fn lift_expression_to_dot(expression: Option<&ExpressionHandle>) -> Result<String, String> {
    DotLifter::new().lift_expression(expression)
}

fn byte_label(node: &NodeHandle, variable: bool) -> Result<Vec<u8>, String> {
    let mut bytes = b"[label=\"".to_vec();
    bytes.extend(print_node_bytes(node)?);
    bytes.extend_from_slice(if variable {
        b"\" rank=max style=filled, color=black, fillcolor=lightgreen];"
    } else {
        b"\"];"
    });
    Ok(bytes)
}

/// Export an AST through a fresh lifter without converting metadata bytes.
pub fn lift_to_dot_bytes(root: Option<&NodeHandle>) -> Result<Vec<u8>, String> {
    DotLifter::new().lift_ast_bytes(root)
}

/// Export an SSA expression through a fresh lifter without converting metadata bytes.
pub fn lift_expression_to_dot_bytes(
    expression: Option<&ExpressionHandle>,
) -> Result<Vec<u8>, String> {
    DotLifter::new().lift_expression_bytes(expression)
}
