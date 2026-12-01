//! Symbolic expressions, AST graphs, paths, memory and taint.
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

/// Maximum bitvector width, including a 2048-bit streaming vector's complete ZA array.
pub const MAX_BITVECTOR_SIZE: u32 = 524_288;

fn mask512() -> BigUint {
    (BigUint::one() << 512usize) - BigUint::one()
}

fn mask(width: u32) -> BigUint {
    // Invalid widths can remain cached after a caught initialization error.
    if width == 0 || width > MAX_BITVECTOR_SIZE {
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
    register_aliases: HashMap<u32, Vec<u32>>,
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
            register_aliases: HashMap::new(),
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

    /// Refresh composite register layouts from `cpu`, retaining canonical taint membership.
    pub fn configure_register_aliases(&mut self, cpu: &impl RegisterState) {
        self.register_aliases.clear();
        for id in 0..cpu.register_count() as u32 {
            let fragments = cpu.register_fragments(RegisterId(id));
            if !fragments.is_empty() {
                self.register_aliases
                    .insert(id, fragments.into_iter().map(|(id, _)| id.0).collect());
            }
        }
        self.registers
            .retain(|id| cpu.get_register(RegisterId(*id)).is_ok());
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
        if let Some(parts) = self.register_aliases.get(&register.get_id().0) {
            return parts.iter().any(|id| self.registers.contains(id));
        }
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
        if let Some(parts) = self.register_aliases.get(&register.get_id().0) {
            for &id in parts {
                Self::set_member(&mut self.registers, id, flag);
            }
            return flag;
        }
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
        let fragments = cpu.register_fragments(register.get_id());
        if !fragments.is_empty() {
            if !fragments
                .iter()
                .any(|(id, _)| self.symbolic_registers[id.0 as usize].is_some())
            {
                return Ok(None);
            }
            let value = cpu
                .composite_register_value(register.get_id())
                .ok_or("Missing composite register snapshot")?;
            let root = self.register_ast_from_value(cpu, register, value)?;
            let expression =
                self.new_expression(Some(&root), 1, "Composite register view".into())?;
            expression.set_origin_register(register);
            expression.set_tainted(fragments.iter().any(|(id, _)| {
                self.symbolic_registers[id.0 as usize]
                    .as_ref()
                    .is_some_and(ExpressionHandle::is_tainted)
            }));
            return Ok(Some(expression));
        }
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
        let fragments = cpu.register_fragments(register.get_id());
        if !fragments.is_empty() {
            for (id, _) in fragments {
                if let Ok(part) = cpu.get_register(id) {
                    self.concretize_register(cpu, &part);
                }
            }
            return;
        }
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
        let fragments = cpu.register_fragments(register.get_id());
        if !fragments.is_empty() {
            let context = self.paths.ast_context.clone();
            let width = register.get_bit_size();
            let mut root = AstContext::bitvector(&context, BigUint::default(), width)?;
            for (id, low) in fragments {
                let part = cpu.get_register(id)?;
                let bits = part.get_bit_size();
                let concrete = (&value >> low) & ((BigUint::from(1u32) << bits) - 1u32);
                let node = self.register_ast_from_value(cpu, &part, concrete)?;
                let extended = AstContext::zx(&context, width - bits, &node)?;
                let shifted = AstContext::binary(
                    &context,
                    BinaryOp::Shl,
                    &extended,
                    &AstContext::bitvector(&context, low.into(), width)?,
                )?;
                root = AstContext::binary(&context, BinaryOp::Or, &root, &shifted)?;
            }
            return Ok(root);
        }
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
        let fragments = cpu.register_fragments(register.get_id());
        if !fragments.is_empty() {
            let reference = AstContext::reference(&self.paths.ast_context, expression.clone())?;
            for (part_id, low) in fragments {
                let part = cpu.get_register(part_id)?;
                let node = AstContext::extract(
                    &self.paths.ast_context,
                    low + part.get_bit_size() - 1,
                    low,
                    &reference,
                )?;
                let owner = self.new_expression(Some(&node), 1, expression.comment())?;
                owner.set_tainted(expression.is_tainted());
                owner.set_origin_register(&part);
                self.symbolic_registers[part_id.0 as usize] = Some(owner);
            }
            return Ok(Some(root.evaluate()));
        }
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
        // Predicate registers can be complete one- or two-byte parents.
        if register.get_id() == parent.get_id() && width == parent_width {
            return Ok(node.clone());
        }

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
            size if size >= 4 && width <= MAX_BITVECTOR_SIZE => {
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
        self.formatted_expression_bytes_with_array_literals(false)
    }

    fn formatted_expression_bytes_with_array_literals(
        &self,
        array_literals: bool,
    ) -> Result<Vec<u8>, String> {
        let root = self.root.clone().ok_or_else(|| {
            "SymbolicExpression::getFormattedExpression(): No AST defined.".to_string()
        })?;
        let representation = root.context().borrow().representation();
        let mut output = ByteOutput::default();
        match representation {
            0 if root.is_array() && root.node_type() == NodeType::Array && !array_literals => {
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
                output.push_bytes(&print_node_bytes_with_array_literals(
                    &root,
                    array_literals,
                )?);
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
        output.push_bytes(
            &expression
                .rc()
                .borrow()
                .formatted_expression_bytes_with_array_literals(!python)?,
        );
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
            output.push_bytes(&print_node_bytes_with_array_literals(
                &AstContext::assert_(context, &node)?,
                !python,
            )?);
            output.push('\n');
        }
        output.push_str("(check-sat)\n(get-model)\n");
    }
    // The native lifters restore only after successful output; error paths deliberately skip this.
    context.borrow_mut().set_representation(saved)?;
    Ok(output.0)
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
    print_node_bytes_with_array_literals(root, false)
}

fn print_node_bytes_with_array_literals(
    root: &NodeHandle,
    array_literals: bool,
) -> Result<Vec<u8>, String> {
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
            NodeKind::Array { index_size, .. } if array_literals && representation == 0 => {
                // All initial arrays are zero-filled in both solver backends.
                // Literals also keep independent index widths from sharing the
                // legacy display name used by native AST formatting.
                output.push_str(&format!(
                    "((as const (Array (_ BitVec {index_size}) (_ BitVec 8))) (_ bv0 8))"
                ));
            }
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
        Self::create(context, NodeKind::Integer(value), Vec::new())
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
                // Compare the complete shift amount before folding oversized shifts.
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
            if width > MAX_BITVECTOR_SIZE {
                return Err("ConcatNode::init(): Size cannot be greater than triton::bitsize::max_supported.".into());
            }
            let mut value_out = value;
            for part in children.iter().skip(1).flatten() {
                value_out = (value_out << part.bitvector_size() as usize) | part.evaluate();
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
            let value_out = if low >= MAX_BITVECTOR_SIZE {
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
            if width > MAX_BITVECTOR_SIZE {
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
                value | (mask(width) ^ mask(size))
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
            if width > MAX_BITVECTOR_SIZE {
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
