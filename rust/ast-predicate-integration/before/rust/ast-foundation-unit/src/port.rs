//! Bounded Triton AST/reference foundation and its characterization transport.
#![forbid(unsafe_code)]

use ferriton_architecture_values_core::{BitsVector, Immediate, Register, RegisterId};
use ferriton_modes_core::{Mode, Modes};
use ferriton_numeric_core::{BinaryOp, BitVector, UnaryOp};
use ferriton_symbolic_variable_core::SymbolicVariable;
#[cfg(feature = "verification")]
use ferriton_symbolic_variable_core::VariableKind;
use num_bigint::BigUint;
use num_traits::{One, Zero};
use std::cell::RefCell;
#[cfg(feature = "verification")]
use std::collections::BTreeMap;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt;
use std::rc::{Rc, Weak};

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
    let mask = mask512();
    (((&value << shift as usize) & &mask) | (&value >> (512 - shift as usize)) | BigUint::one())
        & mask
}

/// An explicit AST node family. The numeric discriminants match Triton's AST enum.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum NodeType {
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
    Shl = 71,
    Smod = 83,
    Srem = 89,
    Sub = 97,
    Udiv = 101,
    Urem = 127,
    Xnor = 131,
    Xor = 137,
    BitVector = 139,
    Concat = 151,
    Extract = 173,
    Integer = 191,
    Reference = 229,
    Sx = 239,
    Variable = 241,
    Zx = 251,
}

#[derive(Clone)]
enum NodeKind {
    Integer(BigUint),
    BitVector,
    Variable(Rc<RefCell<SymbolicVariable>>),
    Binary(BinaryOp),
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
}

impl NodeKind {
    fn node_type(&self) -> NodeType {
        match self {
            Self::Integer(_) => NodeType::Integer,
            Self::BitVector => NodeType::BitVector,
            Self::Variable(_) => NodeType::Variable,
            Self::Binary(operation) => binary_metadata(*operation).0,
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
        }
    }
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

