//! Bounded Triton AST/reference foundation and its characterization transport.
#![forbid(unsafe_code)]

use ferriton_architecture_values_core::{
    BitsVector, Immediate, MemoryState, Register, RegisterId, RegisterSource, RegisterState,
};
use ferriton_modes_core::{Mode, Modes};
use ferriton_numeric_core::{BinaryOp, BitVector, UnaryOp};
use ferriton_symbolic_variable_core::{MetadataString, SymbolicVariable, VariableKind};
use num_bigint::BigUint;
use num_traits::{One, Zero};
use std::cell::{RefCell, RefMut};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::fmt;
use std::rc::{Rc, Weak};

#[path = "dot.rs"]
mod dot;
pub use dot::{
    DotLifter, lift_expression_to_dot, lift_expression_to_dot_bytes, lift_to_dot, lift_to_dot_bytes,
};

const AST_OPTIMIZATIONS: Mode = Mode::AstOptimizations;
const CONSTANT_FOLDING: Mode = Mode::ConstantFolding;

fn mask512() -> BigUint {
    (BigUint::one() << 512usize) - BigUint::one()
}

fn mask(width: u32) -> BigUint {
    // Native masks right-shift a fixed u512 by wrapping (512 - width).
    // Invalid widths can remain cached after a caught initialization error.
    if width == 0 || width > 512 {
        BigUint::zero()
    } else {
        (BigUint::one() << width as usize) - BigUint::one()
    }
}

fn low_u32(value: &BigUint) -> u32 {
    value.iter_u32_digits().next().unwrap_or(0)
}

fn low_u64(value: &BigUint) -> u64 {
    value.iter_u64_digits().next().unwrap_or(0)
}

fn hex(value: &BigUint) -> String {
    format!("0x{value:x}")
}

fn hash2n(mut value: BigUint, count: usize) -> BigUint {
    let mask = mask512();
    for _ in 0..count {
        value = (&value * &value) & &mask;
    }
    value
}

fn rotate_hash(value: BigUint, shift: u32) -> BigUint {
    let shift = shift & 511;
    if shift == 0 {
        return value;
    }
    if value.bits() > 512 {
        let mask = mask512();
        return (((&value << shift as usize) & &mask)
            | (&value >> (512 - shift as usize))
            | BigUint::one())
            & mask;
    }
    let mut digits = [0u32; 16];
    for (slot, digit) in digits.iter_mut().zip(value.iter_u32_digits()) {
        *slot = digit;
    }
    rotate_hash_digits(&digits, shift)
}

// Hashes are uint512 values. Rotate their limbs on the stack instead of
// allocating the intermediate shifts, masks and ORs for every AST node.
fn rotate_hash_digits(digits: &[u32; 16], shift: u32) -> BigUint {
    let shift = shift & 511;
    if shift == 0 {
        return BigUint::from_slice(digits);
    }
    let mut rotated = [0u32; 16];
    let words = shift as usize / 32;
    let bits = shift % 32;
    for (index, digit) in digits.iter().enumerate() {
        rotated[(index + words) & 15] |= digit << bits;
        if bits != 0 {
            rotated[(index + words + 1) & 15] |= digit >> (32 - bits);
        }
    }
    rotated[0] |= 1;
    BigUint::from_slice(&rotated)
}

fn scaled_child_hash(child: Option<&NodeHandle>, factor: u32, shift: u32) -> BigUint {
    let mut digits = [0u32; 16];
    if let Some(child) = child {
        let child = child.rc().borrow();
        if child.hash.bits() > 512 {
            return rotate_hash((&child.hash * factor) & mask512(), shift);
        }
        let mut source = child.hash.iter_u32_digits();
        let mut carry = 0u64;
        for digit in &mut digits {
            let product = u64::from(source.next().unwrap_or(0)) * u64::from(factor) + carry;
            *digit = product as u32;
            carry = product >> 32;
        }
    }
    rotate_hash_digits(&digits, shift)
}

/// An explicit AST node family. The numeric discriminants match Triton's AST enum.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum NodeType {
    Assert = 3,
    Bswap = 5,
    Add = 7,
    And = 13,
    Ashr = 17,
    Lshr = 19,
    Mul = 23,
    Nand = 29,
    Neg = 31,
    Nor = 37,
    Not = 41,
    Or = 43,
    Rol = 47,
    Ror = 53,
    Sdiv = 59,
    Sge = 61,
    Sgt = 67,
    Shl = 71,
    Sle = 73,
    Slt = 79,
    Smod = 83,
    Srem = 89,
    Sub = 97,
    Udiv = 101,
    Uge = 103,
    Ugt = 107,
    Ule = 109,
    Ult = 113,
    Urem = 127,
    Xnor = 131,
    Xor = 137,
    BitVector = 139,
    Compound = 149,
    Concat = 151,
    Declare = 157,
    Distinct = 163,
    Equal = 167,
    Extract = 173,
    Forall = 179,
    Iff = 181,
    Integer = 191,
    Ite = 193,
    Land = 197,
    Let = 199,
    Lnot = 211,
    Lor = 223,
    Lxor = 227,
    Reference = 229,
    String = 233,
    Sx = 239,
    Variable = 241,
    Zx = 251,
    Array = 257,
    Select = 263,
    Store = 269,
}

#[derive(Clone)]
enum NodeKind {
    Assert,
    Compound,
    Declare,
    Forall,
    Let,
    String(MetadataString),
    Integer(BigUint),
    BitVector,
    Variable(Rc<RefCell<SymbolicVariable>>),
    Binary(BinaryOp),
    Comparison(ComparisonOp),
    Iff,
    Ite,
    Logical(LogicalOp),
    Lnot,
    Neg,
    Not,
    Bswap,
    Rol,
    Ror,
    Concat,
    Extract,
    Sx,
    Zx,
    Reference(Option<ExpressionHandle>),
    Array {
        index_size: u32,
        memory: HashMap<u64, u8>,
    },
    Select,
    Store {
        index_size: u32,
        memory: HashMap<u64, u8>,
    },
}

impl NodeKind {
    fn node_type(&self) -> NodeType {
        match self {
            Self::Assert => NodeType::Assert,
            Self::Compound => NodeType::Compound,
            Self::Declare => NodeType::Declare,
            Self::Forall => NodeType::Forall,
            Self::Let => NodeType::Let,
            Self::String(_) => NodeType::String,
            Self::Integer(_) => NodeType::Integer,
            Self::BitVector => NodeType::BitVector,
            Self::Variable(_) => NodeType::Variable,
            Self::Binary(operation) => binary_metadata(*operation).0,
            Self::Comparison(operation) => operation.metadata().0,
            Self::Iff => NodeType::Iff,
            Self::Ite => NodeType::Ite,
            Self::Logical(LogicalOp::And) => NodeType::Land,
            Self::Logical(LogicalOp::Or) => NodeType::Lor,
            Self::Logical(LogicalOp::Xor) => NodeType::Lxor,
            Self::Lnot => NodeType::Lnot,
            Self::Neg => NodeType::Neg,
            Self::Not => NodeType::Not,
            Self::Bswap => NodeType::Bswap,
            Self::Rol => NodeType::Rol,
            Self::Ror => NodeType::Ror,
            Self::Concat => NodeType::Concat,
            Self::Extract => NodeType::Extract,
            Self::Sx => NodeType::Sx,
            Self::Zx => NodeType::Zx,
            Self::Reference(_) => NodeType::Reference,
            Self::Array { .. } => NodeType::Array,
            Self::Select => NodeType::Select,
            Self::Store { .. } => NodeType::Store,
        }
    }
}

/// Native signed/unsigned predicates, distinct from structural `equal_to`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ComparisonOp {
    Sge,
    Sgt,
    Sle,
    Slt,
    Uge,
    Ugt,
    Ule,
    Ult,
    Distinct,
    Equal,
}

impl ComparisonOp {
    fn metadata(self) -> (NodeType, &'static str, &'static str) {
        match self {
            Self::Sge => (NodeType::Sge, "bvsge", ">="),
            Self::Sgt => (NodeType::Sgt, "bvsgt", ">"),
            Self::Sle => (NodeType::Sle, "bvsle", "<="),
            Self::Slt => (NodeType::Slt, "bvslt", "<"),
            Self::Uge => (NodeType::Uge, "bvuge", ">="),
            Self::Ugt => (NodeType::Ugt, "bvugt", ">"),
            Self::Ule => (NodeType::Ule, "bvule", "<="),
            Self::Ult => (NodeType::Ult, "bvult", "<"),
            Self::Distinct => (NodeType::Distinct, "distinct", "!="),
            Self::Equal => (NodeType::Equal, "=", "=="),
        }
    }

    fn signed(self) -> bool {
        matches!(self, Self::Sge | Self::Sgt | Self::Sle | Self::Slt)
    }
}

/// Boolean conjunction, disjunction and parity; inputs must be logical nodes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LogicalOp {
    And,
    Or,
    Xor,
}

fn predicate_metadata(kind: &NodeKind) -> (String, usize) {
    let (name, arity) = match kind {
        NodeKind::Comparison(ComparisonOp::Equal) => ("equal", 2),
        NodeKind::Comparison(operation) => (operation.metadata().1, 2),
        NodeKind::Iff => ("iff", 2),
        NodeKind::Ite => ("ite", 3),
        NodeKind::Logical(LogicalOp::And) => ("land", 2),
        NodeKind::Logical(LogicalOp::Or) => ("lor", 2),
        NodeKind::Logical(LogicalOp::Xor) => ("lxor", 2),
        NodeKind::Lnot => ("lnot", 1),
        _ => unreachable!("predicate dispatch only accepts predicate kinds"),
    };
    (
        format!("{}{}Node", name[..1].to_ascii_uppercase(), &name[1..]),
        arity,
    )
}

fn binary_metadata(operation: BinaryOp) -> (NodeType, &'static str) {
    match operation {
        BinaryOp::Add => (NodeType::Add, "bvadd"),
        BinaryOp::Sub => (NodeType::Sub, "bvsub"),
        BinaryOp::Mul => (NodeType::Mul, "bvmul"),
        BinaryOp::And => (NodeType::And, "bvand"),
        BinaryOp::Or => (NodeType::Or, "bvor"),
        BinaryOp::Xor => (NodeType::Xor, "bvxor"),
        BinaryOp::Nand => (NodeType::Nand, "bvnand"),
        BinaryOp::Nor => (NodeType::Nor, "bvnor"),
        BinaryOp::Xnor => (NodeType::Xnor, "bvxnor"),
        BinaryOp::Shl => (NodeType::Shl, "bvshl"),
        BinaryOp::Lshr => (NodeType::Lshr, "bvlshr"),
        BinaryOp::Ashr => (NodeType::Ashr, "bvashr"),
        BinaryOp::Udiv => (NodeType::Udiv, "bvudiv"),
        BinaryOp::Urem => (NodeType::Urem, "bvurem"),
        BinaryOp::Sdiv => (NodeType::Sdiv, "bvsdiv"),
        BinaryOp::Srem => (NodeType::Srem, "bvsrem"),
        BinaryOp::Smod => (NodeType::Smod, "bvsmod"),
    }
}

fn positional_hash(kind: &NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::BitVector
            | NodeKind::Compound
            | NodeKind::Declare
            | NodeKind::Forall
            | NodeKind::Let
            | NodeKind::Iff
            | NodeKind::Ite
            | NodeKind::Comparison(
                ComparisonOp::Sge
                    | ComparisonOp::Sgt
                    | ComparisonOp::Sle
                    | ComparisonOp::Slt
                    | ComparisonOp::Uge
                    | ComparisonOp::Ugt
                    | ComparisonOp::Ule
                    | ComparisonOp::Ult
            )
            | NodeKind::Rol
            | NodeKind::Ror
            | NodeKind::Concat
            | NodeKind::Extract
            | NodeKind::Sx
            | NodeKind::Zx
            | NodeKind::Binary(
                BinaryOp::Sub
                    | BinaryOp::Shl
                    | BinaryOp::Lshr
                    | BinaryOp::Ashr
                    | BinaryOp::Udiv
                    | BinaryOp::Urem
                    | BinaryOp::Sdiv
                    | BinaryOp::Srem
                    | BinaryOp::Smod
            )
    )
}

struct ParentEntry {
    weak: Weak<RefCell<AstNode>>,
    count: u32,
}

struct AstNode {
    kind: NodeKind,
    context: ContextHandle,
    children: Vec<Option<NodeHandle>>,
    parents: HashMap<usize, ParentEntry>,
    width: u32,
    evaluation: BigUint,
    hash: BigUint,
    depth: u32,
    symbolized: bool,
    logical: bool,
    array: bool,
}

/// A graph edge with source-compatible parent accounting and iterative release.
pub struct NodeHandle(Option<Rc<RefCell<AstNode>>>);

impl Clone for NodeHandle {
    fn clone(&self) -> Self {
        Self(self.0.as_ref().cloned())
    }
}

impl NodeHandle {
    fn new(node: AstNode) -> Self {
        Self(Some(Rc::new(RefCell::new(node))))
    }

    fn rc(&self) -> &Rc<RefCell<AstNode>> {
        self.0.as_ref().expect("live node handle")
    }

    /// Return this live graph node's process-local identity for transient DAG caches.
    pub fn identity(&self) -> usize {
        Rc::as_ptr(self.rc()) as usize
    }

    pub fn ptr_eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(self.rc(), other.rc())
    }

    pub fn node_type(&self) -> NodeType {
        self.rc().borrow().kind.node_type()
    }

    pub fn bitvector_size(&self) -> u32 {
        self.rc().borrow().width
    }

    /// Replace only the cached width, without validating or reinitializing this node.
    pub fn set_bitvector_size(&self, size: u32) {
        self.rc().borrow_mut().width = size;
    }

    pub fn evaluate(&self) -> BigUint {
        self.rc().borrow().evaluation.clone()
    }

    pub fn get_hash(&self) -> BigUint {
        self.rc().borrow().hash.clone()
    }

    pub fn level(&self) -> u32 {
        self.rc().borrow().depth
    }

    pub fn is_symbolized(&self) -> bool {
        self.rc().borrow().symbolized
    }

    pub fn is_logical(&self) -> bool {
        let node = self.rc().borrow();
        match &node.kind {
            NodeKind::Reference(_) | NodeKind::Ite => node.logical,
            NodeKind::Comparison(_)
            | NodeKind::Iff
            | NodeKind::Logical(_)
            | NodeKind::Lnot
            | NodeKind::Forall => true,
            _ => false,
        }
    }

    pub fn is_array(&self) -> bool {
        let node = self.rc().borrow();
        match &node.kind {
            NodeKind::Array { .. } | NodeKind::Store { .. } => true,
            NodeKind::Reference(_) => node.array,
            _ => false,
        }
    }

    /// Return the complete native index-size metadata for an ARRAY or STORE.
    pub fn index_size(&self) -> Result<u32, String> {
        let node = dereference(self)?;
        match &node.rc().borrow().kind {
            NodeKind::Array { index_size, .. } | NodeKind::Store { index_size, .. } => {
                Ok(*index_size)
            }
            _ => Err("triton::ast::getIndexSize(): The given node is not an array.".into()),
        }
    }

    /// Mutate a concrete ARRAY cell without changing its AST caches.
    pub fn store_byte(&self, address: u64, value: u8) -> Result<(), String> {
        match &mut self.rc().borrow_mut().kind {
            NodeKind::Array { memory, .. } => {
                memory.insert(address, value);
                Ok(())
            }
            _ => Err("array store requires an ARRAY or STORE node".into()),
        }
    }

    /// Read a concrete byte; absent sparse cells are zero.
    pub fn select_byte(&self, address: u64) -> Result<u8, String> {
        match &self.rc().borrow().kind {
            NodeKind::Array { memory, .. } | NodeKind::Store { memory, .. } => {
                Ok(memory.get(&address).copied().unwrap_or(0))
            }
            _ => Err("array select requires an ARRAY or STORE node".into()),
        }
    }

    pub fn integer_value(&self) -> Result<BigUint, String> {
        let node = self.rc().borrow();
        match &node.kind {
            NodeKind::Integer(value) => Ok(value.clone()),
            _ => Err("triton::ast::getInteger(): You must provide an INTEGER_NODE.".into()),
        }
    }

    /// Return the length-aware native UTF-8 payload, including embedded NUL.
    pub fn string_value(&self) -> Result<String, String> {
        match &self.rc().borrow().kind {
            NodeKind::String(value) => value
                .as_utf8()
                .map(str::to_owned)
                .map_err(|error| error.to_string()),
            _ => Err("not a string node".into()),
        }
    }

    /// Copy a STRING node's exact native bytes, or return its native type error.
    pub fn string_bytes(&self) -> Result<Vec<u8>, String> {
        match &self.rc().borrow().kind {
            NodeKind::String(value) => Ok(value.as_bytes().to_vec()),
            _ => Err("StringNode::getString(): Invalid node type.".into()),
        }
    }

    pub fn children(&self) -> Vec<Option<NodeHandle>> {
        self.rc().borrow().children.clone()
    }

    /// Borrow the actual child vector; edits deliberately leave parent links and caches unchanged.
    /// Release the guard before invoking other methods on this node, then initialize explicitly.
    pub fn children_mut(&self) -> RefMut<'_, Vec<Option<NodeHandle>>> {
        RefMut::map(self.rc().borrow_mut(), |node| &mut node.children)
    }

    /// Return this reference's shared expression, or None for other kinds or a null target.
    pub fn referenced_expression(&self) -> Option<ExpressionHandle> {
        match &self.rc().borrow().kind {
            NodeKind::Reference(expression) => expression.clone(),
            _ => None,
        }
    }

    /// Retain the original symbolic variable when converting this VARIABLE to a solver term.
    pub fn symbolic_variable(&self) -> Option<VariableHandle> {
        match &self.rc().borrow().kind {
            NodeKind::Variable(variable) => Some(variable.clone()),
            _ => None,
        }
    }

    pub fn context(&self) -> ContextHandle {
        self.rc().borrow().context.clone()
    }

    pub fn identical(&self, other: &Self) -> bool {
        self.ptr_eq(other)
    }

    /// Add one parent occurrence; repeated occurrences share one weak parent entry.
    pub fn set_parent(&self, parent: &Self) {
        let mut node = self.rc().borrow_mut();
        let key = parent.identity();
        if let Some(entry) = node.parents.get_mut(&key)
            && entry.weak.upgrade().is_some()
        {
            entry.count = entry.count.wrapping_add(1);
            return;
        }
        node.parents.insert(
            key,
            ParentEntry {
                weak: Rc::downgrade(parent.rc()),
                count: 1,
            },
        );
    }

    /// Remove one parent occurrence, ignoring parents absent from the weak inventory.
    pub fn remove_parent(&self, parent: &Self) {
        let mut node = self.rc().borrow_mut();
        if let Some(entry) = node.parents.get_mut(&parent.identity()) {
            entry.count = entry.count.wrapping_sub(1);
            if entry.count == 0 {
                node.parents.remove(&parent.identity());
            }
        }
    }

    fn live_parents(&self) -> Vec<NodeHandle> {
        let mut node = self.rc().borrow_mut();
        let mut live = Vec::new();
        node.parents.retain(|_, entry| {
            if let Some(parent) = entry.weak.upgrade() {
                live.push(Self(Some(parent)));
                true
            } else {
                false
            }
        });
        live
    }

    /// Return each live parent once and discard expired weak entries; order is unspecified.
    pub fn parents(&self) -> Vec<NodeHandle> {
        self.live_parents()
    }

    /// Add one occurrence for each distinct parent, matching the native set overload.
    pub fn set_parents<'a>(&self, parents: impl IntoIterator<Item = &'a NodeHandle>) {
        let mut seen = HashSet::new();
        for parent in parents {
            if seen.insert(parent.identity()) {
                self.set_parent(parent);
            }
        }
    }

    pub fn parent_count(&self) -> usize {
        self.live_parents().len()
    }

    pub fn has_parent(&self, parent: &Self) -> bool {
        self.live_parents()
            .iter()
            .any(|candidate| candidate.ptr_eq(parent))
    }

    /// Run the source node initializer. Failed validation retains mutations and caches.
    pub fn init(&self, with_parents: bool) -> Result<(), String> {
        initialize_node(self)?;
        if with_parents {
            self.init_parents()?;
        }
        Ok(())
    }

    pub fn init_parents(&self) -> Result<(), String> {
        for node in extract_parents(self, false) {
            initialize_node(&node)?;
        }
        Ok(())
    }

    pub fn set_child(&self, index: u32, child: Option<&NodeHandle>) -> Result<(), String> {
        let length = self.rc().borrow().children.len();
        if index as usize >= length {
            return Err("AbstractNode::setChild(): Invalid index.".into());
        }
        let Some(child) = child else {
            return Err("AbstractNode::setChild(): child cannot be null.".into());
        };
        let old = self.rc().borrow().children[index as usize]
            .as_ref()
            .cloned()
            .ok_or_else(|| "AbstractNode::setChild(): child cannot be null.".to_string())?;
        if old.ptr_eq(child) {
            return Ok(());
        }
        old.remove_parent(self);
        child.set_parent(self);
        self.rc().borrow_mut().children[index as usize] = Some(child.clone());
        child.init_parents()
    }

    pub fn add_child(&self, child: &NodeHandle) {
        self.rc().borrow_mut().children.push(Some(child.clone()));
    }

    pub fn resize_children(&self, count: usize) -> Result<(), String> {
        let mut node = self.rc().borrow_mut();
        if count > node.children.len() {
            return Err("resize cannot add null slots".into());
        }
        node.children.truncate(count);
        Ok(())
    }

    pub fn signed(&self) -> bool {
        let node = self.rc().borrow();
        node.width != 0 && node.evaluation.bit(u64::from(node.width - 1))
    }

    pub fn bitvector_mask(&self) -> BigUint {
        mask(self.bitvector_size())
    }

    pub fn equal_to(&self, other: &Self) -> bool {
        self.evaluate() == other.evaluate()
            && self.bitvector_size() == other.bitvector_size()
            && self.get_hash() == other.get_hash()
            && self.level() == other.level()
    }

    pub fn has_same_concrete_value_and_type_as(&self, other: &Self) -> bool {
        self.evaluate() == other.evaluate()
            && self.bitvector_size() == other.bitvector_size()
            && self.is_logical() == other.is_logical()
            && self.is_logical() == other.is_logical()
    }

    pub fn can_replace_without_update(&self, other: &Self) -> bool {
        self.has_same_concrete_value_and_type_as(other)
            && self.is_symbolized() == other.is_symbolized()
    }
}

/// Extract the node and its distinct live ancestors in dependency order.
/// `revert` reverses that order; unrelated parents retain unspecified inventory order.
pub fn extract_parents(root: &NodeHandle, revert: bool) -> Vec<NodeHandle> {
    let mut work = vec![(root.clone(), false)];
    let mut visited = HashSet::new();
    let mut ordered = Vec::new();
    while let Some((node, post)) = work.pop() {
        if post {
            ordered.push(node);
            continue;
        }
        if !visited.insert(node.identity()) {
            continue;
        }
        work.push((node.clone(), true));
        for parent in node.parents() {
            if !visited.contains(&parent.identity()) {
                work.push((parent, false));
            }
        }
    }
    if !revert {
        ordered.reverse();
    }
    ordered
}

/// Simplify `root` through `transform`, visiting nonzero-width children in FIFO order.
/// With `callbacks_defined` false, return the same nonnull owner without walking.
/// Callback and initializer errors retain earlier mutations and escape unchanged.
pub fn simplify_ast_with(
    root: Option<&NodeHandle>,
    callbacks_defined: bool,
    mut transform: impl FnMut(&NodeHandle) -> Result<NodeHandle, String>,
) -> Result<NodeHandle, String> {
    let root =
        root.ok_or_else(|| "SymbolicSimplification::simplify(): node cannot be null.".to_string())?;
    if !callbacks_defined {
        return Ok(root.clone());
    }
    let simplified = transform(root)?;
    let mut worklist = VecDeque::from([simplified.clone()]);
    // Shared owners must be visited per edge occurrence, including repeated descendants.
    while let Some(parent) = worklist.pop_front() {
        let mut needs_update = false;
        let mut index = 0;
        loop {
            // Release the node borrow before user code and read each current slot in turn.
            let next = parent.rc().borrow().children.get(index).cloned();
            let Some(child) = next else { break };
            let child = child
                .ok_or_else(|| "AbstractNode::setChild(): child cannot be null.".to_string())?;
            if child.bitvector_size() != 0 {
                let replacement = transform(&child)?;
                // Native setChild installs links before initialization can fail.
                parent.set_child(index as u32, Some(&replacement))?;
                needs_update |= !replacement.can_replace_without_update(&child);
                worklist.push_back(replacement);
            }
            index += 1;
        }
        if needs_update {
            parent.init(true)?;
        }
    }
    Ok(simplified)
}

impl Drop for NodeHandle {
    fn drop(&mut self) {
        let Some(initial) = self.0.take() else {
            return;
        };
        // Shared handles cannot release children or remove their parent links.
        // Avoid allocating the iterative teardown stack for temporary clones.
        if Rc::strong_count(&initial) != 1 {
            return;
        }
        let mut pending = vec![initial];
        while let Some(node_rc) = pending.pop() {
            if Rc::strong_count(&node_rc) == 1
                && let Ok(mut node) = node_rc.try_borrow_mut()
            {
                let identity = Rc::as_ptr(&node_rc) as usize;
                let children = std::mem::take(&mut node.children);
                for mut handle in children.into_iter().flatten() {
                    if let Some(child_rc) = handle.0.take() {
                        // A raw child-vector edit can break a cycle while its node is borrowed.
                        // Expired weak parents are pruned on observation if cleanup must defer.
                        if let Ok(mut child) = child_rc.try_borrow_mut() {
                            child.parents.remove(&identity);
                        }
                        pending.push(child_rc);
                    }
                }
                node.parents.clear();
                if let NodeKind::Reference(expression) = &mut node.kind
                    && let Some(expression) = expression.take()
                    && let Some(expression_rc) = expression.0.as_ref()
                    && Rc::strong_count(expression_rc) == 1
                    && let Ok(mut value) = expression_rc.try_borrow_mut()
                    && let Some(mut root) = value.root.take()
                    && let Some(root_rc) = root.0.take()
                {
                    pending.push(root_rc);
                }
            }
            drop(node_rc);
        }
    }
}

/// An immutable branch record retaining the original shared predicate identity.
#[derive(Clone)]
pub struct BranchConstraint {
    taken: bool,
    source: u64,
    destination: u64,
    predicate: NodeHandle,
}

impl BranchConstraint {
    pub fn is_taken(&self) -> bool {
        self.taken
    }

    pub fn source_address(&self) -> u64 {
        self.source
    }

    pub fn destination_address(&self) -> u64 {
        self.destination
    }

    pub fn predicate(&self) -> &NodeHandle {
        &self.predicate
    }
}

/// Native PathConstraint value semantics over the existing shared AST graph.
///
/// Copies own separate branch containers and metadata, while predicates remain
/// shared, mutable AST handles. Retaining a predicate does not add an AST parent.
#[derive(Clone)]
pub struct PathConstraint {
    branches: Vec<BranchConstraint>,
    thread_id: u32,
    comment: MetadataString,
}

impl Default for PathConstraint {
    fn default() -> Self {
        Self {
            branches: Vec::new(),
            thread_id: u32::MAX,
            comment: MetadataString::default(),
        }
    }
}

impl PathConstraint {
    /// Borrow the exact native comment bytes, including invalid UTF-8.
    pub fn comment_bytes(&self) -> &[u8] {
        self.comment.as_bytes()
    }
    /// Replace native comment with arbitrary length-aware bytes.
    pub fn set_comment_bytes(&mut self, bytes: Vec<u8>) {
        self.comment = MetadataString::from_bytes(bytes);
    }

    pub fn new() -> Self {
        Self::default()
    }

    pub fn assign_from(&mut self, source: &Self) {
        *self = source.clone();
    }

    /// Append verbatim metadata; only a null predicate is rejected.
    pub fn add_branch_constraint(
        &mut self,
        taken: bool,
        source: u64,
        destination: u64,
        predicate: Option<&NodeHandle>,
    ) -> Result<(), String> {
        let predicate = predicate.ok_or_else(|| {
            "PathConstraint::addBranchConstraint(): The PC node cannot be null.".to_string()
        })?;
        self.branches.push(BranchConstraint {
            taken,
            source,
            destination,
            predicate: predicate.clone(),
        });
        Ok(())
    }

    pub fn branch_constraints(&self) -> &[BranchConstraint] {
        &self.branches
    }

    pub fn source_address(&self) -> Result<u64, String> {
        self.branches
            .iter()
            .find(|branch| branch.taken)
            .map(|branch| branch.source)
            .ok_or_else(|| {
                "PathConstraint::getSourceAddress(): Something wrong, no branch.".to_string()
            })
    }

    pub fn taken_address(&self) -> Result<u64, String> {
        self.branches
            .iter()
            .find(|branch| branch.taken)
            .map(|branch| branch.destination)
            .ok_or_else(|| {
                "PathConstraint::getTakenAddress(): Something wrong, no branch taken.".to_string()
            })
    }

    pub fn taken_predicate(&self) -> Result<NodeHandle, String> {
        self.branches
            .iter()
            .find(|branch| branch.taken)
            .map(|branch| branch.predicate.clone())
            .ok_or_else(|| {
                "PathConstraint::getTakenPredicate(): Something wrong, no branch taken.".to_string()
            })
    }

    pub fn is_multiple_branches(&self) -> Result<bool, String> {
        if self.branches.is_empty() {
            Err("PathConstraint::isMultipleBranches(): Path Constraint is empty.".into())
        } else {
            Ok(self.branches.len() > 1)
        }
    }

    pub fn thread_id(&self) -> u32 {
        self.thread_id
    }

    pub fn set_thread_id(&mut self, thread_id: u32) {
        self.thread_id = thread_id;
    }

    /// Borrow a text view, replacing invalid UTF-8; use comment_bytes for lossless access.
    pub fn comment(&self) -> &str {
        self.comment.as_text()
    }

    /// Preserve the native length-aware UTF-8 string, including embedded NUL.
    pub fn set_comment(&mut self, comment: String) {
        self.comment = comment.into();
    }
}

/// Native PathManager storage and AST-derived path queries.
///
/// The manager owns an independent ordered path vector while sharing the mode
/// set and AST context with copied managers. This is the bounded symbolic-path
/// unit; symbolic register/memory state and instruction execution remain
/// separate.
#[derive(Clone)]
pub struct PathManager {
    modes: Rc<RefCell<Modes>>,
    ast_context: ContextHandle,
    paths: Vec<PathConstraint>,
}

impl PathManager {
    pub fn new(modes: Rc<RefCell<Modes>>, ast_context: ContextHandle) -> Self {
        Self {
            modes,
            ast_context,
            paths: Vec::new(),
        }
    }

    pub fn assign_from(&mut self, source: &Self) {
        self.modes = source.modes.clone();
        self.ast_context = source.ast_context.clone();
        self.paths = source.paths.clone();
    }

    pub fn size(&self) -> usize {
        self.paths.len()
    }

    pub fn paths(&self) -> &[PathConstraint] {
        &self.paths
    }

    pub fn paths_of_thread(&self, thread_id: u32) -> Vec<PathConstraint> {
        self.paths
            .iter()
            .filter(|path| path.thread_id() == thread_id)
            .cloned()
            .collect()
    }

    pub fn paths_in_range(&self, start: usize, end: usize) -> Result<Vec<PathConstraint>, String> {
        let size = self.paths.len();
        if start > size {
            return Ok(Vec::new());
        }
        if start < size && end > size {
            return Ok(self.paths[start..].to_vec());
        }
        if start < size && end < size && end > start {
            return Ok(self.paths[start..end].to_vec());
        }
        Err("PathManager::getPathConstraints(): Invalid items extraction.".into())
    }

    fn true_seed(&self) -> Result<NodeHandle, String> {
        let context = &self.ast_context;
        let value = AstContext::bitvector(context, BigUint::one(), 1)?;
        AstContext::equal(context, &value, &value)
    }

    pub fn path_predicate(&self) -> Result<NodeHandle, String> {
        let mut node = self.true_seed()?;
        for path in &self.paths {
            let taken = path.taken_predicate()?;
            node = AstContext::land(&self.ast_context, &node, &taken)?;
        }
        Ok(node)
    }

    pub fn predicates_to_reach_address(&self, address: u64) -> Result<Vec<NodeHandle>, String> {
        let mut predicates = Vec::new();
        let mut prefix = self.true_seed()?;
        for path in &self.paths {
            let branches = path.branch_constraints();
            let multiple = branches.len() >= 2;
            for branch in branches {
                if branch.source_address() == address {
                    predicates.push(prefix.clone());
                }
                if branch.destination_address() == address {
                    predicates.push(AstContext::land(
                        &self.ast_context,
                        &prefix,
                        branch.predicate(),
                    )?);
                }
                if !multiple
                    && branch.source_address() != 0
                    && branch.destination_address() != 0
                    && branch.predicate().node_type() == NodeType::Equal
                {
                    let child = branch
                        .predicate()
                        .children()
                        .into_iter()
                        .next()
                        .flatten()
                        .ok_or_else(|| "malformed equality outside adapter domain".to_string())?;
                    let target = AstContext::bitvector(
                        &self.ast_context,
                        BigUint::from(address),
                        child.bitvector_size(),
                    )?;
                    let equality = AstContext::equal(&self.ast_context, &child, &target)?;
                    predicates.push(AstContext::land(&self.ast_context, &prefix, &equality)?);
                }
            }
            prefix = AstContext::land(&self.ast_context, &prefix, &path.taken_predicate()?)?;
        }
        Ok(predicates)
    }

    pub fn push_path(&mut self, path: &PathConstraint) {
        self.paths.push(path.clone());
    }

    pub fn push_node(&mut self, node: &NodeHandle, comment: String) -> Result<(), String> {
        self.push_node_bytes(node, comment.into_bytes())
    }

    /// Append a logical node with exact comment bytes under the current path modes.
    pub fn push_node_bytes(&mut self, node: &NodeHandle, comment: Vec<u8>) -> Result<(), String> {
        if !node.is_logical() {
            return Err(
                "PathManager::pushPathConstraint(): The node must be a logical node.".into(),
            );
        }
        if self
            .modes
            .borrow()
            .is_mode_enabled(Mode::PcTrackingSymbolic)
            && !node.is_symbolized()
        {
            return Ok(());
        }
        let mut path = PathConstraint::new();
        path.add_branch_constraint(true, 0, 0, Some(node))?;
        path.set_comment_bytes(comment);
        self.paths.push(path);
        Ok(())
    }

    pub fn push_expression(
        &mut self,
        instruction: &Instruction,
        expression: &ExpressionHandle,
    ) -> Result<(), String> {
        let mut node = expression.root()?;
        if self
            .modes
            .borrow()
            .is_mode_enabled(Mode::PcTrackingSymbolic)
            && !node.is_symbolized()
        {
            return Ok(());
        }
        if self.modes.borrow().is_mode_enabled(Mode::OnlyOnTainted) && !expression.is_tainted() {
            return Ok(());
        }
        let destination = low_u64(&node.evaluate());
        let size = node.bitvector_size();
        if size == 0 {
            return Err("PathManager::pushPathConstraint(): The node size cannot be zero.".into());
        }
        if node.node_type() == NodeType::Zx {
            node = node
                .children()
                .get(1)
                .and_then(Option::as_ref)
                .cloned()
                .ok_or_else(|| "malformed zero-extension outside adapter domain".to_string())?;
        }
        let mut path = PathConstraint::new();
        path.set_thread_id(instruction.thread_id());
        if node.node_type() == NodeType::Ite {
            let children = node.children();
            let condition = children
                .first()
                .and_then(Option::as_ref)
                .ok_or_else(|| "malformed ite outside adapter domain".to_string())?;
            let then_node = children
                .get(1)
                .and_then(Option::as_ref)
                .ok_or_else(|| "malformed ite outside adapter domain".to_string())?;
            let else_node = children
                .get(2)
                .and_then(Option::as_ref)
                .ok_or_else(|| "malformed ite outside adapter domain".to_string())?;
            path.add_branch_constraint(
                low_u64(&then_node.evaluate()) == destination,
                instruction.address(),
                low_u64(&then_node.evaluate()),
                Some(condition),
            )?;
            let negated = AstContext::lnot(&self.ast_context, condition)?;
            path.add_branch_constraint(
                low_u64(&else_node.evaluate()) == destination,
                instruction.address(),
                low_u64(&else_node.evaluate()),
                Some(&negated),
            )?;
        } else {
            let target =
                AstContext::bitvector(&self.ast_context, BigUint::from(destination), size)?;
            let predicate = AstContext::equal(&self.ast_context, &node, &target)?;
            path.add_branch_constraint(true, instruction.address(), destination, Some(&predicate))?;
        }
        self.paths.push(path);
        Ok(())
    }

    pub fn pop(&mut self) {
        self.paths.pop();
    }

    pub fn clear(&mut self) {
        self.paths.clear();
    }
}

pub type ContextHandle = Rc<RefCell<AstContext>>;
pub type VariableHandle = Rc<RefCell<SymbolicVariable>>;

pub const VOLATILE_EXPRESSION: u32 = 2;

fn extension_value_child(node: &NodeHandle) -> Result<Option<NodeHandle>, String> {
    if !matches!(node.node_type(), NodeType::Sx | NodeType::Zx) {
        return Ok(None);
    }
    node.rc()
        .borrow()
        .children
        .get(1)
        .cloned()
        .flatten()
        .map(Some)
        .ok_or_else(|| "Missing value child in AST extension".into())
}

/// Current-CPU register-ID membership for the stored operands of an LEA.
/// Determine these flags through metadata lookup, without concrete reads or callbacks.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LeaRegisterValidity {
    /// Whether the base ID belongs to the current CPU.
    pub base: bool,
    /// Whether the index ID belongs to the current CPU.
    pub index: bool,
    /// Whether the segment ID belongs to the current CPU.
    pub segment: bool,
}

/// The callback-free SymbolicEngine registry, register and memory tables, and path state.
/// Copies retain shared AST and mode owners and have independent ID counters and tables.
#[derive(Clone)]
pub struct SymbolicRegistry {
    paths: PathManager,
    next_variable_id: usize,
    next_expression_id: u64,
    variables: HashMap<usize, Weak<RefCell<SymbolicVariable>>>,
    expressions: HashMap<u64, Weak<RefCell<SymbolicExpression>>>,
    symbolic_registers: Vec<Option<ExpressionHandle>>,
    symbolic_bytes: HashMap<u64, ExpressionHandle>,
    aligned_memory: BTreeMap<u64, (u32, ExpressionHandle)>,
    memory_array: Option<ExpressionHandle>,
}

/// An expression ID reserved before callback-driven simplification completes.
///
/// Native publication happens only after simplification succeeds, so a pending
/// allocation can consume an ID without leaving a live weak registry entry.
pub struct PendingExpression {
    id: u64,
    kind: u32,
    comment: Vec<u8>,
}

/// Direct ARM taint state sharing the symbolic registry's mode settings.
///
/// The owning context supplies the same registry for memory propagation and the
/// CPU for parent register enumeration.
/// Cloning copies the sets and shares modes; the caller retains the source CPU
/// and registry. Native assignment instead retains the receiving CPU; see
/// [`Self::assign_from`] for the explicit dependency policy.
#[derive(Clone)]
pub struct TaintEngine {
    modes: Rc<RefCell<Modes>>,
    memory: HashSet<u64>,
    registers: HashSet<u32>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TaintPropagation {
    Assignment,
    Union,
}

impl TaintEngine {
    pub fn new(symbolic: &SymbolicRegistry) -> Self {
        Self {
            modes: symbolic.paths.modes.clone(),
            memory: HashSet::new(),
            registers: HashSet::new(),
        }
    }

    /// Copy native taint membership and adopt the source's shared modes.
    ///
    /// Dependencies remain explicit: subsequent memory propagation must receive
    /// the source symbolic registry, while register enumeration must receive the
    /// receiving engine's original CPU. Unlike copy construction, native
    /// assignment does not rebind that CPU reference or copy physical CPU state.
    /// A separate snapshot is sufficient when assigning self state in safe Rust.
    pub fn assign_from(&mut self, source: &Self) {
        self.modes = source.modes.clone();
        self.memory.clone_from(&source.memory);
        self.registers.clone_from(&source.registers);
    }

    pub fn tainted_memory(&self) -> &HashSet<u64> {
        &self.memory
    }

    pub fn tainted_registers(&self, cpu: &impl RegisterSource) -> Result<Vec<Register>, String> {
        self.registers
            .iter()
            .map(|&id| cpu.get_register(RegisterId(id)))
            .collect()
    }

    fn byte_addresses(address: u64, size: u32) -> impl Iterator<Item = u64> {
        (0..size).map(move |offset| address.wrapping_add(u64::from(offset)))
    }

    pub fn is_memory_range_tainted(&self, address: u64, size: u32) -> bool {
        Self::byte_addresses(address, size).any(|byte| self.memory.contains(&byte))
    }

    pub fn is_memory_tainted(&self, memory: &MemoryAccess) -> bool {
        self.is_memory_tainted_with_pointers(memory, true)
    }

    pub fn is_memory_tainted_with_pointers(&self, memory: &MemoryAccess, pointers: bool) -> bool {
        self.is_memory_range_tainted(memory.address(), memory.size())
            || (pointers
                && self.pointer_mode()
                && [memory.base(), memory.index(), memory.segment()]
                    .into_iter()
                    .any(|register| self.is_register_tainted(register)))
    }

    fn pointer_mode(&self) -> bool {
        self.modes
            .borrow()
            .is_mode_enabled(Mode::TaintThroughPointers)
    }

    pub fn is_register_tainted(&self, register: &Register) -> bool {
        self.registers.contains(&register.get_parent().0)
    }

    pub fn is_tainted(&self, operand: &OperandWrapper) -> bool {
        match operand.kind() {
            OperandType::Immediate => false,
            OperandType::Memory => self.is_memory_tainted(operand.memory()),
            OperandType::Register => self.is_register_tainted(operand.register()),
        }
    }

    fn set_member<T: std::hash::Hash + Eq>(set: &mut HashSet<T>, value: T, flag: bool) -> bool {
        if flag {
            set.insert(value);
        } else {
            set.remove(&value);
        }
        flag
    }

    pub fn set_address_taint(&mut self, address: u64, flag: bool) -> bool {
        Self::set_member(&mut self.memory, address, flag)
    }

    pub fn set_memory_taint(&mut self, memory: &MemoryAccess, flag: bool) -> bool {
        for byte in Self::byte_addresses(memory.address(), memory.size()) {
            self.set_address_taint(byte, flag);
        }
        flag
    }

    pub fn set_register_taint(&mut self, register: &Register, flag: bool) -> bool {
        Self::set_member(&mut self.registers, register.get_parent().0, flag)
    }

    pub fn set_taint(&mut self, operand: &OperandWrapper, flag: bool) -> bool {
        match operand.kind() {
            OperandType::Immediate => false,
            OperandType::Memory => self.set_memory_taint(operand.memory(), flag),
            OperandType::Register => self.set_register_taint(operand.register(), flag),
        }
    }

    pub fn taint_assignment(
        &mut self,
        symbolic: &SymbolicRegistry,
        destination: &OperandWrapper,
        source: &OperandWrapper,
    ) -> Result<bool, String> {
        self.propagate(symbolic, destination, source, TaintPropagation::Assignment)
    }

    pub fn taint_union(
        &mut self,
        symbolic: &SymbolicRegistry,
        destination: &OperandWrapper,
        source: &OperandWrapper,
    ) -> Result<bool, String> {
        self.propagate(symbolic, destination, source, TaintPropagation::Union)
    }

    fn propagate(
        &mut self,
        symbolic: &SymbolicRegistry,
        destination: &OperandWrapper,
        source: &OperandWrapper,
        operation: TaintPropagation,
    ) -> Result<bool, String> {
        let union = operation == TaintPropagation::Union;
        match destination.kind() {
            OperandType::Immediate => Err(match operation {
                TaintPropagation::Assignment => "TaintEngine::taintAssignment(): Invalid operands.",
                TaintPropagation::Union => "TaintEngine::taintUnion(): Invalid operands.",
            }
            .into()),
            OperandType::Register => {
                let register = destination.register();
                let flag = self.is_tainted(source) || (union && self.is_register_tainted(register));
                Ok(self.set_register_taint(register, flag))
            }
            OperandType::Memory => {
                let destination = destination.memory();
                if source.kind() == OperandType::Memory {
                    return Ok(self.propagate_memory(
                        symbolic,
                        destination,
                        source.memory(),
                        union,
                    ));
                }
                let flag = self.is_tainted(source);
                if !union || flag {
                    self.set_memory_taint(destination, flag);
                }
                // The native union helpers return false for an immediate or clear
                // register even when the memory set already contains tainted bytes.
                for address in Self::byte_addresses(destination.address(), destination.size()) {
                    if let Some(expression) = symbolic.symbolic_memory_byte(address) {
                        expression.set_tainted(flag);
                    }
                }
                Ok(flag)
            }
        }
    }

    fn propagate_memory(
        &mut self,
        symbolic: &SymbolicRegistry,
        destination: &MemoryAccess,
        source: &MemoryAccess,
        union: bool,
    ) -> bool {
        // Overlaps read the live source set. Assignment walks the source width,
        // union the destination width, even for differently sized operands.
        let size = if union {
            destination.size()
        } else {
            source.size()
        };
        let mut flag = false;
        for (dst, src) in Self::byte_addresses(destination.address(), size)
            .zip(Self::byte_addresses(source.address(), size))
        {
            let tainted = self.memory.contains(&src);
            if tainted || !union {
                self.set_address_taint(dst, tainted);
            }
            flag |= tainted;
        }
        if self.pointer_mode() && self.is_memory_tainted(source) {
            flag = self.set_memory_taint(destination, true);
        }
        // Existing expression flags use final byte membership and can differ
        // from the memory set when the pointer spreads taint.
        let size = destination.size();
        for (dst, src) in Self::byte_addresses(destination.address(), size)
            .zip(Self::byte_addresses(source.address(), size))
        {
            if let Some(expression) = symbolic.symbolic_memory_byte(dst) {
                expression.set_tainted(
                    self.memory.contains(&src) || (union && self.memory.contains(&dst)),
                );
            }
        }
        flag || (union && self.is_memory_range_tainted(destination.address(), destination.size()))
    }
}

/// Verification-only, non-owning view: observing a copy cannot keep its owners alive.
#[cfg(feature = "verification")]
pub struct RegistryCopyObservation {
    pub next: (u64, usize),
    pub expressions: BTreeMap<u64, Weak<RefCell<SymbolicExpression>>>,
    pub variables: BTreeMap<usize, Weak<RefCell<SymbolicVariable>>>,
    pub registers: Vec<(usize, u64)>,
    pub bytes: BTreeMap<u64, Weak<RefCell<SymbolicExpression>>>,
    pub aligned: BTreeMap<u64, (u32, Weak<RefCell<SymbolicExpression>>)>,
    pub array: Option<Weak<RefCell<SymbolicExpression>>>,
}

impl SymbolicRegistry {
    /// Return the same nonnull `root` for this callback-free registry.
    /// Context-owned callback chains use `simplify_ast_with` without borrowing the registry.
    pub fn simplify(&self, root: Option<&NodeHandle>) -> Result<NodeHandle, String> {
        simplify_ast_with(root, false, |node| Ok(node.clone()))
    }

    pub fn new(modes: Rc<RefCell<Modes>>, ast_context: ContextHandle) -> Self {
        Self {
            paths: PathManager::new(modes, ast_context),
            next_variable_id: 0,
            next_expression_id: 0,
            variables: HashMap::new(),
            expressions: HashMap::new(),
            symbolic_registers: Vec::new(),
            symbolic_bytes: HashMap::new(),
            aligned_memory: BTreeMap::new(),
            memory_array: None,
        }
    }

    /// Match native SymbolicEngine assignment, which retains the receiving array root.
    ///
    /// Unlike `clone()` (copy construction), this adopts the source paths, modes,
    /// context, counters and tables while leaving `memory_array` untouched, even
    /// when its ID collides with an entry in the newly copied weak registry.
    /// CPU owners remain explicit arguments, as with all other registry operations;
    /// callers must use the source CPU after assignment. Safe Rust requires a
    /// separate source borrow; assigning from a snapshot also preserves self state.
    pub fn assign_from(&mut self, source: &Self) {
        self.next_expression_id = source.next_expression_id;
        self.next_variable_id = source.next_variable_id;
        self.variables = source.variables.clone();
        self.expressions = source.expressions.clone();
        self.symbolic_registers = source.symbolic_registers.clone();
        self.symbolic_bytes = source.symbolic_bytes.clone();
        self.aligned_memory = source.aligned_memory.clone();
        self.paths.assign_from(&source.paths);
    }

    #[cfg(feature = "verification")]
    pub fn observe_copy(&self) -> RegistryCopyObservation {
        RegistryCopyObservation {
            next: (self.next_expression_id, self.next_variable_id),
            expressions: self
                .expressions
                .iter()
                .map(|(&id, weak)| (id, weak.clone()))
                .collect(),
            variables: self
                .variables
                .iter()
                .map(|(&id, weak)| (id, weak.clone()))
                .collect(),
            registers: self
                .symbolic_registers
                .iter()
                .enumerate()
                .filter_map(|(id, expr)| expr.as_ref().map(|expr| (id, expr.id())))
                .collect(),
            bytes: self
                .symbolic_bytes
                .iter()
                .map(|(&addr, expr)| (addr, Rc::downgrade(expr.rc())))
                .collect(),
            aligned: self
                .aligned_memory
                .iter()
                .map(|(&addr, (size, expr))| (addr, (*size, Rc::downgrade(expr.rc()))))
                .collect(),
            array: self
                .memory_array
                .as_ref()
                .map(|expr| Rc::downgrade(expr.rc())),
        }
    }

    /// Return an owning handle to the expression at a single byte address.
    pub fn symbolic_memory_byte(&self, address: u64) -> Option<ExpressionHandle> {
        self.symbolic_bytes.get(&address).cloned()
    }

    /// Whether symbolic byte owners or aligned-range caches require memory synchronization.
    pub fn has_symbolic_memory_entries(&self) -> bool {
        !self.symbolic_bytes.is_empty() || !self.aligned_memory.is_empty()
    }

    /// Snapshot all byte expressions, including those whose ASTs are concrete.
    pub fn symbolic_memory(&self) -> BTreeMap<u64, ExpressionHandle> {
        self.symbolic_bytes
            .iter()
            .map(|(&address, expression)| (address, expression.clone()))
            .collect()
    }

    pub fn is_memory_symbolized(&self, memory: &MemoryAccess) -> bool {
        self.is_memory_range_symbolized(memory.address(), memory.size())
    }

    /// Whether any byte expression in the wrapped range contains symbolic variables.
    /// Array STORE history may keep this true even when the selected bytes are concrete.
    pub fn is_memory_range_symbolized(&self, address: u64, size: u32) -> bool {
        (0..size).any(|offset| {
            self.symbolic_bytes
                .get(&address.wrapping_add(u64::from(offset)))
                .is_some_and(ExpressionHandle::is_symbolized)
        })
    }

    fn remove_aligned_memory(&mut self, address: u64, size: u64) {
        if size == 0 || self.aligned_memory.is_empty() || self.array_mode() {
            return;
        }
        // The largest access is 64 bytes, so only an entry starting within the
        // preceding 63 bytes or inside the written range can overlap.
        let first = address.wrapping_sub(63);
        let last = address.wrapping_add(size - 1);
        let mut overlapping = Vec::new();
        let mut check = |(&start, (width, _)): (&u64, &(u32, ExpressionHandle))| {
            if start.wrapping_sub(address) < size || address.wrapping_sub(start) < u64::from(*width)
            {
                overlapping.push(start);
            }
        };
        if size > u64::MAX - 63 {
            self.aligned_memory.iter().for_each(&mut check);
        } else if first <= last {
            self.aligned_memory.range(first..=last).for_each(&mut check);
        } else {
            self.aligned_memory.range(first..).for_each(&mut check);
            self.aligned_memory.range(..=last).for_each(&mut check);
        }
        for start in overlapping {
            self.aligned_memory.remove(&start);
        }
    }

    /// Cache `expression` for the supplied operand, applying overlap and symbolized-only rules.
    /// Retain zero-sized operands here so instruction writes defer their error until the raw SET.
    pub fn add_aligned_memory(&mut self, memory: &MemoryAccess, expression: &ExpressionHandle) {
        self.remove_aligned_memory(memory.address(), u64::from(memory.size()));
        let only_symbolized = self
            .paths
            .modes
            .borrow()
            .is_mode_enabled(Mode::OnlyOnSymbolized);
        if !only_symbolized || expression.is_symbolized() {
            // Invalidation ensures there is at most one cached width at this address.
            self.aligned_memory
                .insert(memory.address(), (memory.size(), expression.clone()));
        }
    }

    fn aligned_mode(&self) -> bool {
        self.paths
            .modes
            .borrow()
            .is_mode_enabled(Mode::AlignedMemory)
    }

    fn array_mode(&self) -> bool {
        self.paths.modes.borrow().is_mode_enabled(Mode::MemoryArray)
    }

    fn memory_array(&mut self, cpu: &impl MemoryState) -> Result<ExpressionHandle, String> {
        if let Some(expression) = &self.memory_array {
            return Ok(expression.clone());
        }
        let node = AstContext::array(&self.paths.ast_context, cpu.gpr_bit_size());
        let expression = self.new_expression(Some(&node), VOLATILE_EXPRESSION, String::new())?;
        self.memory_array = Some(expression.clone());
        Ok(expression)
    }

    /// Return the current array owner without allocating or running user callbacks.
    pub fn current_memory_array(&self) -> Option<ExpressionHandle> {
        self.memory_array.clone()
    }

    /// Install a successfully allocated array owner after callback dispatch completes.
    pub fn install_memory_array(&mut self, expression: &ExpressionHandle) {
        self.memory_array = Some(expression.clone());
    }

    /// Cache `expression` at captured `address`/`size`, independently of its origin metadata.
    pub fn install_aligned_memory(
        &mut self,
        address: u64,
        size: u32,
        expression: &ExpressionHandle,
    ) -> Result<(), String> {
        self.add_aligned_memory(&MemoryAccess::new(address, size)?, expression);
        Ok(())
    }

    /// Install a completed byte expression, updating the array before its origin and byte slot.
    pub fn install_memory_byte(
        &mut self,
        address: u64,
        expression: ExpressionHandle,
    ) -> Result<(), String> {
        self.install_assigned_memory_byte(address, expression, self.array_mode())
    }

    /// Publish a byte using the array branch selected before allocation callbacks ran.
    /// `array_branch` preserves native assignment when a callback changes the current mode.
    pub fn install_assigned_memory_byte(
        &mut self,
        address: u64,
        expression: ExpressionHandle,
        array_branch: bool,
    ) -> Result<(), String> {
        if array_branch {
            self.install_memory_array(&expression);
        }
        expression.set_origin_memory(&MemoryAccess::new(address, 1)?);
        self.symbolic_bytes.insert(address, expression);
        Ok(())
    }

    fn store_memory_array(
        &mut self,
        cpu: &impl MemoryState,
        address: u64,
        value: &NodeHandle,
        comment: &str,
    ) -> Result<ExpressionHandle, String> {
        let array = self.memory_array(cpu)?;
        let context = &self.paths.ast_context;
        let reference = AstContext::reference(context, array)?;
        let root = AstContext::store(context, &reference, BigUint::from(address), value)?;
        let expression = self.new_expression(Some(&root), 0, comment.into())?;
        expression.set_origin_memory(&MemoryAccess::new(address, 1)?);
        self.memory_array = Some(expression.clone());
        Ok(expression)
    }

    /// Import current concrete bytes into the array, then erase their byte-table entries.
    /// In bitvector mode, only byte entries and overlapping aligned entries are removed.
    pub fn concretize_memory_range(
        &mut self,
        cpu: &impl MemoryState,
        address: u64,
        size: usize,
    ) -> Result<(), String> {
        for offset in 0..size {
            self.concretize_memory_byte(cpu, address.wrapping_add(offset as u64))?;
        }
        Ok(())
    }

    pub fn concretize_memory_byte(
        &mut self,
        cpu: &impl MemoryState,
        address: u64,
    ) -> Result<(), String> {
        self.concretize_memory_byte_with_array(cpu, address, true)
    }

    /// Erase a byte owner, optionally importing its concrete byte into the current array.
    /// Disabling the store does not require a CPU read or allocate an array root.
    pub fn concretize_memory_byte_with_array(
        &mut self,
        cpu: &impl MemoryState,
        address: u64,
        array: bool,
    ) -> Result<(), String> {
        if self.array_mode() && array {
            let concrete = cpu.read_concrete_memory_value(address, 1)?;
            return self.concretize_memory_byte_from_value(cpu, address, concrete);
        }
        self.erase_memory_byte(address);
        Ok(())
    }

    /// Complete array concretization after the caller has read the concrete byte.
    ///
    /// Context uses this split to dispatch the read without holding a registry
    /// borrow. The caller selects array mode before the read.
    pub fn concretize_memory_byte_from_value(
        &mut self,
        cpu: &impl MemoryState,
        address: u64,
        concrete: BigUint,
    ) -> Result<(), String> {
        let value = AstContext::bitvector(&self.paths.ast_context, concrete, 8)?;
        self.store_memory_array(cpu, address, &value, "Concretization")?;
        self.erase_memory_byte(address);
        Ok(())
    }

    /// Erase `address`'s byte owner and overlapping aligned cache without reading or allocating.
    pub fn erase_memory_byte(&mut self, address: u64) {
        self.symbolic_bytes.remove(&address);
        self.remove_aligned_memory(address, 1);
    }

    pub fn concretize_memory(
        &mut self,
        cpu: &impl MemoryState,
        memory: &MemoryAccess,
    ) -> Result<(), String> {
        self.concretize_memory_with_array(cpu, memory, true)
    }

    /// Concretize an access in ascending byte order, preserving the native array-store flag.
    pub fn concretize_memory_with_array(
        &mut self,
        cpu: &impl MemoryState,
        memory: &MemoryAccess,
        array: bool,
    ) -> Result<(), String> {
        for offset in 0..memory.size() {
            self.concretize_memory_byte_with_array(
                cpu,
                memory.address().wrapping_add(u64::from(offset)),
                array,
            )?;
        }
        Ok(())
    }

    pub fn concretize_all_memory(&mut self) {
        self.memory_array = None;
        self.symbolic_bytes.clear();
        self.aligned_memory.clear();
    }

    /// Context-style scalar write. Clear symbolic state only after the CPU accepts the value.
    pub fn write_concrete_memory(
        &mut self,
        cpu: &mut impl MemoryState,
        memory: &MemoryAccess,
        value: &BigUint,
    ) -> Result<(), String> {
        cpu.write_concrete_memory_value(memory.address(), memory.size() as usize, value)?;
        self.concretize_memory(cpu, memory)
    }

    /// Context-style area write with consecutive wrapped byte addresses.
    pub fn write_concrete_memory_area(
        &mut self,
        cpu: &mut impl MemoryState,
        address: u64,
        bytes: &[u8],
    ) -> Result<(), String> {
        cpu.write_concrete_memory_area(address, bytes);
        self.concretize_memory_range(cpu, address, bytes.len())
    }

    /// Read the current AST from an exact aligned hit or reconstruct it from byte cells.
    pub fn memory_ast(
        &mut self,
        cpu: &impl MemoryState,
        memory: &MemoryAccess,
    ) -> Result<NodeHandle, String> {
        let address = memory.address();
        let size = memory.size();
        let concrete = cpu.read_concrete_memory_value(address, size as usize)?;
        self.memory_ast_from_value(cpu, address, size, memory, concrete)
    }

    /// Project an already-read value using the pre-callback address/size and current LEA.
    /// Symbolic byte/aligned owners belong to the old address even after a callback refresh.
    /// `cpu` supplies architecture metadata only; this performs no physical memory read.
    pub fn memory_ast_from_value(
        &mut self,
        cpu: &impl MemoryState,
        address: u64,
        size: u32,
        memory: &MemoryAccess,
        concrete: BigUint,
    ) -> Result<NodeHandle, String> {
        if !self.array_mode()
            && self.aligned_mode()
            && let Some((width, expression)) = self.aligned_memory.get(&address)
            && *width == size
        {
            return expression.root();
        }

        let bytes = concrete.to_bytes_le();
        let context = self.paths.ast_context.clone();
        let cells: Result<Vec<_>, _> = (0..size)
            .rev()
            .map(|offset| {
                if self.array_mode() {
                    let width = cpu.gpr_bit_size();
                    let base = match memory.lea() {
                        Some(node) => node,
                        None => AstContext::bitvector(&context, BigUint::from(address), width)?,
                    };
                    let displacement =
                        AstContext::bitvector(&context, BigUint::from(offset), width)?;
                    let mut index =
                        AstContext::binary(&context, BinaryOp::Add, &base, &displacement)?;
                    if !self
                        .paths
                        .modes
                        .borrow()
                        .is_mode_enabled(Mode::SymbolizeLoad)
                    {
                        index = AstContext::bitvector(&context, index.evaluate(), width)?;
                    }
                    let array = self.memory_array(cpu)?;
                    let reference = AstContext::reference(&context, array)?;
                    AstContext::select_node(&context, &reference, &index)
                } else if let Some(expression) =
                    self.symbolic_memory_byte(address.wrapping_add(u64::from(offset)))
                {
                    AstContext::reference(&context, expression)
                } else {
                    let byte = bytes.get(offset as usize).copied().unwrap_or_default();
                    AstContext::bitvector(&context, BigUint::from(byte), 8)
                }
            })
            .collect();
        AstContext::concat_many(&context, &cells?)
    }

    /// Dispatch the active operand payload through the existing decorated AST builders.
    pub fn operand_ast(
        &mut self,
        cpu: &mut (impl MemoryState + RegisterState),
        operand: &OperandWrapper,
    ) -> Result<NodeHandle, String> {
        match operand.kind() {
            OperandType::Immediate => self.immediate_ast(cpu, operand.immediate()),
            OperandType::Memory => self.memory_ast(cpu, operand.memory()),
            OperandType::Register => self.register_ast(cpu, operand.register()),
        }
    }

    /// Append the completed decorated register and its original metadata to instruction inputs.
    pub fn register_ast_for_instruction(
        &mut self,
        cpu: &mut impl RegisterState,
        instruction: &mut Instruction,
        register: &Register,
    ) -> Result<NodeHandle, String> {
        let node = self.register_ast(cpu, register)?;
        instruction.reads_mut().insert(register, Some(&node));
        Ok(node)
    }

    /// Append a completed immediate AST without publishing its extra count/carry reads.
    pub fn immediate_ast_for_instruction(
        &mut self,
        cpu: &mut impl RegisterState,
        instruction: &mut Instruction,
        immediate: &Immediate,
    ) -> Result<NodeHandle, String> {
        let node = self.immediate_ast(cpu, immediate)?;
        instruction.immediates_mut().insert(immediate, Some(&node));
        Ok(node)
    }

    /// Publish a load before sequential segment/base/index inputs, retaining partial failures.
    pub fn memory_ast_for_instruction(
        &mut self,
        cpu: &mut (impl MemoryState + RegisterState),
        instruction: &mut Instruction,
        memory: &MemoryAccess,
    ) -> Result<NodeHandle, String> {
        let node = self.memory_ast(cpu, memory)?;
        instruction.loads_mut().insert(memory, Some(&node));
        for register in [memory.segment(), memory.base(), memory.index()] {
            if cpu.get_register(register.get_id()).is_ok() {
                self.register_ast_for_instruction(cpu, instruction, register)?;
            }
        }
        Ok(node)
    }

    /// Dispatch an instruction input without adding an extra wrapper effect.
    pub fn operand_ast_for_instruction(
        &mut self,
        cpu: &mut (impl MemoryState + RegisterState),
        instruction: &mut Instruction,
        operand: &OperandWrapper,
    ) -> Result<NodeHandle, String> {
        match operand.kind() {
            OperandType::Immediate => {
                self.immediate_ast_for_instruction(cpu, instruction, operand.immediate())
            }
            OperandType::Memory => {
                self.memory_ast_for_instruction(cpu, instruction, operand.memory())
            }
            OperandType::Register => {
                self.register_ast_for_instruction(cpu, instruction, operand.register())
            }
        }
    }

    /// Construct an LEA using CPU-valid base, index and optional segment registers.
    ///
    /// Replaces the concrete address, matching the native engine's default force flag.
    pub fn init_lea_ast(
        &mut self,
        cpu: &mut (impl MemoryState + RegisterState),
        memory: &mut MemoryAccess,
    ) -> Result<(), String> {
        self.init_lea_ast_with_force(cpu, memory, true)
    }

    /// Rebuild the LEA; retain a nonzero concrete address when `force` is false.
    pub fn init_lea_ast_with_force(
        &mut self,
        cpu: &mut (impl MemoryState + RegisterState),
        memory: &mut MemoryAccess,
        force: bool,
    ) -> Result<(), String> {
        let context = self.paths.ast_context.clone();
        let width = cpu.gpr_bit_size();
        let validity = LeaRegisterValidity {
            base: cpu.get_register(memory.base().get_id()).is_ok(),
            index: cpu.get_register(memory.index().get_id()).is_ok(),
            segment: cpu.get_register(memory.segment().get_id()).is_ok(),
        };
        Self::init_lea_ast_with_reader(&context, memory, width, force, validity, |register| {
            self.register_ast(cpu, register)
        })
    }

    /// Build an ARM LEA using sequential, caller-supplied decorated register reads.
    /// `validity` must reflect current-CPU membership of the stored register IDs, without reads.
    /// `read` must construct each node immediately after its concrete callback.
    /// Publish the new node and address only after every read and factory succeeds.
    pub fn init_lea_ast_with_reader(
        context: &ContextHandle,
        memory: &mut MemoryAccess,
        gpr_width: u32,
        force: bool,
        validity: LeaRegisterValidity,
        mut read: impl FnMut(&Register) -> Result<NodeHandle, String>,
    ) -> Result<(), String> {
        if memory.bit_size() < 8 {
            return Ok(());
        }
        let base = memory.base().clone();
        let index = memory.index().clone();
        let displacement = memory.displacement().get_value();
        let scale = memory.scale().get_value();
        let width = if validity.base {
            base.get_bit_size()
        } else if validity.index {
            index.get_bit_size()
        } else if memory.displacement().get_bit_size() != 0 {
            memory.displacement().get_bit_size()
        } else {
            gpr_width
        };
        let base_node = if memory.pc_relative() != 0 {
            AstContext::bitvector(context, BigUint::from(memory.pc_relative()), width)?
        } else if !validity.base {
            AstContext::bitvector(context, BigUint::zero(), width)?
        } else {
            read(&base)?
        };
        let index_node = if !validity.index {
            AstContext::bitvector(context, BigUint::zero(), width)?
        } else {
            read(&index)?
        };
        let scale_node = AstContext::bitvector(context, BigUint::from(scale), width)?;
        let scaled_index = AstContext::binary(context, BinaryOp::Mul, &index_node, &scale_node)?;
        let operation = if index.properties().is_subtracted() {
            BinaryOp::Sub
        } else {
            BinaryOp::Add
        };
        let base_and_index = AstContext::binary(context, operation, &base_node, &scaled_index)?;
        let displacement_node = AstContext::bitvector(context, BigUint::from(displacement), width)?;
        let mut lea =
            AstContext::binary(context, BinaryOp::Add, &base_and_index, &displacement_node)?;
        if validity.segment {
            let segment = memory.segment();
            let segment_node = read(segment)?;
            // Native unsigned subtraction and SX width addition both wrap for narrower segments.
            let extended =
                AstContext::sx(context, segment.get_bit_size().wrapping_sub(width), &lea)?;
            lea = AstContext::binary(context, BinaryOp::Add, &segment_node, &extended)?;
        }
        memory.set_lea(Some(&lea));
        if memory.address() == 0 || force {
            memory.set_address(low_u64(&lea.evaluate()));
        }
        Ok(())
    }

    pub fn symbolic_memory_value(
        &mut self,
        cpu: &impl MemoryState,
        memory: &MemoryAccess,
    ) -> Result<BigUint, String> {
        Ok(self.memory_ast(cpu, memory)?.evaluate())
    }

    pub fn symbolic_memory_byte_value(
        &mut self,
        cpu: &impl MemoryState,
        address: u64,
    ) -> Result<u8, String> {
        let value = self.symbolic_memory_value(cpu, &MemoryAccess::new(address, 1)?)?;
        Ok(low_u32(&value) as u8)
    }

    /// Read consecutive symbolic byte values; arbitrary lengths are independent of scalar widths.
    pub fn symbolic_memory_area_value(
        &mut self,
        cpu: &impl MemoryState,
        address: u64,
        size: usize,
    ) -> Result<Vec<u8>, String> {
        let mut bytes = Vec::with_capacity(size);
        for offset in 0..size {
            bytes.push(self.symbolic_memory_byte_value(cpu, address.wrapping_add(offset as u64))?);
        }
        Ok(bytes)
    }

    fn split_memory_expression(
        &mut self,
        cpu: &impl MemoryState,
        memory: &MemoryAccess,
        root: &NodeHandle,
    ) -> Result<(), String> {
        for offset in (0..memory.size()).rev() {
            let low = offset * 8;
            let node = AstContext::extract(&self.paths.ast_context, low + 7, low, root)?;
            let address = memory.address().wrapping_add(u64::from(offset));
            let cell = MemoryAccess::new(address, 1)?;
            let expression = if self.array_mode() {
                self.store_memory_array(cpu, address, &node, "Byte reference")?
            } else {
                let expression = self.new_expression(Some(&node), 0, "Byte reference".into())?;
                expression.set_origin_memory(&cell);
                expression
            };
            self.symbolic_bytes.insert(address, expression);
        }
        Ok(())
    }

    /// Symbolize consecutive bytes as independent 8-bit memory variables with empty aliases.
    /// A failure keeps preceding byte mutations; a zero-length area allocates nothing.
    pub fn symbolize_memory_area(
        &mut self,
        cpu: &mut impl MemoryState,
        address: u64,
        size: usize,
    ) -> Result<(), String> {
        for offset in 0..size {
            let memory = MemoryAccess::new(address.wrapping_add(offset as u64), 1)?;
            self.symbolize_memory(cpu, &memory, String::new())?;
        }
        Ok(())
    }

    /// Seed a memory variable from concrete bytes, then allocate its aligned and byte expressions.
    pub fn symbolize_memory(
        &mut self,
        cpu: &mut impl MemoryState,
        memory: &MemoryAccess,
        alias: String,
    ) -> Result<VariableHandle, String> {
        self.symbolize_memory_bytes(cpu, memory, alias.into_bytes())
    }

    /// Symbolize the operand using exact alias bytes and preserve its concrete value.
    pub fn symbolize_memory_bytes(
        &mut self,
        cpu: &mut impl MemoryState,
        memory: &MemoryAccess,
        alias: Vec<u8>,
    ) -> Result<VariableHandle, String> {
        let concrete = cpu.read_concrete_memory_value(memory.address(), memory.size() as usize)?;
        let variable = self.new_variable_bytes(
            VariableKind::Memory,
            memory.address(),
            memory.size() * 8,
            alias,
        )?;
        let node = AstContext::variable(&self.paths.ast_context, variable.clone())?;
        self.set_concrete_memory_variable(cpu, &variable, concrete)?;
        if self.aligned_mode() && !self.array_mode() {
            let expression = self.new_expression(Some(&node), 0, "Aligned optimization".into())?;
            expression.set_origin_memory(memory);
            self.add_aligned_memory(memory, &expression);
        }
        self.split_memory_expression(cpu, memory, &node)?;
        Ok(variable)
    }

    /// Publish a memory variable at captured `address`/`size` and return its zero-valued AST.
    pub fn begin_memory_symbolization(
        &mut self,
        address: u64,
        size: u32,
        alias: String,
    ) -> Result<(VariableHandle, NodeHandle), String> {
        self.begin_memory_symbolization_bytes(address, size, alias.into_bytes())
    }

    /// Publish a variable with exact alias bytes and return its initial AST.
    pub fn begin_memory_symbolization_bytes(
        &mut self,
        address: u64,
        size: u32,
        alias: Vec<u8>,
    ) -> Result<(VariableHandle, NodeHandle), String> {
        let variable = self.new_variable_bytes(VariableKind::Memory, address, size * 8, alias)?;
        let node = AstContext::variable(&self.paths.ast_context, variable.clone())?;
        Ok((variable, node))
    }

    /// Validate/update a memory variable's AST value and return its raw physical destination.
    /// The caller performs synchronization after releasing registry and variable borrows.
    pub fn update_memory_variable_value(
        &self,
        variable: &VariableHandle,
        value: &BigUint,
    ) -> Result<Option<MemoryAccess>, String> {
        let (name, address, width) = {
            let variable = variable
                .try_borrow()
                .map_err(|_| "Symbolic variable is already borrowed during value update.")?;
            if variable.get_type() != VariableKind::Memory {
                return Err("Expected a memory variable".into());
            }
            check_variable_value(variable.get_size(), value)?;
            (
                variable.get_name().to_owned(),
                variable.get_origin(),
                variable.get_size(),
            )
        };
        AstContext::update_variable(&self.paths.ast_context, &name, value.clone())?;
        if width != 0 && width.is_multiple_of(8) {
            Ok(Some(MemoryAccess::new(address, width / 8)?))
        } else {
            Ok(None)
        }
    }

    /// Split the expression's current AST into byte cells and synchronize the CPU word.
    pub fn assign_memory_expression(
        &mut self,
        cpu: &mut impl MemoryState,
        expression: &ExpressionHandle,
        memory: &MemoryAccess,
    ) -> Result<(), String> {
        let root = expression.root()?;
        if root.bitvector_size() != memory.bit_size() {
            return Err("SymbolicEngine::assignSymbolicExpressionToMemory(): The size of the symbolic expression is not equal to the memory access.".into());
        }
        if self.aligned_mode() && !self.array_mode() {
            self.add_aligned_memory(memory, expression);
        }
        self.split_memory_expression(cpu, memory, &root)?;
        cpu.write_concrete_memory_value(memory.address(), memory.size() as usize, &root.evaluate())
    }

    /// Update the graph and synchronize only the memory variable's original concrete bytes.
    pub fn set_concrete_memory_variable(
        &self,
        cpu: &mut impl MemoryState,
        variable: &VariableHandle,
        value: BigUint,
    ) -> Result<(), String> {
        if let Some(memory) = self.update_memory_variable_value(variable, &value)? {
            cpu.write_concrete_memory_value(memory.address(), memory.size() as usize, &value)?;
        }
        Ok(())
    }

    fn ensure_register_table(&mut self, cpu: &impl RegisterState) {
        self.symbolic_registers.resize(cpu.register_count(), None);
    }

    /// Return the live expression assigned to a register's parent cell.
    pub fn symbolic_register(
        &mut self,
        cpu: &impl RegisterState,
        register: &Register,
    ) -> Result<Option<ExpressionHandle>, String> {
        self.ensure_register_table(cpu);
        let parent = register.get_parent();
        if parent == RegisterId::INVALID || cpu.get_register(parent).is_err() {
            return Err("SymbolicEngine::getSymbolicRegister(): Invalid Register".into());
        }
        Ok(self
            .symbolic_registers
            .get(parent.0 as usize)
            .cloned()
            .flatten())
    }

    /// Snapshot every live register expression by parent register ID.
    pub fn symbolic_registers(
        &mut self,
        cpu: &impl RegisterState,
    ) -> BTreeMap<RegisterId, ExpressionHandle> {
        self.ensure_register_table(cpu);
        self.symbolic_registers
            .iter()
            .enumerate()
            .filter_map(|(id, expression)| {
                expression
                    .as_ref()
                    .map(|expression| (RegisterId(id as u32), expression.clone()))
            })
            .collect()
    }

    /// Clear the symbolic cell for one register's parent when that parent is valid.
    pub fn concretize_register(&mut self, cpu: &impl RegisterState, register: &Register) {
        self.ensure_register_table(cpu);
        let parent = register.get_parent();
        if parent != RegisterId::INVALID
            && cpu.get_register(parent).is_ok()
            && let Some(cell) = self.symbolic_registers.get_mut(parent.0 as usize)
        {
            *cell = None;
        }
    }

    /// Clear every cell without changing the architecture-sized table.
    pub fn concretize_all_registers(&mut self, cpu: &impl RegisterState) {
        self.ensure_register_table(cpu);
        self.symbolic_registers.fill(None);
    }

    /// Read and decorate a register AST, projecting aliases from the parent's expression.
    pub fn register_ast(
        &mut self,
        cpu: &mut impl RegisterState,
        register: &Register,
    ) -> Result<NodeHandle, String> {
        let value = cpu
            .read_concrete_register_value(register.get_id())
            .map_err(|error| {
                // RegisterState resolves IDs internally; this boundary is a concrete read.
                error.replace(
                    "Cpu::getRegister(): Invalid register for this architecture.",
                    "Cpu::getConcreteRegisterValue(): Invalid register.",
                )
            })?;
        let node = self.register_ast_from_value(cpu, register, value)?;
        let context = self.paths.ast_context.clone();
        Self::decorate_register_ast_with_reader(&context, register, node, |id| {
            let extra = cpu.get_register(id)?;
            self.register_ast(cpu, &extra)
        })
    }

    /// Project the undecorated owner, or construct a constant from an already-read value.
    /// Callers can dispatch concrete callbacks without borrowing the registry across reentry.
    pub fn register_ast_from_value(
        &mut self,
        cpu: &impl RegisterState,
        register: &Register,
        value: BigUint,
    ) -> Result<NodeHandle, String> {
        let expression = self.symbolic_register(cpu, register)?;
        if let Some(expression) = expression {
            let reference = AstContext::reference(&self.paths.ast_context, expression)?;
            AstContext::extract(
                &self.paths.ast_context,
                register.get_high(),
                register.get_low(),
                &reference,
            )
        } else {
            AstContext::bitvector(&self.paths.ast_context, value, register.get_bit_size())
        }
    }

    /// Decorate an already-built source using complete AST reads for extra register IDs.
    /// The caller must release registry borrows before `read` can dispatch callbacks.
    pub fn decorate_register_ast_with_reader(
        context: &ContextHandle,
        register: &Register,
        node: NodeHandle,
        read: impl FnMut(RegisterId) -> Result<NodeHandle, String>,
    ) -> Result<NodeHandle, String> {
        let properties = register.properties();
        let extension = properties.get_extend_type();
        if extension != 0 {
            let bits = match extension {
                1 | 5 => 8,
                2 | 6 => 16,
                3 | 7 => 32,
                4 | 8 => 64,
                _ => return Err("SymbolicEngine::getExtendAst(): Invalid extend operand.".into()),
            };
            let low = AstContext::extract(context, bits - 1, 0, &node)?;
            let amount = properties.get_extend_size();
            let extended = if extension >= 5 {
                AstContext::sx(context, amount, &low)?
            } else {
                AstContext::zx(context, amount, &low)?
            };
            let count = AstContext::bitvector(
                context,
                properties.get_shift_immediate().into(),
                amount.wrapping_add(bits),
            )?;
            return AstContext::binary(context, BinaryOp::Shl, &extended, &count);
        }
        if properties.get_shift_type() != 0 {
            return Self::shift_ast_with_reader(
                context,
                &node,
                properties.get_shift_type(),
                properties.get_shift_immediate(),
                properties.get_shift_register(),
                read,
            );
        }
        let bits = properties.get_vas_size() * 8;
        if properties.get_vector_index() != -1 && bits != 0 {
            // Native arithmetic promotes the signed index to uint32, including negatives.
            let low = (properties.get_vector_index() as u32).wrapping_mul(bits);
            return AstContext::extract(
                context,
                low.wrapping_add(bits).wrapping_sub(1),
                low,
                &node,
            );
        }
        Ok(node)
    }

    /// Build an immediate AST using CPU reads only for a shift count or ARM32 carry.
    pub fn immediate_ast(
        &mut self,
        cpu: &mut impl RegisterState,
        immediate: &Immediate,
    ) -> Result<NodeHandle, String> {
        let context = self.paths.ast_context.clone();
        Self::immediate_ast_with_reader(&context, immediate, |id| {
            let register = cpu.get_register(id)?;
            self.register_ast(cpu, &register)
        })
    }

    /// Construct the constant before any extra read; only shift metadata applies.
    pub fn immediate_ast_with_reader(
        context: &ContextHandle,
        immediate: &Immediate,
        read: impl FnMut(RegisterId) -> Result<NodeHandle, String>,
    ) -> Result<NodeHandle, String> {
        let node = AstContext::bitvector(
            context,
            immediate.get_value().into(),
            immediate.get_bit_size(),
        )?;
        let properties = immediate.properties();
        if properties.get_shift_type() == 0 {
            return Ok(node);
        }
        Self::shift_ast_with_reader(
            context,
            &node,
            properties.get_shift_type(),
            properties.get_shift_immediate(),
            properties.get_shift_register(),
            read,
        )
    }

    fn shift_ast_with_reader(
        context: &ContextHandle,
        node: &NodeHandle,
        kind: u32,
        immediate: u32,
        register: u32,
        mut read: impl FnMut(RegisterId) -> Result<NodeHandle, String>,
    ) -> Result<NodeHandle, String> {
        if kind == 5 {
            // ARM32_C is global register_e 1302 in the pinned source, even on AArch64.
            let carry = read(RegisterId(1302))?;
            let joined = AstContext::concat(context, node, &carry)?;
            let rotated = AstContext::bvror(context, &joined, 1)?;
            return AstContext::extract(context, node.bitvector_size(), 1, &rotated);
        }
        if kind == 10 {
            return Err(
                "SymbolicEngine::getShiftAst(): ID_SHIFT_RRX_REG is an invalid shift operand."
                    .into(),
            );
        }
        let count = match kind {
            1..=4 => AstContext::bitvector(context, immediate.into(), node.bitvector_size())?,
            6..=9 => {
                let count = read(RegisterId(register))?;
                let low = AstContext::extract(context, 7, 0, &count)?;
                AstContext::zx(context, count.bitvector_size().wrapping_sub(8), &low)?
            }
            _ => return Err("SymbolicEngine::getShiftAst(): Invalid shift operand.".into()),
        };
        match kind {
            1 | 6 => AstContext::binary(context, BinaryOp::Ashr, node, &count),
            2 | 7 => AstContext::binary(context, BinaryOp::Shl, node, &count),
            3 | 8 => AstContext::binary(context, BinaryOp::Lshr, node, &count),
            _ => AstContext::bvror_node(context, node, &count),
        }
    }

    /// Return the next expression ID so callers can bracket callback-driven allocations.
    pub fn next_expression_id(&self) -> u64 {
        self.next_expression_id
    }

    /// Consume an ID without publishing an expression owner.
    ///
    /// Context uses this boundary before invoking user callbacks so nested
    /// allocations observe the native monotonic ID order.
    pub fn reserve_expression(&mut self, kind: u32, comment: String) -> PendingExpression {
        self.reserve_expression_bytes(kind, comment.into_bytes())
    }

    /// Reserve an expression ID with an arbitrary-byte native comment.
    pub fn reserve_expression_bytes(&mut self, kind: u32, comment: Vec<u8>) -> PendingExpression {
        let id = self.next_expression_id;
        self.next_expression_id = id.wrapping_add(1);
        PendingExpression { id, kind, comment }
    }

    /// Publish a successfully simplified root under its earlier reservation.
    pub fn publish_expression(
        &mut self,
        pending: PendingExpression,
        root: NodeHandle,
    ) -> ExpressionHandle {
        let expression =
            SymbolicExpression::new_bytes(Some(root), pending.id, pending.kind, pending.comment);
        self.expressions
            .insert(pending.id, Rc::downgrade(expression.rc()));
        expression
    }

    /// Append live IDs allocated since `first`, stamping current instruction metadata.
    /// Return the actual vector tail, which may be an earlier entry after removals.
    pub fn attach_instruction_expressions(
        &mut self,
        instruction: &mut Instruction,
        first: u64,
    ) -> Result<ExpressionHandle, String> {
        for id in first..self.next_expression_id {
            if self.expression_exists(id) {
                let expression = self.expression(id)?;
                instruction.add_symbolic_expression(Some(&expression))?;
            }
        }
        instruction.expressions().last().cloned().ok_or_else(|| {
            "No live symbolic expression is available for instruction attachment.".into()
        })
    }

    /// Allocate `root` as volatile and attach all live auxiliary expressions to `instruction`.
    pub fn create_volatile_expression(
        &mut self,
        instruction: &mut Instruction,
        root: Option<&NodeHandle>,
        comment: String,
    ) -> Result<ExpressionHandle, String> {
        self.create_volatile_expression_bytes(instruction, root, comment.into_bytes())
    }

    /// Create and attach the expression using exact comment bytes.
    pub fn create_volatile_expression_bytes(
        &mut self,
        instruction: &mut Instruction,
        root: Option<&NodeHandle>,
        comment: Vec<u8>,
    ) -> Result<ExpressionHandle, String> {
        let first = self.next_expression_id;
        let _expression = self.new_expression_bytes(root, VOLATILE_EXPRESSION, comment)?;
        self.attach_instruction_expressions(instruction, first)
    }

    /// Assign `node` through callback-free CPU state, then publish its write and live expressions.
    pub fn create_register_expression(
        &mut self,
        cpu: &mut impl RegisterState,
        instruction: &mut Instruction,
        node: &NodeHandle,
        register: &Register,
        comment: String,
    ) -> Result<ExpressionHandle, String> {
        self.create_register_expression_bytes(
            cpu,
            instruction,
            node,
            register,
            comment.into_bytes(),
        )
    }

    /// Create and attach the expression using exact comment bytes.
    pub fn create_register_expression_bytes(
        &mut self,
        cpu: &mut impl RegisterState,
        instruction: &mut Instruction,
        node: &NodeHandle,
        register: &Register,
        comment: Vec<u8>,
    ) -> Result<ExpressionHandle, String> {
        let first = self.next_expression_id;
        let root = self.insert_register_node(cpu, register, node, true)?;
        let expression = self.new_expression_bytes(Some(&root), 1, comment)?;
        let parent = Register::from_cpu(cpu, register.get_parent())?;
        if let Some(value) = self.assign_register_expression(cpu, &expression, &parent)? {
            cpu.write_concrete_register_value(parent.get_id(), &value)?;
        }
        instruction.writes_mut().insert(register, Some(node));
        self.attach_instruction_expressions(instruction, first)
    }

    /// Build this instruction byte's index before array allocation or callback dispatch.
    /// Preserve explicit LEAs and optimization-before-validation when concretizing indices.
    pub fn instruction_store_index(
        context: &ContextHandle,
        memory: &MemoryAccess,
        address: u64,
        offset: u32,
        width: u32,
        symbolize: bool,
    ) -> Result<NodeHandle, String> {
        let base = match memory.lea() {
            Some(lea) => lea,
            None => AstContext::bitvector(context, address.into(), width)?,
        };
        let displacement = AstContext::bitvector(context, offset.into(), width)?;
        let index = AstContext::binary(context, BinaryOp::Add, &base, &displacement)?;
        if symbolize {
            Ok(index)
        } else {
            AstContext::bitvector(context, index.evaluate(), width)
        }
    }

    /// Install `node`'s descending byte/array owners and return the first attachable ID.
    /// Creation deliberately defers concrete width validation until after store publication.
    pub fn prepare_memory_expression(
        &mut self,
        cpu: &impl MemoryState,
        node: &NodeHandle,
        memory: &MemoryAccess,
        comment: &str,
    ) -> Result<u64, String> {
        self.prepare_memory_expression_bytes(cpu, node, memory, comment.as_bytes())
    }

    /// Publish descending memory owners with exact byte comment prefixes.
    pub fn prepare_memory_expression_bytes(
        &mut self,
        cpu: &impl MemoryState,
        node: &NodeHandle,
        memory: &MemoryAccess,
        comment: &[u8],
    ) -> Result<u64, String> {
        let (address, size) = (memory.address(), memory.size());
        let mut first = self.next_expression_id;
        if self.aligned_mode() && !self.array_mode() {
            let aligned = self.new_expression_bytes(
                Some(node),
                0,
                [b"Aligned optimization - ".as_slice(), comment].concat(),
            )?;
            aligned.set_origin_memory(memory);
            self.add_aligned_memory(memory, &aligned);
            // The aligned owner and its optimization auxiliaries never attach to this store.
            first = self.next_expression_id;
        }
        for offset in (0..size).rev() {
            let context = self.paths.ast_context.clone();
            let low = offset * 8;
            let byte = AstContext::extract(&context, low + 7, low, node)?;
            let cell_address = address.wrapping_add(u64::from(offset));
            let root = if self.array_mode() {
                let width = cpu.gpr_bit_size();
                let base = match memory.lea() {
                    Some(lea) => lea,
                    None => AstContext::bitvector(&context, address.into(), width)?,
                };
                let displacement = AstContext::bitvector(&context, offset.into(), width)?;
                let mut index = AstContext::binary(&context, BinaryOp::Add, &base, &displacement)?;
                if !self
                    .paths
                    .modes
                    .borrow()
                    .is_mode_enabled(Mode::SymbolizeStore)
                {
                    // Constructing the addition first preserves bad-LEA errors in concrete mode.
                    index = AstContext::bitvector(&context, index.evaluate(), width)?;
                }
                let array = self.memory_array(cpu)?;
                let reference = AstContext::reference(&context, array)?;
                AstContext::store_node(&context, &reference, &index, &byte)?
            } else {
                byte
            };
            let expression = self.new_expression_bytes(
                Some(&root),
                0,
                [b"Byte reference - ".as_slice(), comment].concat(),
            )?;
            expression.set_origin_memory(&MemoryAccess::new(cell_address, 1)?);
            if self.array_mode() {
                self.memory_array = Some(expression.clone());
            }
            self.symbolic_bytes.insert(cell_address, expression);
        }
        Ok(first)
    }

    /// Allocate the original store after physical synchronization and attach live IDs since `first`.
    /// Return the instruction's actual shared tail using its current metadata.
    pub fn finish_memory_expression(
        &mut self,
        instruction: &mut Instruction,
        node: &NodeHandle,
        memory: &MemoryAccess,
        comment: String,
        first: u64,
    ) -> Result<ExpressionHandle, String> {
        self.finish_memory_expression_bytes(instruction, node, memory, comment.into_bytes(), first)
    }

    /// Attach the synchronized original store with its exact byte comment prefix.
    pub fn finish_memory_expression_bytes(
        &mut self,
        instruction: &mut Instruction,
        node: &NodeHandle,
        memory: &MemoryAccess,
        comment: Vec<u8>,
        first: u64,
    ) -> Result<ExpressionHandle, String> {
        let expression = self.new_expression_bytes(
            Some(node),
            0,
            [b"Original memory access - ".as_slice(), comment.as_slice()].concat(),
        )?;
        expression.set_origin_memory(memory);
        self.attach_instruction_expressions(instruction, first)
    }

    /// Create a store through callback-free `cpu`, retaining completed stages on failure.
    /// The instruction retains the original `memory` metadata and exact `node` identity.
    pub fn create_memory_expression(
        &mut self,
        cpu: &mut (impl MemoryState + RegisterState),
        instruction: &mut Instruction,
        node: &NodeHandle,
        memory: &MemoryAccess,
        comment: String,
    ) -> Result<ExpressionHandle, String> {
        self.create_memory_expression_bytes(cpu, instruction, node, memory, comment.into_bytes())
    }

    /// Create and attach the expression using exact comment bytes.
    pub fn create_memory_expression_bytes(
        &mut self,
        cpu: &mut (impl MemoryState + RegisterState),
        instruction: &mut Instruction,
        node: &NodeHandle,
        memory: &MemoryAccess,
        comment: Vec<u8>,
    ) -> Result<ExpressionHandle, String> {
        let (address, size) = (memory.address(), memory.size());
        let first = self.prepare_memory_expression_bytes(cpu, node, memory, &comment)?;
        for register in [memory.segment(), memory.base(), memory.index()] {
            if cpu.get_register(register.get_id()).is_ok() {
                self.register_ast_for_instruction(cpu, instruction, register)?;
            }
        }
        instruction.stores_mut().insert(memory, Some(node));
        cpu.write_concrete_memory_operand(
            address,
            size as usize,
            memory.bit_size(),
            &node.evaluate(),
        )?;
        self.finish_memory_expression_bytes(instruction, node, memory, comment, first)
    }

    /// Dispatch `destination` creation through the shared memory/register paths.
    /// Immediate destinations return the native invalid-operand error without allocation.
    pub fn create_expression(
        &mut self,
        cpu: &mut (impl MemoryState + RegisterState),
        instruction: &mut Instruction,
        node: &NodeHandle,
        destination: &OperandWrapper,
        comment: String,
    ) -> Result<ExpressionHandle, String> {
        self.create_expression_bytes(cpu, instruction, node, destination, comment.into_bytes())
    }

    /// Dispatch memory/register expression creation with exact comment bytes.
    pub fn create_expression_bytes(
        &mut self,
        cpu: &mut (impl MemoryState + RegisterState),
        instruction: &mut Instruction,
        node: &NodeHandle,
        destination: &OperandWrapper,
        comment: Vec<u8>,
    ) -> Result<ExpressionHandle, String> {
        match destination.kind() {
            OperandType::Memory => self.create_memory_expression_bytes(
                cpu,
                instruction,
                node,
                destination.memory(),
                comment,
            ),
            OperandType::Register => self.create_register_expression_bytes(
                cpu,
                instruction,
                node,
                destination.register(),
                comment,
            ),
            OperandType::Immediate => {
                Err("SymbolicEngine::createSymbolicExpression(): Invalid operand.".into())
            }
        }
    }

    /// Assign an expression to a parent register and return the value its caller must synchronize.
    pub fn assign_register_expression(
        &mut self,
        cpu: &mut impl RegisterState,
        expression: &ExpressionHandle,
        register: &Register,
    ) -> Result<Option<BigUint>, String> {
        let root = expression.root()?;
        let id = register.get_parent();
        if register.get_id() != id {
            return Err("SymbolicEngine::assignSymbolicExpressionToRegister(): We can assign an expression only on parent registers.".into());
        }
        if root.bitvector_size() != register.get_bit_size() {
            return Err("SymbolicEngine::assignSymbolicExpressionToRegister(): The size of the symbolic expression is not equal to the target register.".into());
        }

        expression.set_type(1);
        expression.set_origin_register(register);
        if !register.is_mutable() {
            return Ok(None);
        }

        self.ensure_register_table(cpu);
        self.symbolic_registers[id.0 as usize] = Some(expression.clone());
        let concrete = root.evaluate();
        Ok(Some(concrete))
    }

    /// Create a register variable, preserve its initial concrete value, and assign its parent.
    pub fn symbolize_register(
        &mut self,
        cpu: &mut impl RegisterState,
        register: &Register,
        alias: String,
    ) -> Result<VariableHandle, String> {
        self.symbolize_register_bytes(cpu, register, alias.into_bytes())
    }

    /// Symbolize the operand using exact alias bytes and preserve its concrete value.
    pub fn symbolize_register_bytes(
        &mut self,
        cpu: &mut impl RegisterState,
        register: &Register,
        alias: Vec<u8>,
    ) -> Result<VariableHandle, String> {
        let parent = Register::from_cpu(cpu, register.get_parent())?;
        let concrete = cpu.read_concrete_register_value(register.get_id())?;
        if register.get_parent() == RegisterId::INVALID
            || cpu.get_register(register.get_parent()).is_err()
        {
            return Err("SymbolicEngine::symbolizeRegister(): Invalid register id".into());
        }
        if !register.is_mutable() {
            return Err("SymbolicEngine::symbolizeRegister(): This register is immutable".into());
        }

        let variable = self.new_variable_bytes(
            VariableKind::Register,
            u64::from(register.get_id().0),
            register.get_bit_size(),
            alias,
        )?;
        let variable_node = AstContext::variable(&self.paths.ast_context, variable.clone())?;
        let root = self.insert_register_node(cpu, register, &variable_node, false)?;
        AstContext::update_variable(
            &self.paths.ast_context,
            variable.borrow().get_name(),
            concrete,
        )?;
        let expression = self.new_expression(Some(&root), 1, String::new())?;
        if let Some(value) = self.assign_register_expression(cpu, &expression, &parent)? {
            cpu.write_concrete_register_value(parent.get_id(), &value)?;
        }
        Ok(variable)
    }

    /// Publish a variable for `register` and return it with its zero-valued AST node.
    /// The caller releases this registry borrow before preservation reads or callbacks.
    pub fn begin_register_symbolization(
        &mut self,
        register: &Register,
        alias: String,
    ) -> Result<(VariableHandle, NodeHandle), String> {
        self.begin_register_symbolization_bytes(register, alias.into_bytes())
    }

    /// Publish a variable with exact alias bytes and return its initial AST.
    pub fn begin_register_symbolization_bytes(
        &mut self,
        register: &Register,
        alias: Vec<u8>,
    ) -> Result<(VariableHandle, NodeHandle), String> {
        let variable = self.new_variable_bytes(
            VariableKind::Register,
            u64::from(register.get_id().0),
            register.get_bit_size(),
            alias,
        )?;
        let node = AstContext::variable(&self.paths.ast_context, variable.clone())?;
        Ok((variable, node))
    }

    /// Validate and update `variable`'s AST value, returning its physical register ID.
    /// Physical writes remain separate so Context can release borrows before callbacks.
    pub fn update_register_variable_value(
        &self,
        variable: &VariableHandle,
        value: &BigUint,
    ) -> Result<RegisterId, String> {
        let (name, origin) = {
            let variable = variable
                .try_borrow()
                .map_err(|_| "Symbolic variable is already borrowed during value update.")?;
            if variable.get_type() != VariableKind::Register {
                return Err("Expected a register variable".into());
            }
            check_variable_value(variable.get_size(), value)?;
            (variable.get_name().to_owned(), variable.get_origin())
        };
        AstContext::update_variable(&self.paths.ast_context, &name, value.clone())?;
        let id = u32::try_from(origin).map_err(|_| "Invalid register variable origin")?;
        Ok(RegisterId(id))
    }

    /// Update a register variable's live AST value and synchronize its concrete parent state.
    pub fn set_concrete_register_variable(
        &self,
        cpu: &mut impl RegisterState,
        variable: &VariableHandle,
        value: BigUint,
    ) -> Result<(), String> {
        let id = self.update_register_variable_value(variable, &value)?;
        cpu.write_concrete_register_value(id, &value)
    }

    /// Test symbolization from the assigned expression root, not from its table slot.
    pub fn is_register_symbolized(
        &mut self,
        cpu: &impl RegisterState,
        register: &Register,
    ) -> Result<bool, String> {
        Ok(self
            .symbolic_register(cpu, register)?
            .is_some_and(|expression| expression.is_symbolized()))
    }

    fn insert_register_node(
        &mut self,
        cpu: &mut impl RegisterState,
        register: &Register,
        node: &NodeHandle,
        zero_extend: bool,
    ) -> Result<NodeHandle, String> {
        let parent = cpu.get_register(register.get_parent())?;
        // Canonical CPU metadata classifies flags by ID, including custom operands.
        let is_flag = cpu
            .get_register(register.get_id())
            .is_ok_and(|canonical| canonical.get_bit_size() == 1);
        Self::insert_register_ast_with_reader(
            &self.paths.ast_context.clone(),
            register,
            &parent,
            is_flag,
            node,
            zero_extend,
            |parent| self.register_ast(cpu, parent),
        )
    }

    /// Insert `node` using canonical parent/flag metadata and a callback-safe parent AST reader.
    /// `zero_extend` selects assignment rather than symbolization for large register sizes.
    pub fn insert_register_ast_with_reader(
        context: &ContextHandle,
        register: &Register,
        parent: &Register,
        is_flag: bool,
        node: &NodeHandle,
        zero_extend: bool,
        mut read: impl FnMut(&Register) -> Result<NodeHandle, String>,
    ) -> Result<NodeHandle, String> {
        if is_flag {
            return Ok(node.clone());
        }
        let width = register.get_bit_size();
        let parent_width = parent.get_bit_size();

        match register.get_size() {
            1 => {
                let original = read(parent)?;
                // Native byte placement distinguishes zero from every nonzero low offset.
                let middle = register.get_low() != 0;
                let keep = AstContext::extract(
                    context,
                    parent_width.wrapping_sub(1),
                    if middle { 16 } else { 8 },
                    &original,
                )?;
                if middle {
                    let low = AstContext::extract(context, 7, 0, &original)?;
                    let inserted = AstContext::concat(context, node, &low)?;
                    AstContext::concat(context, &keep, &inserted)
                } else {
                    AstContext::concat(context, &keep, node)
                }
            }
            2 => {
                let original = read(parent)?;
                let keep =
                    AstContext::extract(context, parent_width.wrapping_sub(1), 16, &original)?;
                AstContext::concat(context, &keep, node)
            }
            4 | 8 | 10 | 16 | 32 | 64 => {
                if zero_extend {
                    return AstContext::zx(
                        context,
                        parent_width.wrapping_sub(node.bitvector_size()),
                        node,
                    );
                }
                if width >= parent_width {
                    return Ok(node.clone());
                }
                let high = register.get_high().wrapping_add(1);
                let original = read(parent)?;
                let top = AstContext::extract(context, parent_width - 1, high, &original)?;
                AstContext::concat(context, &top, node)
            }
            _ => Err("SymbolicEngine::insertSubRegisterInParent(): Invalid register size.".into()),
        }
    }

    pub fn path_manager(&self) -> &PathManager {
        &self.paths
    }

    pub fn path_manager_mut(&mut self) -> &mut PathManager {
        &mut self.paths
    }

    pub fn new_variable(
        &mut self,
        kind: VariableKind,
        origin: u64,
        size: u32,
        alias: String,
    ) -> Result<VariableHandle, String> {
        let id = self.next_variable_id;
        self.next_variable_id = id.wrapping_add(1);
        let variable = Rc::new(RefCell::new(SymbolicVariable::new(
            kind, origin, id, size, alias,
        )?));
        self.variables.insert(id, Rc::downgrade(&variable));
        Ok(variable)
    }

    /// Allocate a native variable with a length-aware arbitrary-byte alias.
    pub fn new_variable_bytes(
        &mut self,
        kind: VariableKind,
        origin: u64,
        size: u32,
        alias: Vec<u8>,
    ) -> Result<VariableHandle, String> {
        let variable = self.new_variable(kind, origin, size, String::new())?;
        variable.borrow_mut().set_alias_bytes(alias);
        Ok(variable)
    }

    pub fn variable(&self, id: usize) -> Result<VariableHandle, String> {
        let weak = self.variables.get(&id).ok_or_else(|| {
            "SymbolicEngine::getSymbolicVariable(): Unregistred symbolic variable.".to_owned()
        })?;
        weak.upgrade().ok_or_else(|| {
            "SymbolicEngine::getSymbolicVariable(): This symbolic variable is dead.".into()
        })
    }

    /// If multiple live entries match a name or alias, returns one of them.
    pub fn variable_by_name(&self, name: &str) -> Result<VariableHandle, String> {
        self.variable_by_name_bytes(name.as_bytes())
    }

    /// Resolve a native name or alias using exact bytes, retaining one matching live variable.
    pub fn variable_by_name_bytes(&self, name: &[u8]) -> Result<VariableHandle, String> {
        self.variables
            .values()
            .filter_map(Weak::upgrade)
            .find(|variable| {
                let variable = variable.borrow();
                variable.get_name().as_bytes() == name || variable.alias_bytes() == name
            })
            .ok_or_else(|| {
                "SymbolicEngine::getSymbolicVariable(): Unregistred or dead symbolic variable."
                    .into()
            })
    }

    pub fn variables(&mut self) -> BTreeMap<usize, VariableHandle> {
        let mut snapshot = BTreeMap::new();
        self.variables.retain(|id, weak| {
            if let Some(variable) = weak.upgrade() {
                snapshot.insert(*id, variable);
                true
            } else {
                false
            }
        });
        snapshot
    }

    pub fn new_expression(
        &mut self,
        root: Option<&NodeHandle>,
        kind: u32,
        comment: String,
    ) -> Result<ExpressionHandle, String> {
        self.new_expression_bytes(root, kind, comment.into_bytes())
    }

    /// Allocate native expressions and optimization-prefix comments with exact byte metadata.
    pub fn new_expression_bytes(
        &mut self,
        root: Option<&NodeHandle>,
        kind: u32,
        comment: Vec<u8>,
    ) -> Result<ExpressionHandle, String> {
        let mut current = root.cloned();
        let mut extensions = Vec::new();
        if self.paths.modes.borrow().is_mode_enabled(AST_OPTIMIZATIONS) {
            if current.is_none() {
                return Err("Null root with AST optimizations enabled".into());
            }
            while let Some(node) = current.as_ref() {
                let Some(child) = extension_value_child(node)? else {
                    break;
                };
                if matches!(child.node_type(), NodeType::Reference | NodeType::Variable) {
                    break;
                }
                extensions.push(node.clone());
                current = Some(child);
            }
        }
        // Allocate the deepest extension's expression first, as the native recursion does.
        while let Some(parent) = extensions.pop() {
            let mut inner_comment = "Extended part - ".repeat(extensions.len() + 1).into_bytes();
            inner_comment.extend_from_slice(&comment);
            let inner = self.allocate_expression(current, VOLATILE_EXPRESSION, inner_comment)?;
            let reference = AstContext::reference(&self.paths.ast_context, inner)?;
            parent.set_child(1, Some(&reference))?;
            current = Some(parent);
        }
        self.allocate_expression(current, kind, comment)
    }

    fn allocate_expression(
        &mut self,
        root: Option<NodeHandle>,
        kind: u32,
        comment: Vec<u8>,
    ) -> Result<ExpressionHandle, String> {
        let pending = self.reserve_expression_bytes(kind, comment);
        let root = root
            .ok_or_else(|| "SymbolicSimplification::simplify(): node cannot be null.".to_owned())?;
        Ok(self.publish_expression(pending, root))
    }

    pub fn expression_exists(&self, id: u64) -> bool {
        self.expressions
            .get(&id)
            .is_some_and(|weak| weak.strong_count() != 0)
    }

    pub fn expression(&mut self, id: u64) -> Result<ExpressionHandle, String> {
        let weak = self.expressions.get(&id).ok_or_else(|| {
            "SymbolicEngine::getSymbolicExpression(): symbolic expression id not found".to_owned()
        })?;
        if let Some(expression) = weak.upgrade() {
            return Ok(ExpressionHandle(Some(expression)));
        }
        self.expressions.remove(&id);
        Err(
            "SymbolicEngine::getSymbolicExpression(): symbolic expression is not available anymore"
                .into(),
        )
    }

    pub fn remove_volatile(&mut self, expression: &ExpressionHandle) -> Result<(), String> {
        if expression.kind() != VOLATILE_EXPRESSION {
            return Err("Register and memory expression removal requires concrete state".into());
        }
        self.expressions.remove(&expression.id());
        Ok(())
    }

    /// Remove a memory expression issued by this engine and erase its current origin range.
    /// An absent ID or a different expression kind has no effect. Retained ASTs and the
    /// array root keep their owners, and the concrete memory remains untouched.
    pub fn remove_memory_expression(&mut self, expression: &ExpressionHandle) {
        let id = expression.id();
        if !self.expressions.contains_key(&id) || !expression.is_memory() {
            return;
        }
        let origin = expression.origin_memory();
        for offset in 0..u64::from(origin.size()) {
            self.erase_memory_byte(origin.address().wrapping_add(offset));
        }
        self.expressions.remove(&id);
    }

    /// Remove a register expression issued by this engine and clear its current parent cell.
    /// An absent ID or a different expression kind has no effect. Retained ASTs and concrete
    /// register values remain untouched.
    pub fn remove_register_expression(
        &mut self,
        cpu: &impl RegisterState,
        expression: &ExpressionHandle,
    ) {
        let id = expression.id();
        if !self.expressions.contains_key(&id) || !expression.is_register() {
            return;
        }
        self.concretize_register(cpu, &expression.origin_register());
        self.expressions.remove(&id);
    }

    fn visit_live_expressions(&mut self, mut visit: impl FnMut(u64, ExpressionHandle)) {
        self.expressions.retain(|id, weak| {
            if let Some(expression) = weak.upgrade() {
                visit(*id, ExpressionHandle(Some(expression)));
                true
            } else {
                false
            }
        });
    }

    pub fn expressions(&mut self) -> HashMap<u64, ExpressionHandle> {
        let mut snapshot = HashMap::new();
        self.visit_live_expressions(|id, expression| {
            snapshot.insert(id, expression);
        });
        snapshot
    }

    pub fn tainted_expressions(&mut self) -> Vec<ExpressionHandle> {
        let mut snapshot = Vec::new();
        self.visit_live_expressions(|_, expression| {
            if expression.is_tainted() {
                snapshot.push(expression);
            }
        });
        snapshot
    }

    pub fn slice_expressions(
        expression: Option<&ExpressionHandle>,
    ) -> Result<HashMap<u64, ExpressionHandle>, String> {
        let expression = expression
            .ok_or_else(|| "SymbolicEngine::sliceExpressions(): expr cannot be null.".to_owned())?;
        let mut slice = HashMap::from([(expression.id(), expression.clone())]);
        for node in extract_nodes(&expression.root()?, true, false)? {
            if let NodeKind::Reference(Some(target)) = &node.rc().borrow().kind {
                slice.insert(target.id(), target.clone());
            }
        }
        Ok(slice)
    }

    pub fn concrete_variable_value(&self, variable: &VariableHandle) -> Result<BigUint, String> {
        self.paths
            .ast_context
            .borrow()
            .variable_value(variable.borrow().get_name())
    }

    pub fn set_concrete_variable_value(
        &self,
        variable: &VariableHandle,
        value: BigUint,
    ) -> Result<(), String> {
        let name = {
            let variable = variable.borrow();
            if variable.get_type() != VariableKind::Undefined {
                return Err("Register and memory variables require concrete state".into());
            }
            check_variable_value(variable.get_size(), &value)?;
            variable.get_name().to_owned()
        };
        AstContext::update_variable(&self.paths.ast_context, &name, value)
    }

    pub fn symbolize_expression(
        &mut self,
        id: u64,
        size: u32,
        alias: String,
    ) -> Result<VariableHandle, String> {
        self.symbolize_expression_bytes(id, size, alias.into_bytes())
    }

    /// Replace an expression with a free input carrying exact alias bytes.
    pub fn symbolize_expression_bytes(
        &mut self,
        id: u64,
        size: u32,
        alias: Vec<u8>,
    ) -> Result<VariableHandle, String> {
        let expression = self.expression(id)?;
        let variable = self.new_variable_bytes(VariableKind::Undefined, 0, size, alias)?;
        let replacement = AstContext::variable(&self.paths.ast_context, variable.clone())?;
        self.set_concrete_variable_value(&variable, expression.root()?.evaluate())?;
        expression.set_root(&replacement)?;
        Ok(variable)
    }
}

fn check_variable_value(width: u32, value: &BigUint) -> Result<(), String> {
    if value.bits() > u64::from(width) {
        return Err("SymbolicEngine::setConcreteVariableValue(): Can not set this value (too big) to this symbolic variable.".into());
    }
    Ok(())
}

#[derive(Clone)]
pub struct ExpressionHandle(Option<Rc<RefCell<SymbolicExpression>>>);

impl ExpressionHandle {
    /// Copy the exact native comment bytes from the shared expression.
    pub fn comment_bytes(&self) -> Vec<u8> {
        self.rc().borrow().comment_bytes().to_vec()
    }
    /// Replace shared expression comment with arbitrary bytes.
    pub fn set_comment_bytes(&self, bytes: Vec<u8>) {
        self.rc().borrow_mut().set_comment_bytes(bytes);
    }
    /// Copy the exact native disassembly bytes from the shared expression.
    pub fn disassembly_bytes(&self) -> Vec<u8> {
        self.rc().borrow().disassembly_bytes().to_vec()
    }
    /// Replace shared expression disassembly with arbitrary bytes.
    pub fn set_disassembly_bytes(&self, bytes: Vec<u8>) {
        self.rc().borrow_mut().set_disassembly_bytes(bytes);
    }
    /// Format this shared expression without converting metadata to UTF-8.
    pub fn formatted_expression_bytes(&self) -> Result<Vec<u8>, String> {
        self.rc().borrow().formatted_expression_bytes()
    }
    /// Format this shared expression's comment without converting metadata.
    pub fn formatted_comment_bytes(&self) -> Result<Vec<u8>, String> {
        self.rc().borrow().formatted_comment_bytes()
    }

    fn rc(&self) -> &Rc<RefCell<SymbolicExpression>> {
        self.0.as_ref().expect("live expression handle")
    }

    /// Test shared expression ownership without comparing IDs or structural AST values.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(self.rc(), other.rc())
    }

    pub fn root(&self) -> Result<NodeHandle, String> {
        self.rc().borrow().root()
    }

    pub fn set_root(&self, root: &NodeHandle) -> Result<(), String> {
        SymbolicExpression::set_root(self, root)
    }

    pub fn id(&self) -> u64 {
        self.rc().borrow().id()
    }

    pub fn kind(&self) -> u32 {
        self.rc().borrow().kind()
    }

    pub fn comment(&self) -> String {
        self.rc().borrow().comment().to_owned()
    }

    pub fn address(&self) -> u64 {
        self.rc().borrow().address()
    }

    pub fn disassembly(&self) -> String {
        self.rc().borrow().disassembly().to_owned()
    }

    pub fn is_tainted(&self) -> bool {
        self.rc().borrow().is_tainted()
    }

    pub fn is_symbolized(&self) -> bool {
        self.rc().borrow().is_symbolized()
    }

    pub fn is_memory(&self) -> bool {
        self.rc().borrow().is_memory()
    }

    pub fn is_register(&self) -> bool {
        self.rc().borrow().is_register()
    }

    pub fn origin_memory(&self) -> MemoryAccess {
        self.rc().borrow().origin_memory().clone()
    }

    pub fn origin_register(&self) -> Register {
        self.rc().borrow().origin_register().clone()
    }

    pub fn set_comment(&self, comment: String) {
        self.rc().borrow_mut().set_comment(comment);
    }

    pub fn set_address(&self, address: u64) {
        self.rc().borrow_mut().set_address(address);
    }

    pub fn set_type(&self, kind: u32) {
        self.rc().borrow_mut().set_type(kind);
    }

    pub fn set_tainted(&self, tainted: bool) {
        self.rc().borrow_mut().set_tainted(tainted);
    }

    pub fn set_origin_memory(&self, memory: &MemoryAccess) {
        self.rc().borrow_mut().set_origin_memory(memory);
    }

    pub fn set_origin_register(&self, register: &Register) {
        self.rc().borrow_mut().set_origin_register(register);
    }

    pub fn set_disassembly(&self, disassembly: String) {
        self.rc().borrow_mut().set_disassembly(disassembly);
    }

    pub fn formatted_id(&self) -> Result<String, String> {
        self.rc().borrow().formatted_id()
    }

    pub fn formatted_comment(&self) -> Result<String, String> {
        self.rc().borrow().formatted_comment()
    }

    pub fn formatted_expression(&self) -> Result<String, String> {
        self.rc().borrow().formatted_expression()
    }

    pub fn copy_construct(&self) -> Self {
        SymbolicExpression::copy_construct(self)
    }

    pub fn copy_assign_from(&self, source: &Self) {
        if !Rc::ptr_eq(self.rc(), source.rc()) {
            let source_copy = SymbolicExpression::copy_construct(source);
            let source_copy = source_copy.rc().borrow();
            self.rc().borrow_mut().copy_assign_from(&source_copy);
        }
    }
}

/// Full native MemoryAccess value, including independently mutable ARM metadata.
#[derive(Clone, Default)]
pub struct MemoryAccess {
    bits: BitsVector,
    address: u64,
    pc_relative: u64,
    segment: Register,
    base: Register,
    index: Register,
    displacement: Immediate,
    scale: Immediate,
    lea: Option<NodeHandle>,
}

impl MemoryAccess {
    pub fn new(address: u64, size: u32) -> Result<Self, String> {
        if size == 0 {
            return Err("MemoryAccess::MemoryAccess(): size cannot be zero.".into());
        }
        if !matches!(size, 1 | 2 | 4 | 8 | 10 | 16 | 32 | 64) {
            return Err("MemoryAccess::MemoryAccess(): size must be aligned.".into());
        }
        let mut value = Self {
            address,
            ..Self::default()
        };
        value.bits = BitsVector::new(size * 8 - 1, 0)?;
        Ok(value)
    }

    pub fn address(&self) -> u64 {
        self.address
    }

    pub fn set_address(&mut self, address: u64) {
        self.address = address;
    }

    pub fn pc_relative(&self) -> u64 {
        self.pc_relative
    }

    pub fn set_pc_relative(&mut self, pc_relative: u64) {
        self.pc_relative = pc_relative;
    }

    pub fn size(&self) -> u32 {
        self.bits.get_vector_size() / 8
    }

    pub fn bit_size(&self) -> u32 {
        self.bits.get_vector_size()
    }

    pub fn range(&self) -> &BitsVector {
        &self.bits
    }

    pub fn range_mut(&mut self) -> &mut BitsVector {
        &mut self.bits
    }

    pub fn segment(&self) -> &Register {
        &self.segment
    }

    pub fn segment_mut(&mut self) -> &mut Register {
        &mut self.segment
    }

    pub fn base(&self) -> &Register {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut Register {
        &mut self.base
    }

    pub fn index(&self) -> &Register {
        &self.index
    }

    pub fn index_mut(&mut self) -> &mut Register {
        &mut self.index
    }

    pub fn displacement(&self) -> &Immediate {
        &self.displacement
    }

    pub fn displacement_mut(&mut self) -> &mut Immediate {
        &mut self.displacement
    }

    pub fn scale(&self) -> &Immediate {
        &self.scale
    }

    pub fn scale_mut(&mut self) -> &mut Immediate {
        &mut self.scale
    }

    pub fn lea(&self) -> Option<NodeHandle> {
        self.lea.clone()
    }

    pub fn set_lea(&mut self, lea: Option<&NodeHandle>) {
        self.lea = lea.cloned();
    }

    pub fn is_overlap_with(&self, other: &Self) -> bool {
        (self.address <= other.address
            && other.address < self.address.wrapping_add(u64::from(self.size())))
            || (other.address <= self.address
                && self.address < other.address.wrapping_add(u64::from(other.size())))
    }

    fn ordering_key(&self) -> u64 {
        let mut seed = 0u64;
        for value in [self.address, u64::from(self.size())] {
            seed ^= value
                .wrapping_add(0x9e37_79b9_7f4a_7c13)
                .wrapping_add(seed << 6)
                .wrapping_add(seed >> 2);
        }
        seed
    }

    pub fn is_less_than(&self, other: &Self) -> bool {
        self.ordering_key() < other.ordering_key()
    }
}

impl PartialEq for MemoryAccess {
    fn eq(&self, other: &Self) -> bool {
        self.address == other.address
            && self.size() == other.size()
            && self.base == other.base
            && self.index == other.index
            && self.scale == other.scale
            && self.displacement == other.displacement
            && self.segment == other.segment
            && self.pc_relative == other.pc_relative
    }
}

impl Eq for MemoryAccess {}

impl fmt::Display for MemoryAccess {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "[@0x{:x}]:{} bv[{}..{}]",
            self.address,
            self.bit_size(),
            self.bits.get_high(),
            self.bits.get_low()
        )
    }
}

/// Native OperandWrapper tag. Invalid tags cannot be publicly constructed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u32)]
pub enum OperandType {
    Immediate = 1,
    Memory = 2,
    Register = 3,
}

/// A tag and three independent payloads, including inactive payload ownership.
#[derive(Clone)]
pub struct OperandWrapper {
    kind: OperandType,
    immediate: Immediate,
    memory: MemoryAccess,
    register: Register,
}

impl OperandWrapper {
    pub fn from_immediate(value: &Immediate) -> Self {
        Self {
            kind: OperandType::Immediate,
            immediate: value.clone(),
            memory: MemoryAccess::default(),
            register: Register::default(),
        }
    }

    pub fn from_memory(value: &MemoryAccess) -> Self {
        Self {
            kind: OperandType::Memory,
            immediate: Immediate::default(),
            memory: value.clone(),
            register: Register::default(),
        }
    }

    pub fn from_register(value: &Register) -> Self {
        Self {
            kind: OperandType::Register,
            immediate: Immediate::default(),
            memory: MemoryAccess::default(),
            register: value.clone(),
        }
    }

    pub fn kind(&self) -> OperandType {
        self.kind
    }
    pub fn immediate(&self) -> &Immediate {
        &self.immediate
    }
    pub fn memory(&self) -> &MemoryAccess {
        &self.memory
    }
    pub fn register(&self) -> &Register {
        &self.register
    }
    pub fn immediate_mut(&mut self) -> &mut Immediate {
        &mut self.immediate
    }
    pub fn memory_mut(&mut self) -> &mut MemoryAccess {
        &mut self.memory
    }
    pub fn register_mut(&mut self) -> &mut Register {
        &mut self.register
    }
    pub fn set_immediate(&mut self, value: &Immediate) {
        self.immediate = value.clone();
    }
    pub fn set_memory(&mut self, value: &MemoryAccess) {
        self.memory = value.clone();
    }
    pub fn set_register(&mut self, value: &Register) {
        self.register = value.clone();
    }

    fn range(&self) -> &BitsVector {
        match self.kind {
            OperandType::Immediate => &self.immediate,
            OperandType::Memory => self.memory.range(),
            OperandType::Register => &self.register,
        }
    }

    pub fn size(&self) -> u32 {
        self.bit_size() / 8
    }
    pub fn bit_size(&self) -> u32 {
        self.range().get_vector_size()
    }
    pub fn high(&self) -> u32 {
        self.range().get_high()
    }
    pub fn low(&self) -> u32 {
        self.range().get_low()
    }

    pub fn is_less_than(&self, other: &Self) -> bool {
        if self.kind != other.kind {
            return self.kind < other.kind;
        }
        match self.kind {
            OperandType::Immediate => self.immediate.is_less_than(&other.immediate),
            OperandType::Memory => self.memory.is_less_than(&other.memory),
            OperandType::Register => self.register.is_less_than(&other.register),
        }
    }
}

impl PartialEq for OperandWrapper {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind
            && match self.kind {
                OperandType::Immediate => self.immediate == other.immediate,
                OperandType::Memory => self.memory == other.memory,
                OperandType::Register => self.register == other.register,
            }
    }
}
impl Eq for OperandWrapper {}

impl fmt::Display for OperandWrapper {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.kind {
            OperandType::Immediate => self.immediate.fmt(f),
            OperandType::Memory => self.memory.fmt(f),
            OperandType::Register => self.register.fmt(f),
        }
    }
}

/// Native first-key equivalence and coarse removal for an instruction effect.
pub trait EffectValue: Clone {
    fn effect_ordering_key(&self) -> u64;
    fn matches_removal(&self, other: &Self) -> bool;
}

impl EffectValue for MemoryAccess {
    fn effect_ordering_key(&self) -> u64 {
        self.ordering_key()
    }
    fn matches_removal(&self, other: &Self) -> bool {
        self.address == other.address
    }
}
impl EffectValue for Register {
    fn effect_ordering_key(&self) -> u64 {
        u64::from(self.get_id().0)
    }
    fn matches_removal(&self, other: &Self) -> bool {
        self.get_id() == other.get_id()
    }
}
impl EffectValue for Immediate {
    fn effect_ordering_key(&self) -> u64 {
        // Same wrapping hash as Immediate::<; equality is deliberately finer.
        let mut seed = 0u64;
        for value in [self.get_value(), u64::from(self.get_size())] {
            seed ^= value
                .wrapping_add(0x9e37_79b9_7f4a_7c13)
                .wrapping_add(seed << 6)
                .wrapping_add(seed >> 2);
        }
        seed
    }
    fn matches_removal(&self, other: &Self) -> bool {
        self.get_value() == other.get_value()
    }
}

/// Copied architecture value and a nullable strong shared AST owner.
#[derive(Clone)]
pub struct EffectEntry<T> {
    value: T,
    node: Option<NodeHandle>,
}
impl<T> EffectEntry<T> {
    pub fn value(&self) -> &T {
        &self.value
    }
    pub fn node(&self) -> Option<&NodeHandle> {
        self.node.as_ref()
    }
}

/// Members with an equivalent native first key. Member iteration is unordered.
/// ADR-029 excludes native raw-pointer tie order from equivalence.
#[derive(Clone)]
pub struct EffectGroup<T> {
    members: HashMap<Option<usize>, EffectEntry<T>>,
}
impl<T> EffectGroup<T> {
    pub fn members(&self) -> impl Iterator<Item = &EffectEntry<T>> {
        self.members.values()
    }
    pub fn len(&self) -> usize {
        self.members.len()
    }
    pub fn is_empty(&self) -> bool {
        self.members.is_empty()
    }
}

/// First-key ordered groups, deduplicated by first key and AST identity.
#[derive(Clone)]
pub struct EffectSet<T> {
    groups: BTreeMap<u64, EffectGroup<T>>,
}
impl<T> Default for EffectSet<T> {
    fn default() -> Self {
        Self {
            groups: BTreeMap::new(),
        }
    }
}
impl<T: EffectValue> EffectSet<T> {
    /// Return first-key order with equivalent-key members ordered by local AST address.
    /// Addresses are process-local; this reproduces the native comparator, not another process's sequence.
    pub fn entries_by_address(&self) -> Vec<&EffectEntry<T>> {
        let mut entries = self
            .groups
            .values()
            .flat_map(EffectGroup::members)
            .collect::<Vec<_>>();
        entries.sort_by_key(|entry| {
            (
                entry.value.effect_ordering_key(),
                entry.node.as_ref().map(NodeHandle::identity),
            )
        });
        entries
    }

    pub fn groups(&self) -> impl Iterator<Item = &EffectGroup<T>> {
        self.groups.values()
    }
    pub fn len(&self) -> usize {
        self.groups.values().map(EffectGroup::len).sum()
    }
    pub fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }
    pub fn clear(&mut self) {
        self.groups.clear();
    }

    /// Retain entries whose optional node satisfies `keep`, preserving key order and identity.
    pub fn retain_nodes(&mut self, mut keep: impl FnMut(Option<&NodeHandle>) -> bool) {
        self.groups.retain(|_, group| {
            group.members.retain(|_, entry| keep(entry.node.as_ref()));
            !group.is_empty()
        });
    }

    pub fn insert(&mut self, value: &T, node: Option<&NodeHandle>) {
        let group = self
            .groups
            .entry(value.effect_ordering_key())
            .or_insert_with(|| EffectGroup {
                members: HashMap::new(),
            });
        group
            .members
            .entry(node.map(NodeHandle::identity))
            .or_insert_with(|| EffectEntry {
                value: value.clone(),
                node: node.cloned(),
            });
    }

    /// Remove every matching address, register ID or immediate numeric value.
    pub fn remove(&mut self, value: &T) {
        self.groups.retain(|_, group| {
            group
                .members
                .retain(|_, entry| !entry.value.matches_removal(value));
            !group.is_empty()
        });
    }

    fn any(&self, predicate: impl Fn(&T) -> bool) -> bool {
        self.groups()
            .flat_map(EffectGroup::members)
            .any(|entry| predicate(entry.value()))
    }
}

/// Native instruction data/effects; no decoding or execution engine.
#[derive(Default)]
pub struct Instruction {
    address: u64,
    architecture: u32,
    thread_id: u32,
    instruction_type: u32,
    prefix: u32,
    condition: u32,
    size: u32,
    opcode: [u8; 16],
    disassembly: MetadataString,
    branch: bool,
    control_flow: bool,
    condition_taken: bool,
    tainted: bool,
    thumb: bool,
    write_back: bool,
    update_flag: bool,
    loads: EffectSet<MemoryAccess>,
    stores: EffectSet<MemoryAccess>,
    reads: EffectSet<Register>,
    writes: EffectSet<Register>,
    immediates: EffectSet<Immediate>,
    undefined: BTreeMap<RegisterId, Register>,
    operands: Vec<OperandWrapper>,
    expressions: Vec<ExpressionHandle>,
}

impl Clone for Instruction {
    /// Native copy leaves Thumb indeterminate. Safe copies initialize it false;
    /// native equivalence applies only after explicit initialization (ADR-029).
    fn clone(&self) -> Self {
        Self {
            address: self.address,
            architecture: self.architecture,
            thread_id: self.thread_id,
            instruction_type: self.instruction_type,
            prefix: self.prefix,
            condition: self.condition,
            size: self.size,
            opcode: self.opcode,
            disassembly: self.disassembly.clone(),
            branch: self.branch,
            control_flow: self.control_flow,
            condition_taken: self.condition_taken,
            tainted: self.tainted,
            thumb: false,
            write_back: self.write_back,
            update_flag: self.update_flag,
            loads: self.loads.clone(),
            stores: self.stores.clone(),
            reads: self.reads.clone(),
            writes: self.writes.clone(),
            immediates: self.immediates.clone(),
            undefined: self.undefined.clone(),
            operands: self.operands.clone(),
            expressions: self.expressions.clone(),
        }
    }

    fn clone_from(&mut self, source: &Self) {
        self.assign_from(source);
    }
}

impl Instruction {
    /// Borrow the exact native disassembly bytes, including invalid UTF-8.
    pub fn disassembly_bytes(&self) -> &[u8] {
        self.disassembly.as_bytes()
    }
    /// Replace native disassembly with arbitrary length-aware bytes.
    pub fn set_disassembly_bytes(&mut self, bytes: Vec<u8>) {
        self.disassembly = MetadataString::from_bytes(bytes);
    }
    /// Render the native instruction stream with exact disassembly bytes.
    pub fn render_bytes(&self) -> Vec<u8> {
        let mut bytes = format!("0x{:x}: ", self.address).into_bytes();
        bytes.extend_from_slice(if self.disassembly.is_empty() {
            b"<not disassembled>"
        } else {
            self.disassembly.as_bytes()
        });
        bytes
    }

    pub fn new(opcode: &[u8]) -> Result<Self, String> {
        Self::at(0, opcode)
    }
    pub fn at(address: u64, opcode: &[u8]) -> Result<Self, String> {
        let mut value = Self {
            address,
            ..Self::default()
        };
        value.set_opcode(opcode)?;
        Ok(value)
    }
    pub fn address(&self) -> u64 {
        self.address
    }
    pub fn set_address(&mut self, value: u64) {
        self.address = value;
    }
    pub fn next_address(&self) -> u64 {
        self.address.wrapping_add(u64::from(self.size))
    }
    pub fn architecture(&self) -> u32 {
        self.architecture
    }
    /// Native architecture enum value, within 0..=6 in the defined contract.
    pub fn set_architecture(&mut self, value: u32) {
        self.architecture = value;
    }
    pub fn thread_id(&self) -> u32 {
        self.thread_id
    }
    pub fn set_thread_id(&mut self, value: u32) {
        self.thread_id = value;
    }
    pub fn instruction_type(&self) -> u32 {
        self.instruction_type
    }
    pub fn set_instruction_type(&mut self, value: u32) {
        self.instruction_type = value;
    }
    pub fn prefix(&self) -> u32 {
        self.prefix
    }
    /// Native prefix enum metadata (0..=4), independent of architecture.
    pub fn set_prefix(&mut self, value: u32) {
        self.prefix = value;
    }
    pub fn condition(&self) -> u32 {
        self.condition
    }
    /// Native ARM condition enum metadata (0..=15).
    pub fn set_condition(&mut self, value: u32) {
        self.condition = value;
    }
    pub fn size(&self) -> u32 {
        self.size
    }
    pub fn set_size(&mut self, value: u32) {
        self.size = value;
    }
    /// Bounded physical storage, independent of full-u32 size metadata.
    pub fn opcode_buffer(&self) -> &[u8; 16] {
        &self.opcode
    }
    pub fn set_opcode(&mut self, value: &[u8]) -> Result<(), String> {
        if value.len() > self.opcode.len() {
            return Err("Instruction::setOpcode(): Invalid size (too big).".into());
        }
        self.opcode[..value.len()].copy_from_slice(value);
        self.size = value.len() as u32;
        Ok(())
    }
    /// Borrow a text view, replacing invalid UTF-8; use disassembly_bytes for lossless access.
    pub fn disassembly(&self) -> &str {
        self.disassembly.as_text()
    }
    pub fn set_disassembly(&mut self, value: String) {
        self.disassembly = value.into();
    }
    pub fn is_branch(&self) -> bool {
        self.branch
    }
    pub fn set_branch(&mut self, value: bool) {
        self.branch = value;
    }
    pub fn is_control_flow(&self) -> bool {
        self.control_flow
    }
    pub fn set_control_flow(&mut self, value: bool) {
        self.control_flow = value;
    }
    pub fn is_condition_taken(&self) -> bool {
        self.condition_taken
    }
    pub fn set_condition_taken(&mut self, value: bool) {
        self.condition_taken = value;
    }
    pub fn is_tainted(&self) -> bool {
        self.tainted
    }
    pub fn set_taint(&mut self, value: bool) {
        self.tainted = value;
    }
    pub fn is_thumb(&self) -> bool {
        self.thumb
    }
    pub fn set_thumb(&mut self, value: bool) {
        self.thumb = value;
    }
    pub fn is_write_back(&self) -> bool {
        self.write_back
    }
    pub fn set_write_back(&mut self, value: bool) {
        self.write_back = value;
    }
    pub fn is_update_flag(&self) -> bool {
        self.update_flag
    }
    pub fn set_update_flag(&mut self, value: bool) {
        self.update_flag = value;
    }
    pub fn is_prefixed(&self) -> bool {
        self.prefix != 0
    }
    pub fn is_memory_read(&self) -> bool {
        !self.loads.is_empty()
    }
    pub fn is_memory_write(&self) -> bool {
        !self.stores.is_empty()
    }
    pub fn loads(&self) -> &EffectSet<MemoryAccess> {
        &self.loads
    }
    pub fn loads_mut(&mut self) -> &mut EffectSet<MemoryAccess> {
        &mut self.loads
    }
    pub fn stores(&self) -> &EffectSet<MemoryAccess> {
        &self.stores
    }
    pub fn stores_mut(&mut self) -> &mut EffectSet<MemoryAccess> {
        &mut self.stores
    }
    pub fn reads(&self) -> &EffectSet<Register> {
        &self.reads
    }
    pub fn reads_mut(&mut self) -> &mut EffectSet<Register> {
        &mut self.reads
    }
    pub fn writes(&self) -> &EffectSet<Register> {
        &self.writes
    }
    pub fn writes_mut(&mut self) -> &mut EffectSet<Register> {
        &mut self.writes
    }
    pub fn immediates(&self) -> &EffectSet<Immediate> {
        &self.immediates
    }
    pub fn immediates_mut(&mut self) -> &mut EffectSet<Immediate> {
        &mut self.immediates
    }
    pub fn undefined_registers(&self) -> impl Iterator<Item = &Register> {
        self.undefined.values()
    }
    pub fn set_undefined_register(&mut self, value: &Register) {
        self.undefined
            .entry(value.get_id())
            .or_insert_with(|| value.clone());
    }
    pub fn remove_undefined_register(&mut self, value: &Register) {
        self.undefined.remove(&value.get_id());
    }
    pub fn clear_undefined_registers(&mut self) {
        self.undefined.clear();
    }
    pub fn operands(&self) -> &[OperandWrapper] {
        &self.operands
    }
    pub fn operands_mut(&mut self) -> &mut Vec<OperandWrapper> {
        &mut self.operands
    }
    pub fn expressions(&self) -> &[ExpressionHandle] {
        &self.expressions
    }
    /// Direct vector edits, like native public vector edits, do not write back metadata.
    pub fn expressions_mut(&mut self) -> &mut Vec<ExpressionHandle> {
        &mut self.expressions
    }

    pub fn add_symbolic_expression(
        &mut self,
        expression: Option<&ExpressionHandle>,
    ) -> Result<(), String> {
        let expression = expression.ok_or_else(|| {
            "Instruction::addSymbolicExpression(): Cannot add a null expression.".to_owned()
        })?;
        expression.set_disassembly_bytes(self.render_bytes());
        expression.set_address(self.address);
        self.expressions.push(expression.clone());
        Ok(())
    }
    pub fn recompute_taint(&mut self) {
        self.tainted |= self.expressions.iter().any(ExpressionHandle::is_tainted);
    }
    pub fn is_symbolized(&self) -> bool {
        self.expressions.iter().any(ExpressionHandle::is_symbolized)
    }
    pub fn is_read_from(&self, operand: &OperandWrapper) -> bool {
        match operand.kind {
            OperandType::Immediate => self.immediates.any(|value| value == operand.immediate()),
            OperandType::Memory => self
                .loads
                .any(|value| value.is_overlap_with(operand.memory())),
            OperandType::Register => self
                .reads
                .any(|value| value.is_overlap_with(operand.register())),
        }
    }
    pub fn is_write_to(&self, operand: &OperandWrapper) -> bool {
        match operand.kind {
            OperandType::Immediate => false,
            OperandType::Memory => self
                .stores
                .any(|value| value.is_overlap_with(operand.memory())),
            OperandType::Register => self
                .writes
                .any(|value| value.is_overlap_with(operand.register())),
        }
    }
    /// Assignment preserves the destination's Thumb flag, as native copy does.
    pub fn assign_from(&mut self, source: &Self) {
        let thumb = self.thumb;
        *self = source.clone();
        self.thumb = thumb;
    }
    /// Retains architecture, Thumb and undefined registers.
    pub fn clear(&mut self) {
        let undefined = std::mem::take(&mut self.undefined);
        *self = Self {
            architecture: self.architecture,
            thumb: self.thumb,
            undefined,
            ..Self::default()
        };
    }
}

impl fmt::Display for Instruction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "0x{:x}: {}",
            self.address,
            if self.disassembly.is_empty() {
                "<not disassembled>"
            } else {
                self.disassembly.as_text()
            }
        )
    }
}

/// Instruction value container with shared AST/expression handles (ADR-103).
#[derive(Default)]
pub struct BasicBlock {
    instructions: Vec<Instruction>,
}

impl Clone for BasicBlock {
    /// Copy values with ADR-029's safe false Thumb policy, retaining shared graph handles.
    fn clone(&self) -> Self {
        Self::from_instructions(&self.instructions)
    }

    fn clone_from(&mut self, source: &Self) {
        self.assign_from(source);
    }
}

impl BasicBlock {
    /// Render all instructions as native bytes separated by LF, without a trailing LF.
    pub fn render_bytes(&self) -> Vec<u8> {
        let mut output = Vec::new();
        for (index, instruction) in self.instructions.iter().enumerate() {
            if index != 0 {
                output.push(b'\n');
            }
            output.extend(instruction.render_bytes());
        }
        output
    }

    /// Return an empty block.
    pub fn new() -> Self {
        Self::default()
    }

    /// Copy `instructions` without changing supplied addresses; new copies have Thumb false.
    pub fn from_instructions(instructions: &[Instruction]) -> Self {
        Self {
            instructions: instructions.to_vec(),
        }
    }

    /// Copy `source`, preserving initialized destination Thumb in overlapping slots.
    pub fn assign_from(&mut self, source: &Self) {
        let overlap = self.instructions.len().min(source.instructions.len());
        for (destination, instruction) in self.instructions.iter_mut().zip(&source.instructions) {
            destination.assign_from(instruction);
        }
        self.instructions.truncate(source.instructions.len());
        self.instructions
            .extend_from_slice(&source.instructions[overlap..]);
    }

    /// Append a copy of `instruction`, using the preceding next address when nonempty.
    pub fn add(&mut self, instruction: &Instruction) {
        let mut copy = instruction.clone();
        if let Some(previous) = self.instructions.last() {
            copy.set_address(previous.next_address());
        }
        self.instructions.push(copy);
    }

    /// Erase `position` without rebasing addresses; return false if out of range.
    pub fn remove(&mut self, position: u32) -> bool {
        let Ok(position) = usize::try_from(position) else {
            return false;
        };
        if position >= self.instructions.len() {
            return false;
        }
        // Native erase assigns into existing slots; moving values would also move Thumb.
        for index in position..self.instructions.len() - 1 {
            let (before, after) = self.instructions.split_at_mut(index + 1);
            before[index].assign_from(&after[0]);
        }
        self.instructions.pop();
        true
    }

    /// Assign `instruction` into an existing slot, retaining its initialized Thumb flag.
    pub fn replace_instruction(&mut self, position: usize, instruction: &Instruction) -> bool {
        let Some(destination) = self.instructions.get_mut(position) else {
            return false;
        };
        destination.assign_from(instruction);
        true
    }

    /// Insert a copied value without rebasing addresses; retain Thumb in existing destination slots.
    /// New slots use the safe false-Thumb copy policy, including when storage grows.
    pub fn insert_instruction(&mut self, position: usize, instruction: &Instruction) -> bool {
        let length = self.instructions.len();
        if position > length {
            return false;
        }
        if position == length {
            self.instructions.push(instruction.clone());
            return true;
        }
        self.instructions
            .push(self.instructions[length - 1].clone());
        for index in (position + 1..length).rev() {
            let (before, after) = self.instructions.split_at_mut(index);
            after[0].assign_from(&before[index - 1]);
        }
        self.instructions[position].assign_from(instruction);
        true
    }

    /// Erase a valid half-open range using native destination-slot assignment semantics.
    /// Invalid ranges return false; an empty valid range leaves all values unchanged.
    pub fn erase_instructions(&mut self, range: std::ops::Range<usize>) -> bool {
        let length = self.instructions.len();
        if range.start > range.end || range.end > length {
            return false;
        }
        let count = range.end - range.start;
        if count == 0 {
            return true;
        }
        for index in range.start..length - count {
            let (before, after) = self.instructions.split_at_mut(index + count);
            before[index].assign_from(&after[0]);
        }
        self.instructions.truncate(length - count);
        true
    }

    /// Resize without rebasing; new instructions use the native default constructor's initialized values.
    pub fn resize_instructions(&mut self, length: usize) {
        self.instructions.resize_with(length, Instruction::default);
    }

    /// Return the stored instructions in block order.
    pub fn instructions(&self) -> &[Instruction] {
        &self.instructions
    }

    /// Borrow live storage; external Vec edits use Rust move and allocation semantics.
    /// C++ slot-Thumb preservation applies to this type's own methods, not raw Vec edits.
    pub fn instructions_mut(&mut self) -> &mut Vec<Instruction> {
        &mut self.instructions
    }

    /// Return the number of instructions, including zero-sized metadata entries.
    pub fn size(&self) -> usize {
        self.instructions.len()
    }

    /// Return the first instruction's address, or the native empty-block diagnostic.
    pub fn first_address(&self) -> Result<u64, String> {
        self.instructions
            .first()
            .map(Instruction::address)
            .ok_or_else(|| "BasicBlock::getFirstAddress(): No instruction in the block.".into())
    }

    /// Return the last instruction's start address, or the native empty-block diagnostic.
    pub fn last_address(&self) -> Result<u64, String> {
        self.instructions
            .last()
            .map(Instruction::address)
            .ok_or_else(|| "BasicBlock::getLastAddress(): No instruction in the block.".into())
    }
}

impl fmt::Display for BasicBlock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, instruction) in self.instructions.iter().enumerate() {
            if index != 0 {
                writeln!(f)?;
            }
            write!(f, "{instruction}")?;
        }
        Ok(())
    }
}

/// Materialize the complete register snapshot used by MemoryAccess origins.
pub fn register_value(
    id: u32,
    parent: u32,
    name: String,
    high: u32,
    low: u32,
    mutable: bool,
) -> Result<Register, String> {
    Register::new(RegisterId(id), name, RegisterId(parent), high, low, mutable)
}

/// Expression metadata owns value copies of these shared architecture values.
pub fn immediate_value(value: u64, size: u32) -> Result<Immediate, String> {
    Immediate::new(value, size)
}

/// Symbolic expression metadata and its actual root graph handle.
pub struct SymbolicExpression {
    root: Option<NodeHandle>,
    id: u64,
    kind: u32,
    comment: MetadataString,
    address: u64,
    disassembly: MetadataString,
    tainted: bool,
    origin_memory: MemoryAccess,
    origin_register: Register,
}

impl SymbolicExpression {
    /// Borrow the exact native comment bytes, including invalid UTF-8.
    pub fn comment_bytes(&self) -> &[u8] {
        self.comment.as_bytes()
    }
    /// Replace native comment with arbitrary length-aware bytes.
    pub fn set_comment_bytes(&mut self, bytes: Vec<u8>) {
        self.comment = MetadataString::from_bytes(bytes);
    }
    /// Borrow the exact native disassembly bytes, including invalid UTF-8.
    pub fn disassembly_bytes(&self) -> &[u8] {
        self.disassembly.as_bytes()
    }
    /// Replace native disassembly with arbitrary length-aware bytes.
    pub fn set_disassembly_bytes(&mut self, bytes: Vec<u8>) {
        self.disassembly = MetadataString::from_bytes(bytes);
    }

    #[expect(
        clippy::new_ret_no_self,
        reason = "the public constructor returns the Rc-backed shared handle used by reference nodes"
    )]
    pub fn new(root: Option<NodeHandle>, id: u64, kind: u32, comment: String) -> ExpressionHandle {
        Self::new_bytes(root, id, kind, comment.into_bytes())
    }

    /// Construct a shared expression with an arbitrary-byte native comment.
    pub fn new_bytes(
        root: Option<NodeHandle>,
        id: u64,
        kind: u32,
        comment: Vec<u8>,
    ) -> ExpressionHandle {
        ExpressionHandle(Some(Rc::new(RefCell::new(Self {
            root,
            id,
            kind,
            comment: MetadataString::from_bytes(comment),
            address: u64::MAX,
            disassembly: MetadataString::default(),
            tainted: false,
            origin_memory: MemoryAccess::default(),
            origin_register: Register::default(),
        }))))
    }

    pub fn copy_construct(source: &ExpressionHandle) -> ExpressionHandle {
        let source = source.rc().borrow();
        ExpressionHandle(Some(Rc::new(RefCell::new(Self {
            root: source.root.clone(),
            id: source.id,
            kind: source.kind,
            comment: source.comment.clone(),
            address: source.address,
            disassembly: MetadataString::default(),
            tainted: source.tainted,
            origin_memory: source.origin_memory.clone(),
            origin_register: source.origin_register.clone(),
        }))))
    }

    pub fn copy_assign_from(&mut self, source: &Self) {
        self.root = source.root.clone();
        self.id = source.id;
        self.kind = source.kind;
        self.comment.clone_from(&source.comment);
        self.address = source.address;
        self.tainted = source.tainted;
        self.origin_memory.clone_from(&source.origin_memory);
        self.origin_register.clone_from(&source.origin_register);
        // Native assignment deliberately leaves the destination disassembly intact.
    }

    pub fn root(&self) -> Result<NodeHandle, String> {
        self.root
            .clone()
            .ok_or_else(|| "SymbolicExpression::getAst(): No AST defined.".into())
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn kind(&self) -> u32 {
        self.kind
    }

    /// Borrow a text view, replacing invalid UTF-8; use comment_bytes for lossless access.
    pub fn comment(&self) -> &str {
        self.comment.as_text()
    }

    pub fn address(&self) -> u64 {
        self.address
    }

    /// Borrow a text view, replacing invalid UTF-8; use disassembly_bytes for lossless access.
    pub fn disassembly(&self) -> &str {
        self.disassembly.as_text()
    }

    pub fn is_tainted(&self) -> bool {
        self.tainted
    }

    pub fn is_symbolized(&self) -> bool {
        self.root.as_ref().is_some_and(NodeHandle::is_symbolized)
    }

    pub fn is_memory(&self) -> bool {
        self.kind == 0
    }

    pub fn is_register(&self) -> bool {
        self.kind == 1
    }

    pub fn origin_memory(&self) -> &MemoryAccess {
        &self.origin_memory
    }

    pub fn origin_register(&self) -> &Register {
        &self.origin_register
    }

    pub fn set_root(expression: &ExpressionHandle, new_root: &NodeHandle) -> Result<(), String> {
        let needs_init = {
            let mut expression = expression.rc().borrow_mut();
            let old_root = expression.root.clone();
            if old_root.as_ref().is_some_and(|old| old.ptr_eq(new_root)) {
                return Ok(());
            }
            if let Some(old) = &old_root {
                for parent in old.live_parents() {
                    new_root.set_parent(&parent);
                }
            }
            let needs_init = old_root
                .as_ref()
                .is_none_or(|old| !old.can_replace_without_update(new_root));
            expression.root = Some(new_root.clone());
            needs_init
        };
        if needs_init {
            new_root.init_parents()?;
        }
        Ok(())
    }

    pub fn set_comment(&mut self, comment: String) {
        self.comment = comment.into();
    }

    pub fn set_address(&mut self, address: u64) {
        self.address = address;
    }

    pub fn set_type(&mut self, kind: u32) {
        self.kind = kind;
    }

    pub fn set_tainted(&mut self, tainted: bool) {
        self.tainted = tainted;
    }

    pub fn set_origin_memory(&mut self, memory: &MemoryAccess) {
        self.origin_memory.clone_from(memory);
    }

    pub fn set_origin_register(&mut self, register: &Register) {
        self.origin_register.clone_from(register);
    }

    pub fn set_disassembly(&mut self, disassembly: String) {
        self.disassembly = disassembly.into();
    }

    pub fn formatted_id(&self) -> Result<String, String> {
        let root = self
            .root
            .clone()
            .ok_or_else(|| "SymbolicExpression::getFormattedId(): No AST defined.".to_string())?;
        match root.context().borrow().representation() {
            0 => Ok(format!("ref!{}", self.id)),
            1 => Ok(format!("ref_{}", self.id)),
            2 if self.is_memory() => Ok(format!(
                "@[0x{:x}:{}]",
                self.origin_memory.address(),
                self.origin_memory.bit_size()
            )),
            2 if self.is_register() => {
                Ok(format!("{}_{}", self.origin_register.get_name(), self.id))
            }
            2 => Ok(format!("tmp_{}", self.id)),
            _ => {
                Err("SymbolicExpression::getFormattedId(): Invalid AST representation mode.".into())
            }
        }
    }

    pub fn formatted_comment(&self) -> Result<String, String> {
        metadata_utf8(self.formatted_comment_bytes()?)
    }

    /// Format native comment bytes using the root's representation, or its native error.
    pub fn formatted_comment_bytes(&self) -> Result<Vec<u8>, String> {
        let root = self.root.clone().ok_or_else(|| {
            "SymbolicExpression::getFormattedComment(): No AST defined.".to_string()
        })?;
        if self.comment.is_empty() {
            return Ok(Vec::new());
        }
        match root.context().borrow().representation() {
            0..=2 => {
                let mut bytes = if root.context().borrow().representation() == 1 {
                    b"# ".to_vec()
                } else {
                    b"; ".to_vec()
                };
                bytes.extend_from_slice(self.comment.as_bytes());
                Ok(bytes)
            }
            _ => Err(
                "SymbolicExpression::getFormattedComment(): Invalid AST representation mode."
                    .into(),
            ),
        }
    }

    pub fn formatted_expression(&self) -> Result<String, String> {
        metadata_utf8(self.formatted_expression_bytes()?)
    }

    /// Format the complete native expression stream as exact bytes, or its native error.
    pub fn formatted_expression_bytes(&self) -> Result<Vec<u8>, String> {
        let root = self.root.clone().ok_or_else(|| {
            "SymbolicExpression::getFormattedExpression(): No AST defined.".to_string()
        })?;
        let representation = root.context().borrow().representation();
        let mut output = ByteOutput::default();
        match representation {
            0 if root.is_array() && root.node_type() == NodeType::Array => {
                output.push_str(&format!(
                    "(declare-fun {} () (Array (_ BitVec {}) (_ BitVec 8)))",
                    self.formatted_id()?,
                    root.index_size()?
                ));
            }
            0 => {
                let sort = if root.is_array() {
                    format!("(Array (_ BitVec {}) (_ BitVec 8))", root.index_size()?)
                } else {
                    format!("(_ BitVec {})", root.bitvector_size())
                };
                output.push_str(&format!("(define-fun {} () {sort} ", self.formatted_id()?));
                output.push_bytes(&print_node_bytes(&root)?);
                output.push(')');
            }
            1 | 2 => {
                output.push_str(&format!("{} = ", self.formatted_id()?));
                output.push_bytes(&print_node_bytes(&root)?);
            }
            _ => return Err(
                "SymbolicExpression::getFormattedExpression(): Invalid AST representation mode."
                    .into(),
            ),
        }
        if self.comment.is_empty() {
            Ok(output.0)
        } else {
            {
                output.push(' ');
                output.push_bytes(&self.formatted_comment_bytes()?);
                Ok(output.0)
            }
        }
    }
}

const PYTHON_EXPORT_HELPERS: &str = r#"def select(mem, index):
    return mem[index]

def store(mem, index, value):
    mem[index] = value
    return mem

def sx(bits, value):
    sign_bit = 1 << (bits - 1)
    return (value & (sign_bit - 1)) - (value & sign_bit)

def rol(value, rot, bits):
    return ((value << rot) | (value >> (bits - rot))) & ((0b1 << bits) - 1)

def ror(value, rot, bits):
    return ((value >> rot) | (value << (bits - rot))) & ((0b1 << bits) - 1)

def forall(variables, expr):
    return True

def bswap(value, size):
    v = value & 0xff
    for index in range(8, size, 8):
        v <<= 8
        v |= (value >> index) & 0xff
    return v

"#;

const SMT_EXPORT_HELPERS: &str = r#"(define-fun bswap8 ((value (_ BitVec 8))) (_ BitVec 8)
    value
)

(define-fun bswap16 ((value (_ BitVec 16))) (_ BitVec 16)
  (bvor
    (bvshl
      (bvand value (_ bv255 16))
      (_ bv8 16)
    )
    (bvand (bvlshr value (_ bv8 16)) (_ bv255 16))
  )
)

(define-fun bswap32 ((value (_ BitVec 32))) (_ BitVec 32)
  (bvor
    (bvshl
      (bvor
        (bvshl
          (bvor
            (bvshl
              (bvand value (_ bv255 32))
              (_ bv8 32)
            )
            (bvand (bvlshr value (_ bv8 32)) (_ bv255 32))
          )
          (_ bv8 32)
        )
        (bvand (bvlshr value (_ bv16 32)) (_ bv255 32))
      )
      (_ bv8 32)
    )
    (bvand (bvlshr value (_ bv24 32)) (_ bv255 32))
  )
)

(define-fun bswap64 ((value (_ BitVec 64))) (_ BitVec 64)
  (bvor
    (bvshl
      (bvor
        (bvshl
          (bvor
            (bvshl
              (bvor
                (bvshl
                  (bvor
                    (bvshl
                      (bvor
                        (bvshl
                          (bvor
                            (bvshl
                              (bvand value (_ bv255 64))
                              (_ bv8 64)
                            )
                            (bvand (bvlshr value (_ bv8 64)) (_ bv255 64))
                          )
                          (_ bv8 64)
                        )
                        (bvand (bvlshr value (_ bv16 64)) (_ bv255 64))
                      )
                      (_ bv8 64)
                    )
                    (bvand (bvlshr value (_ bv24 64)) (_ bv255 64))
                  )
                  (_ bv8 64)
                )
                (bvand (bvlshr value (_ bv32 64)) (_ bv255 64))
              )
              (_ bv8 64)
            )
            (bvand (bvlshr value (_ bv40 64)) (_ bv255 64))
          )
          (_ bv8 64)
        )
        (bvand (bvlshr value (_ bv48 64)) (_ bv255 64))
      )
      (_ bv8 64)
    )
    (bvand (bvlshr value (_ bv56 64)) (_ bv255 64))
  )
)

"#;

/// Export `expression` and its SSA dependencies as native Python source.
/// `context` owns declarations and representation; `instruction_comments` appends disassembly.
/// Return exact text or the native error, retaining the target representation on failure.
pub fn lift_to_python(
    context: &ContextHandle,
    expression: Option<&ExpressionHandle>,
    instruction_comments: bool,
) -> Result<String, String> {
    metadata_utf8(lift_to_python_bytes(
        context,
        expression,
        instruction_comments,
    )?)
}

/// Export `expression` and its SSA dependencies as native SMT-LIB text.
/// `assertions` emits root conjuncts and solver commands; comments optionally append disassembly.
/// This formats a query without invoking a solver. Errors retain the SMT representation.
pub fn lift_to_smt(
    context: &ContextHandle,
    expression: Option<&ExpressionHandle>,
    assertions: bool,
    instruction_comments: bool,
) -> Result<String, String> {
    metadata_utf8(lift_to_smt_bytes(
        context,
        expression,
        assertions,
        instruction_comments,
    )?)
}

/// Export Python source as exact native bytes; metadata is never decoded or escaped.
pub fn lift_to_python_bytes(
    context: &ContextHandle,
    expression: Option<&ExpressionHandle>,
    instruction_comments: bool,
) -> Result<Vec<u8>, String> {
    lift_symbolic_expression(context, expression, true, false, instruction_comments)
}

/// Export SMT-LIB as exact native bytes; errors retain the native representation state.
pub fn lift_to_smt_bytes(
    context: &ContextHandle,
    expression: Option<&ExpressionHandle>,
    assertions: bool,
    instruction_comments: bool,
) -> Result<Vec<u8>, String> {
    lift_symbolic_expression(context, expression, false, assertions, instruction_comments)
}

fn lift_symbolic_expression(
    context: &ContextHandle,
    expression: Option<&ExpressionHandle>,
    python: bool,
    assertions: bool,
    instruction_comments: bool,
) -> Result<Vec<u8>, String> {
    let saved = context.borrow().representation();
    context.borrow_mut().set_representation(u32::from(python))?;
    let slice = SymbolicRegistry::slice_expressions(expression)?;
    // slice_expressions checks null before we access the requested root.
    let expression = expression
        .ok_or_else(|| "SymbolicEngine::sliceExpressions(): expr cannot be null.".to_owned())?;
    let root = expression.root()?;
    let mut variables = BTreeMap::new();
    for node in search(&root, Some(NodeType::Variable))? {
        if let NodeKind::Variable(variable) = &node.rc().borrow().kind {
            variables.insert(variable.borrow().get_id(), variable.clone());
        }
    }
    let mut output = ByteOutput::from(if python {
        PYTHON_EXPORT_HELPERS
    } else {
        SMT_EXPORT_HELPERS
    });
    if python {
        for array in search(&root, Some(NodeType::Array))? {
            output.push_bytes(&print_node_bytes(&AstContext::declare(context, &array)?)?);
            output.push('\n');
        }
    }
    for variable in variables.into_values() {
        let node = AstContext::variable(context, variable)?;
        output.push_bytes(&print_node_bytes(&AstContext::declare(context, &node)?)?);
        output.push('\n');
    }
    let mut expressions: Vec<_> = slice.into_iter().collect();
    expressions.sort_by_key(|(id, _)| *id);
    if assertions {
        // Native removes the greatest ID, even when a mutated root references a newer expression.
        expressions.pop();
    }
    for (_, expression) in expressions {
        output.push_bytes(&expression.formatted_expression_bytes()?);
        let disassembly = expression.disassembly_bytes();
        if instruction_comments && !disassembly.is_empty() {
            output.push_str(if !expression.comment().is_empty() {
                " - "
            } else if python {
                " # "
            } else {
                " ; "
            });
            output.push_bytes(&disassembly);
        }
        output.push('\n');
    }
    if assertions {
        let mut pending = vec![root];
        let mut conjuncts = Vec::new();
        while let Some(node) = pending.pop() {
            if node.node_type() == NodeType::Land {
                pending.extend(node.children().into_iter().flatten());
            } else {
                conjuncts.push(node);
            }
        }
        // Flatten direct LAND children only, retaining duplicates and the native leaf order.
        for node in conjuncts.into_iter().rev() {
            output.push_bytes(&print_node_bytes(&AstContext::assert_(context, &node)?)?);
            output.push('\n');
        }
        output.push_str("(check-sat)\n(get-model)\n");
    }
    // The native lifters restore only after successful output; error paths deliberately skip this.
    context.borrow_mut().set_representation(saved)?;
    Ok(output.0)
}

#[cfg(test)]
mod symbolic_export_tests {
    use super::*;

    #[test]
    fn forward_reference_assertion_removes_greatest_id_and_keeps_requested_root() {
        let ctx = Rc::new(RefCell::new(AstContext::new(AstContext::default_modes())));
        let n = AstContext::bitvector(&ctx, 1u32.into(), 8).unwrap();
        let p = AstContext::equal(&ctx, &n, &n).unwrap();
        let early = SymbolicExpression::new(Some(p.clone()), 2, 2, "early".into());
        let late = SymbolicExpression::new(Some(p), 9, 2, "late".into());
        let reference = AstContext::reference(&ctx, late).unwrap();
        early.set_root(&reference).unwrap();
        let smt = lift_to_smt(&ctx, Some(&early), true, false).unwrap();
        assert!(smt.contains("(define-fun ref!2"));
        assert!(!smt.contains("(define-fun ref!9"));
        assert!(smt.ends_with("(assert ref!9)\n(check-sat)\n(get-model)\n"));
    }

    #[test]
    fn native_metadata_is_length_aware_and_original_comment_survives_flag() {
        let ctx = Rc::new(RefCell::new(AstContext::new(AstContext::default_modes())));
        let n = AstContext::bitvector(&ctx, 42u32.into(), 8).unwrap();
        let expression = SymbolicExpression::new(Some(n), 0, 2, "註解\0tail".into());
        expression.set_disassembly("0x4000: mov x0, #42\0尾端".into());
        assert!(
            lift_to_python(&ctx, Some(&expression), true)
                .unwrap()
                .ends_with("ref_0 = 0x2a # 註解\0tail - 0x4000: mov x0, #42\0尾端\n")
        );
        assert!(
            lift_to_smt(&ctx, Some(&expression), false, false)
                .unwrap()
                .ends_with("(define-fun ref!0 () (_ BitVec 8) (_ bv42 8)) ; 註解\0tail\n")
        );
    }

    #[test]
    fn deep_reference_slice_exports_iteratively_on_a_small_stack() {
        std::thread::Builder::new()
            .stack_size(256 * 1024)
            .spawn(|| {
                let ctx = Rc::new(RefCell::new(AstContext::new(AstContext::default_modes())));
                let root = AstContext::bitvector(&ctx, 7u32.into(), 8).unwrap();
                let mut expression = SymbolicExpression::new(Some(root), 0, 2, String::new());
                for id in 1..20_001 {
                    let reference = AstContext::reference(&ctx, expression).unwrap();
                    expression = SymbolicExpression::new(Some(reference), id, 2, String::new());
                }
                let python = lift_to_python(&ctx, Some(&expression), false).unwrap();
                assert_eq!(python.matches("ref_").count(), 40_001);
                let smt = lift_to_smt(&ctx, Some(&expression), false, false).unwrap();
                assert_eq!(smt.matches("define-fun ref!").count(), 20_001);
            })
            .unwrap()
            .join()
            .unwrap();
    }
}

#[derive(Default)]
struct ByteOutput(Vec<u8>);
impl ByteOutput {
    fn push_str(&mut self, text: &str) {
        self.0.extend_from_slice(text.as_bytes());
    }
    fn push_bytes(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
    fn push(&mut self, character: char) {
        self.push_str(character.encode_utf8(&mut [0; 4]));
    }
}
impl From<&str> for ByteOutput {
    fn from(text: &str) -> Self {
        Self(text.as_bytes().to_vec())
    }
}
impl fmt::Write for ByteOutput {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.push_str(text);
        Ok(())
    }
}

fn metadata_utf8(bytes: Vec<u8>) -> Result<String, String> {
    String::from_utf8(bytes)
        .map_err(|error| format!("Metadata is not valid UTF-8; use the bytes API: {error}"))
}

enum PrintPart {
    Text(String),
    Bytes(Vec<u8>),
    Node(NodeHandle),
}

/// Render this finite grammar without using the host call stack.
pub fn print_node(root: &NodeHandle) -> Result<String, String> {
    metadata_utf8(print_node_bytes(root)?)
}

/// Render a finite AST as exact native bytes, including arbitrary metadata.
pub fn print_node_bytes(root: &NodeHandle) -> Result<Vec<u8>, String> {
    let mut pending = vec![PrintPart::Node(root.clone())];
    let mut output = ByteOutput::default();
    while let Some(part) = pending.pop() {
        let node = match part {
            PrintPart::Text(text) => {
                output.push_str(&text);
                continue;
            }
            PrintPart::Bytes(bytes) => {
                output.push_bytes(&bytes);
                continue;
            }
            PrintPart::Node(node) => node,
        };
        // Native streaming dispatches each child through that child's context.
        let representation = node.context().borrow().representation();
        let (kind, children) = {
            let node = node.rc().borrow();
            (node.kind.clone(), node.children.clone())
        };
        match kind {
            NodeKind::String(value) => output.push_bytes(value.as_bytes()),
            NodeKind::Array { .. } => output.push_str("Memory"),
            NodeKind::Select | NodeKind::Store { .. } => {
                schedule_array(&mut pending, &kind, &children, representation)?;
            }
            NodeKind::Assert
            | NodeKind::Compound
            | NodeKind::Declare
            | NodeKind::Forall
            | NodeKind::Let => {
                schedule_statement(&mut pending, &kind, &children, representation)?;
            }
            NodeKind::Comparison(_)
            | NodeKind::Iff
            | NodeKind::Ite
            | NodeKind::Logical(_)
            | NodeKind::Lnot => {
                schedule_predicate(&mut pending, &kind, &children, representation)?;
            }
            NodeKind::Bswap
            | NodeKind::Rol
            | NodeKind::Ror
            | NodeKind::Concat
            | NodeKind::Extract
            | NodeKind::Sx
            | NodeKind::Zx => {
                schedule_transform(&mut pending, &kind, &node, &children, representation)?;
            }
            NodeKind::Integer(value) => match representation {
                0 => output.push_str(&value.to_str_radix(10)),
                1 | 2 => output.push_str(&hex(&value)),
                _ => return Err("AstRepresentation: Invalid mode.".into()),
            },
            NodeKind::Variable(variable) => {
                let variable = variable.borrow();
                if variable.get_alias().is_empty() {
                    output.push_str(variable.get_name());
                } else {
                    output.push_bytes(variable.alias_bytes());
                }
            }
            NodeKind::Reference(Some(expression)) => {
                if representation == 2 && node.is_array() {
                    output.push_str("Memory");
                } else {
                    output.push_str(&expression.rc().borrow().formatted_id()?);
                }
            }
            NodeKind::Reference(None) => {
                return Err("SymbolicExpression::getAst(): No AST defined.".into());
            }
            NodeKind::BitVector => {
                let first = children
                    .first()
                    .and_then(Option::as_ref)
                    .cloned()
                    .ok_or_else(|| {
                        "rendering malformed child counts outside native-defined domain".to_string()
                    })?;
                let second = children
                    .get(1)
                    .and_then(Option::as_ref)
                    .cloned()
                    .ok_or_else(|| {
                        "rendering malformed child counts outside native-defined domain".to_string()
                    })?;
                if representation == 0 {
                    pending.push(PrintPart::Text(")".into()));
                    pending.push(PrintPart::Node(second));
                    pending.push(PrintPart::Text(" ".into()));
                    pending.push(PrintPart::Node(first));
                    pending.push(PrintPart::Text("(_ bv".into()));
                } else {
                    pending.push(PrintPart::Node(first));
                }
            }
            NodeKind::Neg | NodeKind::Not => {
                let first = children
                    .first()
                    .and_then(Option::as_ref)
                    .cloned()
                    .ok_or_else(|| {
                        "rendering malformed child counts outside native-defined domain".to_string()
                    })?;
                let (name, symbol) = if matches!(kind, NodeKind::Neg) {
                    ("bvneg", "-")
                } else {
                    ("bvnot", "~")
                };
                let (prefix, suffix) = match representation {
                    0 => (format!("({name} "), ")".to_string()),
                    1 => (
                        format!("({symbol}("),
                        format!(") & {})", hex(&node.bitvector_mask())),
                    ),
                    2 => (format!("{symbol}("), ")".to_string()),
                    _ => return Err("AstRepresentation: Invalid mode.".into()),
                };
                pending.push(PrintPart::Text(suffix));
                pending.push(PrintPart::Node(first));
                pending.push(PrintPart::Text(prefix));
            }
            NodeKind::Binary(operation) => {
                let first = children
                    .first()
                    .and_then(Option::as_ref)
                    .cloned()
                    .ok_or_else(|| {
                        "rendering malformed child counts outside native-defined domain".to_string()
                    })?;
                let second = children
                    .get(1)
                    .and_then(Option::as_ref)
                    .cloned()
                    .ok_or_else(|| {
                        "rendering malformed child counts outside native-defined domain".to_string()
                    })?;
                if representation == 0 {
                    let name = binary_metadata(operation).1;
                    schedule_binary(&mut pending, first, second, &format!("({name} "), " ", ")");
                    continue;
                }
                if representation != 1 && representation != 2 {
                    return Err("AstRepresentation: Invalid mode.".into());
                }
                let infix = match operation {
                    BinaryOp::Add => " + ",
                    BinaryOp::Sub => " - ",
                    BinaryOp::Mul => " * ",
                    BinaryOp::And | BinaryOp::Nand => " & ",
                    BinaryOp::Or | BinaryOp::Nor => " | ",
                    BinaryOp::Xor | BinaryOp::Xnor => " ^ ",
                    BinaryOp::Shl => " << ",
                    BinaryOp::Lshr | BinaryOp::Ashr => " >> ",
                    BinaryOp::Udiv | BinaryOp::Sdiv => " / ",
                    BinaryOp::Urem | BinaryOp::Srem | BinaryOp::Smod => " % ",
                };
                let complemented =
                    matches!(operation, BinaryOp::Nand | BinaryOp::Nor | BinaryOp::Xnor);
                let masked = representation == 1
                    && (complemented
                        || matches!(
                            operation,
                            BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Shl
                        ));
                let prefix = match (masked, complemented) {
                    (true, true) => "(~(",
                    (false, true) => "~(",
                    (true, false) => "((",
                    (false, false) => "(",
                };
                let suffix = if masked {
                    format!(") & {})", hex(&node.bitvector_mask()))
                } else {
                    ")".into()
                };
                schedule_binary(&mut pending, first, second, prefix, infix, &suffix);
            }
        }
    }
    Ok(output.0)
}

fn variable_label(child: &NodeHandle) -> Option<(Vec<u8>, u32)> {
    let node = child.rc().borrow();
    let NodeKind::Variable(variable) = &node.kind else {
        return None;
    };
    let variable = variable.borrow();
    let name = if variable.get_alias().is_empty() {
        variable.get_name().as_bytes()
    } else {
        variable.alias_bytes()
    };
    Some((name.to_vec(), variable.get_size()))
}

fn schedule_statement(
    pending: &mut Vec<PrintPart>,
    kind: &NodeKind,
    children: &[Option<NodeHandle>],
    representation: u32,
) -> Result<(), String> {
    if representation > 2 {
        return Err("AstRepresentation: Invalid mode.".into());
    }
    let text = |s: &str| PrintPart::Text(s.into());
    let child = |index| {
        required_child(children, index)
            .cloned()
            .map(PrintPart::Node)
    };
    let mut parts = Vec::new();
    match kind {
        NodeKind::Assert => parts.extend([
            text(if representation == 0 {
                "(assert "
            } else {
                "assert("
            }),
            child(0)?,
            text(")"),
        ]),
        NodeKind::Compound => {
            if children.is_empty() {
                return Err("malformed statement printer outside domain".into());
            }
            for index in 0..children.len() {
                if index != 0 {
                    parts.push(text("\n"));
                }
                parts.push(child(index)?);
            }
        }
        NodeKind::Declare => {
            let declaration = required_child(children, 0)?;
            if declaration.node_type() == NodeType::Array {
                if representation == 0 {
                    let index_size = declaration
                        .children()
                        .first()
                        .and_then(Option::as_ref)
                        .cloned()
                        .ok_or_else(|| "malformed array declaration outside domain".to_string())?;
                    parts.extend([
                        text("(define-fun "),
                        child(0)?,
                        text(" () (Array (_ BitVec "),
                        PrintPart::Node(index_size.clone()),
                        text(") (_ BitVec 8)) ((as const (Array (_ BitVec "),
                        PrintPart::Node(index_size),
                        text(") (_ BitVec 8))) (_ bv0 8)))"),
                    ]);
                } else {
                    parts.extend([
                        child(0)?,
                        text(if representation == 1 {
                            " = bytearray()"
                        } else {
                            " = memory()"
                        }),
                    ]);
                }
            } else {
                let Some((name, width)) = variable_label(declaration) else {
                    let printer = if representation == 2 { "Pcode" } else { "Smt" };
                    return Err(format!(
                        "Ast{printer}Representation::print(DeclareNode): Invalid sort."
                    ));
                };
                let mut declaration = ByteOutput::default();
                if representation == 0 {
                    declaration.push_str("(declare-fun ");
                }
                declaration.push_bytes(&name);
                declaration.push_str(&match representation {
                    0 => format!(" () (_ BitVec {width}))"),
                    1 => " = int(input())".into(),
                    _ => " = input()".into(),
                });
                parts.push(PrintPart::Bytes(declaration.0));
            }
        }
        NodeKind::Forall => {
            if children.len() < 2 {
                return Err("malformed statement printer outside domain".into());
            }
            let mut prefix = ByteOutput::from(if representation == 0 {
                "(forall ("
            } else {
                "forall(["
            });
            for index in 0..children.len() - 1 {
                let (name, width) =
                    variable_label(required_child(children, index)?).ok_or_else(|| {
                        "nonvariable forall binder printing outside domain".to_string()
                    })?;
                if index != 0 {
                    prefix.push_str(if representation == 0 { " " } else { ", " });
                }
                if representation == 0 {
                    prefix.push('(');
                }
                prefix.push_bytes(&name);
                if representation == 0 {
                    prefix.push_str(&format!(" (_ BitVec {width}))"));
                }
            }
            prefix.push_str(if representation == 0 { ") " } else { "], " });
            parts.extend([
                PrintPart::Bytes(prefix.0),
                child(children.len() - 1)?,
                text(")"),
            ]);
        }

        NodeKind::Let if representation == 0 => parts.extend([
            text("(let (("),
            child(0)?,
            text(" "),
            child(1)?,
            text(")) "),
            child(2)?,
            text(")"),
        ]),
        NodeKind::Let => parts.push(child(2)?),
        _ => unreachable!("statement rendering dispatch only accepts structural statements"),
    }
    pending.extend(parts.into_iter().rev());
    Ok(())
}

fn schedule_predicate(
    pending: &mut Vec<PrintPart>,
    kind: &NodeKind,
    children: &[Option<NodeHandle>],
    representation: u32,
) -> Result<(), String> {
    if representation > 2 {
        return Err("AstRepresentation: Invalid mode.".into());
    }
    let text = |s: &str| PrintPart::Text(s.into());
    let child = |index| {
        required_child(children, index)
            .cloned()
            .map(PrintPart::Node)
    };
    let mut parts = Vec::new();
    match kind {
        NodeKind::Comparison(operation) => {
            let (_, smt, symbol) = operation.metadata();
            schedule_binary(
                pending,
                required_child(children, 0)?.clone(),
                required_child(children, 1)?.clone(),
                &if representation == 0 {
                    format!("({smt} ")
                } else {
                    "(".into()
                },
                &if representation == 0 {
                    " ".into()
                } else {
                    format!(" {symbol} ")
                },
                ")",
            );
            return Ok(());
        }
        NodeKind::Iff if representation == 0 => {
            parts.extend([text("(iff "), child(0)?, text(" "), child(1)?, text(")")]);
        }
        NodeKind::Iff => {
            parts.extend([
                text("("),
                child(0)?,
                text(" and "),
                child(1)?,
                text(") or (not "),
                child(0)?,
                text(" and not "),
                child(1)?,
                text(")"),
            ]);
        }
        NodeKind::Ite if representation == 0 => {
            parts.extend([
                text("(ite "),
                child(0)?,
                text(" "),
                child(1)?,
                text(" "),
                child(2)?,
                text(")"),
            ]);
        }
        NodeKind::Ite => {
            parts.extend([
                text("("),
                child(1)?,
                text(" if "),
                child(0)?,
                text(" else "),
                child(2)?,
                text(")"),
            ]);
        }
        NodeKind::Lnot => {
            parts.extend([
                text(if representation == 0 { "(not " } else { "not " }),
                child(0)?,
            ]);
            if representation == 0 {
                parts.push(text(")"));
            }
        }
        NodeKind::Logical(operation) => {
            let (smt, infix) = match operation {
                LogicalOp::And => ("and", " and "),
                LogicalOp::Or => ("or", " or "),
                LogicalOp::Xor => ("xor", ") != bool("),
            };
            parts.push(text(&if representation == 0 {
                format!("({smt}")
            } else if *operation == LogicalOp::Xor {
                "(bool(".into()
            } else {
                "(".into()
            }));
            for index in 0..children.len() {
                if representation == 0 {
                    parts.push(text(" "));
                } else if index != 0 {
                    parts.push(text(infix));
                }
                parts.push(child(index)?);
            }
            parts.push(text(
                if representation != 0 && *operation == LogicalOp::Xor {
                    "))"
                } else {
                    ")"
                },
            ));
        }
        _ => unreachable!("predicate rendering has exhaustive predicate dispatch"),
    }
    pending.extend(parts.into_iter().rev());
    Ok(())
}

fn schedule_transform(
    pending: &mut Vec<PrintPart>,
    kind: &NodeKind,
    node: &NodeHandle,
    children: &[Option<NodeHandle>],
    representation: u32,
) -> Result<(), String> {
    let mut parts = Vec::new();
    let text = |s: &str| PrintPart::Text(s.into());
    let child = |index| {
        required_child(children, index)
            .cloned()
            .map(PrintPart::Node)
    };
    match kind {
        NodeKind::Bswap => {
            if representation == 0 {
                parts.extend([
                    text(&format!("(bswap{} ", node.bitvector_size())),
                    child(0)?,
                    text(")"),
                ]);
            } else {
                parts.extend([
                    text("bswap("),
                    child(0)?,
                    text(&format!(", {})", node.bitvector_size())),
                ]);
            }
        }
        NodeKind::Rol | NodeKind::Ror => {
            let right = matches!(kind, NodeKind::Ror);
            if representation == 0 {
                parts.extend([
                    text(if right {
                        "((_ rotate_right "
                    } else {
                        "((_ rotate_left "
                    }),
                    child(1)?,
                    text(") "),
                    child(0)?,
                    text(")"),
                ]);
            } else {
                parts.extend([
                    text(if right { "ror(" } else { "rol(" }),
                    child(0)?,
                    text(", "),
                    child(1)?,
                    text(&format!(", {})", node.bitvector_size())),
                ]);
            }
        }
        NodeKind::Concat => {
            if representation == 1 {
                parts.push(text(&"(".repeat(children.len())));
                for index in 0..children.len() {
                    parts.push(child(index)?);
                    if index + 1 < children.len() {
                        parts.push(text(&format!(
                            ") << {} | ",
                            required_child(children, index + 1)?.bitvector_size()
                        )));
                    }
                }
                parts.push(text(")"));
            } else {
                parts.push(text(if representation == 0 {
                    "(concat "
                } else {
                    "concat("
                }));
                for index in 0..children.len() {
                    if index != 0 {
                        parts.push(text(if representation == 0 { " " } else { ", " }));
                    }
                    parts.push(child(index)?);
                }
                parts.push(text(")"));
            }
        }
        NodeKind::Extract => {
            if representation == 0 {
                parts.extend([
                    text("((_ extract "),
                    child(0)?,
                    text(" "),
                    child(1)?,
                    text(") "),
                    child(2)?,
                    text(")"),
                ]);
            } else if representation == 1 {
                let low = low_u32(&required_child(children, 1)?.integer_value()?);
                if low == 0 {
                    parts.extend([
                        text("("),
                        child(2)?,
                        text(&format!(" & {})", hex(&node.bitvector_mask()))),
                    ]);
                } else {
                    parts.extend([
                        text("(("),
                        child(2)?,
                        text(&format!(" >> {low}) & {})", hex(&node.bitvector_mask()))),
                    ]);
                }
            } else {
                let high = low_u32(&required_child(children, 0)?.integer_value()?);
                let low = low_u32(&required_child(children, 1)?.integer_value()?);
                parts.extend([
                    text(&format!("extract({high}, {low}, ")),
                    child(2)?,
                    text(")"),
                ]);
            }
        }
        NodeKind::Sx | NodeKind::Zx => {
            if representation == 0 {
                parts.extend([
                    text(if matches!(kind, NodeKind::Sx) {
                        "((_ sign_extend "
                    } else {
                        "((_ zero_extend "
                    }),
                    child(0)?,
                    text(") "),
                    child(1)?,
                    text(")"),
                ]);
            } else if matches!(kind, NodeKind::Sx)
                && low_u32(&required_child(children, 0)?.integer_value()?) != 0
            {
                parts.extend([text("sx("), child(0)?, text(", "), child(1)?, text(")")]);
            } else {
                parts.push(child(1)?);
            }
        }
        _ => unreachable!("transform rendering has exhaustive transform dispatch"),
    }
    pending.extend(parts.into_iter().rev());
    Ok(())
}

fn schedule_array(
    pending: &mut Vec<PrintPart>,
    kind: &NodeKind,
    children: &[Option<NodeHandle>],
    representation: u32,
) -> Result<(), String> {
    let arity = if matches!(kind, NodeKind::Select) {
        2
    } else {
        3
    };
    if children.len() < arity {
        return Err("malformed array node printing outside native-defined domain".into());
    }
    if representation > 2 {
        return Err("AstRepresentation: Invalid mode.".into());
    }
    let name = if matches!(kind, NodeKind::Select) {
        "select"
    } else {
        "store"
    };
    let mut parts = Vec::with_capacity(arity * 2 + 1);
    parts.push(PrintPart::Text(if representation == 0 {
        format!("({name} ")
    } else {
        format!("{name}(")
    }));
    for index in 0..arity {
        if index != 0 {
            parts.push(PrintPart::Text(
                if representation == 0 { " " } else { ", " }.into(),
            ));
        }
        parts.push(PrintPart::Node(required_child(children, index)?.clone()));
    }
    parts.push(PrintPart::Text(")".into()));
    pending.extend(parts.into_iter().rev());
    Ok(())
}

fn schedule_binary(
    pending: &mut Vec<PrintPart>,
    first: NodeHandle,
    second: NodeHandle,
    prefix: &str,
    infix: &str,
    suffix: &str,
) {
    pending.push(PrintPart::Text(suffix.into()));
    pending.push(PrintPart::Node(second));
    pending.push(PrintPart::Text(infix.into()));
    pending.push(PrintPart::Node(first));
    pending.push(PrintPart::Text(prefix.into()));
}

/// Deep-clone graph nodes while retaining variable and reference-expression identities.
pub fn duplicate(root: &NodeHandle, unroll: bool) -> Result<NodeHandle, String> {
    let mut order = Vec::<NodeHandle>::new();
    let mut seen = HashSet::new();
    let mut pending = vec![(root.clone(), false)];
    while let Some((node, post)) = pending.pop() {
        let identity = node.identity();
        if post {
            order.push(node);
            continue;
        }
        if !seen.insert(identity) {
            continue;
        }
        pending.push((node.clone(), true));
        let (kind, children) = {
            let value = node.rc().borrow();
            (value.kind.clone(), value.children.clone())
        };
        if unroll && let NodeKind::Reference(Some(expression)) = kind {
            let target = expression
                .rc()
                .borrow()
                .root
                .clone()
                .ok_or_else(|| "SymbolicExpression::getAst(): No AST defined.".to_string())?;
            pending.push((target, false));
            continue;
        }
        for child in children.into_iter().flatten() {
            pending.push((child, false));
        }
    }
    let mut copies = HashMap::<usize, NodeHandle>::new();
    for node in order {
        let identity = node.identity();
        let (kind, context, children) = {
            let value = node.rc().borrow();
            (
                value.kind.clone(),
                value.context.clone(),
                value.children.clone(),
            )
        };
        let NodeKind::Reference(expression) = kind.clone() else {
            if let NodeKind::Variable(_) = kind {
                copies.insert(identity, node);
                continue;
            }
            let replacement = if unroll {
                children
                    .into_iter()
                    .flatten()
                    .map(|child| copies.get(&child.identity()).cloned())
                    .collect::<Option<Vec<_>>>()
                    .ok_or_else(|| "missing topological child during graph copy".to_string())?
                    .into_iter()
                    .map(Some)
                    .collect()
            } else {
                children
                    .into_iter()
                    .map(|child| {
                        child
                            .map(|child| {
                                copies.get(&child.identity()).cloned().ok_or_else(|| {
                                    "missing topological child during graph copy".to_string()
                                })
                            })
                            .transpose()
                    })
                    .collect::<Result<Vec<_>, _>>()?
            };
            let copy = NodeHandle::new(AstNode {
                kind,
                context: context.clone(),
                children: replacement,
                parents: copied_parent_entries(&node),
                width: node.bitvector_size(),
                evaluation: node.evaluate(),
                hash: node.get_hash(),
                depth: node.level(),
                symbolized: node.is_symbolized(),
                logical: node.is_logical(),
                array: node.is_array(),
            });
            for child in copy.children().into_iter().flatten() {
                child.set_parent(&copy);
            }
            context.borrow_mut().collect(&copy);
            copies.insert(identity, copy);
            continue;
        };
        if unroll {
            let target = expression
                .ok_or_else(|| "SymbolicExpression::getAst(): No AST defined.".to_string())?
                .rc()
                .borrow()
                .root
                .clone()
                .ok_or_else(|| "SymbolicExpression::getAst(): No AST defined.".to_string())?;
            copies.insert(
                identity,
                copies.get(&target.identity()).cloned().ok_or_else(|| {
                    "missing unrolled reference target during graph copy".to_string()
                })?,
            );
        } else {
            let (kind, parents, width, evaluation, hash, depth, symbolized, logical, array) = {
                let original = node.rc().borrow();
                (
                    original.kind.clone(),
                    original
                        .parents
                        .iter()
                        .map(|(key, entry)| {
                            (
                                *key,
                                ParentEntry {
                                    weak: entry.weak.clone(),
                                    count: entry.count,
                                },
                            )
                        })
                        .collect(),
                    original.width,
                    original.evaluation.clone(),
                    original.hash.clone(),
                    original.depth,
                    original.symbolized,
                    original.logical,
                    original.array,
                )
            };
            let copy = NodeHandle::new(AstNode {
                kind,
                context: context.clone(),
                children: Vec::new(),
                parents,
                width,
                evaluation,
                hash,
                depth,
                symbolized,
                logical,
                array,
            });
            for parent in node.live_parents() {
                let mut copied = copy.rc().borrow_mut();
                let key = parent.identity();
                let remove = if let Some(entry) = copied.parents.get_mut(&key) {
                    entry.count = entry.count.wrapping_sub(1);
                    entry.count == 0
                } else {
                    false
                };
                if remove {
                    copied.parents.remove(&key);
                }
            }
            context.borrow_mut().collect(&copy);
            copies.insert(identity, copy);
        }
    }
    copies
        .remove(&root.identity())
        .ok_or_else(|| "missing graph root during copy".into())
}

fn copied_parent_entries(node: &NodeHandle) -> HashMap<usize, ParentEntry> {
    let mut parents = {
        let original = node.rc().borrow();
        original
            .parents
            .iter()
            .map(|(key, entry)| {
                (
                    *key,
                    ParentEntry {
                        weak: entry.weak.clone(),
                        count: entry.count,
                    },
                )
            })
            .collect::<HashMap<_, _>>()
    };
    for parent in node.live_parents() {
        if let Some(entry) = parents.get_mut(&parent.identity()) {
            entry.count = entry.count.wrapping_sub(1);
            if entry.count == 0 {
                parents.remove(&parent.identity());
            }
        }
    }
    parents
}

pub fn dereference(root: &NodeHandle) -> Result<NodeHandle, String> {
    let mut node = root.clone();
    let mut visited = HashSet::new();
    loop {
        if !visited.insert(node.identity()) {
            return Err("cyclic reference outside the finite AST domain".into());
        }
        let expression = {
            let node = node.rc().borrow();
            match &node.kind {
                NodeKind::Reference(expression) => Some(expression.clone()),
                _ => None,
            }
        };
        let Some(expression) = expression else {
            return Ok(node);
        };
        node = expression
            .as_ref()
            .ok_or_else(|| "SymbolicExpression::getAst(): No AST defined.".to_string())?
            .rc()
            .borrow()
            .root
            .clone()
            .ok_or_else(|| "SymbolicExpression::getAst(): No AST defined.".to_string())?;
    }
}

struct VariableEntry {
    node: Option<Weak<RefCell<AstNode>>>,
    value: BigUint,
}

/// Per-graph modes, representation, weak variable pool, and depth anchors.
pub struct AstContext {
    modes: Rc<RefCell<Modes>>,
    representation: u32,
    anchors: VecDeque<NodeHandle>,
    variables: HashMap<String, VariableEntry>,
}

impl AstContext {
    pub fn new(modes: Rc<RefCell<Modes>>) -> Self {
        Self {
            modes,
            representation: 0,
            anchors: VecDeque::new(),
            variables: HashMap::new(),
        }
    }

    pub fn default_modes() -> Rc<RefCell<Modes>> {
        Rc::new(RefCell::new(Modes::new()))
    }

    pub fn set_representation(&mut self, representation: u32) -> Result<(), String> {
        if representation >= 3 {
            return Err("AstRepresentation::setMode(): Invalid representation mode.".into());
        }
        self.representation = representation;
        Ok(())
    }

    pub fn representation(&self) -> u32 {
        self.representation
    }

    pub fn garbage(&mut self) {
        self.anchors.retain(|node| Rc::strong_count(node.rc()) != 1);
    }

    /// Retain a depth anchor when required and return the same shared node identity.
    pub fn collect(&mut self, node: &NodeHandle) -> NodeHandle {
        let level = node.level();
        if level != 0 && level.is_multiple_of(10_000) {
            self.anchors.push_front(node.clone());
        }
        node.clone()
    }

    pub fn assign_from(&mut self, other: &AstContext) {
        self.representation = other.representation;
        self.modes = other.modes.clone();
        self.anchors = other.anchors.clone();
        self.variables = other
            .variables
            .iter()
            .map(|(name, entry)| {
                (
                    name.clone(),
                    VariableEntry {
                        node: entry.node.clone(),
                        value: entry.value.clone(),
                    },
                )
            })
            .collect();
    }

    pub fn init_variable(
        &mut self,
        name: String,
        value: BigUint,
        node: Option<&NodeHandle>,
    ) -> Result<(), String> {
        if self.variables.contains_key(&name) {
            return Err("AstContext::initVariable(): Ast variable already initialized.".into());
        }
        self.variables.insert(
            name,
            VariableEntry {
                node: node.map(|value| Rc::downgrade(value.rc())),
                value,
            },
        );
        Ok(())
    }

    pub fn update_variable(
        context: &ContextHandle,
        name: &str,
        value: BigUint,
    ) -> Result<(), String> {
        let node = {
            let mut context = context.borrow_mut();
            let Some(entry) = context.variables.get_mut(name) else {
                return Err("AstContext::updateVariable(): This symbolic variable is not assigned at any AbstractNode or does not exist.".into());
            };
            let node = entry
                .node
                .as_ref()
                .and_then(Weak::upgrade)
                .map(NodeHandle::from_rc)
                .ok_or_else(|| {
                    "AstContext::updateVariable(): This symbolic variable is dead.".to_string()
                })?;
            entry.value = value;
            node
        };
        node.init_parents()
    }

    pub fn variable_node(&self, name: &str) -> Result<Option<NodeHandle>, String> {
        let Some(entry) = self.variables.get(name) else {
            return Ok(None);
        };
        entry
            .node
            .as_ref()
            .and_then(Weak::upgrade)
            .map(NodeHandle::from_rc)
            .map(Some)
            .ok_or_else(|| "AstContext::getVariableNode(): This symbolic variable is dead.".into())
    }

    pub fn variable_value(&self, name: &str) -> Result<BigUint, String> {
        let Some(entry) = self.variables.get(name) else {
            return Err("AstContext::updateVariable(): Variable does not exist.".into());
        };
        if entry.node.as_ref().and_then(Weak::upgrade).is_none() {
            return Err("AstContext::getVariableValue(): This symbolic variable is dead.".into());
        }
        Ok(entry.value.clone())
    }

    pub fn integer(context: &ContextHandle, value: BigUint) -> NodeHandle {
        Self::create(context, NodeKind::Integer(value & mask512()), Vec::new())
    }

    /// Native metadata string: raw UTF-8 bytes, no quoting or normalization.
    pub fn string(context: &ContextHandle, value: String) -> NodeHandle {
        Self::string_bytes(context, value.into_bytes())
    }

    /// Create a native STRING leaf from arbitrary length-aware bytes.
    pub fn string_bytes(context: &ContextHandle, value: Vec<u8>) -> NodeHandle {
        Self::create(
            context,
            NodeKind::String(MetadataString::from_bytes(value)),
            Vec::new(),
        )
    }

    /// Create a sparse byte array with full-width index-size metadata.
    pub fn array(context: &ContextHandle, index_size: u32) -> NodeHandle {
        let size = Self::integer(context, BigUint::from(index_size));
        Self::create(
            context,
            NodeKind::Array {
                index_size,
                memory: HashMap::new(),
            },
            vec![Some(size)],
        )
    }

    /// Construct SELECT from a concrete host-sized address. As in Triton, the
    /// array's index metadata is fetched before the index bitvector is built.
    pub fn select(
        _context: &ContextHandle,
        array: &NodeHandle,
        index: BigUint,
    ) -> Result<NodeHandle, String> {
        let context = array.context();
        let index_size = array.index_size()?;
        let index_node = Self::bitvector(&context, index, index_size)?;
        Self::select_node(&context, array, &index_node)
    }

    /// Construct SELECT with an explicit AST index, preserving initializer error order.
    pub fn select_node(
        _context: &ContextHandle,
        array: &NodeHandle,
        index: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        let context = array.context();
        let node = Self::new_node(
            &context,
            NodeKind::Select,
            vec![Some(array.clone()), Some(index.clone())],
        )?;
        node.init(false)?;
        context.borrow_mut().collect(&node);
        Ok(node)
    }

    /// Construct STORE from a concrete host-sized address.
    pub fn store(
        _context: &ContextHandle,
        array: &NodeHandle,
        index: BigUint,
        value: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        let context = array.context();
        let index_size = array.index_size()?;
        let index_node = Self::bitvector(&context, index, index_size)?;
        Self::store_node(&context, array, &index_node, value)
    }

    /// Construct STORE with an explicit AST index, preserving initializer error order.
    pub fn store_node(
        _context: &ContextHandle,
        array: &NodeHandle,
        index: &NodeHandle,
        value: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        let context = array.context();
        let node = Self::new_node(
            &context,
            NodeKind::Store {
                index_size: 0,
                memory: HashMap::new(),
            },
            vec![
                Some(array.clone()),
                Some(index.clone()),
                Some(value.clone()),
            ],
        )?;
        node.init(false)?;
        context.borrow_mut().collect(&node);
        Ok(node)
    }

    pub fn assert_(context: &ContextHandle, child: &NodeHandle) -> Result<NodeHandle, String> {
        Self::predicate_node(
            context,
            &child.context(),
            NodeKind::Assert,
            vec![child.clone()],
        )
    }

    pub fn declare(context: &ContextHandle, child: &NodeHandle) -> Result<NodeHandle, String> {
        Self::predicate_node(
            context,
            &child.context(),
            NodeKind::Declare,
            vec![child.clone()],
        )
    }

    /// Keep collection identity even for a single child; metadata width is zero.
    pub fn compound(
        context: &ContextHandle,
        children: &[NodeHandle],
    ) -> Result<NodeHandle, String> {
        Self::predicate_node(context, context, NodeKind::Compound, children.to_vec())
    }

    /// Preserve native quantifier metadata; cached evaluation is always zero.
    pub fn forall(
        context: &ContextHandle,
        binders: &[NodeHandle],
        body: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        let mut children = binders.to_vec();
        children.push(body.clone());
        Self::predicate_node(context, &body.context(), NodeKind::Forall, children)
    }

    /// Copy the body's raw caches without resolving aliases or substituting names.
    pub fn let_(
        context: &ContextHandle,
        alias: String,
        bound: &NodeHandle,
        body: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        Self::let_bytes(context, alias.into_bytes(), bound, body)
    }

    /// Create LET with an arbitrary-byte alias; no name substitution or UTF-8 decoding occurs.
    pub fn let_bytes(
        context: &ContextHandle,
        alias: Vec<u8>,
        bound: &NodeHandle,
        body: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        let actual_context = bound.context();
        let alias = Self::string_bytes(&actual_context, alias);
        Self::predicate_node(
            context,
            &actual_context,
            NodeKind::Let,
            vec![alias, bound.clone(), body.clone()],
        )
    }

    pub fn bitvector(
        context: &ContextHandle,
        value: BigUint,
        width: u32,
    ) -> Result<NodeHandle, String> {
        let payload = value & mask(width);
        let left = Self::integer(context, payload);
        let right = Self::integer(context, BigUint::from(width));
        let node = Self::new_node(context, NodeKind::BitVector, vec![Some(left), Some(right)])?;
        node.init(false)?;
        context.borrow_mut().collect(&node);
        Ok(node)
    }

    pub fn variable(
        context: &ContextHandle,
        variable: Rc<RefCell<SymbolicVariable>>,
    ) -> Result<NodeHandle, String> {
        let name = variable.borrow().get_name().to_string();
        let size = variable.borrow().get_size();
        if let Some(existing) = context.borrow().variables.get(&name) {
            if let Some(node) = existing.node.as_ref().and_then(Weak::upgrade) {
                let node = NodeHandle::from_rc(node);
                if node.bitvector_size() != size {
                    return Err("AstContext::variable(): Missmatching variable size.".into());
                }
                return Ok(node);
            }
            return Err("AstContext::variable(): This symbolic variable is dead.".into());
        }
        let node = Self::new_node(context, NodeKind::Variable(variable.clone()), Vec::new())?;
        context.borrow_mut().variables.insert(
            name,
            VariableEntry {
                node: Some(Rc::downgrade(node.rc())),
                value: BigUint::zero(),
            },
        );
        node.init(false)?;
        context.borrow_mut().collect(&node);
        Ok(node)
    }

    pub fn reference(
        context: &ContextHandle,
        expression: ExpressionHandle,
    ) -> Result<NodeHandle, String> {
        let root = expression
            .rc()
            .borrow()
            .root
            .as_ref()
            .cloned()
            .ok_or_else(|| "SymbolicExpression::getAst(): No AST defined.".to_string())?;
        let actual_context = root.context();
        let _ = context;
        let node = Self::new_node(
            &actual_context,
            NodeKind::Reference(Some(expression)),
            Vec::new(),
        )?;
        node.init(false)?;
        actual_context.borrow_mut().collect(&node);
        Ok(node)
    }

    /// Construct a predicate without applying scalar folding or simplification.
    pub fn comparison(
        context: &ContextHandle,
        operation: ComparisonOp,
        left: &NodeHandle,
        right: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        Self::predicate_node(
            context,
            &left.context(),
            NodeKind::Comparison(operation),
            vec![left.clone(), right.clone()],
        )
    }

    pub fn bvsge(
        context: &ContextHandle,
        left: &NodeHandle,
        right: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        Self::comparison(context, ComparisonOp::Sge, left, right)
    }

    pub fn bvsgt(
        context: &ContextHandle,
        left: &NodeHandle,
        right: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        Self::comparison(context, ComparisonOp::Sgt, left, right)
    }

    pub fn bvsle(
        context: &ContextHandle,
        left: &NodeHandle,
        right: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        Self::comparison(context, ComparisonOp::Sle, left, right)
    }

    pub fn bvslt(
        context: &ContextHandle,
        left: &NodeHandle,
        right: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        Self::comparison(context, ComparisonOp::Slt, left, right)
    }

    pub fn bvuge(
        context: &ContextHandle,
        left: &NodeHandle,
        right: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        Self::comparison(context, ComparisonOp::Uge, left, right)
    }

    pub fn bvugt(
        context: &ContextHandle,
        left: &NodeHandle,
        right: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        Self::comparison(context, ComparisonOp::Ugt, left, right)
    }

    pub fn bvule(
        context: &ContextHandle,
        left: &NodeHandle,
        right: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        Self::comparison(context, ComparisonOp::Ule, left, right)
    }

    pub fn bvult(
        context: &ContextHandle,
        left: &NodeHandle,
        right: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        Self::comparison(context, ComparisonOp::Ult, left, right)
    }

    pub fn distinct(
        context: &ContextHandle,
        left: &NodeHandle,
        right: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        Self::comparison(context, ComparisonOp::Distinct, left, right)
    }

    pub fn equal(
        context: &ContextHandle,
        left: &NodeHandle,
        right: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        Self::comparison(context, ComparisonOp::Equal, left, right)
    }

    pub fn iff(
        context: &ContextHandle,
        left: &NodeHandle,
        right: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        Self::predicate_node(
            context,
            &left.context(),
            NodeKind::Iff,
            vec![left.clone(), right.clone()],
        )
    }

    /// Receiver modes may select a branch before validating any node kinds or widths.
    pub fn ite(
        context: &ContextHandle,
        condition: &NodeHandle,
        then_node: &NodeHandle,
        otherwise: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        let settings = context.borrow();
        if (settings.mode_enabled(AST_OPTIMIZATIONS) || settings.mode_enabled(CONSTANT_FOLDING))
            && !condition.is_symbolized()
        {
            return Ok(if condition.evaluate().is_zero() {
                otherwise
            } else {
                then_node
            }
            .clone());
        }
        drop(settings);
        Self::predicate_node(
            context,
            &condition.context(),
            NodeKind::Ite,
            vec![condition.clone(), then_node.clone(), otherwise.clone()],
        )
    }

    pub fn lnot(context: &ContextHandle, child: &NodeHandle) -> Result<NodeHandle, String> {
        Self::predicate_node(
            context,
            &child.context(),
            NodeKind::Lnot,
            vec![child.clone()],
        )
    }

    pub fn land(
        context: &ContextHandle,
        left: &NodeHandle,
        right: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        Self::predicate_node(
            context,
            &left.context(),
            NodeKind::Logical(LogicalOp::And),
            vec![left.clone(), right.clone()],
        )
    }

    pub fn land_many(
        context: &ContextHandle,
        children: &[NodeHandle],
    ) -> Result<NodeHandle, String> {
        Self::logical_many(context, LogicalOp::And, children)
    }

    pub fn lor(
        context: &ContextHandle,
        left: &NodeHandle,
        right: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        Self::predicate_node(
            context,
            &left.context(),
            NodeKind::Logical(LogicalOp::Or),
            vec![left.clone(), right.clone()],
        )
    }

    pub fn lor_many(
        context: &ContextHandle,
        children: &[NodeHandle],
    ) -> Result<NodeHandle, String> {
        Self::logical_many(context, LogicalOp::Or, children)
    }

    pub fn lxor(
        context: &ContextHandle,
        left: &NodeHandle,
        right: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        Self::predicate_node(
            context,
            &left.context(),
            NodeKind::Logical(LogicalOp::Xor),
            vec![left.clone(), right.clone()],
        )
    }

    pub fn lxor_many(
        context: &ContextHandle,
        children: &[NodeHandle],
    ) -> Result<NodeHandle, String> {
        Self::logical_many(context, LogicalOp::Xor, children)
    }

    /// Collection construction uses the receiver context, including for arity errors.
    pub fn logical_many(
        context: &ContextHandle,
        operation: LogicalOp,
        children: &[NodeHandle],
    ) -> Result<NodeHandle, String> {
        Self::predicate_node(
            context,
            context,
            NodeKind::Logical(operation),
            children.to_vec(),
        )
    }

    fn predicate_node(
        context: &ContextHandle,
        node_context: &ContextHandle,
        kind: NodeKind,
        children: Vec<NodeHandle>,
    ) -> Result<NodeHandle, String> {
        let node = Self::new_node(node_context, kind, children.into_iter().map(Some).collect())?;
        node.init(false)?;
        context.borrow_mut().collect(&node);
        Ok(node)
    }

    pub fn binary(
        context: &ContextHandle,
        operation: BinaryOp,
        left: &NodeHandle,
        right: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        if context.borrow().mode_enabled(AST_OPTIMIZATIONS) {
            let lc = !left.is_symbolized();
            let rc = !right.is_symbolized();
            let lv = left.evaluate();
            let rv = right.evaluate();
            let lzero = lc && lv.is_zero();
            let rzero = rc && rv.is_zero();
            let equal = lc && rc && left.equal_to(right);
            match operation {
                BinaryOp::Add if lzero => return Ok(right.clone()),
                BinaryOp::Add if rzero => return Ok(left.clone()),
                BinaryOp::Xor if rzero => return Ok(left.clone()),
                BinaryOp::Xor if lzero => return Ok(right.clone()),
                BinaryOp::Xor if equal => {
                    return Self::bitvector(context, BigUint::zero(), left.bitvector_size());
                }
                BinaryOp::And if lzero || rzero => {
                    return Self::bitvector(context, BigUint::zero(), left.bitvector_size());
                }
                BinaryOp::And if rc && rv == right.bitvector_mask() => return Ok(left.clone()),
                BinaryOp::And if lc && lv == left.bitvector_mask() => return Ok(right.clone()),
                BinaryOp::And if equal => return Ok(left.clone()),
                BinaryOp::Ashr | BinaryOp::Lshr | BinaryOp::Shl if lzero => {
                    return Self::bitvector(context, BigUint::zero(), left.bitvector_size());
                }
                BinaryOp::Ashr | BinaryOp::Lshr | BinaryOp::Shl if rzero => return Ok(left.clone()),
                // Factories compare all 512 bits; node evaluation narrows to u32.
                BinaryOp::Lshr | BinaryOp::Shl
                    if rc && rv >= BigUint::from(left.bitvector_size()) =>
                {
                    return Self::bitvector(context, BigUint::zero(), left.bitvector_size());
                }
                BinaryOp::Mul if lzero || rzero => {
                    return Self::bitvector(context, BigUint::zero(), left.bitvector_size());
                }
                BinaryOp::Mul if lc && lv.is_one() => return Ok(right.clone()),
                BinaryOp::Mul if rc && rv.is_one() => return Ok(left.clone()),
                BinaryOp::Or if lzero => return Ok(right.clone()),
                BinaryOp::Or if rzero => return Ok(left.clone()),
                BinaryOp::Or if lc && lv == left.bitvector_mask() => {
                    return Self::bitvector(context, left.bitvector_mask(), left.bitvector_size());
                }
                BinaryOp::Or if rc && rv == right.bitvector_mask() => {
                    return Self::bitvector(
                        context,
                        right.bitvector_mask(),
                        right.bitvector_size(),
                    );
                }
                BinaryOp::Or if equal => return Ok(left.clone()),
                BinaryOp::Sdiv | BinaryOp::Udiv if rc && rv.is_one() => return Ok(left.clone()),
                BinaryOp::Sub if rzero => return Ok(left.clone()),
                BinaryOp::Sub if lzero => return Self::unary(context, UnaryOp::Neg, right),
                BinaryOp::Sub if equal => {
                    return Self::bitvector(context, BigUint::zero(), left.bitvector_size());
                }
                _ => {}
            }
        }
        Self::operator(
            context,
            NodeKind::Binary(operation),
            vec![left.clone(), right.clone()],
        )
    }

    pub fn unary(
        context: &ContextHandle,
        operation: UnaryOp,
        child: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        let kind = match operation {
            UnaryOp::Neg => NodeKind::Neg,
            UnaryOp::Not => NodeKind::Not,
            UnaryOp::Identity => return Err("unsupported unary operation".into()),
        };
        Self::operator_with_children(context, kind, vec![Some(child.clone())])
    }

    /// Byte permutation deliberately bypasses constant folding.
    pub fn bswap(context: &ContextHandle, child: &NodeHandle) -> Result<NodeHandle, String> {
        let node = Self::new_node(&child.context(), NodeKind::Bswap, vec![Some(child.clone())])?;
        node.init(false)?;
        context.borrow_mut().collect(&node);
        Ok(node)
    }

    pub fn bvrol(
        context: &ContextHandle,
        child: &NodeHandle,
        count: u32,
    ) -> Result<NodeHandle, String> {
        Self::rotation(context, child, BigUint::from(count), false)
    }

    pub fn bvror(
        context: &ContextHandle,
        child: &NodeHandle,
        count: u32,
    ) -> Result<NodeHandle, String> {
        Self::rotation(context, child, BigUint::from(count), true)
    }

    pub fn bvrol_node(
        context: &ContextHandle,
        child: &NodeHandle,
        count: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        Self::rotation_node(context, child, count, false)
    }

    pub fn bvror_node(
        context: &ContextHandle,
        child: &NodeHandle,
        count: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        Self::rotation_node(context, child, count, true)
    }

    fn rotation(
        context: &ContextHandle,
        child: &NodeHandle,
        count: BigUint,
        right: bool,
    ) -> Result<NodeHandle, String> {
        let integer = Self::integer(&child.context(), count);
        Self::operator(
            context,
            if right { NodeKind::Ror } else { NodeKind::Rol },
            vec![child.clone(), integer],
        )
    }

    fn rotation_node(
        context: &ContextHandle,
        child: &NodeHandle,
        count: &NodeHandle,
        right: bool,
    ) -> Result<NodeHandle, String> {
        if !context.borrow().mode_enabled(Mode::SymbolizeIndexRotation) {
            return Self::rotation(context, child, count.evaluate(), right);
        }
        let width = child.bitvector_size();
        let size = Self::bitvector(context, width.into(), width)?;
        // Match the native nested factory order on MSVC: the second argument
        // (including any errors) is evaluated before the first argument.
        let modulo = Self::binary(context, BinaryOp::Smod, count, &size)?;
        let complement = Self::binary(context, BinaryOp::Sub, &size, &modulo)?;
        let second = Self::binary(
            context,
            if right { BinaryOp::Shl } else { BinaryOp::Lshr },
            child,
            &complement,
        )?;
        let modulo = Self::binary(context, BinaryOp::Smod, count, &size)?;
        let first = Self::binary(
            context,
            if right { BinaryOp::Lshr } else { BinaryOp::Shl },
            child,
            &modulo,
        )?;
        Self::binary(context, BinaryOp::Or, &first, &second)
    }

    /// The binary overload inherits the first operand's context.
    pub fn concat(
        context: &ContextHandle,
        left: &NodeHandle,
        right: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        Self::concatenation(context, &left.context(), vec![left.clone(), right.clone()])
    }

    /// Collection construction uses the receiver's context, with singleton identity.
    pub fn concat_many(
        context: &ContextHandle,
        parts: &[NodeHandle],
    ) -> Result<NodeHandle, String> {
        if let [only] = parts {
            return Ok(only.clone());
        }
        Self::concatenation(context, context, parts.to_vec())
    }

    fn concatenation(
        context: &ContextHandle,
        node_context: &ContextHandle,
        parts: Vec<NodeHandle>,
    ) -> Result<NodeHandle, String> {
        let node = Self::new_node(
            node_context,
            NodeKind::Concat,
            parts.iter().cloned().map(Some).collect(),
        )?;
        node.init(false)?;
        if context.borrow().mode_enabled(CONSTANT_FOLDING) && !node.is_symbolized() {
            return Self::bitvector(context, node.evaluate(), node.bitvector_size());
        }
        if context.borrow().mode_enabled(AST_OPTIMIZATIONS)
            && let Some(simplified) = Self::simplify_concat(context, parts)?
        {
            return Ok(simplified);
        }
        context.borrow_mut().collect(&node);
        Ok(node)
    }

    fn simplify_concat(
        context: &ContextHandle,
        mut parts: Vec<NodeHandle>,
    ) -> Result<Option<NodeHandle>, String> {
        let mut high = 0u32;
        let mut low = 1u32;
        let mut target: Option<(NodeHandle, NodeHandle)> = None;
        while let Some(part) = parts.pop() {
            let node = dereference(&part)?;
            let children = node.children();
            if node.node_type() == NodeType::Concat {
                parts.extend(children.into_iter().flatten());
                continue;
            }
            if node.node_type() != NodeType::Extract {
                return Ok(None);
            }
            let hi = low_u32(&required_child(&children, 0)?.integer_value()?);
            let lo = low_u32(&required_child(&children, 1)?.integer_value()?);
            if hi < lo {
                return Ok(None);
            }
            let source = required_child(&children, 2)?;
            let root = dereference(source)?;
            if let Some((_, expected)) = &target {
                if high.wrapping_add(1) != lo || !root.equal_to(expected) {
                    return Ok(None);
                }
                high = hi;
            } else {
                high = hi;
                low = lo;
                target = Some((source.clone(), root));
            }
        }
        match target {
            Some((source, _)) if high >= low => {
                Self::extract(context, high, low, &source).map(Some)
            }
            _ => Ok(None),
        }
    }

    pub fn extract(
        context: &ContextHandle,
        mut high: u32,
        mut low: u32,
        child: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        let mut child = child.clone();
        loop {
            if low == 0 && high.wrapping_add(1) == child.bitvector_size() {
                return Ok(child);
            }
            if context.borrow().mode_enabled(AST_OPTIMIZATIONS)
                && let Some((hi, lo, source)) = Self::simplify_extract(high, low, &child)?
            {
                high = hi;
                low = lo;
                child = source;
                continue;
            }
            let actual = child.context();
            let hi = Self::integer(&actual, high.into());
            let lo = Self::integer(&actual, low.into());
            return Self::operator(context, NodeKind::Extract, vec![hi, lo, child]);
        }
    }

    fn simplify_extract(
        mut high: u32,
        mut low: u32,
        child: &NodeHandle,
    ) -> Result<Option<(u32, u32, NodeHandle)>, String> {
        if high <= low || high >= child.bitvector_size() {
            return Ok(None);
        }
        let mut node = child.clone();
        loop {
            let current = dereference(&node)?;
            let children = current.children();
            match current.node_type() {
                NodeType::Concat => {
                    let mut hi = current.bitvector_size().wrapping_sub(1);
                    let mut next = None;
                    for part in children.iter().flatten() {
                        if hi < high {
                            break;
                        }
                        let size = part.bitvector_size();
                        let lo = hi.wrapping_add(1).wrapping_sub(size);
                        if hi == high && lo == low {
                            return Ok(Some((size.wrapping_sub(1), 0, part.clone())));
                        }
                        if hi >= high && lo <= low {
                            next = Some(part.clone());
                            high = high.wrapping_sub(lo);
                            low = low.wrapping_sub(lo);
                            break;
                        }
                        hi = hi.wrapping_sub(size);
                    }
                    if let Some(next) = next {
                        node = next;
                        continue;
                    }
                }
                NodeType::Sx | NodeType::Zx => {
                    let source = required_child(&children, 1)?;
                    let size = source.bitvector_size();
                    if low == 0 && high.wrapping_add(1) == size {
                        return Ok(Some((high, low, source.clone())));
                    }
                    if high < size {
                        node = source.clone();
                        continue;
                    }
                }
                _ => {}
            }
            break;
        }
        let current = dereference(&node)?;
        if current.node_type() == NodeType::Extract {
            let children = current.children();
            let hi = low_u32(&required_child(&children, 0)?.integer_value()?);
            let lo = low_u32(&required_child(&children, 1)?.integer_value()?);
            if lo.wrapping_add(high) <= hi {
                node = required_child(&children, 2)?.clone();
                high = high.wrapping_add(lo);
                low = low.wrapping_add(lo);
            }
        }
        Ok((!node.ptr_eq(child)).then_some((high, low, node)))
    }

    pub fn sx(
        context: &ContextHandle,
        extension: u32,
        child: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        Self::extension(context, extension, child, true)
    }

    pub fn zx(
        context: &ContextHandle,
        extension: u32,
        child: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        Self::extension(context, extension, child, false)
    }

    fn extension(
        context: &ContextHandle,
        extension: u32,
        child: &NodeHandle,
        signed: bool,
    ) -> Result<NodeHandle, String> {
        if extension == 0 {
            return Ok(child.clone());
        }
        let size = Self::integer(&child.context(), extension.into());
        Self::operator(
            context,
            if signed { NodeKind::Sx } else { NodeKind::Zx },
            vec![size, child.clone()],
        )
    }

    fn operator(
        context: &ContextHandle,
        kind: NodeKind,
        children: Vec<NodeHandle>,
    ) -> Result<NodeHandle, String> {
        Self::operator_with_children(context, kind, children.into_iter().map(Some).collect())
    }

    fn operator_with_children(
        context: &ContextHandle,
        kind: NodeKind,
        children: Vec<Option<NodeHandle>>,
    ) -> Result<NodeHandle, String> {
        let node_context = children[0]
            .as_ref()
            .expect("non-null operator child")
            .context();
        let node = Self::new_node(&node_context, kind, children)?;
        node.init(false)?;
        if context.borrow().mode_enabled(CONSTANT_FOLDING) && !node.is_symbolized() {
            return Self::bitvector(context, node.evaluate(), node.bitvector_size());
        }
        context.borrow_mut().collect(&node);
        Ok(node)
    }

    fn create(
        context: &ContextHandle,
        kind: NodeKind,
        children: Vec<Option<NodeHandle>>,
    ) -> NodeHandle {
        let node = Self::new_node(context, kind, children)
            .expect("new AST node has a valid kind and children");
        node.init(false)
            .expect("new AST node initialization is validated by its constructor");
        context.borrow_mut().collect(&node);
        node
    }

    fn new_node(
        context: &ContextHandle,
        kind: NodeKind,
        children: Vec<Option<NodeHandle>>,
    ) -> Result<NodeHandle, String> {
        let node = NodeHandle::new(AstNode {
            kind,
            context: context.clone(),
            children,
            parents: HashMap::new(),
            width: 0,
            evaluation: BigUint::zero(),
            hash: BigUint::zero(),
            depth: 1,
            symbolized: false,
            logical: false,
            array: false,
        });
        Ok(node)
    }

    fn variable_concrete_value(&self, name: &str) -> Result<BigUint, String> {
        self.variables
            .get(name)
            .filter(|entry| entry.node.as_ref().and_then(Weak::upgrade).is_some())
            .map(|entry| entry.value.clone())
            .ok_or_else(|| "AstContext::getVariableValue(): This symbolic variable is dead.".into())
    }

    pub fn shared(modes: Rc<RefCell<Modes>>) -> ContextHandle {
        Rc::new(RefCell::new(Self::new(modes)))
    }

    pub fn set_mode(&self, mode: Mode, enabled: bool) {
        self.modes.borrow_mut().set_mode(mode, enabled);
    }

    pub fn mode_enabled(&self, mode: Mode) -> bool {
        self.modes.borrow().is_mode_enabled(mode)
    }
}

impl NodeHandle {
    fn from_rc(node: Rc<RefCell<AstNode>>) -> Self {
        Self(Some(node))
    }
}

fn numeric_error(error: String) -> String {
    error
        .strip_prefix("TypeError: ")
        .unwrap_or(&error)
        .to_owned()
}

fn evaluated_value(node: &NodeHandle) -> Result<BitVector, String> {
    BitVector::from_evaluated(node.evaluate(), node.bitvector_size()).map_err(numeric_error)
}

fn required_child(children: &[Option<NodeHandle>], index: usize) -> Result<&NodeHandle, String> {
    children
        .get(index)
        .and_then(Option::as_ref)
        .ok_or_else(|| "rendering malformed child counts outside native-defined domain".to_string())
}

fn transform_metadata(kind: &NodeKind) -> (&'static str, usize) {
    match kind {
        NodeKind::Bswap => ("BswapNode", 1),
        NodeKind::Rol => ("BvrolNode", 2),
        NodeKind::Ror => ("BvrorNode", 2),
        NodeKind::Concat => ("ConcatNode", 2),
        NodeKind::Extract => ("ExtractNode", 3),
        NodeKind::Sx => ("SxNode", 2),
        NodeKind::Zx => ("ZxNode", 2),
        _ => unreachable!("transform dispatch only accepts transform kinds"),
    }
}

fn initialize_transform(
    handle: &NodeHandle,
    kind: &NodeKind,
    children: &[Option<NodeHandle>],
) -> Result<(u32, BigUint), String> {
    let (label, arity) = transform_metadata(kind);
    if children.len() < arity {
        let count = match arity {
            1 => "one child",
            2 => "two children",
            _ => "three children",
        };
        return Err(format!("{label}::init(): Must take at least {count}."));
    }
    let value_index = match kind {
        NodeKind::Extract => 2,
        NodeKind::Sx | NodeKind::Zx => 1,
        _ => 0,
    };
    let child = required_child(children, value_index)?;
    let size = child.bitvector_size();
    if matches!(kind, NodeKind::Bswap) && !size.is_multiple_of(8) {
        return Err("BswapNode::init(): Invalid size, must be aligned on 8-bit.".into());
    }
    if !matches!(kind, NodeKind::Concat) && child.is_array() {
        return Err(format!(
            "{label}::init(): Cannot take an array as argument."
        ));
    }
    let value = child.evaluate();
    let (width, evaluation) = match kind {
        NodeKind::Bswap => {
            if size == 0 {
                return Err("width-zero bswap outside domain".into());
            }
            let mut value_out = &value & BigUint::from(255u32);
            for offset in (8..size).step_by(8) {
                value_out =
                    (value_out << 8usize) | ((&value >> offset as usize) & BigUint::from(255u32));
            }
            (size, value_out)
        }
        NodeKind::Rol | NodeKind::Ror => {
            let count = low_u32(&required_child(children, 1)?.integer_value()?);
            if size == 0 {
                return Err("width-zero rotation outside domain".into());
            }
            let shift = count % size;
            let value_out = if matches!(kind, NodeKind::Rol) {
                (&value << shift as usize) | (&value >> (size - shift) as usize)
            } else {
                (&value >> shift as usize) | (&value << (size - shift) as usize)
            };
            (size, value_out & mask(size))
        }
        NodeKind::Concat => {
            let width = children
                .iter()
                .flatten()
                .fold(0u32, |sum, part| sum.wrapping_add(part.bitvector_size()));
            {
                let mut node = handle.rc().borrow_mut();
                node.depth = 1;
                node.symbolized = false;
                node.width = width;
            }
            if width > 512 {
                return Err("ConcatNode::init(): Size cannot be greater than triton::bitsize::max_supported.".into());
            }
            let mut value_out = value;
            for part in children.iter().skip(1).flatten() {
                value_out =
                    ((value_out << part.bitvector_size() as usize) | part.evaluate()) & mask512();
            }
            (width, value_out)
        }
        NodeKind::Extract => {
            let high = low_u32(&required_child(children, 0)?.integer_value()?);
            let low = low_u32(&required_child(children, 1)?.integer_value()?);
            if low > high {
                return Err(
                    "ExtractNode::init(): The high bit must be greater than the low bit.".into(),
                );
            }
            let width = high.wrapping_sub(low).wrapping_add(1);
            let value_out = if low >= 512 {
                BigUint::zero()
            } else {
                (value >> low as usize) & mask(width)
            };
            {
                let mut node = handle.rc().borrow_mut();
                node.width = width;
                node.evaluation = value_out.clone();
                node.depth = 1;
                node.symbolized = false;
            }
            if width > size || high >= size {
                return Err("ExtractNode::init(): The size of the extraction is higher than the child expression.".into());
            }
            (width, value_out)
        }
        NodeKind::Sx | NodeKind::Zx => {
            let extension = low_u32(&required_child(children, 0)?.integer_value()?);
            let width = extension.wrapping_add(size);
            handle.rc().borrow_mut().width = width;
            if width > 512 {
                let method = if matches!(kind, NodeKind::Sx) {
                    "SxNode"
                } else {
                    "init"
                };
                return Err(format!(
                    "{label}::{method}(): Size cannot be greater than triton::bitsize::max_supported."
                ));
            }
            let value_out = if matches!(kind, NodeKind::Sx)
                && size != 0
                && !(&value >> (size - 1) as usize).is_zero()
            {
                value | (mask512() ^ mask(size))
            } else {
                value
            };
            (width, value_out & mask(width))
        }
        _ => unreachable!("transform initialization has exhaustive transform dispatch"),
    };
    Ok((width, evaluation))
}

fn initialize_logic(
    handle: &NodeHandle,
    kind: &NodeKind,
    children: &[Option<NodeHandle>],
) -> Result<(BigUint, u32, bool), String> {
    let (label, arity) = predicate_metadata(kind);
    if children.len() < arity {
        let count = if arity == 1 {
            "one child"
        } else {
            "two children"
        };
        return Err(format!("{label}::init(): Must take at least {count}."));
    }
    let mut evaluation = match kind {
        NodeKind::Logical(LogicalOp::And) => BigUint::one(),
        NodeKind::Lnot => BigUint::from(required_child(children, 0)?.evaluate().is_zero()),
        _ => BigUint::zero(),
    };
    let mut depth = 1;
    let mut symbolized = false;
    {
        let mut node = handle.rc().borrow_mut();
        node.width = 1;
        node.evaluation = evaluation.clone();
        node.depth = depth;
        node.symbolized = symbolized;
    }
    for child in children.iter().flatten() {
        if !child.is_logical() {
            let arguments = if matches!(kind, NodeKind::Lnot) {
                "arguments"
            } else {
                "as arguments"
            };
            return Err(format!(
                "{label}::init(): Must take logical nodes {arguments}."
            ));
        }
        child.set_parent(handle);
        symbolized |= child.is_symbolized();
        let truth = !child.evaluate().is_zero();
        evaluation = match kind {
            NodeKind::Logical(LogicalOp::And) => BigUint::from(!evaluation.is_zero() && truth),
            NodeKind::Logical(LogicalOp::Or) => BigUint::from(!evaluation.is_zero() || truth),
            NodeKind::Logical(LogicalOp::Xor) => BigUint::from(!evaluation.is_zero() != truth),
            _ => evaluation,
        };
        depth = depth.max(child.level().wrapping_add(1));
        let mut node = handle.rc().borrow_mut();
        node.evaluation = evaluation.clone();
        node.depth = depth;
        node.symbolized = symbolized;
    }
    Ok((evaluation, depth, symbolized))
}

fn initialize_statement(
    kind: &NodeKind,
    children: &[Option<NodeHandle>],
) -> Result<(u32, BigUint), String> {
    let (label, arity, count) = match kind {
        NodeKind::Assert => ("AssertNode", 1, "one child"),
        NodeKind::Compound => ("CompoundNode", 1, "one child"),
        NodeKind::Declare => ("DeclareNode", 1, "one child"),
        NodeKind::Forall => ("ForallNode", 2, "two children"),
        NodeKind::Let => ("LetNode", 3, "three children"),
        _ => unreachable!("statement initialization dispatch only accepts structural statements"),
    };
    if children.len() < arity {
        return Err(format!("{label}::init(): Must take at least {count}."));
    }
    let first = required_child(children, 0)?;
    match kind {
        NodeKind::Assert => {
            if !first.is_logical() {
                return Err("AssertNode::init(): Must take a logical node as argument.".into());
            }
            Ok((
                first.bitvector_size(),
                first.evaluate() & first.bitvector_mask(),
            ))
        }
        NodeKind::Compound => Ok((0, BigUint::zero())),
        NodeKind::Declare => {
            if !matches!(first.node_type(), NodeType::Variable | NodeType::Array) {
                return Err(
                    "DeclareNode::init(): The child node must be a VARIABLE_NODE or an ARRAY_NODE."
                        .into(),
                );
            }
            Ok((first.bitvector_size(), first.evaluate()))
        }
        NodeKind::Forall => {
            for index in 0..children.len() - 1 {
                if required_child(children, index)?.node_type() != NodeType::Variable {
                    return Err(
                        "ForallNode::init(): Must take a variable node as first arguments.".into(),
                    );
                }
            }
            if !required_child(children, children.len() - 1)?.is_logical() {
                return Err("ForallNode::init(): Must take a logical node as body.".into());
            }
            Ok((1, BigUint::zero()))
        }
        NodeKind::Let => {
            if first.node_type() != NodeType::String {
                return Err("LetNode::init(): The alias node must be a STRING_NODE.".into());
            }
            let body = required_child(children, 2)?;
            Ok((body.bitvector_size(), body.evaluate()))
        }
        _ => unreachable!("validated statement initialization dispatch"),
    }
}

fn string_hash(value: &[u8]) -> BigUint {
    let mut hash = BigUint::from(NodeType::String as u32);
    for (index, byte) in value.iter().copied().enumerate() {
        // The accepted Windows native target uses signed char. Converting a
        // negative char to u512 sign-extends; rotation uses its low nine bits.
        let signed = byte as i8;
        let character = if signed < 0 {
            (BigUint::one() << 512usize) - BigUint::from(signed.unsigned_abs())
        } else {
            BigUint::from(byte)
        };
        hash = rotate_hash(
            character ^ hash.clone() ^ hash2n(hash, index + 1),
            signed as u32,
        );
    }
    rotate_hash(hash, 1)
}

fn initialize_node(handle: &NodeHandle) -> Result<(), String> {
    let (kind, context, children) = {
        let node = handle.rc().borrow();
        (
            node.kind.clone(),
            node.context.clone(),
            node.children.clone(),
        )
    };
    let mut width = 0;
    let mut evaluation = BigUint::zero();
    let mut depth = 1u32;
    let mut symbolized = false;
    let mut logical = false;
    let mut array = false;

    match &kind {
        NodeKind::Assert
        | NodeKind::Compound
        | NodeKind::Declare
        | NodeKind::Forall
        | NodeKind::Let => {
            (width, evaluation) = initialize_statement(&kind, &children)?;
        }
        NodeKind::String(_) => {}
        NodeKind::Array { .. } => {
            array = true;
        }
        NodeKind::Select => {
            if children.len() != 2 {
                return Err("SelectNode::init(): Must take two children.".into());
            }
            let base = required_child(&children, 0)?;
            let index = required_child(&children, 1)?;
            if !base.is_array() {
                return Err("SelectNode::init(): Must take an array as first argument.".into());
            }
            if base.index_size()? != index.bitvector_size() {
                return Err("SelectNode::init(): Size of indexing must be equal.".into());
            }
            let base = dereference(base)?;
            evaluation = BigUint::from(base.select_byte(low_u64(&index.evaluate()))?);
            width = 8;
        }
        NodeKind::Store { .. } => {
            if children.len() != 3 {
                return Err("StoreNode::init(): Must take three children.".into());
            }
            let base = required_child(&children, 0)?;
            let index = required_child(&children, 1)?;
            let value = required_child(&children, 2)?;
            if !base.is_array() {
                return Err("StoreNode::init(): Must take an array as first argument.".into());
            }
            let index_size = base.index_size()?;
            if index_size != index.bitvector_size() {
                return Err(
                    "StoreNode::init(): Size of indexing must be equal to the array indexing size."
                        .into(),
                );
            }
            if value.bitvector_size() != 8 {
                return Err("StoreNode::init(): The stored node must be 8-bit long".into());
            }
            width = 0;
            evaluation = value.evaluate();
            let base = dereference(base)?;
            let mut memory = match &base.rc().borrow().kind {
                NodeKind::Array { memory, .. } | NodeKind::Store { memory, .. } => memory.clone(),
                _ => return Err("StoreNode::init(): Invalid sort".into()),
            };
            memory.insert(low_u64(&index.evaluate()), low_u64(&value.evaluate()) as u8);
            if let NodeKind::Store {
                index_size: stored_index_size,
                memory: stored_memory,
            } = &mut handle.rc().borrow_mut().kind
            {
                *stored_index_size = index_size;
                *stored_memory = memory;
            }
            array = true;
        }
        NodeKind::Comparison(_) | NodeKind::Iff | NodeKind::Ite => {
            let (label, arity) = predicate_metadata(&kind);
            if children.len() < arity {
                let count = if arity == 3 {
                    "three children"
                } else {
                    "two children"
                };
                return Err(format!("{label}::init(): Must take at least {count}."));
            }
            let left = required_child(&children, 0)?;
            let right = required_child(&children, 1)?;
            width = 1;
            evaluation = match &kind {
                NodeKind::Comparison(operation) => {
                    if left.bitvector_size() != right.bitvector_size() {
                        return Err(format!(
                            "{label}::init(): Must take two nodes of same size."
                        ));
                    }
                    if left.is_array() || right.is_array() {
                        return Err(format!(
                            "{label}::init(): Cannot take an array as argument."
                        ));
                    }
                    let ordering = if operation.signed() {
                        evaluated_value(left)?
                            .signed_value()
                            .cmp(&evaluated_value(right)?.signed_value())
                    } else {
                        left.evaluate().cmp(&right.evaluate())
                    };
                    let result = match operation {
                        ComparisonOp::Sge | ComparisonOp::Uge => !ordering.is_lt(),
                        ComparisonOp::Sgt | ComparisonOp::Ugt => ordering.is_gt(),
                        ComparisonOp::Sle | ComparisonOp::Ule => !ordering.is_gt(),
                        ComparisonOp::Slt | ComparisonOp::Ult => ordering.is_lt(),
                        ComparisonOp::Equal => ordering.is_eq(),
                        ComparisonOp::Distinct => !ordering.is_eq(),
                    };
                    BigUint::from(result)
                }
                NodeKind::Iff => {
                    for (child, position) in [(left, "first"), (right, "second")] {
                        if !child.is_logical() {
                            return Err(format!(
                                "IffNode::init(): Must take a logical node as {position} argument."
                            ));
                        }
                    }
                    BigUint::from(left.evaluate().is_zero() == right.evaluate().is_zero())
                }
                NodeKind::Ite => {
                    let otherwise = required_child(&children, 2)?;
                    if !left.is_logical() {
                        return Err(
                            "IteNode::init(): Must take a logical node as first argument.".into(),
                        );
                    }
                    if right.bitvector_size() != otherwise.bitvector_size() {
                        return Err("IteNode::init(): Must take two nodes of same size as 'then' and 'else' branches.".into());
                    }
                    if right.is_array() || otherwise.is_array() {
                        return Err("IteNode::init(): Cannot take an array as argument.".into());
                    }
                    if right.is_logical() != otherwise.is_logical() {
                        return Err("IteNode::init(): Must take either two logical nodes or two bv nodes as 'then' and 'else' branches.".into());
                    }
                    width = right.bitvector_size();
                    logical = right.is_logical();
                    let selected = if left.evaluate().is_zero() {
                        otherwise
                    } else {
                        right
                    };
                    symbolized = left.is_symbolized() || selected.is_symbolized();
                    selected.evaluate()
                }
                _ => unreachable!("checked predicate initializer dispatch"),
            };
        }
        NodeKind::Logical(_) | NodeKind::Lnot => {
            (evaluation, depth, symbolized) = initialize_logic(handle, &kind, &children)?;
            width = 1;
        }
        NodeKind::Bswap
        | NodeKind::Rol
        | NodeKind::Ror
        | NodeKind::Concat
        | NodeKind::Extract
        | NodeKind::Sx
        | NodeKind::Zx => {
            (width, evaluation) = initialize_transform(handle, &kind, &children)?;
        }
        NodeKind::Integer(_) => {}
        NodeKind::BitVector => {
            if children.len() < 2 {
                return Err("BvNode::init(): Must take at least two children.".into());
            }
            let value = children[0]
                .as_ref()
                .ok_or_else(|| {
                    "triton::ast::getInteger(): You must provide an INTEGER_NODE.".to_string()
                })?
                .integer_value()?;
            let size = children[1]
                .as_ref()
                .ok_or_else(|| {
                    "triton::ast::getInteger(): You must provide an INTEGER_NODE.".to_string()
                })?
                .integer_value()?;
            width = low_u32(&size);
            if width == 0 {
                return Err("BvNode::init(): Size cannot be equal to zero.".into());
            }
            if width > 512 {
                return Err(
                    "BvNode::init(): Size cannot be greater than triton::bitsize::max_supported."
                        .into(),
                );
            }
            evaluation = value & mask(width);
        }
        NodeKind::Variable(variable) => {
            let name = variable.borrow().get_name().to_string();
            width = variable.borrow().get_size();
            evaluation = context.borrow().variable_concrete_value(&name)? & mask(width);
            symbolized = true;
        }
        NodeKind::Neg | NodeKind::Not => {
            let (label, operation) = if matches!(kind, NodeKind::Neg) {
                ("BvnegNode", UnaryOp::Neg)
            } else {
                ("BvnotNode", UnaryOp::Not)
            };
            let child = children
                .first()
                .and_then(Option::as_ref)
                .ok_or_else(|| format!("{label}::init(): Must take at least one child."))?;
            if child.is_array() {
                return Err(format!(
                    "{label}::init(): Cannot take an array as argument."
                ));
            }
            width = child.bitvector_size();
            evaluation = evaluated_value(child)?.unary(operation).value().clone();
        }
        NodeKind::Binary(operation) => {
            let name = binary_metadata(*operation).1;
            let label = format!("B{}Node", &name[1..]);
            if children.len() < 2 {
                return Err(format!("{label}::init(): Must take at least two children."));
            }
            let left = children[0]
                .as_ref()
                .ok_or_else(|| format!("{label}::init(): Must take two nodes of same size."))?;
            let right = children[1]
                .as_ref()
                .ok_or_else(|| format!("{label}::init(): Must take two nodes of same size."))?;
            // Pinned BVOR compares the left width to itself, accepting mixed widths.
            if *operation != BinaryOp::Or && left.bitvector_size() != right.bitvector_size() {
                return Err(format!(
                    "{label}::init(): Must take two nodes of same size."
                ));
            }
            if left.is_array() || right.is_array() {
                return Err(format!(
                    "{label}::init(): Cannot take an array as argument."
                ));
            }
            width = left.bitvector_size();
            // Keep the foundation's width-zero INTEGER Add/Xor behavior.
            evaluation = match (width, operation) {
                (0, BinaryOp::Add) => BigUint::zero(),
                (0, BinaryOp::Xor) => left.evaluate() ^ right.evaluate(),
                _ => evaluated_value(left)?
                    .binary(*operation, &evaluated_value(right)?)
                    .map_err(numeric_error)?
                    .value()
                    .clone(),
            };
        }
        NodeKind::Reference(expression) => {
            let root = expression
                .as_ref()
                .and_then(|expression| expression.rc().borrow().root.clone())
                .ok_or_else(|| "SymbolicExpression::getAst(): No AST defined.".to_string())?;
            width = root.bitvector_size();
            evaluation = root.evaluate();
            logical = root.is_logical();
            array = root.is_array();
            symbolized = root.is_symbolized();
            depth = root.level().wrapping_add(1);
        }
    }

    {
        let mut node = handle.rc().borrow_mut();
        node.width = width;
        node.evaluation = evaluation;
        node.depth = depth;
        node.symbolized = symbolized;
        node.logical = logical;
        node.array = array;
    }

    if matches!(&kind, NodeKind::Integer(_)) {
        let NodeKind::Integer(value) = kind else {
            unreachable!()
        };
        let mut hash = BigUint::from(NodeType::Integer as u32) ^ value.clone();
        if !value.bit(0) {
            hash = BigUint::from(NodeType::Integer as u32) ^ value;
        } else {
            hash ^= (BigUint::one() << 64usize) | BigUint::one();
        }
        handle.rc().borrow_mut().hash = hash & mask512();
        return Ok(());
    }

    if let NodeKind::String(value) = &kind {
        handle.rc().borrow_mut().hash = string_hash(value.as_bytes());
        return Ok(());
    }

    if let NodeKind::Reference(Some(expression)) = &kind {
        let root = expression
            .rc()
            .borrow()
            .root
            .clone()
            .ok_or_else(|| "SymbolicExpression::getAst(): No AST defined.".to_string())?;
        root.set_parent(handle);
        let hash = root.get_hash();
        handle.rc().borrow_mut().hash = hash;
        return Ok(());
    }

    if !matches!(
        &kind,
        NodeKind::Variable(_) | NodeKind::Logical(_) | NodeKind::Lnot
    ) {
        for child in &children {
            let Some(child) = child else { continue };
            if matches!(&kind, NodeKind::Concat) && child.is_array() {
                return Err("ConcatNode::init(): Cannot take an array as argument.".into());
            }
            child.set_parent(handle);
            if !matches!(&kind, NodeKind::Ite) {
                symbolized |= child.is_symbolized();
            }
            depth = depth.max(child.level().wrapping_add(1));
            if matches!(&kind, NodeKind::Concat) {
                // Native CONCAT retains each preceding child's links and caches on failure.
                let mut node = handle.rc().borrow_mut();
                node.symbolized = symbolized;
                node.depth = depth;
            }
        }
        let mut node = handle.rc().borrow_mut();
        node.symbolized = symbolized;
        node.depth = depth;
    }

    let (node_type, depth, variable) = {
        let node = handle.rc().borrow();
        let variable = match &node.kind {
            NodeKind::Variable(variable) => Some(variable.clone()),
            _ => None,
        };
        (node.kind.node_type(), node.depth, variable)
    };
    let hash = if let Some(variable) = variable {
        let id = variable.borrow().get_id() as u64 & 511;
        let name = variable.borrow().get_name().to_string();
        let mut hash = BigUint::from(NodeType::Variable as u32);
        let mut index = 1u32;
        for byte in name.bytes() {
            let char_value = if byte.is_ascii() {
                BigUint::from(byte)
            } else {
                let signed = byte as i8 as i64;
                if signed < 0 {
                    (mask512() + BigUint::from(signed.unsigned_abs())) & mask512()
                } else {
                    BigUint::from(signed as u64)
                }
            };
            hash = rotate_hash(
                char_value ^ hash.clone() ^ hash2n(hash, index as usize),
                id as u32,
            );
            index = index.wrapping_add(1);
        }
        rotate_hash(hash, depth)
    } else if children.len() == 1 && !positional_hash(&kind) {
        scaled_child_hash(children[0].as_ref(), node_type as u32, depth)
    } else {
        let mut hash = BigUint::from(node_type as u32) * BigUint::from(children.len());
        for (index, child) in children.iter().enumerate() {
            let child_hash = child
                .as_ref()
                .map(NodeHandle::get_hash)
                .unwrap_or_else(BigUint::zero);
            let factor = if positional_hash(&kind) {
                hash2n(child_hash, index + 1)
            } else {
                child_hash
            };
            hash = (&hash * factor) & mask512();
        }
        rotate_hash(hash, depth)
    };
    handle.rc().borrow_mut().hash = hash;
    Ok(())
}

#[cfg(feature = "verification")]
use serde_json::{Map, Value, json};

#[cfg(feature = "verification")]
fn field<'a>(value: &'a Value, name: &str) -> Result<&'a Value, String> {
    value
        .as_object()
        .and_then(|object| object.get(name))
        .ok_or_else(|| format!("missing field: {name}"))
}

#[cfg(feature = "verification")]
fn text(value: &Value, name: &str) -> Result<String, String> {
    field(value, name)?
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| "invalid text".into())
}

#[cfg(feature = "verification")]
fn number(value: &Value, name: &str) -> Result<u64, String> {
    field(value, name)?
        .as_u64()
        .ok_or_else(|| "invalid integer".into())
}

#[cfg(feature = "verification")]
fn small(value: &Value, name: &str) -> Result<u32, String> {
    u32::try_from(number(value, name)?).map_err(|_| "invalid u32".into())
}

#[cfg(feature = "verification")]
fn signed(value: &Value, name: &str) -> Result<i32, String> {
    i32::try_from(
        field(value, name)?
            .as_i64()
            .ok_or_else(|| "invalid index".to_string())?,
    )
    .map_err(|_| "invalid index".into())
}

#[cfg(feature = "verification")]
fn flag(value: &Value, name: &str) -> Result<bool, String> {
    field(value, name)?
        .as_bool()
        .ok_or_else(|| "invalid bool".into())
}

#[cfg(feature = "verification")]
fn big(value: &Value, name: &str) -> Result<BigUint, String> {
    let value = text(value, name)?;
    if value.len() < 3
        || value.len() > 130
        || !value.starts_with("0x")
        || !value.as_bytes()[2..]
            .iter()
            .all(|digit| digit.is_ascii_digit() || (b'a'..=b'f').contains(digit))
    {
        return Err("invalid u512".into());
    }
    let number = BigUint::parse_bytes(&value.as_bytes()[2..], 16)
        .ok_or_else(|| "invalid u512".to_string())?;
    if number.bits() > 512 {
        return Err("invalid u512".into());
    }
    Ok(number)
}

#[cfg(feature = "verification")]
fn error_value(error: String) -> Value {
    json!({"error": error})
}

#[cfg(feature = "verification")]
fn label(node: &NodeHandle, nodes: &BTreeMap<String, NodeHandle>) -> Value {
    let labels = nodes
        .iter()
        .filter_map(|(name, candidate)| node.ptr_eq(candidate).then_some(name.clone()))
        .collect::<Vec<_>>();
    json!(labels)
}

#[cfg(feature = "verification")]
fn optional_label(node: Option<&NodeHandle>, nodes: &BTreeMap<String, NodeHandle>) -> Value {
    node.map(|node| label(node, nodes)).unwrap_or(Value::Null)
}

#[cfg(feature = "verification")]
fn range_value(bits: &BitsVector) -> Value {
    let maximum = bits.get_max_value();
    json!({
        "high": bits.get_high(),
        "low": bits.get_low(),
        "bits": bits.get_vector_size(),
        "max": hex(&maximum),
        "text": bits.to_string(),
    })
}

#[cfg(feature = "verification")]
fn properties_value(value: &Register) -> Value {
    let properties = value.properties();
    json!({
        "shift": properties.get_shift_type(),
        "shift_value": properties.get_shift_immediate(),
        "shift_register": properties.get_shift_register(),
        "extend": properties.get_extend_type(),
        "extend_size": properties.get_extend_size(),
        "vas": properties.get_vas_type(),
        "vector_index": properties.get_vector_index(),
        "subtracted": properties.is_subtracted(),
    })
}

#[cfg(feature = "verification")]
fn immediate_properties_value(value: &Immediate) -> Value {
    let properties = value.properties();
    json!({
        "shift": properties.get_shift_type(),
        "shift_value": properties.get_shift_immediate(),
        "shift_register": properties.get_shift_register(),
        "extend": properties.get_extend_type(),
        "extend_size": properties.get_extend_size(),
        "vas": properties.get_vas_type(),
        "vector_index": properties.get_vector_index(),
        "subtracted": properties.is_subtracted(),
    })
}

#[cfg(feature = "verification")]
fn register_state(value: &Register) -> Value {
    let mut result = range_value(value);
    if let Some(object) = result.as_object_mut() {
        object.insert("text".into(), json!(value.to_string()));
        object.insert("id".into(), json!(value.get_id().0));
        object.insert("parent".into(), json!(value.get_parent().0));
        object.insert("name".into(), json!(value.get_name()));
        object.insert("mutable".into(), json!(value.is_mutable()));
        object.insert("properties".into(), properties_value(value));
    }
    result
}

#[cfg(feature = "verification")]
fn immediate_state(value: &Immediate) -> Value {
    let mut result = range_value(value);
    if let Some(object) = result.as_object_mut() {
        object.insert("text".into(), json!(value.to_string()));
        object.insert(
            "value".into(),
            json!(hex(&BigUint::from(value.get_value()))),
        );
        object.insert("properties".into(), immediate_properties_value(value));
    }
    result
}

#[cfg(feature = "verification")]
fn set_properties(value: &Value, properties: &mut impl OperandProperties) -> Result<(), String> {
    if value.get("shift").is_some() {
        let shift = small(value, "shift")?;
        if shift > 10 {
            return Err("invalid shift enum".into());
        }
        properties.set_shift_type(shift)?;
    }
    if value.get("shift_value").is_some() {
        properties.set_shift_immediate(small(value, "shift_value")?);
    }
    if value.get("shift_register").is_some() {
        let id = small(value, "shift_register")?;
        if id != 0 && !(288..=1305).contains(&id) {
            return Err("invalid shift register enum".into());
        }
        properties.set_shift_register(id);
    }
    if value.get("extend").is_some() {
        let extend = small(value, "extend")?;
        if extend > 8 {
            return Err("invalid extend enum".into());
        }
        properties.set_extend_type(extend)?;
    }
    if value.get("extend_size").is_some() {
        properties.set_extended_size(small(value, "extend_size")?)?;
    }
    if value.get("vas").is_some() {
        let vas = small(value, "vas")?;
        if vas > 14 {
            return Err("invalid vas enum".into());
        }
        properties.set_vas_type(vas)?;
    }
    if value.get("vector_index").is_some() {
        properties.set_vector_index(signed(value, "vector_index")?);
    }
    if value.get("subtracted").is_some() {
        properties.set_subtracted(flag(value, "subtracted")?);
    }
    Ok(())
}

#[cfg(feature = "verification")]
trait OperandProperties {
    fn set_shift_type(&mut self, value: u32) -> Result<(), String>;
    fn set_shift_immediate(&mut self, value: u32);
    fn set_shift_register(&mut self, value: u32);
    fn set_extend_type(&mut self, value: u32) -> Result<(), String>;
    fn set_extended_size(&mut self, value: u32) -> Result<(), String>;
    fn set_vas_type(&mut self, value: u32) -> Result<(), String>;
    fn set_vector_index(&mut self, value: i32);
    fn set_subtracted(&mut self, value: bool);
}

#[cfg(feature = "verification")]
impl OperandProperties for ferriton_arm_operands_core::ArmOperandProperties {
    fn set_shift_type(&mut self, value: u32) -> Result<(), String> {
        self.set_shift_type(value)
    }
    fn set_shift_immediate(&mut self, value: u32) {
        self.set_shift_immediate(value);
    }
    fn set_shift_register(&mut self, value: u32) {
        self.set_shift_register(value);
    }
    fn set_extend_type(&mut self, value: u32) -> Result<(), String> {
        self.set_extend_type(value)
    }
    fn set_extended_size(&mut self, value: u32) -> Result<(), String> {
        self.set_extended_size(value)
    }
    fn set_vas_type(&mut self, value: u32) -> Result<(), String> {
        self.set_vas_type(value)
    }
    fn set_vector_index(&mut self, value: i32) {
        self.set_vector_index(value);
    }
    fn set_subtracted(&mut self, value: bool) {
        self.set_subtracted(value);
    }
}

#[cfg(feature = "verification")]
fn set_register_properties(value: &Value, register: &mut Register) -> Result<(), String> {
    set_properties(value, register.properties_mut())
}

#[cfg(feature = "verification")]
fn set_immediate_properties(value: &Value, immediate: &mut Immediate) -> Result<(), String> {
    set_properties(value, immediate.properties_mut())
}

#[cfg(feature = "verification")]
fn make_register(value: &Value) -> Result<Register, String> {
    let id = small(value, "id")?;
    let parent = small(value, "parent")?;
    if (id != 0 && !(288..=1305).contains(&id)) || (parent != 0 && !(288..=1305).contains(&parent))
    {
        return Err("invalid ARM register enum".into());
    }
    let mut register = register_value(
        id,
        parent,
        text(value, "name")?,
        small(value, "high")?,
        small(value, "low")?,
        flag(value, "mutable")?,
    )?;
    set_register_properties(value, &mut register)?;
    Ok(register)
}

#[cfg(feature = "verification")]
fn make_immediate(value: &Value) -> Result<Immediate, String> {
    let mut immediate = immediate_value(number(value, "value")?, small(value, "size")?)?;
    set_immediate_properties(value, &mut immediate)?;
    Ok(immediate)
}

#[cfg(feature = "verification")]
fn memory_state(value: &MemoryAccess, nodes: &BTreeMap<String, NodeHandle>) -> Value {
    let mut output = range_value(value.range());
    let lea = value.lea();
    if let Some(object) = output.as_object_mut() {
        object.insert("text".into(), json!(value.to_string()));
        object.insert(
            "address".into(),
            json!(hex(&BigUint::from(value.address()))),
        );
        object.insert(
            "pc_relative".into(),
            json!(hex(&BigUint::from(value.pc_relative()))),
        );
        object.insert("size".into(), json!(value.size()));
        object.insert("segment".into(), register_state(value.segment()));
        object.insert("base".into(), register_state(value.base()));
        object.insert("index".into(), register_state(value.index()));
        object.insert("displacement".into(), immediate_state(value.displacement()));
        object.insert("scale".into(), immediate_state(value.scale()));
        object.insert("lea".into(), optional_label(lea.as_ref(), nodes));
        if let Some(lea) = lea {
            object.insert("lea_value".into(), json!(hex(&lea.evaluate())));
        }
    }
    output
}

#[cfg(feature = "verification")]
fn labels_for_context(
    context: &ContextHandle,
    contexts: &BTreeMap<String, ContextHandle>,
) -> Option<String> {
    contexts
        .iter()
        .find_map(|(key, candidate)| Rc::ptr_eq(context, candidate).then(|| key.clone()))
}

#[cfg(feature = "verification")]
fn node_state(
    value: &NodeHandle,
    render: bool,
    nodes: &BTreeMap<String, NodeHandle>,
    contexts: &BTreeMap<String, ContextHandle>,
) -> Result<Value, String> {
    let (children, width, evaluation, hash, depth, symbolized, logical, array, kind) = {
        let node = value.rc().borrow();
        (
            node.children.clone(),
            node.width,
            node.evaluation.clone(),
            node.hash.clone(),
            node.depth,
            node.symbolized,
            value.is_logical(),
            node.array,
            node.kind.clone(),
        )
    };
    let child_values = children
        .iter()
        .map(|child| match child {
            Some(child) => json!({
                "labels": label(child, nodes),
                "type": child.node_type() as u32,
                "hash": hex(&child.get_hash()),
            }),
            None => json!({"labels": Value::Null}),
        })
        .collect::<Vec<_>>();
    let parents = value.live_parents();
    let mut memberships = Map::new();
    for (name, candidate) in nodes {
        if parents.iter().any(|parent| parent.ptr_eq(candidate)) {
            memberships.insert(name.clone(), Value::Bool(true));
        }
    }
    let mut output = json!({
        "type": value.node_type() as u32,
        "width": width,
        "value": hex(&evaluation),
        "hash": hex(&hash),
        "depth": depth,
        "symbolized": symbolized,
        "logical": logical,
        "array": array,
        "children": child_values,
        "parent_membership": memberships,
        "parent_count": parents.len(),
    });
    let array_state = match &kind {
        NodeKind::Array { index_size, memory } | NodeKind::Store { index_size, memory } => {
            Some((*index_size, memory))
        }
        _ => None,
    };
    if let Some((index_size, memory)) = array_state {
        let mut entries = memory
            .iter()
            .map(|(address, value)| (*address, *value))
            .collect::<Vec<_>>();
        entries.sort_unstable_by_key(|(address, _)| *address);
        output["index_size"] = json!(index_size);
        output["memory"] = Value::Array(
            entries
                .into_iter()
                .map(|(address, value)| {
                    json!({"address": hex(&BigUint::from(address)), "value": value})
                })
                .collect(),
        );
    }
    if width != 0 {
        output["signed"] = json!(value.signed());
        output["mask"] = json!(hex(&mask(width)));
    }
    if let NodeKind::String(value) = &kind {
        output["string"] = json!(value.as_text());
    }
    if let NodeKind::Integer(integer) = kind {
        output["integer"] = json!(hex(&integer));
    }
    if let Some(context) = labels_for_context(&value.context(), contexts) {
        output["context"] = json!(context);
    }
    if render {
        ensure_renderable(value)?;
        output["text"] = match print_node(value) {
            Ok(text) => json!(text),
            Err(error) => error_value(error),
        };
    }
    Ok(output)
}

#[cfg(feature = "verification")]
fn ensure_renderable(root: &NodeHandle) -> Result<(), String> {
    let mut pending = vec![root.clone()];
    let mut seen = HashSet::new();
    while let Some(node) = pending.pop() {
        if !seen.insert(node.identity()) {
            continue;
        }
        let (kind, children) = {
            let value = node.rc().borrow();
            (value.kind.clone(), value.children.clone())
        };
        if (matches!(
            &kind,
            NodeKind::Assert | NodeKind::Declare | NodeKind::Compound
        ) && children.is_empty())
            || (matches!(&kind, NodeKind::Forall) && children.len() < 2)
            || (matches!(&kind, NodeKind::Let) && children.len() < 3)
        {
            return Err("malformed statement printer outside domain".into());
        }
        if matches!(&kind, NodeKind::Forall) {
            for child in &children[..children.len() - 1] {
                if child
                    .as_ref()
                    .is_none_or(|node| node.node_type() != NodeType::Variable)
                {
                    return Err("nonvariable forall binder printing outside domain".into());
                }
            }
        }
        if (matches!(
            &kind,
            NodeKind::Comparison(_) | NodeKind::Iff | NodeKind::Logical(_)
        ) && children.len() < 2)
            || (matches!(&kind, NodeKind::Lnot) && children.is_empty())
            || (matches!(&kind, NodeKind::Ite) && children.len() < 3)
        {
            return Err("malformed predicate printer outside domain".into());
        }
        if (matches!(&kind, NodeKind::Bswap) && children.is_empty())
            || (matches!(
                &kind,
                NodeKind::Rol | NodeKind::Ror | NodeKind::Concat | NodeKind::Sx | NodeKind::Zx
            ) && children.len() < 2)
            || (matches!(&kind, NodeKind::Extract) && children.len() < 3)
        {
            return Err("malformed transform printer outside domain".into());
        }
        if (matches!(&kind, NodeKind::BitVector | NodeKind::Binary(_)) && children.len() < 2)
            || (matches!(&kind, NodeKind::Neg | NodeKind::Not) && children.is_empty())
            || (matches!(&kind, NodeKind::Select) && children.len() < 2)
            || (matches!(&kind, NodeKind::Store { .. }) && children.len() < 3)
        {
            return Err("rendering malformed child counts outside native-defined domain".into());
        }
        for child in children.into_iter().flatten() {
            pending.push(child);
        }
        if let NodeKind::Reference(Some(expression)) = kind
            && let Some(root) = expression.rc().borrow().root.clone()
        {
            pending.push(root);
        }
    }
    Ok(())
}

#[cfg(feature = "verification")]
fn expression_state(expression: &ExpressionHandle, nodes: &BTreeMap<String, NodeHandle>) -> Value {
    let expression = expression.rc().borrow();
    let root = expression.root.clone();
    let attempts = |query: Result<String, String>| match query {
        Ok(value) => json!(value),
        Err(error) => error_value(error),
    };
    let mut output = json!({
        "id": expression.id,
        "type": expression.kind,
        "comment": expression.comment.as_text(),
        "address": hex(&BigUint::from(expression.address)),
        "disassembly": expression.disassembly.as_text(),
        "tainted": expression.tainted,
        "symbolized": expression.is_symbolized(),
        "is_memory": expression.is_memory(),
        "is_register": expression.is_register(),
        "origin_memory": memory_state(&expression.origin_memory, nodes),
        "origin_register": register_state(&expression.origin_register),
    });
    output["root"] = root
        .as_ref()
        .map(|root| label(root, nodes))
        .unwrap_or_else(|| error_value("SymbolicExpression::getAst(): No AST defined.".into()));
    output["formatted_id"] = attempts(expression.formatted_id());
    output["formatted_comment"] = attempts(expression.formatted_comment());
    output["text"] = attempts(expression.formatted_expression());
    output
}

#[cfg(feature = "verification")]
fn registry_variable_state(variable: &VariableHandle) -> Value {
    let variable = variable.borrow();
    json!({
        "id": variable.get_id(), "kind": variable.get_type() as u32,
        "origin": variable.get_origin(), "size": variable.get_size(),
        "name": variable.get_name(), "alias": variable.get_alias(),
        "comment": variable.get_comment(), "text": variable.to_string(),
    })
}

#[cfg(feature = "verification")]
#[derive(Debug)]
enum ExecuteError {
    Transport(String),
    Native(String),
}

#[cfg(feature = "verification")]
impl From<String> for ExecuteError {
    fn from(value: String) -> Self {
        Self::Transport(value)
    }
}

#[cfg(feature = "register_observer")]
enum RegisterCpu {
    Aarch64(ferriton_aarch64_core::Aarch64Cpu),
    Arm32(ferriton_arm32_core::Arm32Cpu),
}

#[cfg(feature = "register_observer")]
impl RegisterCpu {
    fn new(architecture: &str) -> Result<Self, ExecuteError> {
        match architecture {
            "aarch64" => Ok(Self::Aarch64(ferriton_aarch64_core::Aarch64Cpu::new())),
            "arm32" => Ok(Self::Arm32(ferriton_arm32_core::Arm32Cpu::new())),
            _ => Err(ExecuteError::Transport("invalid architecture".into())),
        }
    }

    fn register(&self, name: &str) -> Result<Register, String> {
        let id = match self {
            Self::Aarch64(cpu) => {
                cpu.register(name)
                    .map(|register| register.id())
                    .map_err(|_| {
                        "AArch64Cpu::getRegister(): Invalid register for this architecture."
                            .to_owned()
                    })?
            }
            Self::Arm32(cpu) => cpu
                .register(name)
                .map(|register| register.id())
                .map_err(|_| {
                    "Arm32Cpu::getRegister(): Invalid register for this architecture.".to_owned()
                })?,
        };
        Register::from_cpu(self, RegisterId(id))
    }
}

#[cfg(feature = "register_observer")]
impl RegisterSource for RegisterCpu {
    fn get_register(&self, id: RegisterId) -> Result<Register, String> {
        match self {
            Self::Aarch64(cpu) => cpu.get_register(id),
            Self::Arm32(cpu) => cpu.get_register(id),
        }
    }
}

#[cfg(feature = "register_observer")]
impl RegisterState for RegisterCpu {
    fn register_count(&self) -> usize {
        match self {
            Self::Aarch64(cpu) => RegisterState::register_count(cpu),
            Self::Arm32(cpu) => RegisterState::register_count(cpu),
        }
    }

    fn read_concrete_register_value(&mut self, id: RegisterId) -> Result<BigUint, String> {
        match self {
            Self::Aarch64(cpu) => RegisterState::read_concrete_register_value(cpu, id),
            Self::Arm32(cpu) => RegisterState::read_concrete_register_value(cpu, id),
        }
    }

    fn write_concrete_register_value(
        &mut self,
        id: RegisterId,
        value: &BigUint,
    ) -> Result<(), String> {
        match self {
            Self::Aarch64(cpu) => RegisterState::write_concrete_register_value(cpu, id, value),
            Self::Arm32(cpu) => RegisterState::write_concrete_register_value(cpu, id, value),
        }
    }
}

#[cfg(feature = "verification")]
struct Session {
    contexts: BTreeMap<String, ContextHandle>,
    settings: BTreeMap<String, Rc<RefCell<Modes>>>,
    nodes: BTreeMap<String, NodeHandle>,
    variables: BTreeMap<String, VariableHandle>,
    expressions: BTreeMap<String, ExpressionHandle>,
    memories: BTreeMap<String, MemoryAccess>,
    paths: BTreeMap<String, PathConstraint>,
    managers: BTreeMap<String, PathManager>,
    engines: BTreeMap<String, SymbolicRegistry>,
    #[cfg(feature = "register_observer")]
    register_cpus: BTreeMap<String, Rc<RefCell<RegisterCpu>>>,
    variable_snapshots: BTreeMap<String, BTreeMap<usize, VariableHandle>>,
    expression_snapshots: BTreeMap<String, HashMap<u64, ExpressionHandle>>,
    instructions: BTreeMap<String, Instruction>,
    operands: BTreeMap<String, OperandWrapper>,
    weak_nodes: BTreeMap<String, Weak<RefCell<AstNode>>>,
    weak_contexts: BTreeMap<String, Weak<RefCell<AstContext>>>,
}

#[cfg(feature = "verification")]
impl Session {
    fn new() -> Self {
        Self {
            contexts: BTreeMap::new(),
            settings: BTreeMap::new(),
            nodes: BTreeMap::new(),
            variables: BTreeMap::new(),
            expressions: BTreeMap::new(),
            memories: BTreeMap::new(),
            paths: BTreeMap::new(),
            managers: BTreeMap::new(),
            engines: BTreeMap::new(),
            #[cfg(feature = "register_observer")]
            register_cpus: BTreeMap::new(),
            variable_snapshots: BTreeMap::new(),
            expression_snapshots: BTreeMap::new(),
            instructions: BTreeMap::new(),
            operands: BTreeMap::new(),
            weak_nodes: BTreeMap::new(),
            weak_contexts: BTreeMap::new(),
        }
    }

    fn get<T: Clone>(
        map: &BTreeMap<String, T>,
        value: &Value,
        name: &str,
    ) -> Result<T, ExecuteError> {
        let key = text(value, name)?;
        map.get(&key)
            .cloned()
            .ok_or_else(|| ExecuteError::Transport(format!("unknown handle: {name}")))
    }

    fn optional_node(&self, value: &Value, name: &str) -> Result<Option<NodeHandle>, ExecuteError> {
        if field(value, name)?.is_null() {
            Ok(None)
        } else {
            Self::get(&self.nodes, value, name).map(Some)
        }
    }

    fn acyclic_from(
        &self,
        from: &NodeHandle,
        target: Option<&NodeHandle>,
        expression: Option<usize>,
    ) -> Result<(), ExecuteError> {
        let target_id = target.map(NodeHandle::identity);
        let mut pending = vec![from.clone()];
        let mut seen = HashSet::new();
        while let Some(node) = pending.pop() {
            if Some(node.identity()) == target_id {
                return Err(ExecuteError::Transport(
                    "cyclic graph outside adapter domain".into(),
                ));
            }
            if !seen.insert(node.identity()) {
                continue;
            }
            let (children, reference) = {
                let value = node.rc().borrow();
                let reference = match &value.kind {
                    NodeKind::Reference(expression) => expression.clone(),
                    _ => None,
                };
                (value.children.clone(), reference)
            };
            for child in children.into_iter().flatten() {
                pending.push(child);
            }
            if let Some(reference) = reference {
                if Some(Rc::as_ptr(reference.rc()) as usize) == expression {
                    return Err(ExecuteError::Transport(
                        "cyclic graph outside adapter domain".into(),
                    ));
                }
                let value = reference.rc().borrow();
                if let Some(root) = value.root.clone() {
                    pending.push(root);
                }
                if let Some(lea) = value.origin_memory.lea() {
                    pending.push(lea);
                }
            }
        }
        Ok(())
    }

    fn context(&self, value: &Value, name: &str) -> Result<ContextHandle, ExecuteError> {
        Self::get(&self.contexts, value, name)
    }

    fn expression(&self, value: &Value, name: &str) -> Result<ExpressionHandle, ExecuteError> {
        Self::get(&self.expressions, value, name)
    }

    fn memory(&self, value: &Value, name: &str) -> Result<MemoryAccess, ExecuteError> {
        let key = text(value, name)?;
        self.memories
            .get(&key)
            .cloned()
            .ok_or_else(|| ExecuteError::Transport(format!("unknown handle: {name}")))
    }

    fn put_node(
        &mut self,
        value: &Value,
        name: &str,
        node: NodeHandle,
    ) -> Result<(), ExecuteError> {
        self.nodes.insert(text(value, name)?, node);
        Ok(())
    }

    fn path(&self, op: &Value, name: &str) -> Result<&PathConstraint, ExecuteError> {
        self.paths
            .get(&text(op, name)?)
            .ok_or_else(|| ExecuteError::Transport(format!("unknown handle: {name}")))
    }

    fn path_mut(&mut self, op: &Value) -> Result<&mut PathConstraint, ExecuteError> {
        self.paths
            .get_mut(&text(op, "path")?)
            .ok_or_else(|| ExecuteError::Transport("unknown handle: path".into()))
    }

    fn manager(&self, op: &Value, name: &str) -> Result<&PathManager, ExecuteError> {
        self.managers
            .get(&text(op, name)?)
            .ok_or_else(|| ExecuteError::Transport(format!("unknown handle: {name}")))
    }

    fn manager_mut(&mut self, op: &Value) -> Result<&mut PathManager, ExecuteError> {
        self.managers
            .get_mut(&text(op, "manager")?)
            .ok_or_else(|| ExecuteError::Transport("unknown handle: manager".into()))
    }

    fn manager_state(&self, manager: &PathManager, render: bool) -> Result<Value, ExecuteError> {
        let paths = manager
            .paths()
            .iter()
            .map(|path| self.path_state(path, render))
            .collect::<Result<Vec<_>, _>>()?;
        let predicate = match manager.path_predicate() {
            Ok(node) => node_state(&node, render, &self.nodes, &self.contexts)
                .map_err(ExecuteError::Native)?,
            Err(error) => error_value(error),
        };
        Ok(json!({"size": manager.size(), "paths": paths, "predicate": predicate}))
    }

    fn manager_paths(&self, paths: &[PathConstraint], render: bool) -> Result<Value, ExecuteError> {
        paths
            .iter()
            .map(|path| self.path_state(path, render))
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Array)
    }

    fn manager_nodes(&self, nodes: &[NodeHandle], render: bool) -> Result<Value, ExecuteError> {
        nodes
            .iter()
            .map(|node| node_state(node, render, &self.nodes, &self.contexts))
            .collect::<Result<Vec<_>, _>>()
            .map_err(ExecuteError::Native)
            .map(Value::Array)
    }

    fn path_state(&self, path: &PathConstraint, render: bool) -> Result<Value, ExecuteError> {
        let mut branches = Vec::with_capacity(path.branch_constraints().len());
        for branch in path.branch_constraints() {
            let predicate = branch.predicate();
            branches.push(json!({
                "taken": branch.is_taken(),
                "source": format!("{:#x}", branch.source_address()),
                "destination": format!("{:#x}", branch.destination_address()),
                "predicate_labels": label(predicate, &self.nodes),
                "predicate": node_state(predicate, render, &self.nodes, &self.contexts)?,
            }));
        }
        Ok(json!({
            "thread_id": path.thread_id(),
            "comment": path.comment(),
            "branches": branches,
            "source": path.source_address().map(|value| json!(format!("{value:#x}"))).unwrap_or_else(error_value),
            "taken_address": path.taken_address().map(|value| json!(format!("{value:#x}"))).unwrap_or_else(error_value),
            "taken_predicate": path.taken_predicate().map(|node| label(&node, &self.nodes)).unwrap_or_else(error_value),
            "multiple": path.is_multiple_branches().map(|value| json!(value)).unwrap_or_else(error_value),
        }))
    }

    fn instruction(&self, op: &Value) -> Result<&Instruction, ExecuteError> {
        self.instructions
            .get(&text(op, "instruction")?)
            .ok_or_else(|| ExecuteError::Transport("unknown instruction".into()))
    }

    fn instruction_mut(&mut self, op: &Value) -> Result<&mut Instruction, ExecuteError> {
        self.instructions
            .get_mut(&text(op, "instruction")?)
            .ok_or_else(|| ExecuteError::Transport("unknown instruction".into()))
    }

    fn make_operand(&self, op: &Value) -> Result<OperandWrapper, ExecuteError> {
        Ok(match text(op, "kind")?.as_str() {
            "immediate" => OperandWrapper::from_immediate(&make_immediate(field(op, "value")?)?),
            "memory" => OperandWrapper::from_memory(&self.memory(op, "memory")?),
            "register" => OperandWrapper::from_register(&make_register(field(op, "value")?)?),
            _ => return Err(ExecuteError::Transport("invalid operand kind".into())),
        })
    }

    fn operand_state(&self, operand: &OperandWrapper) -> Value {
        json!({"type": operand.kind() as u32, "size": operand.size(), "bits": operand.bit_size(),
            "high": operand.high(), "low": operand.low(), "text": operand.to_string(),
            "immediate": immediate_state(operand.immediate()), "memory": memory_state(operand.memory(), &self.nodes),
            "register": register_state(operand.register())})
    }

    fn effect_state<T: EffectValue>(
        &self,
        effects: &EffectSet<T>,
        observe: impl Fn(&T) -> Value,
    ) -> Result<Value, ExecuteError> {
        let mut rows = Vec::with_capacity(effects.len());
        for group in effects.groups() {
            let mut members = BTreeMap::new();
            for entry in group.members() {
                let labels = optional_label(entry.node(), &self.nodes);
                // Verification-only labelled membership projection, never a production tie order.
                // Use the seam's stdlib repr only for tied groups, including arbitrary Unicode labels.
                let key = if group.len() == 1 {
                    String::new()
                } else if labels.is_null() {
                    "None".to_owned()
                } else {
                    use pyo3::prelude::*;
                    let names = labels
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str);
                    Python::initialize();
                    Python::attach(|py| -> PyResult<String> {
                        pyo3::types::PyList::new(py, names.collect::<Vec<_>>())?
                            .repr()?
                            .extract()
                    })
                    .map_err(|error| ExecuteError::Transport(error.to_string()))?
                };
                let node = entry
                    .node()
                    .map(|node| node_state(node, false, &self.nodes, &self.contexts))
                    .transpose()
                    .map_err(ExecuteError::Transport)?;
                let row = json!({"value": observe(entry.value()), "node": node, "labels": labels});
                if members.insert(key, row).is_some() {
                    return Err(ExecuteError::Transport(
                        "unlabelled tied nodes outside observation domain".into(),
                    ));
                }
            }
            rows.extend(members.into_values());
        }
        Ok(Value::Array(rows))
    }

    fn instruction_state(&self, value: &Instruction) -> Result<Value, ExecuteError> {
        let expressions = value
            .expressions()
            .iter()
            .map(|expression| {
                let labels = self
                    .expressions
                    .iter()
                    .filter_map(|(name, candidate)| {
                        Rc::ptr_eq(expression.rc(), candidate.rc()).then_some(name)
                    })
                    .collect::<Vec<_>>();
                json!({"labels": labels, "value": expression_state(expression, &self.nodes)})
            })
            .collect::<Vec<_>>();
        Ok(json!({
            "address": format!("{:#x}", value.address()), "next_address": format!("{:#x}", value.next_address()),
            "thread_id": value.thread_id(), "architecture": value.architecture(), "type": value.instruction_type(),
            "prefix": value.prefix(), "condition": value.condition(), "size": value.size(),
            "opcode_buffer": value.opcode_buffer(), "disassembly": value.disassembly(), "text": value.to_string(),
            "branch": value.is_branch(), "control_flow": value.is_control_flow(), "condition_taken": value.is_condition_taken(),
            "tainted": value.is_tainted(), "symbolized": value.is_symbolized(), "memory_read": value.is_memory_read(),
            "memory_write": value.is_memory_write(), "prefixed": value.is_prefixed(), "write_back": value.is_write_back(),
            "update_flag": value.is_update_flag(), "thumb": value.is_thumb(),
            "operands": value.operands().iter().map(|op| self.operand_state(op)).collect::<Vec<_>>(),
            "expressions": expressions, "undefined": value.undefined_registers().map(register_state).collect::<Vec<_>>(),
            "loads": self.effect_state(value.loads(), |memory| memory_state(memory, &self.nodes))?,
            "stores": self.effect_state(value.stores(), |memory| memory_state(memory, &self.nodes))?,
            "reads": self.effect_state(value.reads(), register_state)?, "writes": self.effect_state(value.writes(), register_state)?,
            "immediates": self.effect_state(value.immediates(), immediate_state)?,
        }))
    }

    fn opcode_bytes(op: &Value) -> Result<Vec<u8>, ExecuteError> {
        let bytes = field(op, "value")?
            .as_array()
            .ok_or_else(|| ExecuteError::Transport("invalid opcode transport".into()))?;
        if bytes.len() > 17 {
            return Err(ExecuteError::Transport("invalid opcode transport".into()));
        }
        bytes
            .iter()
            .map(|value| {
                value
                    .as_u64()
                    .and_then(|n| u8::try_from(n).ok())
                    .ok_or_else(|| ExecuteError::Transport("invalid byte".into()))
            })
            .collect()
    }

    fn engine(&mut self, op: &Value) -> Result<&mut SymbolicRegistry, ExecuteError> {
        self.engines
            .get_mut(&text(op, "engine")?)
            .ok_or_else(|| ExecuteError::Transport("unknown handle: engine".into()))
    }

    #[cfg(feature = "register_observer")]
    fn register_cpu(&self, op: &Value) -> Result<Rc<RefCell<RegisterCpu>>, ExecuteError> {
        self.register_cpus
            .get(&text(op, "engine")?)
            .cloned()
            .ok_or_else(|| ExecuteError::Transport("unknown handle: engine".into()))
    }

    #[cfg(feature = "register_observer")]
    fn register_state(&mut self, op: &Value) -> Result<Value, ExecuteError> {
        let cpu_owner = self.register_cpu(op)?;
        let mut cpu = cpu_owner.borrow_mut();
        let register = cpu
            .register(&text(op, "name")?)
            .map_err(ExecuteError::Native)?;
        let concrete = cpu
            .read_concrete_register_value(register.get_id())
            .map_err(ExecuteError::Native)?;
        let expression = self
            .engine(op)?
            .symbolic_register(&*cpu, &register)
            .map_err(ExecuteError::Native)?;
        let expression_id = expression.as_ref().map(ExpressionHandle::id);
        let expression_value = expression
            .as_ref()
            .map(|expression| expression_state(expression, &self.nodes));
        Ok(json!({
            "id": register.get_id().0,
            "parent": register.get_parent().0,
            "name": register.get_name(),
            "bits": register.get_bit_size(),
            "high": register.get_high(),
            "low": register.get_low(),
            "size": register.get_size(),
            "mutable": register.is_mutable(),
            "concrete": hex(&concrete),
            "expression_id": expression_id,
            "expression": expression_value,
            "symbolized": expression.as_ref().is_some_and(ExpressionHandle::is_symbolized),
        }))
    }

    fn execute_registry(&mut self, op: &Value, action: &str) -> Result<Value, ExecuteError> {
        match action {
            "engine" => {
                let arch = text(op, "arch")?;
                let modes = Self::get(&self.settings, op, "ctx")?;
                let context = self.context(op, "ctx")?;
                match arch.as_str() {
                    "null" => return Err(ExecuteError::Native(
                        "SymbolicEngine::SymbolicEngine(): The architecture pointer must be valid."
                            .into(),
                    )),
                    "arm32" | "aarch64" => (),
                    _ => return Err("invalid architecture".to_owned().into()),
                }
                let key = text(op, "key")?;
                self.engines
                    .insert(key.clone(), SymbolicRegistry::new(modes, context));
                #[cfg(feature = "register_observer")]
                self.register_cpus
                    .insert(key, Rc::new(RefCell::new(RegisterCpu::new(&arch)?)));
            }
            "engine_copy" => {
                let key = text(op, "key")?;
                let copy = self.engine(op)?.clone();
                #[cfg(feature = "register_observer")]
                let cpu = self.register_cpu(op)?;
                self.engines.insert(key.clone(), copy);
                #[cfg(feature = "register_observer")]
                self.register_cpus.insert(key, cpu);
            }
            "engine_assign" => {
                let key = text(op, "engine")?;
                let source_key = text(op, "source")?;
                let copy = self
                    .engines
                    .get(&source_key)
                    .cloned()
                    .ok_or_else(|| ExecuteError::Transport("unknown handle: source".into()))?;
                #[cfg(feature = "register_observer")]
                let cpu = self
                    .register_cpus
                    .get(&source_key)
                    .cloned()
                    .ok_or_else(|| ExecuteError::Transport("unknown handle: source".into()))?;
                self.engines
                    .get_mut(&key)
                    .ok_or_else(|| ExecuteError::Transport("unknown handle: engine".into()))?
                    .assign_from(&copy);
                #[cfg(feature = "register_observer")]
                self.register_cpus.insert(key, cpu);
            }
            "engine_drop" => {
                let key = text(op, "key")?;
                self.engines.remove(&key);
                #[cfg(feature = "register_observer")]
                self.register_cpus.remove(&key);
            }
            "engine_new_variable" => {
                let kind = match small(op, "kind")? {
                    0 => VariableKind::Memory,
                    1 => VariableKind::Register,
                    2 => VariableKind::Undefined,
                    _ => return Err("invalid variable kind".to_owned().into()),
                };
                let variable = self
                    .engine(op)?
                    .new_variable(
                        kind,
                        number(op, "origin")?,
                        small(op, "size")?,
                        text(op, "alias")?,
                    )
                    .map_err(ExecuteError::Native)?;
                self.variables.insert(text(op, "key")?, variable);
            }
            "engine_get_variable" => {
                let engine = self.engine(op)?;
                let variable = if op.get("name").is_some() {
                    engine.variable_by_name(&text(op, "name")?)
                } else {
                    let id = usize::try_from(number(op, "id")?)
                        .map_err(|_| "invalid usize".to_owned())?;
                    engine.variable(id)
                }
                .map_err(ExecuteError::Native)?;
                let state = registry_variable_state(&variable);
                if op.get("key").is_some() {
                    self.variables.insert(text(op, "key")?, variable);
                }
                return Ok(state);
            }
            "engine_variable_state" => {
                return Ok(registry_variable_state(&Self::get(
                    &self.variables,
                    op,
                    "var",
                )?));
            }
            "engine_same_variable" => {
                let left = Self::get(&self.variables, op, "var")?;
                let right = Self::get(&self.variables, op, "other")?;
                return Ok(json!(Rc::ptr_eq(&left, &right)));
            }
            "engine_variables" => {
                let snapshot = self.engine(op)?.variables();
                let ids: Vec<_> = snapshot.keys().copied().collect();
                if op.get("key").is_some() {
                    self.variable_snapshots.insert(text(op, "key")?, snapshot);
                }
                return Ok(json!(ids));
            }
            "engine_concrete_get" | "engine_concrete_set" => {
                let variable = Self::get(&self.variables, op, "var")?;
                if variable.borrow().get_type() != VariableKind::Undefined {
                    return Err("concrete synchronization outside domain".to_owned().into());
                }
                let engine = self.engine(op)?;
                if action == "engine_concrete_get" {
                    let value = engine
                        .concrete_variable_value(&variable)
                        .map_err(ExecuteError::Native)?;
                    return Ok(json!(hex(&value)));
                }
                engine
                    .set_concrete_variable_value(&variable, big(op, "value")?)
                    .map_err(ExecuteError::Native)?;
            }
            #[cfg(feature = "register_observer")]
            "engine_register_set_concrete" => {
                let cpu_owner = self.register_cpu(op)?;
                let mut cpu = cpu_owner.borrow_mut();
                let register = cpu
                    .register(&text(op, "name")?)
                    .map_err(ExecuteError::Native)?;
                cpu.write_concrete_register_value(register.get_id(), &big(op, "value")?)
                    .map_err(ExecuteError::Native)?;
            }
            #[cfg(feature = "register_observer")]
            "engine_register_state" => return self.register_state(op),
            #[cfg(feature = "register_observer")]
            "engine_register_ast" => {
                let cpu_owner = self.register_cpu(op)?;
                let mut cpu = cpu_owner.borrow_mut();
                let register = cpu
                    .register(&text(op, "name")?)
                    .map_err(ExecuteError::Native)?;
                let node = self
                    .engine(op)?
                    .register_ast(&mut *cpu, &register)
                    .map_err(ExecuteError::Native)?;
                return node_state(&node, true, &self.nodes, &self.contexts)
                    .map_err(ExecuteError::Native);
            }
            #[cfg(feature = "register_observer")]
            "engine_register_symbolized" => {
                let cpu_owner = self.register_cpu(op)?;
                let cpu = cpu_owner.borrow();
                let register = cpu
                    .register(&text(op, "name")?)
                    .map_err(ExecuteError::Native)?;
                return Ok(json!(
                    self.engine(op)?
                        .is_register_symbolized(&*cpu, &register)
                        .map_err(ExecuteError::Native)?
                ));
            }
            #[cfg(feature = "register_observer")]
            #[cfg(feature = "register_observer")]
            "engine_registers" => {
                let cpu_owner = self.register_cpu(op)?;
                let cpu = cpu_owner.borrow();
                let mut ids: Vec<_> = self
                    .engine(op)?
                    .symbolic_registers(&*cpu)
                    .keys()
                    .map(|id| id.0)
                    .collect();
                ids.sort_unstable();
                return Ok(json!(ids));
            }
            #[cfg(feature = "register_observer")]
            "engine_registers_concretize_all" => {
                let cpu_owner = self.register_cpu(op)?;
                let cpu = cpu_owner.borrow();
                self.engine(op)?.concretize_all_registers(&*cpu);
            }
            #[cfg(feature = "register_observer")]
            "engine_register_concretize" => {
                let cpu_owner = self.register_cpu(op)?;
                let cpu = cpu_owner.borrow();
                let register = cpu
                    .register(&text(op, "name")?)
                    .map_err(ExecuteError::Native)?;
                self.engine(op)?.concretize_register(&*cpu, &register);
            }
            #[cfg(feature = "register_observer")]
            "engine_symbolize_register" => {
                let cpu_owner = self.register_cpu(op)?;
                let mut cpu = cpu_owner.borrow_mut();
                let register = cpu
                    .register(&text(op, "name")?)
                    .map_err(ExecuteError::Native)?;
                let variable = self
                    .engine(op)?
                    .symbolize_register(&mut *cpu, &register, text(op, "alias")?)
                    .map_err(ExecuteError::Native)?;
                let state = registry_variable_state(&variable);
                if op.get("key").is_some() {
                    self.variables.insert(text(op, "key")?, variable);
                }
                return Ok(state);
            }
            #[cfg(feature = "register_observer")]
            "engine_assign_register" => {
                let expression = self.expression(op, "expr")?;
                let cpu_owner = self.register_cpu(op)?;
                let mut cpu = cpu_owner.borrow_mut();
                let register = cpu
                    .register(&text(op, "name")?)
                    .map_err(ExecuteError::Native)?;
                let concrete = self
                    .engine(op)?
                    .assign_register_expression(&mut *cpu, &expression, &register)
                    .map_err(ExecuteError::Native)?;
                if let Some(value) = concrete {
                    cpu.write_concrete_register_value(register.get_id(), &value)
                        .map_err(ExecuteError::Native)?;
                }
            }
            "engine_new_expression" => {
                let kind = small(op, "type")?;
                if kind > VOLATILE_EXPRESSION {
                    return Err("invalid expression type".to_owned().into());
                }
                let root = self.optional_node(op, "node")?;
                let engine = self.engine(op)?;
                if engine
                    .paths
                    .modes
                    .borrow()
                    .is_mode_enabled(AST_OPTIMIZATIONS)
                {
                    let mut current = root
                        .clone()
                        .ok_or_else(|| "null root outside AST optimization domain".to_owned())?;
                    let mut depth = 0;
                    while let Some(child) = extension_value_child(&current)? {
                        depth += 1;
                        if depth > 256 {
                            return Err("invalid AST optimization input".to_owned().into());
                        }
                        current = child;
                    }
                }
                let expression = engine
                    .new_expression(root.as_ref(), kind, text(op, "comment")?)
                    .map_err(ExecuteError::Native)?;
                self.expressions.insert(text(op, "key")?, expression);
            }
            "engine_remove_volatile" => {
                let expression = self.expression(op, "expr")?;
                self.engine(op)?.remove_volatile(&expression)?;
            }
            "engine_get_expression" => {
                let expression = self
                    .engine(op)?
                    .expression(number(op, "id")?)
                    .map_err(ExecuteError::Native)?;
                let state = expression_state(&expression, &self.nodes);
                if op.get("key").is_some() {
                    self.expressions.insert(text(op, "key")?, expression);
                }
                return Ok(state);
            }
            "engine_same_expression" => {
                return Ok(json!(Rc::ptr_eq(
                    self.expression(op, "expr")?.rc(),
                    self.expression(op, "other")?.rc()
                )));
            }
            "engine_hold_root" => {
                let root = self
                    .expression(op, "expr")?
                    .root()
                    .map_err(ExecuteError::Native)?;
                self.put_node(op, "key", root)?;
            }
            "engine_expression_exists" => {
                return Ok(json!(self.engine(op)?.expression_exists(number(op, "id")?)));
            }
            "engine_expressions" | "engine_slice" => {
                let snapshot = if action == "engine_slice" {
                    let expression = if field(op, "expr")?.is_null() {
                        None
                    } else {
                        Some(self.expression(op, "expr")?)
                    };
                    self.engine(op)?;
                    SymbolicRegistry::slice_expressions(expression.as_ref())
                        .map_err(ExecuteError::Native)?
                } else {
                    self.engine(op)?.expressions()
                };
                let mut ids: Vec<_> = snapshot.keys().copied().collect();
                ids.sort_unstable();
                if op.get("key").is_some() {
                    self.expression_snapshots.insert(text(op, "key")?, snapshot);
                }
                return Ok(json!(ids));
            }
            "engine_tainted" => {
                let mut ids: Vec<_> = self
                    .engine(op)?
                    .tainted_expressions()
                    .iter()
                    .map(ExpressionHandle::id)
                    .collect();
                if op.get("raw_order").is_none() || !flag(op, "raw_order")? {
                    ids.sort_unstable();
                }
                return Ok(json!(ids));
            }
            "engine_drop_snapshot" => {
                let key = text(op, "key")?;
                self.variable_snapshots.remove(&key);
                self.expression_snapshots.remove(&key);
            }
            "engine_symbolize" => {
                let variable = self
                    .engine(op)?
                    .symbolize_expression(number(op, "id")?, small(op, "size")?, text(op, "alias")?)
                    .map_err(ExecuteError::Native)?;
                self.variables.insert(text(op, "key")?, variable);
            }
            "engine_path_push" => {
                let node = Self::get(&self.nodes, op, "node")?;
                self.engine(op)?
                    .path_manager_mut()
                    .push_node(&node, text(op, "comment")?)
                    .map_err(ExecuteError::Native)?;
            }
            "engine_path_pop" => self.engine(op)?.path_manager_mut().pop(),
            "engine_path_state" => {
                let manager = self
                    .engines
                    .get(&text(op, "engine")?)
                    .ok_or_else(|| "unknown handle: engine".to_owned())?;
                return self.manager_state(manager.path_manager(), false);
            }
            _ => return Err("unknown symbolic registry operation".to_owned().into()),
        }
        Ok(Value::Null)
    }

    fn execute(&mut self, op: &Value) -> Result<Value, ExecuteError> {
        let action = text(op, "op")?;
        if action == "engine" || action.starts_with("engine_") {
            return self.execute_registry(op, &action);
        }
        match action.as_str() {
            "instruction" => {
                let mut value = if op.get("value").is_some() {
                    Instruction::new(&Self::opcode_bytes(op)?).map_err(ExecuteError::Native)?
                } else {
                    Instruction::default()
                };
                if op.get("address").is_some() {
                    value.set_address(number(op, "address")?);
                }
                if op.get("thread").is_some() {
                    value.set_thread_id(small(op, "thread")?);
                }
                self.instructions.insert(text(op, "key")?, value);
                Ok(Value::Null)
            }
            "instruction_state" => self.instruction_state(self.instruction(op)?),
            "instruction_copy" => {
                let mut value = self.instruction(op)?.clone();
                value.set_thumb(flag(op, "thumb")?);
                self.instructions.insert(text(op, "key")?, value);
                Ok(Value::Null)
            }
            "instruction_assign" => {
                let source = Self::get(&self.instructions, op, "source")?;
                self.instruction_mut(op)?.assign_from(&source);
                Ok(Value::Null)
            }
            "instruction_clear" => {
                self.instruction_mut(op)?.clear();
                Ok(Value::Null)
            }
            "instruction_opcode" => {
                let bytes = Self::opcode_bytes(op)?;
                self.instruction_mut(op)?
                    .set_opcode(&bytes)
                    .map_err(ExecuteError::Native)?;
                Ok(Value::Null)
            }
            "instruction_number" => {
                let slot = text(op, "slot")?;
                if slot == "address" {
                    let n = number(op, "value")?;
                    self.instruction_mut(op)?.set_address(n);
                } else {
                    let n = small(op, "value")?;
                    let value = self.instruction_mut(op)?;
                    match slot.as_str() {
                        "thread" => value.set_thread_id(n),
                        "size" => value.set_size(n),
                        "type" => value.set_instruction_type(n),
                        "architecture" if n <= 6 => value.set_architecture(n),
                        "prefix" if n <= 4 => value.set_prefix(n),
                        "condition" if n <= 15 => value.set_condition(n),
                        _ => {
                            return Err(ExecuteError::Transport(
                                "invalid instruction number slot or enum".into(),
                            ));
                        }
                    }
                }
                Ok(Value::Null)
            }
            "instruction_flag" => {
                let slot = text(op, "slot")?;
                let n = flag(op, "value")?;
                let value = self.instruction_mut(op)?;
                match slot.as_str() {
                    "thumb" => value.set_thumb(n),
                    "branch" => value.set_branch(n),
                    "control_flow" => value.set_control_flow(n),
                    "condition_taken" => value.set_condition_taken(n),
                    "tainted" => value.set_taint(n),
                    "write_back" => value.set_write_back(n),
                    "update_flag" => value.set_update_flag(n),
                    _ => {
                        return Err(ExecuteError::Transport(
                            "invalid instruction flag slot".into(),
                        ));
                    }
                }
                Ok(Value::Null)
            }
            "instruction_disassembly" => {
                let text = text(op, "value")?;
                self.instruction_mut(op)?.set_disassembly(text);
                Ok(Value::Null)
            }
            "instruction_taint" => {
                self.instruction_mut(op)?.recompute_taint();
                Ok(Value::Null)
            }
            "instruction_expression" => {
                let expression = if field(op, "expr")?.is_null() {
                    None
                } else {
                    Some(self.expression(op, "expr")?)
                };
                self.instruction_mut(op)?
                    .add_symbolic_expression(expression.as_ref())
                    .map_err(ExecuteError::Native)?;
                Ok(Value::Null)
            }
            "instruction_get_expression" => {
                let index = small(op, "index")? as usize;
                let expression = self
                    .instruction(op)?
                    .expressions()
                    .get(index)
                    .cloned()
                    .ok_or_else(|| ExecuteError::Transport("invalid expression index".into()))?;
                self.expressions.insert(text(op, "key")?, expression);
                Ok(Value::Null)
            }
            "instruction_operand" => {
                let operand = Self::get(&self.operands, op, "operand")?;
                self.instruction_mut(op)?.operands_mut().push(operand);
                Ok(Value::Null)
            }
            "instruction_get_operand" => {
                let index = small(op, "index")? as usize;
                let operand = self
                    .instruction(op)?
                    .operands()
                    .get(index)
                    .cloned()
                    .ok_or_else(|| ExecuteError::Transport("invalid operand index".into()))?;
                self.operands.insert(text(op, "key")?, operand);
                Ok(Value::Null)
            }
            "instruction_clear_expressions" => {
                self.instruction_mut(op)?.expressions_mut().clear();
                Ok(Value::Null)
            }
            "instruction_clear_operands" => {
                self.instruction_mut(op)?.operands_mut().clear();
                Ok(Value::Null)
            }
            "instruction_effect" => {
                let slot = text(op, "slot")?;
                let node = self.optional_node(op, "node")?;
                match slot.as_str() {
                    "load" | "store" => {
                        let memory = self.memory(op, "memory")?;
                        let value = self.instruction_mut(op)?;
                        if slot == "load" {
                            value.loads_mut().insert(&memory, node.as_ref());
                        } else {
                            value.stores_mut().insert(&memory, node.as_ref());
                        }
                    }
                    "read" | "write" => {
                        let register = make_register(field(op, "value")?)?;
                        let value = self.instruction_mut(op)?;
                        if slot == "read" {
                            value.reads_mut().insert(&register, node.as_ref());
                        } else {
                            value.writes_mut().insert(&register, node.as_ref());
                        }
                    }
                    "immediate" => {
                        let immediate = make_immediate(field(op, "value")?)?;
                        self.instruction_mut(op)?
                            .immediates_mut()
                            .insert(&immediate, node.as_ref());
                    }
                    _ => return Err(ExecuteError::Transport("invalid effect slot".into())),
                }
                Ok(Value::Null)
            }
            "instruction_remove" => {
                let slot = text(op, "slot")?;
                match slot.as_str() {
                    "load" | "store" => {
                        let memory = self.memory(op, "memory")?;
                        let value = self.instruction_mut(op)?;
                        if slot == "load" {
                            value.loads_mut().remove(&memory);
                        } else {
                            value.stores_mut().remove(&memory);
                        }
                    }
                    "read" | "write" | "undefined" => {
                        let register = make_register(field(op, "value")?)?;
                        let value = self.instruction_mut(op)?;
                        match slot.as_str() {
                            "read" => value.reads_mut().remove(&register),
                            "write" => value.writes_mut().remove(&register),
                            _ => value.remove_undefined_register(&register),
                        }
                    }
                    "immediate" => {
                        let immediate = make_immediate(field(op, "value")?)?;
                        self.instruction_mut(op)?
                            .immediates_mut()
                            .remove(&immediate);
                    }
                    _ => return Err(ExecuteError::Transport("invalid removal slot".into())),
                }
                Ok(Value::Null)
            }
            "instruction_undefined" => {
                let register = make_register(field(op, "value")?)?;
                self.instruction_mut(op)?.set_undefined_register(&register);
                Ok(Value::Null)
            }
            "instruction_query" => {
                let value = self.instruction(op)?;
                let operand = Self::get(&self.operands, op, "operand")?;
                Ok(
                    json!({"read": value.is_read_from(&operand), "write": value.is_write_to(&operand)}),
                )
            }
            "drop_instruction" => {
                self.instructions.remove(&text(op, "key")?);
                Ok(Value::Null)
            }
            "expression_taint" => {
                self.expression(op, "expr")?.set_tainted(flag(op, "value")?);
                Ok(Value::Null)
            }
            "operand" => {
                let value = self.make_operand(op)?;
                self.operands.insert(text(op, "key")?, value);
                Ok(Value::Null)
            }
            "operand_copy" => {
                let value = Self::get(&self.operands, op, "operand")?;
                self.operands.insert(text(op, "key")?, value);
                Ok(Value::Null)
            }
            "operand_assign" => {
                let value = Self::get(&self.operands, op, "source")?;
                let target = self
                    .operands
                    .get_mut(&text(op, "operand")?)
                    .ok_or_else(|| ExecuteError::Transport("unknown operand".into()))?;
                *target = value;
                Ok(Value::Null)
            }
            "operand_set" => {
                let source = self.make_operand(op)?;
                let target = self
                    .operands
                    .get_mut(&text(op, "operand")?)
                    .ok_or_else(|| ExecuteError::Transport("unknown operand".into()))?;
                match source.kind() {
                    OperandType::Immediate => target.set_immediate(source.immediate()),
                    OperandType::Memory => target.set_memory(source.memory()),
                    OperandType::Register => target.set_register(source.register()),
                }
                Ok(Value::Null)
            }
            "operand_state" => Ok(self.operand_state(&Self::get(&self.operands, op, "operand")?)),
            "operand_compare" => {
                let a = Self::get(&self.operands, op, "left")?;
                let b = Self::get(&self.operands, op, "right")?;
                Ok(
                    json!({"equal": a == b, "less": a.is_less_than(&b), "reverse_less": b.is_less_than(&a)}),
                )
            }
            "drop_operand" => {
                self.operands.remove(&text(op, "key")?);
                Ok(Value::Null)
            }
            "context" => {
                let key = text(op, "key")?;
                let modes = if let Some(name) = op.get("share_modes").and_then(Value::as_str) {
                    self.settings.get(name).cloned().ok_or_else(|| {
                        ExecuteError::Transport("unknown handle: share_modes".into())
                    })?
                } else {
                    AstContext::default_modes()
                };
                self.settings.insert(key.clone(), modes.clone());
                self.contexts.insert(key, AstContext::shared(modes));
                Ok(Value::Null)
            }
            "context_assign" => {
                let context = self.context(op, "ctx")?;
                let source = self.context(op, "source")?;
                let settings = self
                    .settings
                    .get(&text(op, "source")?)
                    .cloned()
                    .ok_or_else(|| ExecuteError::Transport("unknown handle: source".into()))?;
                let source_snapshot = {
                    let source = source.borrow();
                    AstContext {
                        modes: source.modes.clone(),
                        representation: source.representation,
                        anchors: source.anchors.clone(),
                        variables: source
                            .variables
                            .iter()
                            .map(|(key, entry)| {
                                (
                                    key.clone(),
                                    VariableEntry {
                                        node: entry.node.clone(),
                                        value: entry.value.clone(),
                                    },
                                )
                            })
                            .collect(),
                    }
                };
                context.borrow_mut().assign_from(&source_snapshot);
                self.settings.insert(text(op, "ctx")?, settings);
                Ok(Value::Null)
            }
            "mode" => {
                let id = small(op, "id")?;
                let mode = Mode::ALL
                    .get(id as usize)
                    .copied()
                    .ok_or_else(|| ExecuteError::Transport("invalid mode enum".into()))?;
                let enabled = flag(op, "enabled")?;
                let key = text(op, "ctx")?;
                self.settings
                    .get(&key)
                    .ok_or_else(|| ExecuteError::Transport("unknown handle: ctx".into()))?
                    .borrow_mut()
                    .set_mode(mode, enabled);
                Ok(Value::Null)
            }
            "representation" => {
                let id = small(op, "id")?;
                if id > 3 {
                    return Err(ExecuteError::Transport(
                        "invalid representation enum".into(),
                    ));
                }
                let context = self.context(op, "ctx")?;
                context
                    .borrow_mut()
                    .set_representation(id)
                    .map_err(ExecuteError::Native)?;
                Ok(Value::Null)
            }
            "variable" => {
                let kind = match small(op, "type")? {
                    0 => VariableKind::Memory,
                    1 => VariableKind::Register,
                    2 => VariableKind::Undefined,
                    _ => return Err(ExecuteError::Transport("invalid variable enum".into())),
                };
                let variable = SymbolicVariable::new(
                    kind,
                    number(op, "origin")?,
                    number(op, "id")? as usize,
                    small(op, "size")?,
                    text(op, "alias")?,
                )
                .map_err(ExecuteError::Native)?;
                let mut variable = variable;
                variable.set_comment(text(op, "comment")?);
                self.variables
                    .insert(text(op, "key")?, Rc::new(RefCell::new(variable)));
                Ok(Value::Null)
            }
            "variable_alias" => {
                let name = text(op, "var")?;
                let variable = self
                    .variables
                    .get(&name)
                    .ok_or_else(|| ExecuteError::Transport("unknown handle: var".into()))?;
                variable.borrow_mut().set_alias(text(op, "value")?);
                Ok(Value::Null)
            }
            "node" => {
                let context = self.context(op, "ctx")?;
                let node = match text(op, "kind")?.as_str() {
                    "string" => AstContext::string(&context, text(op, "value")?),
                    "array" => AstContext::array(&context, small(op, "index_size")?),
                    "select" => {
                        let array = Self::get(&self.nodes, op, "array")?;
                        if op.get("index_node").is_some() {
                            let index = Self::get(&self.nodes, op, "index_node")?;
                            AstContext::select_node(&context, &array, &index)
                        } else {
                            AstContext::select(
                                &context,
                                &array,
                                BigUint::from(number(op, "index")?),
                            )
                        }
                        .map_err(ExecuteError::Native)?
                    }
                    "store" => {
                        let array = Self::get(&self.nodes, op, "array")?;
                        let value = Self::get(&self.nodes, op, "expr")?;
                        if op.get("index_node").is_some() {
                            let index = Self::get(&self.nodes, op, "index_node")?;
                            AstContext::store_node(&context, &array, &index, &value)
                        } else {
                            AstContext::store(
                                &context,
                                &array,
                                BigUint::from(number(op, "index")?),
                                &value,
                            )
                        }
                        .map_err(ExecuteError::Native)?
                    }
                    "assert" => AstContext::assert_(&context, &Self::get(&self.nodes, op, "node")?)
                        .map_err(ExecuteError::Native)?,
                    "declare" => {
                        AstContext::declare(&context, &Self::get(&self.nodes, op, "node")?)
                            .map_err(ExecuteError::Native)?
                    }
                    "let" => AstContext::let_(
                        &context,
                        text(op, "alias")?,
                        &Self::get(&self.nodes, op, "bound")?,
                        &Self::get(&self.nodes, op, "body")?,
                    )
                    .map_err(ExecuteError::Native)?,
                    "compound" | "forall" => {
                        let parts = field(op, "children")?
                            .as_array()
                            .ok_or_else(|| ExecuteError::Transport("invalid children".into()))?
                            .iter()
                            .map(|label| {
                                label
                                    .as_str()
                                    .and_then(|key| self.nodes.get(key))
                                    .cloned()
                                    .ok_or_else(|| ExecuteError::Transport("invalid label".into()))
                            })
                            .collect::<Result<Vec<_>, _>>()?;
                        if op.get("list").is_some() {
                            flag(op, "list")?;
                        }
                        if text(op, "kind")? == "compound" {
                            AstContext::compound(&context, &parts)
                        } else {
                            AstContext::forall(
                                &context,
                                &parts,
                                &Self::get(&self.nodes, op, "body")?,
                            )
                        }
                        .map_err(ExecuteError::Native)?
                    }
                    "sge" | "sgt" | "sle" | "slt" | "uge" | "ugt" | "ule" | "ult" | "equal"
                    | "distinct" => {
                        let operation = match text(op, "kind")?.as_str() {
                            "sge" => ComparisonOp::Sge,
                            "sgt" => ComparisonOp::Sgt,
                            "sle" => ComparisonOp::Sle,
                            "slt" => ComparisonOp::Slt,
                            "uge" => ComparisonOp::Uge,
                            "ugt" => ComparisonOp::Ugt,
                            "ule" => ComparisonOp::Ule,
                            "ult" => ComparisonOp::Ult,
                            "equal" => ComparisonOp::Equal,
                            _ => ComparisonOp::Distinct,
                        };
                        AstContext::comparison(
                            &context,
                            operation,
                            &Self::get(&self.nodes, op, "left")?,
                            &Self::get(&self.nodes, op, "right")?,
                        )
                        .map_err(ExecuteError::Native)?
                    }
                    "iff" => AstContext::iff(
                        &context,
                        &Self::get(&self.nodes, op, "left")?,
                        &Self::get(&self.nodes, op, "right")?,
                    )
                    .map_err(ExecuteError::Native)?,
                    "ite" => AstContext::ite(
                        &context,
                        &Self::get(&self.nodes, op, "if")?,
                        &Self::get(&self.nodes, op, "then")?,
                        &Self::get(&self.nodes, op, "else")?,
                    )
                    .map_err(ExecuteError::Native)?,
                    "lnot" => AstContext::lnot(&context, &Self::get(&self.nodes, op, "node")?)
                        .map_err(ExecuteError::Native)?,
                    "land" | "lor" | "lxor" => {
                        let operation = match text(op, "kind")?.as_str() {
                            "land" => LogicalOp::And,
                            "lor" => LogicalOp::Or,
                            _ => LogicalOp::Xor,
                        };
                        if let Some(labels) = op.get("children") {
                            let labels = labels.as_array().ok_or_else(|| {
                                ExecuteError::Transport("invalid children".into())
                            })?;
                            let parts = labels
                                .iter()
                                .map(|label| {
                                    let label = label.as_str().ok_or_else(|| {
                                        ExecuteError::Transport("invalid label".into())
                                    })?;
                                    self.nodes.get(label).cloned().ok_or_else(|| {
                                        ExecuteError::Transport("unknown handle: key".into())
                                    })
                                })
                                .collect::<Result<Vec<_>, _>>()?;
                            if op.get("list").is_some() {
                                flag(op, "list")?;
                            }
                            AstContext::logical_many(&context, operation, &parts)
                        } else {
                            let left = Self::get(&self.nodes, op, "left")?;
                            let right = Self::get(&self.nodes, op, "right")?;
                            AstContext::predicate_node(
                                &context,
                                &left.context(),
                                NodeKind::Logical(operation),
                                vec![left, right],
                            )
                        }
                        .map_err(ExecuteError::Native)?
                    }
                    "bswap" => {
                        let child = Self::get(&self.nodes, op, "node")?;
                        if child.bitvector_size() == 0 {
                            return Err(ExecuteError::Transport(
                                "width-zero bswap outside domain".into(),
                            ));
                        }
                        AstContext::bswap(&context, &child).map_err(ExecuteError::Native)?
                    }
                    "rol" | "ror" => {
                        let child = Self::get(&self.nodes, op, "node")?;
                        if child.bitvector_size() == 0 {
                            return Err(ExecuteError::Transport(
                                "width-zero rotation outside domain".into(),
                            ));
                        }
                        let right = text(op, "kind")? == "ror";
                        if op.get("rot").is_some() {
                            let count = small(op, "rot")?;
                            if right {
                                AstContext::bvror(&context, &child, count)
                            } else {
                                AstContext::bvrol(&context, &child, count)
                            }
                        } else {
                            let count = Self::get(&self.nodes, op, "rotation")?;
                            if right {
                                AstContext::bvror_node(&context, &child, &count)
                            } else {
                                AstContext::bvrol_node(&context, &child, &count)
                            }
                        }
                        .map_err(ExecuteError::Native)?
                    }
                    "concat" => if let Some(labels) = op.get("children") {
                        let parts = labels
                            .as_array()
                            .ok_or_else(|| ExecuteError::Transport("invalid children".into()))?
                            .iter()
                            .map(|label| {
                                label
                                    .as_str()
                                    .and_then(|key| self.nodes.get(key))
                                    .cloned()
                                    .ok_or_else(|| ExecuteError::Transport("invalid label".into()))
                            })
                            .collect::<Result<Vec<_>, _>>()?;
                        if op.get("list").is_some() {
                            let _ = flag(op, "list")?;
                        }
                        AstContext::concat_many(&context, &parts)
                    } else {
                        AstContext::concat(
                            &context,
                            &Self::get(&self.nodes, op, "left")?,
                            &Self::get(&self.nodes, op, "right")?,
                        )
                    }
                    .map_err(ExecuteError::Native)?,
                    "extract" => AstContext::extract(
                        &context,
                        small(op, "high")?,
                        small(op, "low")?,
                        &Self::get(&self.nodes, op, "node")?,
                    )
                    .map_err(ExecuteError::Native)?,
                    "sx" | "zx" => {
                        let child = Self::get(&self.nodes, op, "node")?;
                        let extension = small(op, "size_ext")?;
                        if text(op, "kind")? == "sx" {
                            AstContext::sx(&context, extension, &child)
                        } else {
                            AstContext::zx(&context, extension, &child)
                        }
                        .map_err(ExecuteError::Native)?
                    }
                    "integer" => AstContext::integer(&context, big(op, "value")?),
                    "bv" => AstContext::bitvector(&context, big(op, "value")?, small(op, "size")?)
                        .map_err(ExecuteError::Native)?,
                    "variable" => {
                        let variable = Self::get(&self.variables, op, "var")?;
                        AstContext::variable(&context, variable).map_err(ExecuteError::Native)?
                    }
                    "reference" => {
                        let expression = self.expression(op, "expr")?;
                        AstContext::reference(&context, expression).map_err(ExecuteError::Native)?
                    }
                    "neg" | "not" => {
                        let child = Self::get(&self.nodes, op, "node")?;
                        let operation = if text(op, "kind")? == "neg" {
                            UnaryOp::Neg
                        } else {
                            UnaryOp::Not
                        };
                        AstContext::unary(&context, operation, &child)
                            .map_err(ExecuteError::Native)?
                    }
                    "add" | "xor" | "and" | "or" | "sub" | "mul" | "nand" | "nor" | "xnor"
                    | "shl" | "lshr" | "ashr" | "udiv" | "urem" | "sdiv" | "srem" | "smod" => {
                        let left = Self::get(&self.nodes, op, "left")?;
                        let right = Self::get(&self.nodes, op, "right")?;
                        let operation = match text(op, "kind")?.as_str() {
                            "add" => BinaryOp::Add,
                            "xor" => BinaryOp::Xor,
                            "and" => BinaryOp::And,
                            "or" => BinaryOp::Or,
                            "sub" => BinaryOp::Sub,
                            "mul" => BinaryOp::Mul,
                            "nand" => BinaryOp::Nand,
                            "nor" => BinaryOp::Nor,
                            "xnor" => BinaryOp::Xnor,
                            "shl" => BinaryOp::Shl,
                            "lshr" => BinaryOp::Lshr,
                            "ashr" => BinaryOp::Ashr,
                            "udiv" => BinaryOp::Udiv,
                            "urem" => BinaryOp::Urem,
                            "sdiv" => BinaryOp::Sdiv,
                            "srem" => BinaryOp::Srem,
                            "smod" => BinaryOp::Smod,
                            _ => {
                                return Err(ExecuteError::Transport(
                                    "unsupported node kind".into(),
                                ));
                            }
                        };
                        AstContext::binary(&context, operation, &left, &right)
                            .map_err(ExecuteError::Native)?
                    }
                    _ => return Err(ExecuteError::Transport("unsupported node kind".into())),
                };
                self.put_node(op, "key", node)?;
                Ok(Value::Null)
            }
            "node_state" => {
                let node = Self::get(&self.nodes, op, "node")?;
                let render = op
                    .get("render")
                    .map(|_| flag(op, "render"))
                    .transpose()?
                    .unwrap_or(false);
                if render {
                    ensure_renderable(&node).map_err(ExecuteError::Transport)?;
                }
                node_state(&node, render, &self.nodes, &self.contexts)
                    .map_err(ExecuteError::Transport)
            }
            "alias" => {
                let node = Self::get(&self.nodes, op, "node")?;
                self.put_node(op, "key", node)?;
                Ok(Value::Null)
            }
            "child" => {
                let node = Self::get(&self.nodes, op, "node")?;
                let index = small(op, "index")? as usize;
                let child = node
                    .children()
                    .get(index)
                    .ok_or_else(|| ExecuteError::Transport("invalid child lookup".into()))?
                    .clone()
                    .ok_or_else(|| ExecuteError::Transport("invalid child lookup".into()))?;
                self.put_node(op, "key", child)?;
                Ok(Value::Null)
            }
            "set_child" | "add_child" => {
                let node = Self::get(&self.nodes, op, "node")?;
                let child = self.optional_node(op, "child")?;
                if let Some(child) = &child {
                    self.acyclic_from(child, Some(&node), None)?;
                }
                if action == "set_child" {
                    node.set_child(small(op, "index")?, child.as_ref())
                        .map_err(ExecuteError::Native)?;
                } else {
                    let Some(child) = child else {
                        return Err(ExecuteError::Transport(
                            "null addChild outside domain".into(),
                        ));
                    };
                    node.add_child(&child);
                }
                Ok(Value::Null)
            }
            "resize_children" => {
                let node = Self::get(&self.nodes, op, "node")?;
                node.resize_children(small(op, "count")? as usize)
                    .map_err(ExecuteError::Transport)?;
                Ok(Value::Null)
            }
            "init" => {
                let node = Self::get(&self.nodes, op, "node")?;
                node.init(flag(op, "parents")?)
                    .map_err(ExecuteError::Native)?;
                Ok(Value::Null)
            }
            "parent_add" | "parent_remove" => {
                let node = Self::get(&self.nodes, op, "node")?;
                let parent = Self::get(&self.nodes, op, "parent")?;
                if action == "parent_add" {
                    node.set_parent(&parent);
                } else {
                    node.remove_parent(&parent);
                }
                Ok(Value::Null)
            }
            "compare" => {
                let left = Self::get(&self.nodes, op, "left")?;
                let right = Self::get(&self.nodes, op, "right")?;
                Ok(json!({
                    "identity": left.ptr_eq(&right),
                    "equal": left.equal_to(&right),
                    "concrete_type": left.has_same_concrete_value_and_type_as(&right),
                    "replace_without_update": left.can_replace_without_update(&right),
                }))
            }
            "duplicate" | "unroll" | "dereference" => {
                let node = Self::get(&self.nodes, op, "node")?;
                let copied = match action.as_str() {
                    "duplicate" => duplicate(&node, false),
                    "unroll" => duplicate(&node, true),
                    _ => dereference(&node),
                }
                .map_err(ExecuteError::Native)?;
                self.put_node(op, "key", copied)?;
                Ok(Value::Null)
            }
            "variable_update" => {
                let context = self.context(op, "ctx")?;
                AstContext::update_variable(&context, &text(op, "name")?, big(op, "value")?)
                    .map_err(ExecuteError::Native)?;
                Ok(Value::Null)
            }
            "variable_init" => {
                let context = self.context(op, "ctx")?;
                let node = self.optional_node(op, "node")?;
                context
                    .borrow_mut()
                    .init_variable(text(op, "name")?, big(op, "value")?, node.as_ref())
                    .map_err(ExecuteError::Native)?;
                Ok(Value::Null)
            }
            "variable_value" => {
                let context = self.context(op, "ctx")?;
                let value = context
                    .borrow()
                    .variable_value(&text(op, "name")?)
                    .map_err(ExecuteError::Native)?;
                Ok(json!(hex(&value)))
            }
            "variable_node" => {
                let context = self.context(op, "ctx")?;
                let node = context
                    .borrow()
                    .variable_node(&text(op, "name")?)
                    .map_err(ExecuteError::Native)?;
                Ok(optional_label(node.as_ref(), &self.nodes))
            }
            "integer_value" => {
                let node = Self::get(&self.nodes, op, "node")?;
                Ok(json!(hex(&node
                    .integer_value()
                    .map_err(ExecuteError::Native)?)))
            }
            "path_constraint" => {
                self.paths.insert(text(op, "key")?, PathConstraint::new());
                Ok(Value::Null)
            }
            "path_manager" => {
                let key = text(op, "key")?;
                let context = self.context(op, "ctx")?;
                let modes = self
                    .settings
                    .get(&text(op, "ctx")?)
                    .cloned()
                    .ok_or_else(|| ExecuteError::Transport("unknown handle: ctx".into()))?;
                self.managers.insert(key, PathManager::new(modes, context));
                Ok(Value::Null)
            }
            "path_manager_copy" => {
                let manager = self.manager(op, "manager")?.clone();
                self.managers.insert(text(op, "key")?, manager);
                Ok(Value::Null)
            }
            "path_manager_assign" => {
                let source = self.manager(op, "source")?.clone();
                *self.manager_mut(op)? = source;
                Ok(Value::Null)
            }
            "path_manager_state" => {
                let render = op
                    .get("render")
                    .map(|_| flag(op, "render"))
                    .transpose()?
                    .unwrap_or(true);
                let manager = self.manager(op, "manager")?.clone();
                self.manager_state(&manager, render)
            }
            "path_manager_range" => {
                let render = op
                    .get("render")
                    .map(|_| flag(op, "render"))
                    .transpose()?
                    .unwrap_or(true);
                let start = usize::try_from(number(op, "start")?)
                    .map_err(|_| ExecuteError::Transport("invalid range".into()))?;
                let end = usize::try_from(number(op, "end")?)
                    .map_err(|_| ExecuteError::Transport("invalid range".into()))?;
                let manager = self.manager(op, "manager")?;
                match manager.paths_in_range(start, end) {
                    Ok(paths) => Ok(json!({"result": self.manager_paths(&paths, render)?})),
                    Err(error) => Ok(json!({"result": error_value(error)})),
                }
            }
            "path_manager_thread" => {
                let render = op
                    .get("render")
                    .map(|_| flag(op, "render"))
                    .transpose()?
                    .unwrap_or(true);
                let thread = small(op, "thread")?;
                let manager = self.manager(op, "manager")?;
                let paths = manager.paths_of_thread(thread);
                self.manager_paths(&paths, render)
            }
            "path_manager_reachable" => {
                let render = op
                    .get("render")
                    .map(|_| flag(op, "render"))
                    .transpose()?
                    .unwrap_or(true);
                let address = number(op, "address")?;
                let manager = self.manager(op, "manager")?;
                match manager.predicates_to_reach_address(address) {
                    Ok(nodes) => Ok(json!({"result": self.manager_nodes(&nodes, render)?})),
                    Err(error) => Ok(json!({"result": error_value(error)})),
                }
            }
            "path_manager_push_path" => {
                let path = self.path(op, "path")?.clone();
                self.manager_mut(op)?.push_path(&path);
                Ok(Value::Null)
            }
            "path_manager_push_node" => {
                let node = Self::get(&self.nodes, op, "node")?;
                let comment = text(op, "comment")?;
                self.manager_mut(op)?
                    .push_node(&node, comment)
                    .map_err(ExecuteError::Native)?;
                Ok(Value::Null)
            }
            "path_manager_push_expr" => {
                let instruction = self.instruction(op)?.clone();
                let expression = self.expression(op, "expr")?.clone();
                self.manager_mut(op)?
                    .push_expression(&instruction, &expression)
                    .map_err(ExecuteError::Native)?;
                Ok(Value::Null)
            }
            "path_manager_pop" => {
                self.manager_mut(op)?.pop();
                Ok(Value::Null)
            }
            "path_manager_clear" => {
                self.manager_mut(op)?.clear();
                Ok(Value::Null)
            }
            "path_manager_drop" => {
                self.managers.remove(&text(op, "key")?);
                Ok(Value::Null)
            }
            "path_copy" => {
                let copy = self.path(op, "path")?.clone();
                self.paths.insert(text(op, "key")?, copy);
                Ok(Value::Null)
            }
            "path_assign" => {
                let source = self.path(op, "source")?.clone();
                self.path_mut(op)?.assign_from(&source);
                Ok(Value::Null)
            }
            "path_add" => {
                let predicate = self.optional_node(op, "node")?;
                let taken = flag(op, "taken")?;
                let source = number(op, "source")?;
                let destination = number(op, "destination")?;
                self.path_mut(op)?
                    .add_branch_constraint(taken, source, destination, predicate.as_ref())
                    .map_err(ExecuteError::Native)?;
                Ok(Value::Null)
            }
            "path_thread" => {
                let value = small(op, "value")?;
                self.path_mut(op)?.set_thread_id(value);
                Ok(Value::Null)
            }
            "path_comment" => {
                let value = text(op, "value")?;
                self.path_mut(op)?.set_comment(value);
                Ok(Value::Null)
            }
            "path_state" => {
                let render = op
                    .get("render")
                    .map(|_| flag(op, "render"))
                    .transpose()?
                    .unwrap_or(false);
                self.path_state(self.path(op, "path")?, render)
            }
            "path_taken_node" => {
                let node = self
                    .path(op, "path")?
                    .taken_predicate()
                    .map_err(ExecuteError::Native)?;
                self.put_node(op, "key", node)?;
                Ok(Value::Null)
            }
            "path_branch_node" => {
                let index = small(op, "index")? as usize;
                let node = self
                    .path(op, "path")?
                    .branch_constraints()
                    .get(index)
                    .ok_or_else(|| ExecuteError::Transport("invalid branch lookup".into()))?
                    .predicate()
                    .clone();
                self.put_node(op, "key", node)?;
                Ok(Value::Null)
            }
            "drop_path_constraint" => {
                self.paths.remove(&text(op, "key")?);
                Ok(Value::Null)
            }
            "node_index_size" => {
                let node = Self::get(&self.nodes, op, "node")?;
                Ok(match node.index_size() {
                    Ok(index_size) => json!({"result": index_size}),
                    Err(error) => json!({"result": {"error": error}}),
                })
            }
            "array_select_direct" => {
                let node = dereference(&Self::get(&self.nodes, op, "node")?)
                    .map_err(ExecuteError::Native)?;
                let value = node.select_byte(low_u64(&big(op, "value")?)).map_err(|_| {
                    ExecuteError::Transport("direct select requires ARRAY or STORE".into())
                })?;
                Ok(json!(value))
            }
            "array_store_direct" => {
                let node = dereference(&Self::get(&self.nodes, op, "node")?)
                    .map_err(ExecuteError::Native)?;
                if node.node_type() != NodeType::Array {
                    return Err(ExecuteError::Transport(
                        "direct store requires ARRAY".into(),
                    ));
                }
                node.store_byte(number(op, "address")?, number(op, "value")? as u8)
                    .map_err(ExecuteError::Transport)?;
                Ok(Value::Null)
            }
            "string_value" => {
                let node = Self::get(&self.nodes, op, "node")?;
                node.string_value()
                    .map(Value::String)
                    .map_err(ExecuteError::Transport)
            }
            "extract" | "search" => {
                let node = Self::get(&self.nodes, op, "node")?;
                let output = if action == "extract" {
                    let unroll = flag(op, "unroll")?;
                    let reverse = flag(op, "reverse")?;
                    extract_nodes(&node, unroll, reverse).map_err(ExecuteError::Native)?
                } else {
                    let requested = small(op, "type")?;
                    if !matches!(
                        requested,
                        0 | 7
                            | 137
                            | 139
                            | 191
                            | 229
                            | 241
                            | 3
                            | 149
                            | 157
                            | 179
                            | 199
                            | 233
                            | 257
                            | 263
                            | 269
                    ) {
                        return Err(ExecuteError::Transport("unsupported search enum".into()));
                    }
                    search_nodes(&node, requested).map_err(ExecuteError::Native)?
                };
                output
                    .iter()
                    .map(|node| node_state(node, false, &self.nodes, &self.contexts))
                    .collect::<Result<Vec<_>, _>>()
                    .map(Value::Array)
                    .map_err(ExecuteError::Transport)
            }
            "expression" => {
                let root = self.optional_node(op, "node")?;
                if small(op, "type")? > 2 {
                    return Err(ExecuteError::Transport("invalid expression enum".into()));
                }
                self.expressions.insert(
                    text(op, "key")?,
                    SymbolicExpression::new(
                        root,
                        number(op, "id")?,
                        small(op, "type")?,
                        text(op, "comment")?,
                    ),
                );
                Ok(Value::Null)
            }
            "expression_state" => {
                let expression = self.expression(op, "expr")?;
                if let Some(root) = expression.rc().borrow().root.clone() {
                    ensure_renderable(&root).map_err(ExecuteError::Transport)?;
                }
                Ok(expression_state(&expression, &self.nodes))
            }
            "expression_copy" => {
                let expression = self.expression(op, "expr")?;
                self.expressions.insert(
                    text(op, "key")?,
                    SymbolicExpression::copy_construct(&expression),
                );
                Ok(Value::Null)
            }
            "expression_assign" => {
                let expression = self.expression(op, "expr")?;
                let source = self.expression(op, "source")?;
                if !Rc::ptr_eq(expression.rc(), source.rc()) {
                    let target_id = Rc::as_ptr(expression.rc()) as usize;
                    let (source_root, origin_lea) = {
                        let source = source.rc().borrow();
                        (source.root.clone(), source.origin_memory.lea())
                    };
                    if let Some(root) = &source_root {
                        self.acyclic_from(root, None, Some(target_id))?;
                    }
                    if let Some(root) = &origin_lea {
                        self.acyclic_from(root, None, Some(target_id))?;
                    }
                    let source_copy = SymbolicExpression::copy_construct(&source);
                    let source_copy = source_copy.rc().borrow();
                    expression.rc().borrow_mut().copy_assign_from(&source_copy);
                }
                Ok(Value::Null)
            }
            "expression_ast" => {
                let expression = self.expression(op, "expr")?;
                let Some(root) = self.optional_node(op, "node")? else {
                    return Err(ExecuteError::Transport(
                        "null setAst outside native-defined domain".into(),
                    ));
                };
                self.acyclic_from(&root, None, Some(Rc::as_ptr(expression.rc()) as usize))?;
                SymbolicExpression::set_root(&expression, &root).map_err(ExecuteError::Native)?;
                Ok(Value::Null)
            }
            "expression_new_ast" => {
                let expression = self.expression(op, "expr")?;
                let root = expression.rc().borrow().root.clone().ok_or_else(|| {
                    ExecuteError::Native("SymbolicExpression::getNewAst(): No AST defined.".into())
                })?;
                self.put_node(
                    op,
                    "key",
                    duplicate(&root, false).map_err(ExecuteError::Native)?,
                )?;
                Ok(Value::Null)
            }
            "expression_comment"
            | "expression_address"
            | "expression_tainted"
            | "expression_disassembly"
            | "expression_type" => {
                let expression = self.expression(op, "expr")?;
                match action.as_str() {
                    "expression_comment" => {
                        expression.rc().borrow_mut().set_comment(text(op, "value")?)
                    }
                    "expression_address" => expression
                        .rc()
                        .borrow_mut()
                        .set_address(number(op, "value")?),
                    "expression_tainted" => {
                        expression.rc().borrow_mut().set_tainted(flag(op, "value")?)
                    }
                    "expression_disassembly" => expression
                        .rc()
                        .borrow_mut()
                        .set_disassembly(text(op, "value")?),
                    _ => {
                        let kind = small(op, "value")?;
                        if kind > 2 {
                            return Err(ExecuteError::Transport("invalid expression enum".into()));
                        }
                        expression.rc().borrow_mut().set_type(kind);
                    }
                }
                Ok(Value::Null)
            }
            "expression_memory" => {
                let expression = self.expression(op, "expr")?;
                let memory = self.memory(op, "memory")?;
                if let Some(lea) = memory.lea() {
                    self.acyclic_from(&lea, None, Some(Rc::as_ptr(expression.rc()) as usize))?;
                }
                expression.rc().borrow_mut().set_origin_memory(&memory);
                Ok(Value::Null)
            }
            "expression_register" => {
                let expression = self.expression(op, "expr")?;
                let register =
                    make_register(field(op, "value")?).map_err(ExecuteError::Transport)?;
                expression.rc().borrow_mut().set_origin_register(&register);
                Ok(Value::Null)
            }
            "memory" => {
                let memory = if op.get("address").is_some() {
                    MemoryAccess::new(number(op, "address")?, small(op, "size")?)
                        .map_err(ExecuteError::Native)?
                } else {
                    MemoryAccess::default()
                };
                self.memories.insert(text(op, "key")?, memory);
                Ok(Value::Null)
            }
            "memory_copy" => {
                let memory = self.memory(op, "memory")?;
                self.memories.insert(text(op, "key")?, memory);
                Ok(Value::Null)
            }
            "memory_assign" => {
                let memory = text(op, "memory")?;
                if !self.memories.contains_key(&memory) {
                    return Err(ExecuteError::Transport("unknown handle: memory".into()));
                }
                let source = self.memory(op, "source")?;
                self.memories.insert(memory, source);
                Ok(Value::Null)
            }
            "memory_state" => {
                let memory = self.memory(op, "memory")?;
                Ok(memory_state(&memory, &self.nodes))
            }
            "memory_compare" => {
                let left = self.memory(op, "left")?;
                let right = self.memory(op, "right")?;
                Ok(json!({
                    "equal": left == right,
                    "less": left.is_less_than(&right),
                    "reverse_less": right.is_less_than(&left),
                    "overlap": left.is_overlap_with(&right),
                    "reverse_overlap": right.is_overlap_with(&left),
                }))
            }
            "memory_address" | "memory_pc" => {
                let name = text(op, "memory")?;
                let memory = self
                    .memories
                    .get_mut(&name)
                    .ok_or_else(|| ExecuteError::Transport("unknown handle: memory".into()))?;
                let value = number(op, "value")?;
                if action == "memory_address" {
                    memory.set_address(value);
                } else {
                    memory.set_pc_relative(value);
                }
                Ok(Value::Null)
            }
            "memory_lea" => {
                let name = text(op, "memory")?;
                if !self.memories.contains_key(&name) {
                    return Err(ExecuteError::Transport("unknown handle: memory".into()));
                }
                let node = self.optional_node(op, "node")?;
                self.memories
                    .get_mut(&name)
                    .expect("checked memory handle")
                    .set_lea(node.as_ref());
                Ok(Value::Null)
            }
            "memory_bits" | "memory_high" | "memory_low" => {
                let name = text(op, "memory")?;
                let memory = self
                    .memories
                    .get_mut(&name)
                    .ok_or_else(|| ExecuteError::Transport("unknown handle: memory".into()))?;
                let result = match action.as_str() {
                    "memory_bits" => memory
                        .range_mut()
                        .set_bits(small(op, "high")?, small(op, "low")?),
                    "memory_high" => memory.range_mut().set_high(small(op, "value")?),
                    _ => memory.range_mut().set_low(small(op, "value")?),
                };
                result.map_err(ExecuteError::Native)?;
                Ok(Value::Null)
            }
            "memory_register" => {
                let name = text(op, "memory")?;
                let slot = text(op, "slot")?;
                let register =
                    make_register(field(op, "value")?).map_err(ExecuteError::Transport)?;
                let memory = self
                    .memories
                    .get_mut(&name)
                    .ok_or_else(|| ExecuteError::Transport("unknown handle: memory".into()))?;
                let target = match slot.as_str() {
                    "base" => memory.base_mut(),
                    "index" => memory.index_mut(),
                    "segment" => memory.segment_mut(),
                    _ => return Err(ExecuteError::Transport("invalid register slot".into())),
                };
                *target = register;
                Ok(Value::Null)
            }
            "memory_immediate" => {
                let name = text(op, "memory")?;
                let slot = text(op, "slot")?;
                let immediate =
                    make_immediate(field(op, "value")?).map_err(ExecuteError::Transport)?;
                let memory = self
                    .memories
                    .get_mut(&name)
                    .ok_or_else(|| ExecuteError::Transport("unknown handle: memory".into()))?;
                match slot.as_str() {
                    "scale" => *memory.scale_mut() = immediate,
                    "displacement" => *memory.displacement_mut() = immediate,
                    _ => return Err(ExecuteError::Transport("invalid immediate slot".into())),
                }
                Ok(Value::Null)
            }
            "memory_nested" => self.memory_nested(op),
            "watch_node" => {
                let node = Self::get(&self.nodes, op, "node")?;
                self.weak_nodes
                    .insert(text(op, "key")?, Rc::downgrade(node.rc()));
                Ok(Value::Null)
            }
            "watch_context" => {
                let context = self.context(op, "ctx")?;
                self.weak_contexts
                    .insert(text(op, "key")?, Rc::downgrade(&context));
                Ok(Value::Null)
            }
            "alive_node" => {
                let key = text(op, "key")?;
                let node = self
                    .weak_nodes
                    .get(&key)
                    .ok_or_else(|| ExecuteError::Transport("unknown handle: key".into()))?;
                Ok(json!(node.upgrade().is_some()))
            }
            "alive_context" => {
                let key = text(op, "key")?;
                let context = self
                    .weak_contexts
                    .get(&key)
                    .ok_or_else(|| ExecuteError::Transport("unknown handle: key".into()))?;
                Ok(json!(context.upgrade().is_some()))
            }
            "garbage" => {
                let context = self.context(op, "ctx")?;
                context.borrow_mut().garbage();
                Ok(Value::Null)
            }
            "drop_node" => {
                self.nodes.remove(&text(op, "key")?);
                Ok(Value::Null)
            }
            "drop_expression" => {
                self.expressions.remove(&text(op, "key")?);
                Ok(Value::Null)
            }
            "drop_context" => {
                let key = text(op, "key")?;
                self.contexts.remove(&key);
                self.settings.remove(&key);
                Ok(Value::Null)
            }
            "drop_variable" => {
                self.variables.remove(&text(op, "key")?);
                Ok(Value::Null)
            }
            "drop_memory" => {
                self.memories.remove(&text(op, "key")?);
                Ok(Value::Null)
            }
            _ => Err(ExecuteError::Transport("unknown operation".into())),
        }
    }

    fn memory_nested(&mut self, op: &Value) -> Result<Value, ExecuteError> {
        let name = text(op, "memory")?;
        let slot = text(op, "slot")?;
        let mutation = text(op, "mutation")?;
        let memory = self
            .memories
            .get_mut(&name)
            .ok_or_else(|| ExecuteError::Transport("unknown handle: memory".into()))?;
        match (slot.as_str(), mutation.as_str()) {
            ("base" | "index" | "segment", "bits") => {
                let register = match slot.as_str() {
                    "base" => memory.base_mut(),
                    "index" => memory.index_mut(),
                    _ => memory.segment_mut(),
                };
                register
                    .set_bits(small(op, "high")?, small(op, "low")?)
                    .map_err(ExecuteError::Native)?;
            }
            ("base" | "index" | "segment", "high") => {
                let register = match slot.as_str() {
                    "base" => memory.base_mut(),
                    "index" => memory.index_mut(),
                    _ => memory.segment_mut(),
                };
                register
                    .set_high(small(op, "value")?)
                    .map_err(ExecuteError::Native)?;
            }
            ("base" | "index" | "segment", "low") => {
                let register = match slot.as_str() {
                    "base" => memory.base_mut(),
                    "index" => memory.index_mut(),
                    _ => memory.segment_mut(),
                };
                register
                    .set_low(small(op, "value")?)
                    .map_err(ExecuteError::Native)?;
            }
            ("scale" | "displacement", "bits") => {
                let immediate = if slot == "scale" {
                    memory.scale_mut()
                } else {
                    memory.displacement_mut()
                };
                immediate
                    .set_bits(small(op, "high")?, small(op, "low")?)
                    .map_err(ExecuteError::Native)?;
            }
            ("scale" | "displacement", "high") => {
                let immediate = if slot == "scale" {
                    memory.scale_mut()
                } else {
                    memory.displacement_mut()
                };
                immediate
                    .set_high(small(op, "value")?)
                    .map_err(ExecuteError::Native)?;
            }
            ("scale" | "displacement", "low") => {
                let immediate = if slot == "scale" {
                    memory.scale_mut()
                } else {
                    memory.displacement_mut()
                };
                immediate
                    .set_low(small(op, "value")?)
                    .map_err(ExecuteError::Native)?;
            }
            ("base" | "index" | "segment", "properties") => {
                let register = match slot.as_str() {
                    "base" => memory.base_mut(),
                    "index" => memory.index_mut(),
                    _ => memory.segment_mut(),
                };
                set_register_properties(field(op, "value")?, register)
                    .map_err(ExecuteError::Native)?;
            }
            ("scale" | "displacement", "properties") => {
                let immediate = if slot == "scale" {
                    memory.scale_mut()
                } else {
                    memory.displacement_mut()
                };
                set_immediate_properties(field(op, "value")?, immediate)
                    .map_err(ExecuteError::Native)?;
            }
            ("scale" | "displacement", "value") => {
                let immediate = if slot == "scale" {
                    memory.scale_mut()
                } else {
                    memory.displacement_mut()
                };
                immediate
                    .set_value(number(op, "value")?, small(op, "size")?)
                    .map_err(ExecuteError::Native)?;
            }
            (_, _) => return Err(ExecuteError::Transport("invalid nested mutation".into())),
        }
        Ok(Value::Null)
    }
}

/// Extract nodes in native traversal order, optionally crossing expression references.
pub fn extract_nodes(
    root: &NodeHandle,
    unroll: bool,
    reverse: bool,
) -> Result<Vec<NodeHandle>, String> {
    let mut result = Vec::new();
    let mut visited = HashSet::new();
    let mut pending = vec![(root.clone(), false)];
    while let Some((node, post)) = pending.pop() {
        if post {
            result.push(node);
            continue;
        }
        if !visited.insert(node.identity()) {
            continue;
        }
        pending.push((node.clone(), true));
        let (kind, children) = {
            let node = node.rc().borrow();
            (node.kind.clone(), node.children.clone())
        };
        for child in children.into_iter().flatten() {
            if !visited.contains(&child.identity()) {
                pending.push((child, false));
            }
        }
        if unroll && let NodeKind::Reference(expression) = kind {
            let root = expression
                .ok_or_else(|| "SymbolicExpression::getAst(): No AST defined.".to_string())?
                .rc()
                .borrow()
                .root
                .clone()
                .ok_or_else(|| "SymbolicExpression::getAst(): No AST defined.".to_string())?;
            if !visited.contains(&root.identity()) {
                pending.push((root, false));
            }
        }
    }
    if !reverse {
        result.reverse();
    }
    Ok(result)
}

/// Search every supported kind, or all kinds when `requested` is `None`.
pub fn search(root: &NodeHandle, requested: Option<NodeType>) -> Result<Vec<NodeHandle>, String> {
    search_nodes(root, requested.map_or(0, |kind| kind as u32))
}

fn search_nodes(root: &NodeHandle, requested: u32) -> Result<Vec<NodeHandle>, String> {
    let mut pending = vec![root.clone()];
    let mut result = Vec::new();
    let mut visited = HashSet::new();
    while let Some(node) = pending.pop() {
        if !visited.insert(node.identity()) {
            continue;
        }
        if requested == 0 || node.node_type() as u32 == requested {
            result.push(node.clone());
        }
        let (kind, children) = {
            let node = node.rc().borrow();
            (node.kind.clone(), node.children.clone())
        };
        if let NodeKind::Reference(expression) = kind {
            let root = expression
                .ok_or_else(|| "SymbolicExpression::getAst(): No AST defined.".to_string())?
                .rc()
                .borrow()
                .root
                .clone()
                .ok_or_else(|| "SymbolicExpression::getAst(): No AST defined.".to_string())?;
            pending.push(root);
        } else {
            for child in children.into_iter().flatten() {
                pending.push(child);
            }
        }
    }
    result.reverse();
    Ok(result)
}

/// JSON observation bridge; production graph APIs above this function are plain Rust.
#[cfg(feature = "verification")]
pub fn scenario(request: String) -> Result<String, String> {
    let parsed: Value = match serde_json::from_str(&request) {
        Ok(value) => value,
        Err(_) => return Ok("\"invalid request\"".into()),
    };
    let Some(operations) = parsed.get("ops").and_then(Value::as_array) else {
        return Ok("\"invalid request\"".into());
    };
    if operations.len() > 1000 || operations.iter().any(|op| !op.is_object()) {
        return Ok("\"invalid request\"".into());
    }
    let mut session = Session::new();
    let mut output = Vec::with_capacity(operations.len());
    for operation in operations {
        match session.execute(operation) {
            Ok(result) => output.push(json!({"result": result})),
            Err(ExecuteError::Native(error)) => output.push(error_value(error)),
            Err(ExecuteError::Transport(error)) => {
                drop(error);
                return Ok("\"invalid request\"".into());
            }
        }
    }
    serde_json::to_string(&output).map_err(|error| format!("ValueError: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferriton_symbolic_variable_core::VariableKind;

    #[cfg(feature = "verification")]
    #[test]
    fn assignment_dispatch_retains_destination_array_and_adopts_source_owners() {
        let mut session = Session::new();
        for (context, engine, architecture) in [("s", "source", "arm32"), ("d", "dest", "aarch64")]
        {
            session
                .execute(&json!({"op":"context", "key":context}))
                .unwrap();
            session
                .execute(&json!({"op":"engine", "key":engine, "ctx":context, "arch":architecture}))
                .unwrap();
            let context = session.contexts[context].clone();
            let root = AstContext::array(&context, 32);
            let registry = session.engines.get_mut(engine).unwrap();
            registry.memory_array = Some(
                registry
                    .new_expression(Some(&root), 2, String::new())
                    .unwrap(),
            );
        }
        let old = session.engines["dest"].memory_array.clone().unwrap();
        let source = session.engines["source"].memory_array.clone().unwrap();
        assert_eq!(old.id(), source.id());
        assert!(!Rc::ptr_eq(old.rc(), source.rc()));
        session
            .execute(&json!({"op":"engine_assign", "engine":"dest", "source":"source"}))
            .unwrap();
        assert!(Rc::ptr_eq(
            session.engines["dest"].memory_array.as_ref().unwrap().rc(),
            old.rc()
        ));
        assert!(Rc::ptr_eq(
            session
                .engines
                .get_mut("dest")
                .unwrap()
                .expression(source.id())
                .unwrap()
                .rc(),
            source.rc()
        ));
        #[cfg(feature = "register_observer")]
        assert!(Rc::ptr_eq(
            &session.register_cpus["source"],
            &session.register_cpus["dest"]
        ));
        session
            .execute(&json!({"op":"engine_assign", "engine":"dest", "source":"dest"}))
            .unwrap();
        assert!(Rc::ptr_eq(
            session.engines["dest"].memory_array.as_ref().unwrap().rc(),
            old.rc()
        ));
    }

    fn context() -> ContextHandle {
        AstContext::shared(AstContext::default_modes())
    }

    fn bv(value: u32, width: u32, context: &ContextHandle) -> NodeHandle {
        AstContext::bitvector(context, BigUint::from(value), width).unwrap()
    }

    fn variable(context: &ContextHandle, id: usize, size: u32) -> NodeHandle {
        AstContext::variable(
            context,
            Rc::new(RefCell::new(
                SymbolicVariable::new(VariableKind::Undefined, 0, id, size, String::new()).unwrap(),
            )),
        )
        .unwrap()
    }

    #[test]
    fn hash_rotation_and_scaling_match_uint512_arithmetic_at_every_shift() {
        let context = context();
        let child = bv(3, 8, &context);
        let patterns = [
            BigUint::zero(),
            BigUint::one(),
            mask512(),
            (BigUint::one() << 511usize) | (BigUint::one() << 255usize) | BigUint::from(7u32),
            BigUint::parse_bytes(b"123456789abcdef00112233445566778899aabbccddeeff", 16).unwrap(),
            (BigUint::one() << 777usize) | BigUint::from(0x12345u32),
        ];
        for value in patterns {
            for shift in 0..1024u32 {
                let amount = shift & 511;
                let expected = if amount == 0 {
                    value.clone()
                } else {
                    (((&value << amount as usize) & mask512())
                        | (&value >> (512 - amount as usize))
                        | BigUint::one())
                        & mask512()
                };
                assert_eq!(rotate_hash(value.clone(), shift), expected);
            }
            child.rc().borrow_mut().hash = value.clone();
            for factor in [1, 3, 41, 269, u32::MAX] {
                let product = (&value * factor) & mask512();
                for shift in 0..512u32 {
                    assert_eq!(
                        scaled_child_hash(Some(&child), factor, shift),
                        rotate_hash(product.clone(), shift)
                    );
                }
            }
        }
        assert_eq!(scaled_child_hash(None, 41, 0), BigUint::zero());
        assert_eq!(scaled_child_hash(None, 41, 511), BigUint::one());
    }

    #[test]
    fn dropping_shared_handles_preserves_links_until_the_last_owner() {
        let context = context();
        let leaf = bv(3, 8, &context);
        let parent = AstContext::unary(&context, UnaryOp::Not, &leaf).unwrap();
        let weak_parent = Rc::downgrade(parent.rc());
        let retained = parent.clone();
        drop(parent);
        assert!(leaf.has_parent(&retained));
        drop(leaf.parents());
        assert!(weak_parent.upgrade().is_some());
        assert_eq!(leaf.parent_count(), 1);
        drop(retained);
        assert!(weak_parent.upgrade().is_none());
        assert_eq!(leaf.parent_count(), 0);
    }

    #[test]
    fn path_manager_ranges_copies_and_shared_modes_match_native_storage() {
        let modes = AstContext::default_modes();
        modes.borrow_mut().set_mode(Mode::PcTrackingSymbolic, false);
        let context = AstContext::shared(modes.clone());
        let mut manager = PathManager::new(modes.clone(), context.clone());
        let left = bv(1, 1, &context);
        let right = bv(1, 1, &context);
        let predicate = AstContext::equal(&context, &left, &right).unwrap();
        manager.push_node(&predicate, "first".to_owned()).unwrap();
        manager.push_node(&predicate, "second".to_owned()).unwrap();
        assert_eq!(manager.size(), 2);
        assert_eq!(manager.paths_in_range(0, 1).unwrap().len(), 1);
        assert!(manager.paths_in_range(0, 2).is_err());
        assert!(manager.paths_in_range(2, 2).is_err());
        assert!(manager.paths_in_range(3, 3).unwrap().is_empty());

        let mut copy = manager.clone();
        manager.pop();
        assert_eq!((manager.size(), copy.size()), (1, 2));
        assert!(Rc::ptr_eq(&copy.modes, &modes));
        assert!(Rc::ptr_eq(&copy.ast_context, &context));

        let other_modes = AstContext::default_modes();
        let other_context = AstContext::shared(other_modes.clone());
        let mut assigned = PathManager::new(other_modes, other_context);
        assigned.assign_from(&copy);
        assert_eq!(assigned.size(), 2);
        assert!(Rc::ptr_eq(&assigned.modes, &copy.modes));
        assert!(Rc::ptr_eq(&assigned.ast_context, &copy.ast_context));

        modes.borrow_mut().set_mode(Mode::PcTrackingSymbolic, true);
        assert!(copy.push_node(&predicate, "filtered".to_owned()).is_ok());
        assert_eq!(copy.size(), 2);
    }

    #[test]
    fn path_manager_push_expression_and_reachability_keep_native_order() {
        let modes = AstContext::default_modes();
        modes.borrow_mut().set_mode(Mode::PcTrackingSymbolic, false);
        let context = AstContext::shared(modes.clone());
        let mut manager = PathManager::new(modes, context.clone());
        let one = bv(1, 8, &context);
        let condition = AstContext::equal(&context, &one, &one).unwrap();
        let then_node = bv(0x108, 64, &context);
        let else_node = bv(0x117, 64, &context);
        let root = AstContext::ite(&context, &condition, &then_node, &else_node).unwrap();
        let expression = SymbolicExpression::new(Some(root), 1, 2, String::new());
        let mut instruction = Instruction::default();
        instruction.set_address(17);
        instruction.set_thread_id(42);
        manager.push_expression(&instruction, &expression).unwrap();
        let path = &manager.paths()[0];
        assert_eq!(path.thread_id(), 42);
        assert_eq!(path.branch_constraints().len(), 2);
        assert_eq!(path.branch_constraints()[0].destination_address(), 0x108);
        assert_eq!(path.branch_constraints()[1].destination_address(), 0x117);
        assert!(path.branch_constraints()[0].is_taken());
        assert!(!path.branch_constraints()[1].is_taken());

        let one = bv(1, 8, &context);
        let two = bv(2, 8, &context);
        let equality = AstContext::equal(&context, &one, &two).unwrap();
        let mut direct = PathConstraint::new();
        direct
            .add_branch_constraint(true, 17, 108, Some(&equality))
            .unwrap();
        let mut reach = PathManager::new(context.borrow().modes.clone(), context.clone());
        reach.push_path(&direct);
        let candidates = reach.predicates_to_reach_address(17).unwrap();
        assert_eq!(candidates.len(), 2);
        assert_eq!(candidates[0].node_type(), NodeType::Equal);
        assert_eq!(candidates[1].node_type(), NodeType::Land);
    }

    #[test]
    fn instruction_buffer_errors_assignment_and_clear_omissions() {
        let mut value = Instruction::at(u64::MAX, &[9; 16]).unwrap();
        value.set_opcode(&[1, 2]).unwrap();
        assert_eq!(value.next_address(), 1);
        assert_eq!(&value.opcode_buffer()[2..], &[9; 14]);
        assert_eq!(
            value.set_opcode(&[0; 17]).unwrap_err(),
            "Instruction::setOpcode(): Invalid size (too big)."
        );
        assert_eq!(value.size(), 2);
        value.set_opcode(&[]).unwrap();
        assert_eq!(&value.opcode_buffer()[..2], &[1, 2]);
        value.set_size(u32::MAX);
        assert_eq!(value.next_address(), u64::from(u32::MAX) - 1);
        value.set_architecture(2);
        value.set_thumb(true);
        value.set_undefined_register(&Register::default());
        value.set_disassembly("x\0中🙂".into());
        let mut target = Instruction::default();
        target.assign_from(&value);
        assert!(!target.is_thumb());
        assert_eq!(target.disassembly(), value.disassembly());
        value.clear();
        assert_eq!(
            (
                value.architecture(),
                value.is_thumb(),
                value.undefined_registers().count()
            ),
            (2, true, 1)
        );
        assert_eq!(value.opcode_buffer(), &[0; 16]);
        assert_eq!(value.to_string(), "0x0: <not disassembled>");
        assert_eq!(target.size(), u32::MAX);
    }

    #[test]
    fn instruction_collision_groups_preserve_first_snapshot_and_remove_coarsely() {
        let ctx = context();
        let x = bv(1, 8, &ctx);
        let y = bv(1, 8, &ctx);
        let a = MemoryAccess::new(1, 64).unwrap();
        let b = MemoryAccess::new(2, 1).unwrap();
        assert_eq!(a.effect_ordering_key(), b.effect_ordering_key());
        let mut value = Instruction::default();
        value.loads_mut().insert(&a, Some(&x));
        value.loads_mut().insert(&b, Some(&x));
        value.loads_mut().insert(&b, Some(&y));
        value.loads_mut().insert(&a, None);
        let mut copy = value.clone();
        let group = value.loads().groups().next().unwrap();
        assert_eq!(group.len(), 3);
        let retained = group
            .members()
            .find(|entry| entry.node().is_some_and(|node| node.ptr_eq(&x)))
            .unwrap();
        assert_eq!(
            (retained.value().address(), retained.value().size()),
            (1, 64)
        );
        value.loads_mut().remove(&MemoryAccess::new(1, 1).unwrap());
        assert_eq!(value.loads().len(), 1);
        assert_eq!(
            value
                .loads()
                .groups()
                .next()
                .unwrap()
                .members()
                .next()
                .unwrap()
                .value()
                .address(),
            2
        );
        assert_eq!(copy.loads().len(), 3);
        copy.loads_mut().clear();
        assert!(!copy.is_memory_read());
        assert_eq!((x.parent_count(), y.parent_count()), (0, 0));
        let a = Immediate::new(1, 64).unwrap();
        let b = Immediate::new(2, 1).unwrap();
        value.immediates_mut().insert(&a, Some(&x));
        value.immediates_mut().insert(&b, Some(&x));
        value.immediates_mut().insert(&b, Some(&y));
        assert_eq!(value.immediates().len(), 2);
        value
            .immediates_mut()
            .remove(&Immediate::new(1, 1).unwrap());
        assert_eq!(value.immediates().len(), 1);
    }

    #[test]
    fn operand_inactive_payload_retains_lea_and_selected_comparisons() {
        let ctx = context();
        let node = bv(3, 8, &ctx);
        let weak = Rc::downgrade(node.rc());
        let mut memory = MemoryAccess::new(0, 8).unwrap();
        memory.set_lea(Some(&node));
        let mut operand = OperandWrapper::from_immediate(&Immediate::new(7, 1).unwrap());
        let original = operand.clone();
        operand.set_memory(&memory);
        assert!(operand == original);
        assert!(!operand.is_less_than(&original));
        assert_eq!(operand.kind(), OperandType::Immediate);
        assert_eq!(operand.size(), 1);
        assert_eq!(operand.to_string(), original.to_string());
        let mut instruction = Instruction::default();
        instruction.operands_mut().push(operand.clone());
        drop(operand);
        drop(memory);
        drop(node);
        assert!(weak.upgrade().is_some());
        let held = instruction.operands()[0].clone();
        instruction.clear();
        assert!(weak.upgrade().is_some());
        drop(held);
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn instruction_live_expressions_writeback_and_sticky_taint() {
        let ctx = context();
        let expression = SymbolicExpression::new(None, 1, 2, String::new());
        let mut first = Instruction::at(17, &[1]).unwrap();
        first.set_disassembly("first".into());
        first.add_symbolic_expression(Some(&expression)).unwrap();
        first.add_symbolic_expression(Some(&expression)).unwrap();
        assert_eq!(first.expressions().len(), 2);
        assert!(!first.is_symbolized());
        let mut second = Instruction::at(108, &[2]).unwrap();
        second.add_symbolic_expression(Some(&expression)).unwrap();
        assert_eq!(first.expressions()[0].address(), 108);
        assert_eq!(
            first.expressions()[1].disassembly(),
            "0x6c: <not disassembled>"
        );
        assert_eq!(
            first.add_symbolic_expression(None).unwrap_err(),
            "Instruction::addSymbolicExpression(): Cannot add a null expression."
        );
        assert_eq!(first.expressions().len(), 2);
        expression.set_root(&variable(&ctx, 0, 8)).unwrap();
        assert!(first.is_symbolized());
        expression.set_root(&bv(1, 8, &ctx)).unwrap();
        assert!(!first.is_symbolized());
        expression.set_tainted(true);
        assert!(!first.is_tainted());
        first.recompute_taint();
        expression.set_tainted(false);
        first.recompute_taint();
        assert!(first.is_tainted());
        first.set_taint(false);
        assert!(!first.is_tainted());
        let copy = first.clone();
        first.expressions_mut().clear();
        assert_eq!(copy.expressions().len(), 2);
    }

    #[test]
    fn instruction_queries_use_overlap_and_immediate_equality() {
        let mut instruction = Instruction::default();
        let r = register_value(288, 288, "r".into(), 63, 0, true).unwrap();
        let alias = register_value(289, 288, "alias".into(), 31, 0, true).unwrap();
        instruction.reads_mut().insert(&r, None);
        instruction.writes_mut().insert(&r, None);
        assert!(instruction.is_read_from(&OperandWrapper::from_register(&alias)));
        assert!(instruction.is_write_to(&OperandWrapper::from_register(&alias)));
        instruction
            .immediates_mut()
            .insert(&Immediate::new(7, 1).unwrap(), None);
        assert!(instruction.is_read_from(&OperandWrapper::from_immediate(
            &Immediate::new(7, 1).unwrap()
        )));
        assert!(!instruction.is_read_from(&OperandWrapper::from_immediate(
            &Immediate::new(7, 2).unwrap()
        )));
        assert!(!instruction.is_write_to(&OperandWrapper::from_immediate(
            &Immediate::new(7, 1).unwrap()
        )));
        instruction
            .loads_mut()
            .insert(&MemoryAccess::new(u64::MAX - 3, 8).unwrap(), None);
        assert!(instruction.is_memory_read());
        assert!(!instruction.is_read_from(&OperandWrapper::from_memory(
            &MemoryAccess::new(u64::MAX - 1, 1).unwrap()
        )));
    }

    #[test]
    fn instruction_assignment_and_collision_removal_release_all_replaced_owners() {
        let ctx = context();
        let x = bv(1, 8, &ctx);
        let weak = Rc::downgrade(x.rc());
        let mut memory = MemoryAccess::new(1, 64).unwrap();
        memory.set_lea(Some(&x));
        let other = MemoryAccess::new(2, 1).unwrap();
        let mut instruction = Instruction::default();
        instruction.loads_mut().insert(&memory, None);
        instruction
            .loads_mut()
            .insert(&other, Some(&bv(2, 8, &ctx)));
        drop(memory);
        drop(x);
        assert!(weak.upgrade().is_some());
        instruction
            .loads_mut()
            .remove(&MemoryAccess::new(1, 1).unwrap());
        assert!(weak.upgrade().is_none());
        assert_eq!(instruction.loads().len(), 1);
        let root = bv(3, 8, &ctx);
        let weak = Rc::downgrade(root.rc());
        let expression = SymbolicExpression::new(Some(root.clone()), 7, 2, String::new());
        instruction
            .add_symbolic_expression(Some(&expression))
            .unwrap();
        drop(root);
        drop(expression);
        let held = instruction.expressions()[0].clone();
        instruction.assign_from(&Instruction::default());
        assert!(weak.upgrade().is_some());
        drop(held);
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn path_defaults_and_all_five_errors_preserve_state() {
        let ctx = context();
        let node = bv(0, 8, &ctx);
        let mut path = PathConstraint::new();
        assert_eq!(path.thread_id(), u32::MAX);
        assert_eq!(path.comment(), "");
        assert!(path.branch_constraints().is_empty());
        for populated in [false, true] {
            if populated {
                path.add_branch_constraint(false, 1, 2, Some(&node))
                    .unwrap();
            }
            assert_eq!(
                path.source_address().unwrap_err(),
                "PathConstraint::getSourceAddress(): Something wrong, no branch."
            );
            assert_eq!(
                path.taken_address().unwrap_err(),
                "PathConstraint::getTakenAddress(): Something wrong, no branch taken."
            );
            assert_eq!(
                path.taken_predicate().err().unwrap(),
                "PathConstraint::getTakenPredicate(): Something wrong, no branch taken."
            );
            if populated {
                assert!(!path.is_multiple_branches().unwrap());
            } else {
                assert_eq!(
                    path.is_multiple_branches().unwrap_err(),
                    "PathConstraint::isMultipleBranches(): Path Constraint is empty."
                );
            }
            let count = path.branch_constraints().len();
            path.set_thread_id(27);
            path.set_comment("before\0error".into());
            assert_eq!(
                path.add_branch_constraint(true, 3, 4, None).unwrap_err(),
                "PathConstraint::addBranchConstraint(): The PC node cannot be null."
            );
            assert_eq!(path.branch_constraints().len(), count);
            assert_eq!(path.thread_id(), 27);
            assert_eq!(path.comment(), "before\0error");
        }
    }

    #[test]
    fn path_first_taken_order_boundaries_and_unfiltered_nodes() {
        let ctx = context();
        let zero = bv(0, 8, &ctx);
        let mut path = PathConstraint::new();
        let nodes = [
            zero.clone(),
            AstContext::integer(&ctx, 7u32.into()),
            AstContext::string(&ctx, "metadata\0\u{1f642}".into()),
            AstContext::array(&ctx, u32::MAX),
        ];
        for (index, node) in nodes.iter().enumerate() {
            let hash = node.get_hash();
            let parents = node.live_parents().len();
            path.add_branch_constraint(
                index > 0,
                u64::MAX - index as u64,
                index as u64,
                Some(node),
            )
            .unwrap();
            assert_eq!(node.get_hash(), hash);
            assert_eq!(node.live_parents().len(), parents);
            assert!(path.branch_constraints()[index].predicate().ptr_eq(node));
            assert_eq!(path.branch_constraints()[index].is_taken(), index > 0);
        }
        assert!(path.is_multiple_branches().unwrap());
        assert_eq!(path.source_address().unwrap(), u64::MAX - 1);
        assert_eq!(path.taken_address().unwrap(), 1);
        assert!(path.taken_predicate().unwrap().ptr_eq(&nodes[1]));
        assert_eq!(path.branch_constraints()[0].source_address(), u64::MAX);
        assert_eq!(path.branch_constraints()[0].destination_address(), 0);
        // Metadata can mark a concretely false, nonlogical predicate as taken.
        let mut false_taken = PathConstraint::new();
        false_taken
            .add_branch_constraint(true, 0, u64::MAX, Some(&zero))
            .unwrap();
        assert!(false_taken.taken_predicate().unwrap().evaluate().is_zero());
        assert_eq!(false_taken.taken_address().unwrap(), u64::MAX);
    }

    #[test]
    fn path_copies_own_metadata_but_share_mutable_predicates() {
        let ctx = context();
        let left = bv(1, 8, &ctx);
        let right = bv(2, 8, &ctx);
        let root = AstContext::binary(&ctx, BinaryOp::Add, &left, &right).unwrap();
        let mut path = PathConstraint::new();
        path.add_branch_constraint(true, 17, 108, Some(&root))
            .unwrap();
        let mut copy = path.clone();
        copy.set_comment("copy\0\u{1f642}\n".into());
        copy.set_thread_id(0);
        copy.add_branch_constraint(true, 7, 8, Some(&left)).unwrap();
        assert_eq!(path.comment(), "");
        assert_eq!(path.thread_id(), u32::MAX);
        assert_eq!(path.branch_constraints().len(), 1);
        assert_eq!(copy.branch_constraints().len(), 2);
        let hash = root.get_hash();
        assert!(root.live_parents().is_empty());
        root.set_child(0, Some(&right)).unwrap();
        assert_eq!(
            path.taken_predicate().unwrap().evaluate(),
            BigUint::from(4u32)
        );
        assert!(
            path.taken_predicate()
                .unwrap()
                .ptr_eq(copy.branch_constraints()[0].predicate())
        );
        assert_ne!(root.get_hash(), hash);
        assert!(root.live_parents().is_empty());
        assert_eq!(copy.comment(), "copy\0\u{1f642}\n");
        for thread_id in [0, 1, 0x7fff_ffff, 0x8000_0000, u32::MAX] {
            copy.set_thread_id(thread_id);
            assert_eq!(copy.thread_id(), thread_id);
        }
    }

    #[test]
    fn path_assignment_releases_replaced_roots_and_getter_retains_ownership() {
        let ctx = context();
        let old = bv(1, 8, &ctx);
        let new = bv(2, 8, &ctx);
        let old_weak = Rc::downgrade(old.rc());
        let new_weak = Rc::downgrade(new.rc());
        let context_weak = Rc::downgrade(&ctx);
        let mut target = PathConstraint::new();
        target
            .add_branch_constraint(true, 1, 2, Some(&old))
            .unwrap();
        let mut source = PathConstraint::new();
        source.set_comment("source".into());
        source.set_thread_id(4);
        source
            .add_branch_constraint(true, 3, 4, Some(&new))
            .unwrap();
        drop(old);
        assert!(old_weak.upgrade().is_some());
        target.assign_from(&source);
        assert!(old_weak.upgrade().is_none());
        assert_eq!(target.comment(), "source");
        assert_eq!(target.thread_id(), 4);
        let held = target.taken_predicate().unwrap();
        drop(new);
        drop(ctx);
        drop(source);
        target.assign_from(&PathConstraint::default());
        assert_eq!(target.thread_id(), u32::MAX);
        assert!(target.branch_constraints().is_empty());
        assert!(new_weak.upgrade().is_some());
        assert!(context_weak.upgrade().is_some());
        drop(held);
        assert!(new_weak.upgrade().is_none());
        assert!(context_weak.upgrade().is_none());
    }

    #[test]
    fn path_reference_and_variable_updates_do_not_rewrite_taken_metadata() {
        let ctx = context();
        let variable = variable(&ctx, 0, 8);
        let one = bv(1, 8, &ctx);
        let predicate = AstContext::equal(&ctx, &variable, &one).unwrap();
        let expression = SymbolicExpression::new(Some(predicate), 9, 2, String::new());
        let reference = AstContext::reference(&ctx, expression.clone()).unwrap();
        let mut path = PathConstraint::new();
        path.add_branch_constraint(true, 17, 108, Some(&reference))
            .unwrap();
        let copy = path.clone();
        assert!(copy.taken_predicate().unwrap().evaluate().is_zero());
        AstContext::update_variable(&ctx, "SymVar_0", 1u32.into()).unwrap();
        assert_eq!(copy.taken_predicate().unwrap().evaluate(), BigUint::one());
        expression.set_root(&bv(42, 8, &ctx)).unwrap();
        assert_eq!(
            copy.taken_predicate().unwrap().evaluate(),
            BigUint::from(42u32)
        );
        assert!(copy.taken_predicate().unwrap().ptr_eq(&reference));
        assert!(copy.branch_constraints()[0].is_taken());
        assert_eq!(copy.source_address().unwrap(), 17);
        assert_eq!(copy.taken_address().unwrap(), 108);
    }

    #[test]
    fn statement_string_hashes_match_signed_native_bytes_and_preserve_nul() {
        let ctx = context();
        // Independent Windows C++ oracle values, not a Rust hash recomputation.
        for (value, expected) in [
            ("", "1d3"),
            ("a", "35264000000000000000000000003"),
            (
                "é",
                "15c000000000070fa80000000000000000000000000000000000000000000000000000000000000000000000000000000000000000003",
            ),
            (
                "🙂",
                "3e00000000000000000000000606000000000000000000001adb2ca18000000000000000000000000000000000000000003",
            ),
            (
                "a\0b",
                "d7abf0800000000000929eea9362890000000000000000846a5294c0000000000000000000386fd0000000000000000000000310000000000000003ce19d9e1f",
            ),
        ] {
            let node = AstContext::string(&ctx, value.into());
            assert_eq!(node.string_value().unwrap(), value);
            assert_eq!(
                node.get_hash(),
                BigUint::parse_bytes(expected.as_bytes(), 16).unwrap()
            );
            assert_eq!(node.bitvector_size(), 0);
            for representation in 0..3 {
                ctx.borrow_mut().set_representation(representation).unwrap();
                assert_eq!(print_node(&node).unwrap(), value);
            }
            assert_eq!(
                duplicate(&node, false).unwrap().string_value().unwrap(),
                value
            );
        }
        let composed = AstContext::string(&ctx, "é".into());
        let decomposed = AstContext::string(&ctx, "e\u{301}".into());
        assert_ne!(composed.get_hash(), decomposed.get_hash());
    }

    #[test]
    fn statement_categories_contexts_and_identity_ignore_factory_modes() {
        for bits in 0..4 {
            let source = context();
            let receiver = context();
            receiver.borrow().set_mode(AST_OPTIMIZATIONS, bits & 1 != 0);
            receiver.borrow().set_mode(CONSTANT_FOLDING, bits & 2 != 0);
            let v = variable(&source, 0, 8);
            let b = bv(1, 8, &source);
            let p = AstContext::equal(&source, &b, &b).unwrap();
            let s = AstContext::string(&receiver, "x".into());
            let assertion = AstContext::assert_(&receiver, &p).unwrap();
            let declaration = AstContext::declare(&receiver, &v).unwrap();
            let q = AstContext::forall(&receiver, &[v.clone(), v.clone()], &p).unwrap();
            let binding = AstContext::let_(&receiver, "x".into(), &s, &p).unwrap();
            let block = AstContext::compound(&receiver, std::slice::from_ref(&b)).unwrap();
            assert!(!block.ptr_eq(&b));
            assert_eq!(block.bitvector_size(), 0);
            assert!(q.is_logical());
            assert!(q.evaluate().is_zero());
            for node in [&s, &assertion, &declaration, &binding, &block] {
                assert!(!node.is_logical());
            }
            for node in [&assertion, &declaration, &q] {
                assert!(Rc::ptr_eq(&node.context(), &source));
            }
            for node in [&s, &binding, &block] {
                assert!(Rc::ptr_eq(&node.context(), &receiver));
            }
            let alias = binding.children()[0].clone().unwrap();
            assert!(Rc::ptr_eq(&alias.context(), &receiver));
            assert!(!alias.ptr_eq(&s));
            assert_eq!(binding.node_type(), NodeType::Let);
            assert_eq!(assertion.node_type(), NodeType::Assert);
            assert!(AstContext::assert_(&receiver, &assertion).is_err());
            assert!(AstContext::lnot(&receiver, &binding).is_err());
        }
    }

    #[test]
    fn statement_let_copies_raw_body_without_alias_resolution() {
        let ctx = context();
        let zero = bv(0, 8, &ctx);
        let high = AstContext::bitvector(&ctx, BigUint::one() << 511usize, 512).unwrap();
        let raw = AstContext::binary(&ctx, BinaryOp::Or, &zero, &high).unwrap();
        let binding = AstContext::let_(&ctx, "x".into(), &zero, &raw).unwrap();
        assert_eq!(binding.bitvector_size(), 8);
        assert_eq!(binding.evaluate(), BigUint::one() << 511usize);
        let reference = AstContext::reference(
            &ctx,
            SymbolicExpression::new(Some(binding.clone()), 0, 2, String::new()),
        )
        .unwrap();
        assert_eq!(reference.evaluate(), raw.evaluate());
        let name = AstContext::string(&ctx, "x".into());
        let unresolved = AstContext::let_(&ctx, "x".into(), &high, &name).unwrap();
        assert_eq!(unresolved.bitvector_size(), 0);
        assert!(unresolved.evaluate().is_zero());
        assert_eq!(
            print_node(&unresolved).unwrap(),
            "(let ((x (_ bv0 512))) x)".replace("bv0", &format!("bv{}", high.evaluate()))
        );
        ctx.borrow_mut().set_representation(1).unwrap();
        assert_eq!(print_node(&unresolved).unwrap(), "x");
        let block = AstContext::compound(&ctx, &[binding, unresolved]).unwrap();
        assert_eq!(block.bitvector_size(), 0);
        assert!(block.evaluate().is_zero());
    }

    #[test]
    fn statement_string_init_ignores_children_but_copy_and_set_child_register_them() {
        let ctx = context();
        let v = variable(&ctx, 0, 8);
        let s = AstContext::string(&ctx, "payload".into());
        let hash = s.get_hash();
        s.add_child(&v);
        s.init(false).unwrap();
        assert!(!v.has_parent(&s));
        assert!(!s.is_symbolized());
        assert_eq!(s.level(), 1);
        assert_eq!(s.get_hash(), hash);
        assert!(
            extract_nodes(&s, false, false)
                .unwrap()
                .iter()
                .any(|n| n.ptr_eq(&v))
        );
        let copied = duplicate(&s, false).unwrap();
        assert!(v.has_parent(&copied));
        assert!(!v.has_parent(&s));
        let other = variable(&ctx, 1, 8);
        s.set_child(0, Some(&other)).unwrap();
        assert!(other.has_parent(&s));
        assert_eq!(s.get_hash(), hash);
        assert!(!s.is_symbolized());
        drop(copied);
        assert!(!v.has_parent(&s));
    }

    #[test]
    fn statement_failed_mutations_commit_edges_and_preserve_old_caches() {
        let ctx = context();
        let v = variable(&ctx, 0, 8);
        let b = bv(3, 8, &ctx);
        let p = AstContext::equal(&ctx, &b, &b).unwrap();
        let declaration = AstContext::declare(&ctx, &v).unwrap();
        let old_hash = declaration.get_hash();
        assert!(
            declaration
                .set_child(0, Some(&b))
                .unwrap_err()
                .contains("VARIABLE_NODE")
        );
        assert_eq!(declaration.get_hash(), old_hash);
        assert!(b.has_parent(&declaration));
        assert!(!v.has_parent(&declaration));
        assert!(declaration.is_symbolized());
        for representation in 0..3 {
            ctx.borrow_mut().set_representation(representation).unwrap();
            assert_eq!(
                print_node(&declaration).unwrap_err(),
                format!(
                    "Ast{}Representation::print(DeclareNode): Invalid sort.",
                    if representation == 2 { "Pcode" } else { "Smt" }
                )
            );
        }
        declaration.set_child(0, Some(&v)).unwrap();
        let q = AstContext::forall(&ctx, std::slice::from_ref(&v), &p).unwrap();
        let hash = q.get_hash();
        assert_eq!(
            q.set_child(0, Some(&b)).unwrap_err(),
            "ForallNode::init(): Must take a variable node as first arguments."
        );
        assert_eq!(q.get_hash(), hash);
        assert!(print_node(&q).is_err());
        assert!(
            duplicate(&q, false).unwrap().children()[0]
                .as_ref()
                .unwrap()
                .node_type()
                == NodeType::BitVector
        );
        q.set_child(0, Some(&v)).unwrap();
        assert_eq!(
            q.set_child(1, Some(&b)).unwrap_err(),
            "ForallNode::init(): Must take a logical node as body."
        );
        assert!(q.is_logical());
        assert!(q.evaluate().is_zero());
        q.set_child(1, Some(&p)).unwrap();
        assert!(
            AstContext::declare(
                &ctx,
                &AstContext::reference(&ctx, SymbolicExpression::new(Some(v), 1, 2, String::new()))
                    .unwrap()
            )
            .is_err()
        );
    }

    #[test]
    fn statement_parent_multiplicity_and_extra_children_survive_reinitialization() {
        let ctx = context();
        let b = bv(3, 8, &ctx);
        let p = AstContext::equal(&ctx, &b, &b).unwrap();
        let assertion = AstContext::assert_(&ctx, &p).unwrap();
        let v = variable(&ctx, 0, 8);
        let old = assertion.get_hash();
        assertion.add_child(&v);
        assertion.init(false).unwrap();
        assert!(assertion.is_symbolized());
        assert!(v.has_parent(&assertion));
        assert_ne!(assertion.get_hash(), old);
        assert_eq!(assertion.evaluate(), BigUint::one());
        assert_eq!(
            print_node(&assertion).unwrap(),
            "(assert (= (_ bv3 8) (_ bv3 8)))"
        );
        let block = AstContext::compound(&ctx, &[v.clone(), v.clone()]).unwrap();
        block.init(false).unwrap();
        block.set_child(0, Some(&b)).unwrap();
        block.set_child(1, Some(&b)).unwrap();
        // Repeated init increments counted edges; replacing all slots need not
        // remove the old weak-parent entry until that parent is destroyed.
        assert!(v.has_parent(&block));
        drop(block);
        assert_eq!(v.parent_count(), 1);
    }

    #[test]
    fn statement_alias_printers_use_live_metadata_and_quantifier_categories() {
        let ctx = context();
        let v = variable(&ctx, 0, 8);
        let p = AstContext::equal(&ctx, &v, &v).unwrap();
        let q = AstContext::forall(&ctx, &[v.clone(), v.clone()], &p).unwrap();
        let d = AstContext::declare(&ctx, &v).unwrap();
        let hash = q.get_hash();
        if let NodeKind::Variable(metadata) = &v.rc().borrow().kind {
            metadata.borrow_mut().set_alias("renamed".into());
        }
        assert_eq!(q.get_hash(), hash);
        assert_eq!(
            print_node(&q).unwrap(),
            "(forall ((renamed (_ BitVec 8)) (renamed (_ BitVec 8))) (= renamed renamed))"
        );
        assert_eq!(
            print_node(&d).unwrap(),
            "(declare-fun renamed () (_ BitVec 8))"
        );
        for representation in 1..3 {
            ctx.borrow_mut().set_representation(representation).unwrap();
            assert_eq!(
                print_node(&q).unwrap(),
                "forall([renamed, renamed], (renamed == renamed))"
            );
        }
        let e = SymbolicExpression::new(Some(q.clone()), 0, 2, String::new());
        let r = AstContext::reference(&ctx, e.clone()).unwrap();
        assert!(r.is_logical());
        let wrapper = AstContext::assert_(&ctx, &q).unwrap();
        e.set_root(&wrapper).unwrap();
        assert!(!r.is_logical());
        e.set_root(&q).unwrap();
        assert!(r.is_logical());
    }

    #[test]
    fn predicates_compare_raw_u512_caches_with_native_signed_extension() {
        let ctx = context();
        for width in [1, 8, 64, 256, 511] {
            let zero = bv(0, width, &ctx);
            let high = AstContext::bitvector(&ctx, BigUint::one() << 511usize, 512).unwrap();
            let raw = AstContext::binary(&ctx, BinaryOp::Or, &zero, &high).unwrap();
            assert!(
                AstContext::bvugt(&ctx, &raw, &zero)
                    .unwrap()
                    .evaluate()
                    .is_one()
            );
            assert!(
                AstContext::bvslt(&ctx, &raw, &zero)
                    .unwrap()
                    .evaluate()
                    .is_one()
            );
            assert!(
                AstContext::distinct(&ctx, &raw, &zero)
                    .unwrap()
                    .is_logical()
            );
            let signed =
                AstContext::bitvector(&ctx, BigUint::one() << (width - 1) as usize, width).unwrap();
            let raw_signed = AstContext::binary(&ctx, BinaryOp::Or, &signed, &high).unwrap();
            assert!(
                AstContext::equal(&ctx, &raw_signed, &signed)
                    .unwrap()
                    .evaluate()
                    .is_zero()
            );
            // A set declared sign extends by OR, so raw high bits no longer differ.
            let comparison = AstContext::bvsge(&ctx, &raw_signed, &signed).unwrap();
            assert!(comparison.evaluate().is_one());
            assert!(
                AstContext::bvsle(&ctx, &raw_signed, &signed)
                    .unwrap()
                    .evaluate()
                    .is_one()
            );
        }
        let one = bv(1, 1, &ctx);
        let logical = AstContext::equal(&ctx, &one, &one).unwrap();
        assert!(
            AstContext::equal(&ctx, &logical, &one)
                .unwrap()
                .evaluate()
                .is_one()
        );
        assert!(!one.is_logical());
    }

    #[test]
    fn predicate_modes_preserve_types_and_ite_bypasses_validation_in_receiver() {
        for bits in 0..4 {
            let source = context();
            let receiver = context();
            receiver.borrow().set_mode(AST_OPTIMIZATIONS, bits & 1 != 0);
            receiver.borrow().set_mode(CONSTANT_FOLDING, bits & 2 != 0);
            let one = bv(1, 1, &source);
            let other = bv(7, 8, &source);
            let p = AstContext::equal(&receiver, &one, &one).unwrap();
            assert_eq!(p.node_type(), NodeType::Equal);
            assert!(Rc::ptr_eq(&p.context(), &source));
            let selected = AstContext::ite(&receiver, &one, &other, &p);
            if bits == 0 {
                assert_eq!(
                    selected.err().unwrap(),
                    "IteNode::init(): Must take a logical node as first argument."
                );
            } else {
                assert!(selected.unwrap().ptr_eq(&other));
            }
            let many = AstContext::land_many(&receiver, &[p.clone(), p.clone()]).unwrap();
            assert_eq!(many.node_type(), NodeType::Land);
            assert!(Rc::ptr_eq(&many.context(), &receiver));
            assert!(Rc::ptr_eq(
                &AstContext::land(&receiver, &p, &p).unwrap().context(),
                &source
            ));
            assert!(AstContext::land_many(&receiver, &[p]).is_err());
        }
    }

    #[test]
    fn logical_late_errors_leave_partial_caches_parents_and_old_hash() {
        let ctx = context();
        let zero = bv(0, 8, &ctx);
        let t = AstContext::equal(&ctx, &zero, &zero).unwrap();
        let f = AstContext::distinct(&ctx, &zero, &zero).unwrap();
        for operation in [LogicalOp::And, LogicalOp::Or, LogicalOp::Xor] {
            let node = AstContext::logical_many(&ctx, operation, &[t.clone(), f.clone()]).unwrap();
            let hash = node.get_hash();
            node.add_child(&bv(1, 1, &ctx));
            let error = node.init(false).err().unwrap();
            assert!(error.contains("Must take logical nodes as arguments."));
            assert_eq!(node.get_hash(), hash);
            assert_eq!(node.bitvector_size(), 1);
            assert!(t.has_parent(&node) && f.has_parent(&node));
            let copy = duplicate(&node, false).unwrap();
            let unrolled = duplicate(&node, true).unwrap();
            for saved in [&copy, &unrolled] {
                assert_eq!(saved.evaluate(), node.evaluate());
                assert_eq!(saved.get_hash(), node.get_hash());
                assert!(saved.is_logical());
            }
        }
        let not = AstContext::lnot(&ctx, &t).unwrap();
        let hash = not.get_hash();
        let invalid = bv(0, 1, &ctx);
        assert_eq!(
            not.set_child(0, Some(&invalid)).err().unwrap(),
            "LnotNode::init(): Must take logical nodes arguments."
        );
        assert!(not.evaluate().is_one());
        assert_eq!(not.level(), 1);
        assert_eq!(not.get_hash(), hash);
        assert!(invalid.has_parent(&not));
        not.set_child(0, Some(&f)).unwrap();
        assert!(not.evaluate().is_one());
        assert_eq!(not.level(), f.level() + 1);
    }

    #[test]
    fn ite_symbolization_uses_selected_branch_but_keeps_all_graph_edges() {
        let ctx = context();
        let zero = bv(0, 8, &ctx);
        let metadata = Rc::new(RefCell::new(
            SymbolicVariable::new(VariableKind::Undefined, 0, 981, 8, "x".into()).unwrap(),
        ));
        let variable = AstContext::variable(&ctx, metadata).unwrap();
        let t = AstContext::equal(&ctx, &zero, &zero).unwrap();
        let f = AstContext::distinct(&ctx, &zero, &zero).unwrap();
        let expression = SymbolicExpression::new(Some(t), 81, 2, String::new());
        let condition = AstContext::reference(&ctx, expression.clone()).unwrap();
        let choice = AstContext::ite(&ctx, &condition, &zero, &variable).unwrap();
        assert!(!choice.is_symbolized());
        assert!(variable.has_parent(&choice));
        choice.add_child(&variable);
        choice.init(false).unwrap();
        assert!(!choice.is_symbolized());
        expression.set_root(&f).unwrap();
        assert!(choice.is_symbolized());
        ctx.borrow().set_mode(CONSTANT_FOLDING, true);
        let selected = AstContext::ite(&ctx, &condition, &zero, &variable).unwrap();
        assert!(selected.ptr_eq(&variable));
    }

    #[test]
    fn logical_reference_transitions_trigger_updates_after_concrete_suppression() {
        let ctx = context();
        let one = bv(1, 1, &ctx);
        let t = AstContext::equal(&ctx, &one, &one).unwrap();
        let f = AstContext::distinct(&ctx, &one, &one).unwrap();
        let expression = SymbolicExpression::new(Some(t), 82, 2, String::new());
        let reference = AstContext::reference(&ctx, expression.clone()).unwrap();
        let not = AstContext::lnot(&ctx, &reference).unwrap();
        let cached = (reference.get_hash(), reference.level());
        let equivalent = AstContext::iff(&ctx, &f, &f).unwrap();
        expression.set_root(&equivalent).unwrap();
        assert_eq!((reference.get_hash(), reference.level()), cached);
        assert!(expression.set_root(&one).is_err());
        assert!(expression.root().unwrap().ptr_eq(&one));
        assert!(!reference.is_logical());
        assert!(reference.evaluate().is_one());
        assert!(not.evaluate().is_zero());
        assert_eq!(not.level(), 1);
        expression.set_root(&f).unwrap();
        assert!(reference.is_logical());
        assert!(not.evaluate().is_one());
    }

    #[test]
    fn predicate_hashes_preserve_order_and_extra_child_printing_contract() {
        let ctx = context();
        let a = bv(0, 8, &ctx);
        let b = bv(1, 8, &ctx);
        assert_eq!(
            AstContext::equal(&ctx, &a, &b).unwrap().get_hash(),
            AstContext::equal(&ctx, &b, &a).unwrap().get_hash()
        );
        let p = AstContext::equal(&ctx, &a, &a).unwrap();
        let q = AstContext::equal(&ctx, &a, &b).unwrap();
        assert_ne!(
            AstContext::iff(&ctx, &p, &q).unwrap().get_hash(),
            AstContext::iff(&ctx, &q, &p).unwrap().get_hash()
        );
        let not = AstContext::lnot(&ctx, &p).unwrap();
        let before = (not.evaluate(), print_node(&not).unwrap(), not.get_hash());
        not.add_child(&q);
        not.init(false).unwrap();
        assert_eq!(not.evaluate(), before.0);
        assert_eq!(print_node(&not).unwrap(), before.1);
        assert_ne!(not.get_hash(), before.2);
        assert_eq!(search(&not, Some(NodeType::Equal)).unwrap().len(), 2);
        assert!(q.has_parent(&not));
    }

    #[test]
    fn logical_printers_keep_native_parentheses_and_chained_xor() {
        let ctx = context();
        let zero = bv(0, 1, &ctx);
        let p = AstContext::equal(&ctx, &zero, &zero).unwrap();
        let q = AstContext::distinct(&ctx, &zero, &zero).unwrap();
        let iff = AstContext::iff(&ctx, &p, &q).unwrap();
        let not = AstContext::lnot(&ctx, &p).unwrap();
        let xor = AstContext::lxor_many(&ctx, &[p.clone(), q, p]).unwrap();
        assert_eq!(print_node(&not).unwrap(), "(not (= (_ bv0 1) (_ bv0 1)))");
        for representation in [1, 2] {
            ctx.borrow_mut().set_representation(representation).unwrap();
            assert_eq!(print_node(&not).unwrap(), "not (0x0 == 0x0)");
            assert_eq!(
                print_node(&iff).unwrap(),
                "((0x0 == 0x0) and (0x0 != 0x0)) or (not (0x0 == 0x0) and not (0x0 != 0x0))"
            );
            assert_eq!(
                print_node(&xor).unwrap(),
                "(bool((0x0 == 0x0)) != bool((0x0 != 0x0)) != bool((0x0 == 0x0)))"
            );
        }
    }

    #[test]
    fn copied_logical_references_keep_native_snapshot_until_initialized() {
        let ctx = context();
        let one = bv(1, 1, &ctx);
        let t = AstContext::equal(&ctx, &one, &one).unwrap();
        let f = AstContext::distinct(&ctx, &one, &one).unwrap();
        let expression = SymbolicExpression::new(Some(t), 83, 2, String::new());
        let reference = AstContext::reference(&ctx, expression.clone()).unwrap();
        let copied = duplicate(&reference, false).unwrap();
        expression.set_root(&f).unwrap();
        assert!(reference.evaluate().is_zero());
        assert!(copied.evaluate().is_one());
        assert!(copied.is_logical());
        copied.init(true).unwrap();
        assert!(copied.evaluate().is_zero());
    }

    #[test]
    fn transforms_preserve_raw_caches_and_wrapped_positive_widths() {
        let ctx = context();
        let raw =
            AstContext::binary(&ctx, BinaryOp::Or, &bv(2, 8, &ctx), &bv(256, 16, &ctx)).unwrap();
        assert_eq!(raw.evaluate(), BigUint::from(258u32));
        // At count zero the native rotate also ORs the high cached byte.
        assert_eq!(
            AstContext::bvrol(&ctx, &raw, 0).unwrap().evaluate(),
            BigUint::from(3u32)
        );
        let concat = AstContext::concat(&ctx, &raw, &bv(0, 8, &ctx)).unwrap();
        assert_eq!(concat.bitvector_size(), 16);
        assert_eq!(concat.evaluate(), BigUint::from(0x10200u32));
        assert_eq!(
            AstContext::sx(&ctx, 8, &raw).unwrap().evaluate(),
            BigUint::from(0xff02u32)
        );
        assert_eq!(
            AstContext::zx(&ctx, 8, &raw).unwrap().evaluate(),
            BigUint::from(0x102u32)
        );
        for signed in [false, true] {
            let source = bv(0x82, 8, &ctx);
            let result = if signed {
                AstContext::sx(&ctx, u32::MAX, &source)
            } else {
                AstContext::zx(&ctx, u32::MAX, &source)
            }
            .unwrap();
            assert_eq!(result.bitvector_size(), 7);
            assert_eq!(result.evaluate(), BigUint::from(2u32));
        }
    }

    #[test]
    fn transform_factories_preserve_context_identity_and_folding_order() {
        let receiver = context();
        let owner = context();
        receiver.borrow().set_mode(CONSTANT_FOLDING, true);
        receiver.borrow().set_mode(AST_OPTIMIZATIONS, true);
        let child = bv(0x1234, 16, &owner);
        let swap = AstContext::bswap(&receiver, &child).unwrap();
        assert_eq!(swap.node_type(), NodeType::Bswap);
        assert_eq!(swap.evaluate(), BigUint::from(0x3412u32));
        assert!(Rc::ptr_eq(&swap.context(), &owner));
        assert!(
            AstContext::concat_many(&receiver, std::slice::from_ref(&child))
                .unwrap()
                .ptr_eq(&child)
        );
        assert!(
            AstContext::extract(&receiver, 15, 0, &child)
                .unwrap()
                .ptr_eq(&child)
        );
        assert!(AstContext::sx(&receiver, 0, &child).unwrap().ptr_eq(&child));
        assert!(AstContext::zx(&receiver, 0, &child).unwrap().ptr_eq(&child));
        let folded = AstContext::bvrol(&receiver, &child, 0).unwrap();
        assert_eq!(folded.node_type(), NodeType::BitVector);
        assert!(Rc::ptr_eq(&folded.context(), &receiver));
    }

    #[test]
    fn transform_mutation_keeps_native_partial_caches_and_stale_hash() {
        let ctx = context();
        let source = bv(0xab, 8, &ctx);
        let extended = AstContext::zx(&ctx, 8, &source).unwrap();
        let old_hash = extended.get_hash();
        let bad = AstContext::integer(&ctx, BigUint::from(513u32));
        assert!(extended.set_child(0, Some(&bad)).is_err());
        assert_eq!(extended.bitvector_size(), 521);
        assert_eq!(extended.evaluate(), BigUint::from(0xabu32));
        assert_eq!(extended.get_hash(), old_hash);
        assert_eq!(extended.bitvector_mask(), BigUint::zero());
        let recovered = AstContext::integer(&ctx, BigUint::from(1u32));
        extended.set_child(0, Some(&recovered)).unwrap();
        assert_eq!(extended.bitvector_size(), 9);

        let extracted = AstContext::extract(&ctx, 3, 0, &source).unwrap();
        let hash = extracted.get_hash();
        let high = AstContext::integer(&ctx, BigUint::from(u32::MAX - 1));
        assert!(extracted.set_child(0, Some(&high)).is_err());
        assert_eq!(extracted.bitvector_size(), u32::MAX);
        assert_eq!(extracted.evaluate(), BigUint::zero());
        assert_eq!(extracted.level(), 1);
        assert_eq!(extracted.get_hash(), hash);
        assert_eq!(extracted.bitvector_mask(), BigUint::zero());
    }

    #[test]
    fn reference_aware_transform_simplification_preserves_source_identity() {
        let ctx = context();
        let source = bv(0x1234, 16, &ctx);
        let expression = SymbolicExpression::new(Some(source.clone()), 42, 2, String::new());
        let reference = AstContext::reference(&ctx, expression).unwrap();
        let high = AstContext::extract(&ctx, 15, 8, &source).unwrap();
        let low = AstContext::extract(&ctx, 7, 0, &reference).unwrap();
        ctx.borrow().set_mode(AST_OPTIMIZATIONS, true);
        let joined = AstContext::concat(&ctx, &high, &low).unwrap();
        assert!(joined.ptr_eq(&reference));
        let packed = AstContext::concat(&ctx, &bv(0xff, 8, &ctx), &source).unwrap();
        assert!(
            AstContext::extract(&ctx, 15, 0, &packed)
                .unwrap()
                .ptr_eq(&source)
        );
        // The native simplifier deliberately leaves a one-bit extraction alone.
        assert_eq!(
            AstContext::extract(&ctx, 0, 0, &packed)
                .unwrap()
                .node_type(),
            NodeType::Extract
        );
    }

    #[test]
    fn integer_payload_is_not_evaluation_and_hash_is_unsigned_512() {
        let context = context();
        let value = (BigUint::one() << 511usize) | BigUint::one();
        let node = AstContext::integer(&context, value.clone());
        assert_eq!(node.bitvector_size(), 0);
        assert_eq!(node.evaluate(), BigUint::zero());
        assert_eq!(node.integer_value().unwrap(), value);
        assert_eq!(node.get_hash().bits(), 512);
    }

    #[test]
    fn failed_mutation_keeps_the_installed_child_and_old_cache() {
        let context = context();
        let a = bv(1, 8, &context);
        let b = bv(2, 8, &context);
        let wrong_width = bv(4, 16, &context);
        let parent = AstContext::binary(&context, BinaryOp::Add, &a, &b).unwrap();
        let old = parent.evaluate();
        assert!(parent.set_child(1, Some(&wrong_width)).is_err());
        assert_eq!(parent.evaluate(), old);
        assert!(parent.children()[1].as_ref().unwrap().ptr_eq(&wrong_width));
    }

    #[test]
    fn raw_or_cache_reaches_division_shifts_and_constant_folding() {
        let context = context();
        let a = bv(1, 8, &context);
        let wide = bv(256, 16, &context);
        let raw = AstContext::binary(&context, BinaryOp::Or, &a, &wide).unwrap();
        assert_eq!(raw.bitvector_size(), 8);
        assert_eq!(raw.evaluate(), BigUint::from(257u32));
        let shift = AstContext::binary(&context, BinaryOp::Lshr, &raw, &a).unwrap();
        assert_eq!(shift.evaluate(), BigUint::from(128u32));
        let zero = bv(0, 8, &context);
        let remainder = AstContext::binary(&context, BinaryOp::Srem, &raw, &zero).unwrap();
        assert_eq!(remainder.evaluate(), raw.evaluate());
        context.borrow().set_mode(CONSTANT_FOLDING, true);
        let folded = AstContext::binary(&context, BinaryOp::Urem, &raw, &zero).unwrap();
        assert_eq!(folded.node_type(), NodeType::BitVector);
        assert_eq!(folded.evaluate(), BigUint::one());
    }

    #[test]
    fn factories_compare_full_shift_counts_before_narrowing_or_width_checks() {
        let context = context();
        let a = bv(128, 64, &context);
        let count =
            AstContext::bitvector(&context, (BigUint::one() << 32usize) + BigUint::one(), 64)
                .unwrap();
        let ordinary = AstContext::binary(&context, BinaryOp::Lshr, &a, &count).unwrap();
        assert_eq!(ordinary.evaluate(), BigUint::from(64u32));
        context.borrow().set_mode(AST_OPTIMIZATIONS, true);
        let optimized = AstContext::binary(&context, BinaryOp::Lshr, &a, &count).unwrap();
        assert_eq!(optimized.evaluate(), BigUint::zero());
        let wrong_width_zero = bv(0, 8, &context);
        let identity = AstContext::binary(&context, BinaryOp::Sub, &a, &wrong_width_zero).unwrap();
        assert!(identity.ptr_eq(&a));
    }

    #[test]
    fn mixed_context_printers_dispatch_each_child_and_extra_children_remain_dependencies() {
        let first_context = context();
        let second_context = context();
        second_context.borrow_mut().set_representation(1).unwrap();
        let a = bv(7, 8, &first_context);
        let b = bv(0, 8, &second_context);
        let node = AstContext::binary(&second_context, BinaryOp::And, &a, &b).unwrap();
        assert_eq!(print_node(&node).unwrap(), "(bvand (_ bv7 8) 0x0)");
        let old_hash = node.get_hash();
        let variable = Rc::new(RefCell::new(
            SymbolicVariable::new(
                ferriton_symbolic_variable_core::VariableKind::Register,
                0,
                12,
                16,
                "extra".into(),
            )
            .unwrap(),
        ));
        let extra = AstContext::variable(&first_context, variable).unwrap();
        node.add_child(&extra);
        node.init(false).unwrap();
        assert_eq!(node.evaluate(), BigUint::zero());
        assert!(node.is_symbolized());
        assert!(extra.has_parent(&node));
        assert_ne!(old_hash, node.get_hash());
        assert_eq!(print_node(&node).unwrap(), "(bvand (_ bv7 8) 0x0)");
    }

    #[test]
    fn stale_reference_cache_tracks_the_real_expression_root() {
        let context = context();
        let old = bv(1, 8, &context);
        let new = bv(1, 8, &context);
        let expression = SymbolicExpression::new(Some(old.clone()), 7, 2, String::new());
        let reference = AstContext::reference(&context, expression.clone()).unwrap();
        let hash = reference.get_hash();
        SymbolicExpression::set_root(&expression, &new).unwrap();
        assert_eq!(reference.get_hash(), hash);
        assert!(dereference(&reference).unwrap().ptr_eq(&new));
    }

    #[test]
    fn memory_access_equality_ignores_lea_and_origin_value_is_independent() {
        let mut first = MemoryAccess::new(0x100, 8).unwrap();
        let second = MemoryAccess::new(0x100, 8).unwrap();
        let context = context();
        let lea = AstContext::bitvector(&context, BigUint::from(4u8), 8).unwrap();
        first.set_lea(Some(&lea));
        assert!(first == second);
        assert!(first.is_overlap_with(&MemoryAccess::new(0x107, 2).unwrap()));
    }

    #[test]
    fn array_memory_is_sparse_hash_independent_and_store_is_a_snapshot() {
        let context = context();
        let array = AstContext::array(&context, 512);
        let original_hash = array.get_hash();
        array.store_byte(u64::MAX, 0x31).unwrap();
        assert_eq!(array.select_byte(u64::MAX).unwrap(), 0x31);
        assert_eq!(array.select_byte(7).unwrap(), 0);
        assert_eq!(array.get_hash(), original_hash);

        let huge_index = (BigUint::one() << 511usize) + BigUint::from(u64::MAX);
        let index = AstContext::bitvector(&context, huge_index, 512).unwrap();
        let selected = AstContext::select_node(&context, &array, &index).unwrap();
        assert_eq!(selected.bitvector_size(), 8);
        assert_eq!(selected.evaluate(), BigUint::from(0x31u8));

        let replacement = bv(0xa7, 8, &context);
        let snapshot = AstContext::store_node(&context, &array, &index, &replacement).unwrap();
        assert_eq!(snapshot.index_size().unwrap(), 512);
        assert_eq!(snapshot.select_byte(u64::MAX).unwrap(), 0xa7);
        array.store_byte(u64::MAX, 0x55).unwrap();
        assert_eq!(array.select_byte(u64::MAX).unwrap(), 0x55);
        assert_eq!(snapshot.select_byte(u64::MAX).unwrap(), 0xa7);
        assert_eq!(selected.evaluate(), BigUint::from(0x31u8));
    }

    #[test]
    fn array_index_size_keeps_full_u32_and_numeric_factory_validates_bitvector_width() {
        let context = context();
        let array = AstContext::array(&context, u32::MAX);
        assert_eq!(array.index_size().unwrap(), u32::MAX);
        let error = match AstContext::select(&context, &array, BigUint::zero()) {
            Ok(_) => panic!("oversized concrete index width unexpectedly succeeded"),
            Err(error) => error,
        };
        assert!(error.contains("Size cannot be greater than"));

        let zero_size = AstContext::array(&context, 0);
        let error = match AstContext::select(&context, &zero_size, BigUint::zero()) {
            Ok(_) => panic!("zero-width concrete index unexpectedly succeeded"),
            Err(error) => error,
        };
        assert_eq!(error, "BvNode::init(): Size cannot be equal to zero.");
    }

    #[test]
    fn concat_array_failure_retains_evaluation_and_only_preceding_parent_links() {
        let context = context();
        let scalar = variable(&context, 0, 8);
        AstContext::update_variable(&context, "SymVar_0", BigUint::from(0x31u8)).unwrap();
        let array = AstContext::array(&context, 32);
        for array_first in [true, false] {
            let left = bv(1, 8, &context);
            let right = bv(2, 8, &context);
            let concat = AstContext::concat_many(&context, &[left, right]).unwrap();
            let hash = concat.get_hash();
            let parts = if array_first {
                [array.clone(), scalar.clone()]
            } else {
                [scalar.clone(), array.clone()]
            };
            // Install a stale child vector directly to isolate initializer ordering.
            concat.rc().borrow_mut().children = parts.into_iter().map(Some).collect();
            assert_eq!(
                concat.init(false).unwrap_err(),
                "ConcatNode::init(): Cannot take an array as argument."
            );
            assert_eq!(concat.bitvector_size(), 8);
            assert_eq!(concat.evaluate(), BigUint::from(0x31u8));
            assert_eq!(concat.get_hash(), hash);
            assert_eq!(concat.is_symbolized(), !array_first);
            assert_eq!(concat.level(), if array_first { 1 } else { 2 });
            assert!(!array.has_parent(&concat));
            assert_eq!(scalar.has_parent(&concat), !array_first);
        }
    }

    #[test]
    fn pcode_array_reference_uses_memory_instead_of_origin_id() {
        let context = context();
        let array = AstContext::array(&context, 64);
        let expression = SymbolicExpression::new(Some(array), 7, 0, String::new());
        expression.set_origin_memory(&MemoryAccess::new(0x1003, 1).unwrap());
        let reference = AstContext::reference(&context, expression).unwrap();
        assert_eq!(print_node(&reference).unwrap(), "ref!7");
        context.borrow_mut().set_representation(1).unwrap();
        assert_eq!(print_node(&reference).unwrap(), "ref_7");
        context.borrow_mut().set_representation(2).unwrap();
        assert_eq!(print_node(&reference).unwrap(), "Memory");
        let selected = AstContext::select(&context, &reference, BigUint::from(0x1003u32)).unwrap();
        assert_eq!(print_node(&selected).unwrap(), "select(Memory, 0x1003)");
    }

    #[test]
    fn deep_owned_graph_release_and_render_are_iterative() {
        let context = context();
        let mut node = bv(1, 1, &context);
        for _ in 0..12_000 {
            let expression = SymbolicExpression::new(Some(node.clone()), 1, 2, String::new());
            node = AstContext::reference(&context, expression).unwrap();
        }
        assert_eq!(node.level(), 12_002);
        assert!(print_node(&node).is_ok());
        drop(node);
        context.borrow_mut().garbage();
    }

    #[test]
    fn deep_reference_graph_on_small_stack_child() {
        if std::env::var_os("FERRITON_AST_SMALL_STACK_CHILD").is_none() {
            return;
        }
        std::thread::Builder::new()
            .stack_size(256 * 1024)
            .spawn(|| {
                let context = context();
                let weak_context = Rc::downgrade(&context);
                let leaf = bv(3, 8, &context);
                let mut references = leaf.clone();
                for id in 1..19_999 {
                    let expression =
                        SymbolicExpression::new(Some(references.clone()), id, 2, String::new());
                    references = AstContext::reference(&context, expression).unwrap();
                }
                assert_eq!(references.level(), 20_000);
                assert!(dereference(&references).unwrap().ptr_eq(&leaf));
                let unrolled = duplicate(&references, true).unwrap();
                assert_eq!(unrolled.evaluate(), leaf.evaluate());

                let mut addition = bv(1, 8, &context);
                let one = bv(1, 8, &context);
                for _ in 0..19_999 {
                    addition =
                        AstContext::binary(&context, BinaryOp::Add, &addition, &one).unwrap();
                }
                assert_eq!(addition.level(), 20_001);
                assert!(print_node(&addition).unwrap().len() > 100_000);

                let mut unary = bv(1, 8, &context);
                for _ in 0..19_999 {
                    unary = AstContext::unary(&context, UnaryOp::Neg, &unary).unwrap();
                }
                assert_eq!(unary.level(), 20_001);
                assert!(print_node(&unary).unwrap().len() > 100_000);
                let duplicated_unary = duplicate(&unary, false).unwrap();
                assert_eq!(duplicated_unary.evaluate(), unary.evaluate());

                drop(unrolled);
                drop(duplicated_unary);
                drop(unary);
                drop(references);
                drop(addition);
                drop(leaf);
                drop(one);
                assert!(weak_context.upgrade().is_some());
                while !context.borrow().anchors.is_empty() {
                    context.borrow_mut().garbage();
                }
                drop(context);
                assert!(weak_context.upgrade().is_none());
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn deep_reference_graph_small_stack_subprocess() {
        if std::env::var_os("FERRITON_AST_SMALL_STACK_CHILD").is_some() {
            return;
        }
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--exact")
            .arg(format!(
                "{}::deep_reference_graph_on_small_stack_child",
                module_path!().split_once("::").unwrap().1
            ))
            .arg("--nocapture")
            .env("FERRITON_AST_SMALL_STACK_CHILD", "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "small-stack child failed: {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
    }
}