    fn identity(&self) -> usize {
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
            NodeKind::Reference(_) => node.logical,
            _ => false,
        }
    }

    pub fn is_array(&self) -> bool {
        let node = self.rc().borrow();
        match &node.kind {
            NodeKind::Reference(_) => node.array,
            _ => false,
        }
    }

    pub fn integer_value(&self) -> Result<BigUint, String> {
        let node = self.rc().borrow();
        match &node.kind {
            NodeKind::Integer(value) => Ok(value.clone()),
            _ => Err("triton::ast::getInteger(): You must provide an INTEGER_NODE.".into()),
        }
    }

    pub fn children(&self) -> Vec<Option<NodeHandle>> {
        self.rc().borrow().children.clone()
    }

    pub fn context(&self) -> ContextHandle {
        self.rc().borrow().context.clone()
    }

    pub fn identical(&self, other: &Self) -> bool {
        self.ptr_eq(other)
    }

    fn set_parent(&self, parent: &Self) {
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

    fn remove_parent(&self, parent: &Self) {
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
        let mut work = vec![(self.clone(), false)];
        let mut visited = HashSet::new();
        let mut ordered = Vec::new();
        while let Some((node, post)) = work.pop() {
            let key = node.identity();
            if post {
                ordered.push(node);
                continue;
            }
            if !visited.insert(key) {
                continue;
            }
            work.push((node.clone(), true));
            for parent in node.live_parents() {
                if !visited.contains(&parent.identity()) {
                    work.push((parent, false));
                }
            }
        }
        ordered.reverse();
        for node in ordered {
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

impl Drop for NodeHandle {
    fn drop(&mut self) {
        let Some(initial) = self.0.take() else {
            return;
        };
        let mut pending = vec![initial];
        while let Some(node_rc) = pending.pop() {
            if Rc::strong_count(&node_rc) == 1
                && let Ok(mut node) = node_rc.try_borrow_mut()
            {
                let identity = Rc::as_ptr(&node_rc) as usize;
                let children = std::mem::take(&mut node.children);
                for mut handle in children.into_iter().flatten() {
                    if let Some(child_rc) = handle.0.take() {
                        child_rc.borrow_mut().parents.remove(&identity);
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

pub type ContextHandle = Rc<RefCell<AstContext>>;

#[derive(Clone)]
pub struct ExpressionHandle(Option<Rc<RefCell<SymbolicExpression>>>);

impl ExpressionHandle {
    fn rc(&self) -> &Rc<RefCell<SymbolicExpression>> {
        self.0.as_ref().expect("live expression handle")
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
    comment: String,
    address: u64,
    disassembly: String,
    tainted: bool,
    origin_memory: MemoryAccess,
    origin_register: Register,
}

impl SymbolicExpression {
    #[expect(
        clippy::new_ret_no_self,
        reason = "the public constructor returns the Rc-backed shared handle used by reference nodes"
    )]
    pub fn new(root: Option<NodeHandle>, id: u64, kind: u32, comment: String) -> ExpressionHandle {
        ExpressionHandle(Some(Rc::new(RefCell::new(Self {
            root,
            id,
            kind,
            comment,
            address: u64::MAX,
            disassembly: String::new(),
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
            disassembly: String::new(),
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

    pub fn comment(&self) -> &str {
        &self.comment
    }

    pub fn address(&self) -> u64 {
        self.address
    }

    pub fn disassembly(&self) -> &str {
        &self.disassembly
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
        self.comment = comment;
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
        self.disassembly = disassembly;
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
        let root = self.root.clone().ok_or_else(|| {
            "SymbolicExpression::getFormattedComment(): No AST defined.".to_string()
        })?;
        if self.comment.is_empty() {
            return Ok(String::new());
        }
        match root.context().borrow().representation() {
            0 | 2 => Ok(format!("; {}", self.comment)),
            1 => Ok(format!("# {}", self.comment)),
            _ => Err(
                "SymbolicExpression::getFormattedComment(): Invalid AST representation mode."
                    .into(),
            ),
        }
    }

    pub fn formatted_expression(&self) -> Result<String, String> {
        let root = self.root.clone().ok_or_else(|| {
            "SymbolicExpression::getFormattedExpression(): No AST defined.".to_string()
        })?;
        let representation = root.context().borrow().representation();
        let text = match representation {
            0 => format!(
                "(define-fun {} () (_ BitVec {}) {})",
                self.formatted_id()?,
                root.bitvector_size(),
                print_node(&root)?
            ),
            1 | 2 => format!("{} = {}", self.formatted_id()?, print_node(&root)?),
            _ => {
                return Err(
                    "SymbolicExpression::getFormattedExpression(): Invalid AST representation mode."
                        .into(),
                );
            }
        };
        if self.comment.is_empty() {
            Ok(text)
        } else {
            Ok(format!("{text} {}", self.formatted_comment()?))
        }
    }
}

enum PrintPart {
    Text(String),
    Node(NodeHandle),
}

/// Render this finite grammar without using the host call stack.
pub fn print_node(root: &NodeHandle) -> Result<String, String> {
    let mut pending = vec![PrintPart::Node(root.clone())];
    let mut output = String::new();
    while let Some(part) = pending.pop() {
        let node = match part {
            PrintPart::Text(text) => {
                output.push_str(&text);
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
                    output.push_str(variable.get_alias());
                }
            }
            NodeKind::Reference(Some(expression)) => {
                output.push_str(&expression.rc().borrow().formatted_id()?);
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
    Ok(output)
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

    fn collect(&mut self, node: &NodeHandle) {
        let level = node.level();
        if level != 0 && level.is_multiple_of(10_000) {
            self.anchors.push_front(node.clone());
        }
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
        Self::operator(context, kind, vec![child.clone()])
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
        let node_context = children[0].context();
        let node = Self::new_node(
            &node_context,
            kind,
            children.into_iter().map(Some).collect(),
        )?;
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

    if !matches!(&kind, NodeKind::Variable(_)) {
        for child in &children {
            let Some(child) = child else { continue };
            child.set_parent(handle);
            symbolized |= child.is_symbolized();
            depth = depth.max(child.level().wrapping_add(1));
        }
        let mut node = handle.rc().borrow_mut();
        node.symbolized = symbolized;
        node.depth = depth;
    }

    let (node_type, current_children, width, depth, variable) = {
        let node = handle.rc().borrow();
        let variable = match &node.kind {
            NodeKind::Variable(variable) => Some(variable.clone()),
            _ => None,
        };
        (
            node.kind.node_type(),
            node.children.clone(),
            node.width,
            node.depth,
            variable,
        )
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
    } else {
        let mut hash = BigUint::from(node_type as u32) * BigUint::from(current_children.len());
        for (index, child) in current_children.iter().enumerate() {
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
    let _ = width;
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
            node.logical,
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
    if width != 0 {
        output["signed"] = json!(value.signed());
        output["mask"] = json!(hex(&mask(width)));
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
        "comment": expression.comment,
        "address": hex(&BigUint::from(expression.address)),
        "disassembly": expression.disassembly,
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

#[cfg(feature = "verification")]
struct Session {
    contexts: BTreeMap<String, ContextHandle>,
    settings: BTreeMap<String, Rc<RefCell<Modes>>>,
    nodes: BTreeMap<String, NodeHandle>,
    variables: BTreeMap<String, Rc<RefCell<SymbolicVariable>>>,
    expressions: BTreeMap<String, ExpressionHandle>,
    memories: BTreeMap<String, MemoryAccess>,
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

    fn execute(&mut self, op: &Value) -> Result<Value, ExecuteError> {
        let action = text(op, "op")?;
        match action.as_str() {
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
            "extract" | "search" => {
                let node = Self::get(&self.nodes, op, "node")?;
                let output = if action == "extract" {
                    let unroll = flag(op, "unroll")?;
                    let reverse = flag(op, "reverse")?;
                    extract_nodes(&node, unroll, reverse).map_err(ExecuteError::Native)?
                } else {
                    let requested = small(op, "type")?;
                    if !matches!(requested, 0 | 7 | 137 | 139 | 191 | 229 | 241) {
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

#[cfg(feature = "verification")]
fn extract_nodes(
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

#[cfg(feature = "verification")]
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

    fn context() -> ContextHandle {
        AstContext::shared(AstContext::default_modes())
    }

    fn bv(value: u32, width: u32, context: &ContextHandle) -> NodeHandle {
        AstContext::bitvector(context, BigUint::from(value), width).unwrap()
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
