//! Version-matched forward/reverse conversion over the existing shared AST.

use ferriton_ast_foundation_core::{
    AstContext, ComparisonOp, ContextHandle, ExpressionHandle, LogicalOp, NodeHandle, NodeType,
    extract_nodes, search,
};
use ferriton_numeric_core::BinaryOp;
use inkwell::{
    IntPredicate,
    builder::Builder,
    context::Context,
    memory_buffer::MemoryBuffer,
    module::Module,
    types::{BasicMetadataTypeEnum, BasicTypeEnum},
    values::{
        AnyValue, BasicValue, BasicValueEnum, CallSiteValue, InstructionOpcode, InstructionValue,
        IntValue,
    },
};
use num_bigint::BigUint;
use std::collections::HashMap;

const UNSUPPORTED: &str = "LLVMToTriton::do_convert(): LLVM instruction not supported";

/// LLVM ownership context used by the public direct converters.
pub use inkwell::context::Context as LlvmContext;
/// LLVM module retaining its context through the binding's checked lifetime.
pub use inkwell::module::Module as LlvmModule;
/// LLVM instruction handle for direct reverse conversion.
pub use inkwell::values::InstructionValue as LlvmInstruction;
/// LLVM integer handle for direct reverse conversion.
pub use inkwell::values::IntValue as LlvmInteger;

fn builder_error(error: inkwell::builder::BuilderError) -> String {
    error.to_string()
}
fn int(value: BasicValueEnum<'_>) -> Result<IntValue<'_>, String> {
    match value {
        BasicValueEnum::IntValue(value) => Ok(value),
        _ => Err(UNSUPPORTED.into()),
    }
}

// LLVM i1 represents both predicates and single-bit integers. SMT distinguishes them.
fn bitvector(node: NodeHandle) -> Result<NodeHandle, String> {
    if !node.is_logical() {
        return Ok(node);
    }
    let context = node.context();
    let one = AstContext::bitvector(&context, 1u8.into(), 1)?;
    let zero = AstContext::bitvector(&context, 0u8.into(), 1)?;
    AstContext::ite(&context, &node, &one, &zero)
}

/// Run the same target-independent per-module O3 pipeline as the original.
pub fn optimize(module: &Module<'_>) -> Result<(), String> {
    use inkwell::llvm_sys::{error::*, transforms::pass_builder::*};
    // SAFETY: the module is live for this call; LLVM owns all its values. Options
    // are created/disposed here, and LLVM explicitly accepts a null target machine.
    unsafe {
        let options = LLVMCreatePassBuilderOptions();
        LLVMPassBuilderOptionsSetVerifyEach(options, 0);
        let result = LLVMRunPasses(
            module.as_mut_ptr(),
            c"default<O3>".as_ptr(),
            std::ptr::null_mut(),
            options,
        );
        LLVMDisposePassBuilderOptions(options);
        if result.is_null() {
            return Ok(());
        }
        let message = LLVMGetErrorMessage(result);
        let text = std::ffi::CStr::from_ptr(message)
            .to_string_lossy()
            .into_owned();
        LLVMDisposeErrorMessage(message);
        Err(text)
    }
}

/// Convert ASTs into one persistent LLVM module, retaining variable lookup state.
pub struct TritonToLlvm<'ctx> {
    context: &'ctx Context,
    module: Module<'ctx>,
    builder: Builder<'ctx>,
    variables: HashMap<usize, IntValue<'ctx>>,
    owners: Vec<NodeHandle>,
}

impl<'ctx> TritonToLlvm<'ctx> {
    /// Create a fresh `tritonModule` within `context`, with no target machine.
    pub fn new(context: &'ctx Context) -> Self {
        Self {
            context,
            module: context.create_module("tritonModule"),
            builder: context.create_builder(),
            variables: HashMap::new(),
            owners: Vec::new(),
        }
    }

    /// Borrow the accumulated module; subsequent conversions append to this owner.
    pub fn module(&self) -> &Module<'ctx> {
        &self.module
    }

    /// Append a named function for `node`; optionally optimize the entire module.
    pub fn convert(
        &mut self,
        node: &NodeHandle,
        name: &str,
        optimized: bool,
    ) -> Result<&Module<'ctx>, String> {
        let mut variables = search(node, Some(NodeType::Variable))?;
        variables.sort_by_key(|v| v.symbolic_variable().map(|v| v.borrow().get_id()));
        let mut types: Vec<BasicMetadataTypeEnum<'ctx>> = Vec::new();
        for variable in &variables {
            let width = variable.bitvector_size();
            types.push(
                self.context
                    .custom_width_int_type(
                        std::num::NonZeroU32::new(width).ok_or("zero integer width")?,
                    )?
                    .into(),
            );
        }
        if node.bitvector_size() == 0 {
            return Err("zero-width LLVM return is outside the native-defined domain".into());
        }
        let ty = self
            .context
            .custom_width_int_type(
                std::num::NonZeroU32::new(node.bitvector_size()).ok_or("zero integer width")?,
            )?
            .fn_type(&types, false);
        let name = name.split('\0').next().unwrap_or_default();
        let function = self.module.add_function(name, ty, None);
        for (index, variable) in variables.iter().enumerate() {
            let argument = int(function
                .get_nth_param(index as u32)
                .ok_or("missing LLVM parameter")?)?;
            let owner = variable
                .symbolic_variable()
                .ok_or("missing symbolic variable")?;
            argument.set_name(owner.borrow().get_name());
            self.variables.insert(variable.identity(), argument);
            self.owners.push(variable.clone());
        }
        let block = self.context.append_basic_block(function, "entry");
        self.builder.position_at_end(block);
        let mut results = HashMap::new();
        for current in extract_nodes(node, true, true)? {
            if current.bitvector_size() != 0 {
                let result = self.convert_node(&current, &results)?;
                results.insert(current.identity(), result);
            }
        }
        let result = results.get(&node.identity()).ok_or("unordered_map::at")?;
        self.builder
            .build_return(Some(result))
            .map_err(builder_error)?;
        if optimized {
            optimize(&self.module)?;
        }
        Ok(&self.module)
    }

    fn select(
        &self,
        condition: IntValue<'ctx>,
        yes: IntValue<'ctx>,
        no: IntValue<'ctx>,
    ) -> Result<IntValue<'ctx>, String> {
        int(self
            .builder
            .build_select(condition, yes, no, "")
            .map_err(builder_error)?)
    }

    fn shift(
        &self,
        op: NodeType,
        value: IntValue<'ctx>,
        amount: IntValue<'ctx>,
    ) -> Result<IntValue<'ctx>, String> {
        let b = &self.builder;
        let ty = value.get_type();
        let width = u64::from(ty.get_bit_width());
        let valid = b
            .build_int_compare(IntPredicate::ULT, amount, ty.const_int(width, false), "")
            .map_err(builder_error)?;
        // Clamp before shifting. AShr at width - 1 already replicates the sign bit.
        let safe = self.select(valid, amount, ty.const_int(width - 1, false))?;
        let shifted = match op {
            NodeType::Shl => b.build_left_shift(value, safe, ""),
            _ => b.build_right_shift(value, safe, op == NodeType::Ashr, ""),
        }
        .map_err(builder_error)?;
        if op == NodeType::Ashr {
            Ok(shifted)
        } else {
            self.select(valid, shifted, ty.const_zero())
        }
    }

    fn division(
        &self,
        op: NodeType,
        x: IntValue<'ctx>,
        y: IntValue<'ctx>,
    ) -> Result<IntValue<'ctx>, String> {
        use NodeType::*;
        let b = &self.builder;
        let ty = x.get_type();
        let zero = ty.const_zero();
        let one = ty.const_int(1, false);
        let ones = ty.const_all_ones();
        let compare = |pred, lhs, rhs| {
            b.build_int_compare(pred, lhs, rhs, "")
                .map_err(builder_error)
        };
        let by_zero = compare(IntPredicate::EQ, y, zero)?;
        if ty.get_bit_width() == 1 {
            // i1 has no positive signed divisor, and -1 / -1 overflows.
            return if matches!(op, Udiv | Sdiv) {
                self.select(by_zero, one, x)
            } else {
                self.select(by_zero, x, zero)
            };
        }
        let divisor = self.select(by_zero, one, y)?;
        if op == Udiv {
            let quotient = b
                .build_int_unsigned_div(x, divisor, "")
                .map_err(builder_error)?;
            return self.select(by_zero, ones, quotient);
        }
        if op == Urem {
            let rem = b
                .build_int_unsigned_rem(x, divisor, "")
                .map_err(builder_error)?;
            return self.select(by_zero, x, rem);
        }
        // Both sdiv and srem are undefined for MIN / -1. Use +1 instead,
        // then negate the quotient with wrapping arithmetic.
        let by_minus_one = compare(IntPredicate::EQ, y, ones)?;
        let safe = self.select(by_minus_one, one, divisor)?;
        if op == Sdiv {
            let quotient = b.build_int_signed_div(x, safe, "").map_err(builder_error)?;
            let negated = b.build_int_neg(x, "").map_err(builder_error)?;
            let normal = self.select(by_minus_one, negated, quotient)?;
            let fallback = self.select(compare(IntPredicate::SLT, x, zero)?, one, ones)?;
            return self.select(by_zero, fallback, normal);
        }
        let mut rem = b.build_int_signed_rem(x, safe, "").map_err(builder_error)?;
        if op == Smod {
            // Only nonzero remainders of the opposite sign need adjustment.
            let signs = b.build_xor(rem, y, "").map_err(builder_error)?;
            let adjust = b
                .build_and(
                    compare(IntPredicate::NE, rem, zero)?,
                    compare(IntPredicate::SLT, signs, zero)?,
                    "",
                )
                .map_err(builder_error)?;
            let sum = b.build_int_add(rem, y, "").map_err(builder_error)?;
            rem = self.select(adjust, sum, rem)?;
        }
        self.select(by_zero, x, rem)
    }

    fn convert_node(
        &self,
        node: &NodeHandle,
        results: &HashMap<usize, IntValue<'ctx>>,
    ) -> Result<IntValue<'ctx>, String> {
        let nodes = node.children();
        let child_node = |i: usize| {
            nodes
                .get(i)
                .and_then(Option::as_ref)
                .ok_or("missing child".to_string())
        };
        let child = |i: usize| {
            results
                .get(&child_node(i)?.identity())
                .copied()
                .ok_or("unordered_map::at".to_string())
        };
        let b = &self.builder;
        let width = node.bitvector_size();
        let ty = self
            .context
            .custom_width_int_type(std::num::NonZeroU32::new(width).ok_or("zero integer width")?)?;
        use NodeType::*;
        let result = match node.node_type() {
            Variable => {
                return self
                    .variables
                    .get(&node.identity())
                    .copied()
                    .ok_or("map::at".into());
            }
            Reference => {
                let root = node
                    .referenced_expression()
                    .ok_or("SymbolicExpression::getAst(): No AST defined.")?
                    .root()?;
                return results
                    .get(&root.identity())
                    .copied()
                    .ok_or("unordered_map::at".into());
            }
            BitVector => {
                let mut words = node.evaluate().to_u64_digits();
                // LLVM reads every limb implied by the type, including a zero constant.
                words.resize(width.div_ceil(64) as usize, 0);
                return Ok(ty.const_int_arbitrary_precision(&words));
            }
            Add => b.build_int_add(child(0)?, child(1)?, ""),
            Sub => b.build_int_sub(child(0)?, child(1)?, ""),
            Mul => b.build_int_mul(child(0)?, child(1)?, ""),
            And => b.build_and(child(0)?, child(1)?, ""),
            Or => b.build_or(child(0)?, child(1)?, ""),
            Xor => b.build_xor(child(0)?, child(1)?, ""),
            Nand | Nor | Xnor => {
                let value = match node.node_type() {
                    Nand => b.build_and(child(0)?, child(1)?, ""),
                    Nor => b.build_or(child(0)?, child(1)?, ""),
                    _ => b.build_xor(child(0)?, child(1)?, ""),
                }
                .map_err(builder_error)?;
                b.build_not(value, "")
            }
            Not => b.build_not(child(0)?, ""),
            Neg => b.build_int_neg(child(0)?, ""),
            op @ (Shl | Lshr | Ashr) => return self.shift(op, child(0)?, child(1)?),
            op @ (Sdiv | Udiv | Srem | Urem | Smod) => {
                return self.division(op, child(0)?, child(1)?);
            }
            Equal | Distinct | Sge | Sgt | Sle | Slt | Uge | Ugt | Ule | Ult => {
                let predicate = match node.node_type() {
                    Equal => IntPredicate::EQ,
                    Distinct => IntPredicate::NE,
                    Sge => IntPredicate::SGE,
                    Sgt => IntPredicate::SGT,
                    Sle => IntPredicate::SLE,
                    Slt => IntPredicate::SLT,
                    Uge => IntPredicate::UGE,
                    Ugt => IntPredicate::UGT,
                    Ule => IntPredicate::ULE,
                    _ => IntPredicate::ULT,
                };
                b.build_int_compare(predicate, child(0)?, child(1)?, "")
            }
            Sx | Zx => {
                let input = child(1)?;
                if input.get_type() == ty {
                    return Ok(input);
                }
                if node.node_type() == Sx {
                    b.build_int_s_extend(input, ty, "")
                } else {
                    b.build_int_z_extend(input, ty, "")
                }
            }
            Extract => {
                let low = child_node(1)?
                    .integer_value()?
                    .to_u64_digits()
                    .first()
                    .copied()
                    .unwrap_or(0);
                let value = child(2)?;
                let shifted = if low == 0 {
                    value
                } else {
                    b.build_right_shift(value, value.get_type().const_int(low, false), false, "")
                        .map_err(builder_error)?
                };
                if shifted.get_type() == ty {
                    return Ok(shifted);
                }
                b.build_int_truncate(shifted, ty, "")
            }
            Concat => {
                let mut value = b
                    .build_int_z_extend(child(0)?, ty, "")
                    .map_err(builder_error)?;
                for i in 1..nodes.len() {
                    value = b
                        .build_left_shift(
                            value,
                            ty.const_int(u64::from(child_node(i)?.bitvector_size()), false),
                            "",
                        )
                        .map_err(builder_error)?;
                    let next = b
                        .build_int_z_extend(child(i)?, ty, "")
                        .map_err(builder_error)?;
                    value = b.build_or(value, next, "").map_err(builder_error)?;
                }
                return Ok(value);
            }
            Rol | Ror => {
                let rotation = child_node(1)?
                    .integer_value()?
                    .to_u32_digits()
                    .first()
                    .copied()
                    .unwrap_or(0)
                    % width;
                let input = child(0)?;
                if rotation == 0 {
                    return Ok(input);
                }
                let rotation = u64::from(rotation);
                let a = ty.const_int(rotation, false);
                let z = ty.const_int(u64::from(width) - rotation, false);
                // The pinned MSVC oracle evaluates CreateOr's right argument first;
                // instruction insertion order is observable in unoptimized IR.
                let (right, left) = if node.node_type() == Rol {
                    (
                        b.build_right_shift(input, z, false, ""),
                        b.build_left_shift(input, a, ""),
                    )
                } else {
                    (
                        b.build_left_shift(input, z, ""),
                        b.build_right_shift(input, a, false, ""),
                    )
                };
                b.build_or(
                    left.map_err(builder_error)?,
                    right.map_err(builder_error)?,
                    "",
                )
            }
            Ite => {
                return self.select(child(0)?, child(1)?, child(2)?);
            }
            Land | Lor | Lxor => {
                let mut value = child(0)?;
                for i in 1..nodes.len() {
                    value = match node.node_type() {
                        Land => b.build_and(value, child(i)?, ""),
                        Lor => b.build_or(value, child(i)?, ""),
                        _ => b.build_xor(value, child(i)?, ""),
                    }
                    .map_err(builder_error)?;
                }
                b.build_int_compare(
                    IntPredicate::EQ,
                    value,
                    self.context.bool_type().const_int(1, false),
                    "",
                )
            }
            Lnot => {
                let value = b.build_not(child(0)?, "").map_err(builder_error)?;
                b.build_int_compare(
                    IntPredicate::EQ,
                    value,
                    self.context.bool_type().const_int(1, false),
                    "",
                )
            }
            Bswap => {
                if width == 8 {
                    return child(0);
                }
                if !width.is_multiple_of(16) {
                    return Err("TritonToLLVM::do_convert(): Invalid bswap size.".into());
                }
                let intrinsic = inkwell::intrinsics::Intrinsic::find("llvm.bswap")
                    .ok_or("missing bswap intrinsic")?;
                let function = intrinsic
                    .get_declaration(&self.module, &[ty.into()])
                    .ok_or("missing bswap declaration")?;
                return int(b
                    .build_call(function, &[child(0)?.into()], "")
                    .map_err(builder_error)?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("missing bswap result")?);
            }
            Select => {
                let ptr = b
                    .build_int_to_ptr(child(1)?, self.context.ptr_type(Default::default()), "")
                    .map_err(builder_error)?;
                return int(b
                    .build_load(self.context.i8_type(), ptr, "")
                    .map_err(builder_error)?);
            }
            // Native STORE nodes have zero bitvector width and are skipped by extraction.
            _ => return Err("TritonToLLVM::do_convert(): Invalid kind of node.".into()),
        };
        result.map_err(builder_error)
    }
}

/// Allocator used to keep reverse variable IDs in the caller's existing registry.
type VariableAllocator<'a> = dyn FnMut(u32, &str) -> Result<NodeHandle, String> + 'a;

/// Reverse conversion with persistent native name-keyed variable owners.
pub struct LlvmToTriton<'a> {
    context: ContextHandle,
    allocate: Option<&'a mut VariableAllocator<'a>>,
    variables: HashMap<String, Option<NodeHandle>>,
}

impl<'a> LlvmToTriton<'a> {
    /// Resolve LLVM variable names in an existing AST context without allocating IDs.
    pub fn new(context: ContextHandle) -> Self {
        Self {
            context,
            allocate: None,
            variables: HashMap::new(),
        }
    }
    /// Allocate missing named values using the original Context's variable service.
    pub fn with_allocator(
        context: ContextHandle,
        allocate: &'a mut dyn FnMut(u32, &str) -> Result<NodeHandle, String>,
    ) -> Self {
        Self {
            context,
            allocate: Some(allocate),
            variables: HashMap::new(),
        }
    }
    fn variable(&mut self, name: &str, width: u32) -> Result<Option<NodeHandle>, String> {
        if let Some(node) = self.variables.get(name) {
            return Ok(node.clone());
        }
        let node = if let Some(allocate) = self.allocate.as_mut() {
            Some(allocate(width, name)?)
        } else {
            self.context.borrow().variable_node(name)?
        };
        self.variables.insert(name.into(), node.clone());
        Ok(node)
    }
    /// Convert the named function's entry terminator; retain cache across calls.
    pub fn convert_module(
        &mut self,
        module: &Module<'_>,
        name: &str,
    ) -> Result<Option<NodeHandle>, String> {
        let function = module
            .get_function(name.split('\0').next().unwrap_or_default())
            .ok_or(
                "LLVMToTriton::convert(): llvm::Module doesn't contain the given function name",
            )?;
        let instruction = function
            .get_first_basic_block()
            .and_then(|b| b.get_terminator())
            .ok_or(UNSUPPORTED)?;
        self.convert_instruction(instruction)
    }
    /// Convert one direct instruction, including a non-integer return instruction.
    pub fn convert_instruction(
        &mut self,
        instruction: InstructionValue<'_>,
    ) -> Result<Option<NodeHandle>, String> {
        if instruction.get_opcode() == InstructionOpcode::Return {
            return self.convert_value(
                instruction
                    .get_operand(0)
                    .and_then(|v| v.value())
                    .ok_or(UNSUPPORTED)?,
            );
        }
        if instruction.get_opcode() == InstructionOpcode::Call
            && instruction.get_type().is_void_type()
        {
            return self.variable(
                instruction
                    .get_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
                    .as_str(),
                0,
            );
        }
        let value = BasicValueEnum::try_from(instruction.as_any_value_enum())
            .map_err(|_| UNSUPPORTED.to_string())?;
        self.convert_value(value)
    }
    /// Convert `value`; an unresolved AST-only variable returns the native null result.
    pub fn convert_value(
        &mut self,
        value: BasicValueEnum<'_>,
    ) -> Result<Option<NodeHandle>, String> {
        let symbolized = match value.as_instruction_value() {
            None => !value.is_const(),
            Some(instruction) => match instruction.get_opcode() {
                InstructionOpcode::Load | InstructionOpcode::Phi => true,
                InstructionOpcode::Call => {
                    let call = CallSiteValue::try_from(instruction)
                        .map_err(|_| UNSUPPORTED.to_string())?;
                    let name = call
                        .get_called_fn_value()
                        .map(|v| v.get_name().to_string_lossy().into_owned())
                        .unwrap_or_default();
                    ![
                        "llvm.bswap.i",
                        "llvm.ctpop.i",
                        "llvm.fshl.i",
                        "llvm.fshr.i",
                        "llvm.umin.i",
                        "llvm.umax.i",
                        "llvm.smin.i",
                        "llvm.smax.i",
                        "llvm.bitreverse.i",
                    ]
                    .iter()
                    .any(|prefix| name.starts_with(prefix))
                }
                _ => false,
            },
        };
        if symbolized {
            let mut scalar = value.get_type();
            scalar = match scalar {
                BasicTypeEnum::VectorType(v) => v.get_element_type(),
                BasicTypeEnum::ScalableVectorType(v) => v.get_element_type(),
                _ => scalar,
            };
            let width = match scalar {
                BasicTypeEnum::IntType(t) => t.get_bit_width(),
                BasicTypeEnum::FloatType(t) => t.get_bit_width(),
                _ => 0,
            };
            return self.variable(value.get_name().to_str().map_err(|e| e.to_string())?, width);
        }
        self.convert_integer(value).map(Some)
    }

    fn required_value(&mut self, value: BasicValueEnum<'_>) -> Result<NodeHandle, String> {
        // Native consumers dereference absent children. Keep that undefined domain
        // outside the safe graph while preserving nullable top-level conversions.
        self.convert_value(value)?
            .ok_or("LLVM operand resolved to a null AST node".into())
    }

    fn convert_integer(&mut self, value: BasicValueEnum<'_>) -> Result<NodeHandle, String> {
        let integer = int(value)?;
        let width = integer.get_type().get_bit_width();
        let context = self.context.clone();
        let Some(instruction) = integer.as_instruction() else {
            if integer.is_constant_int() {
                // LLVM may print high-bit constants as signed decimal; recover all
                // limbs before rebuilding the unsigned bitvector value.
                let printed = integer.print_to_string();
                let text = printed.to_str().map_err(|e| e.to_string())?;
                let digits = text.split_whitespace().last().ok_or(UNSUPPORTED)?;
                let number = if digits == "true" {
                    BigUint::from(1u8)
                } else if digits == "false" {
                    BigUint::from(0u8)
                } else if let Some(negative) = digits.strip_prefix('-') {
                    let magnitude =
                        BigUint::parse_bytes(negative.as_bytes(), 10).ok_or(UNSUPPORTED)?;
                    (BigUint::from(1u8) << width) - magnitude
                } else {
                    BigUint::parse_bytes(digits.as_bytes(), 10).ok_or(UNSUPPORTED)?
                };
                return AstContext::bitvector(&context, number, width);
            }
            if integer.is_const() {
                return Err(UNSUPPORTED.into());
            }
            return self
                .variable(
                    integer.get_name().to_str().map_err(|e| e.to_string())?,
                    width,
                )?
                .ok_or("LLVM operand resolved to a null AST node".into());
        };
        let opcode = instruction.get_opcode();
        let operand = |i| {
            instruction
                .get_operand(i)
                .and_then(|v| v.value())
                .ok_or(UNSUPPORTED.to_string())
        };
        if matches!(
            opcode,
            InstructionOpcode::Call | InstructionOpcode::Load | InstructionOpcode::Phi
        ) {
            if opcode == InstructionOpcode::Call {
                let call =
                    CallSiteValue::try_from(instruction).map_err(|_| UNSUPPORTED.to_string())?;
                let name = call
                    .get_called_fn_value()
                    .map(|v| v.get_name().to_string_lossy().into_owned())
                    .unwrap_or_default();
                let min_max = match name.split_once(".i").map(|(op, _)| op) {
                    Some("llvm.umin") => Some(ComparisonOp::Ult),
                    Some("llvm.umax") => Some(ComparisonOp::Ugt),
                    Some("llvm.smin") => Some(ComparisonOp::Slt),
                    Some("llvm.smax") => Some(ComparisonOp::Sgt),
                    _ => None,
                };
                if let Some(op) = min_max {
                    let lhs = self.required_value(operand(0)?)?;
                    let rhs = self.required_value(operand(1)?)?;
                    let cond = AstContext::comparison(&context, op, &lhs, &rhs)?;
                    return AstContext::ite(&context, &cond, &lhs, &rhs);
                }
                if name.starts_with("llvm.bitreverse.i") {
                    let child = self.required_value(operand(0)?)?;
                    if width == 1 {
                        return Ok(child);
                    }
                    let bits = (0..width)
                        .map(|i| AstContext::extract(&context, i, i, &child))
                        .collect::<Result<Vec<_>, _>>()?;
                    return AstContext::concat_many(&context, &bits);
                }
                if name.contains("llvm.bswap.i") {
                    let child = self.required_value(operand(0)?)?;
                    return AstContext::bswap(&context, &child);
                }
                if name.contains("llvm.ctpop.i") {
                    let child = self.required_value(operand(0)?)?;
                    let size = child.bitvector_size();
                    let mut result = AstContext::bitvector(&context, BigUint::from(0u8), size)?;
                    for i in 0..size {
                        let bit = AstContext::extract(&context, i, i, &child)?;
                        let term = AstContext::zx(&context, size - 1, &bit)?;
                        result = AstContext::binary(&context, BinaryOp::Add, &result, &term)?;
                    }
                    return Ok(result);
                }
                if name.contains("llvm.fshl.i") || name.contains("llvm.fshr.i") {
                    let x = self.required_value(operand(0)?)?;
                    let y = self.required_value(operand(1)?)?;
                    let z = self.required_value(operand(2)?)?;
                    let bw = AstContext::bitvector(
                        &context,
                        BigUint::from(x.bitvector_size()),
                        x.bitvector_size(),
                    )?;
                    let z = AstContext::binary(&context, BinaryOp::Urem, &z, &bw)?;
                    let amount = AstContext::binary(&context, BinaryOp::Sub, &bw, &z)?;
                    // AST shifts by the full width yield zero, including at z == 0.
                    let (left, right) = if name.contains("llvm.fshr.i") {
                        (&amount, &z)
                    } else {
                        (&z, &amount)
                    };
                    let lhs = AstContext::binary(&context, BinaryOp::Shl, &x, left)?;
                    let rhs = AstContext::binary(&context, BinaryOp::Lshr, &y, right)?;
                    return AstContext::binary(&context, BinaryOp::Or, &lhs, &rhs);
                }
            }
            return self
                .variable(
                    integer.get_name().to_str().map_err(|e| e.to_string())?,
                    width,
                )?
                .ok_or("LLVM operand resolved to a null AST node".into());
        }
        use InstructionOpcode as I;
        match opcode {
            I::Trunc | I::SExt | I::ZExt => {
                let node = bitvector(self.required_value(operand(0)?)?)?;
                if opcode == I::Trunc {
                    return AstContext::extract(&context, width - 1, 0, &node);
                }
                let amount = width - node.bitvector_size();
                if opcode == I::SExt {
                    AstContext::sx(&context, amount, &node)
                } else {
                    AstContext::zx(&context, amount, &node)
                }
            }
            I::Select => {
                let mut condition = self.required_value(operand(0)?)?;
                let yes = bitvector(self.required_value(operand(1)?)?)?;
                let no = bitvector(self.required_value(operand(2)?)?)?;
                if !condition.is_logical() {
                    let one = AstContext::bitvector(&context, 1u8.into(), 1)?;
                    condition = AstContext::equal(&context, &condition, &one)?;
                }
                AstContext::ite(&context, &condition, &yes, &no)
            }
            I::ICmp => {
                let lhs = bitvector(self.required_value(operand(0)?)?)?;
                let rhs = bitvector(self.required_value(operand(1)?)?)?;
                let op = match instruction.get_icmp_predicate().ok_or(UNSUPPORTED)? {
                    IntPredicate::EQ => ComparisonOp::Equal,
                    IntPredicate::NE => ComparisonOp::Distinct,
                    IntPredicate::UGE => ComparisonOp::Uge,
                    IntPredicate::UGT => ComparisonOp::Ugt,
                    IntPredicate::ULE => ComparisonOp::Ule,
                    IntPredicate::ULT => ComparisonOp::Ult,
                    IntPredicate::SGE => ComparisonOp::Sge,
                    IntPredicate::SGT => ComparisonOp::Sgt,
                    IntPredicate::SLE => ComparisonOp::Sle,
                    IntPredicate::SLT => ComparisonOp::Slt,
                };
                AstContext::comparison(&context, op, &lhs, &rhs)
            }
            I::Add
            | I::Sub
            | I::Mul
            | I::And
            | I::Or
            | I::Xor
            | I::AShr
            | I::LShr
            | I::Shl
            | I::SDiv
            | I::UDiv
            | I::SRem
            | I::URem => {
                let lhs = self.required_value(operand(0)?)?;
                let rhs = self.required_value(operand(1)?)?;
                if lhs.is_logical() && rhs.is_logical() && matches!(opcode, I::And | I::Or | I::Xor)
                {
                    let op = match opcode {
                        I::And => LogicalOp::And,
                        I::Or => LogicalOp::Or,
                        _ => LogicalOp::Xor,
                    };
                    let cond = AstContext::logical_many(&context, op, &[lhs, rhs])?;
                    return bitvector(cond);
                }
                let op = match opcode {
                    I::Add => BinaryOp::Add,
                    I::Sub => BinaryOp::Sub,
                    I::Mul => BinaryOp::Mul,
                    I::And => BinaryOp::And,
                    I::Or => BinaryOp::Or,
                    I::Xor => BinaryOp::Xor,
                    I::AShr => BinaryOp::Ashr,
                    I::LShr => BinaryOp::Lshr,
                    I::Shl => BinaryOp::Shl,
                    I::SDiv => BinaryOp::Sdiv,
                    I::UDiv => BinaryOp::Udiv,
                    I::SRem => BinaryOp::Srem,
                    _ => BinaryOp::Urem,
                };
                AstContext::binary(&context, op, &bitvector(lhs)?, &bitvector(rhs)?)
            }
            _ => Err(UNSUPPORTED.into()),
        }
    }
}

/// Parse text into a module owned by `context`; parsing is not code execution.
pub fn parse_ir<'ctx>(context: &'ctx Context, text: &str) -> Result<Module<'ctx>, String> {
    context
        .create_module_from_ir(MemoryBuffer::create_from_memory_range_copy(
            text.as_bytes(),
            "input",
        ))
        .map_err(|e| e.to_string_lossy().into_owned())
}

/// Export `node` into native LLVM module text with optional O3 optimization.
pub fn lift_to_llvm(node: &NodeHandle, name: &str, optimized: bool) -> Result<String, String> {
    let context = Context::create();
    let mut converter = TritonToLlvm::new(&context);
    converter.convert(node, name, optimized)?;
    Ok(converter
        .module()
        .print_to_string()
        .to_string_lossy()
        .into_owned())
}

/// Optimize `node` through LLVM and reconstruct it in its original AST context.
pub fn simplify_ast_via_llvm(node: &NodeHandle) -> Result<Option<NodeHandle>, String> {
    let context = Context::create();
    let mut converter = TritonToLlvm::new(&context);
    let module = converter.convert(node, "__tmp", true)?;
    let ast = node.context();
    let Some(result) = LlvmToTriton::new(ast.clone()).convert_module(module, "__tmp")? else {
        return Ok(None);
    };
    if node.is_logical() && !result.is_logical() {
        let one = AstContext::bitvector(&ast, 1u8.into(), 1)?;
        AstContext::equal(&ast, &result, &one).map(Some)
    } else if !node.is_logical() {
        bitvector(result).map(Some)
    } else {
        Ok(Some(result))
    }
}

/// Stateless stream lifter; every export owns a fresh LLVM context and module.
#[derive(Default)]
pub struct LiftingToLlvm;

impl LiftingToLlvm {
    /// Append `node`'s module to `stream`, returning the same stream after success.
    pub fn lift_to<'s, W: std::io::Write>(
        &self,
        stream: &'s mut W,
        node: &NodeHandle,
        name: &str,
        optimized: bool,
    ) -> Result<&'s mut W, String> {
        let text = lift_to_llvm(node, name, optimized)?;
        stream
            .write_all(text.as_bytes())
            .map_err(|e| e.to_string())?;
        Ok(stream)
    }

    /// Append `expression`'s referenced graph to `stream` and return that stream.
    pub fn lift_expression_to<'s, W: std::io::Write>(
        &self,
        stream: &'s mut W,
        expression: &ExpressionHandle,
        name: &str,
        optimized: bool,
    ) -> Result<&'s mut W, String> {
        self.lift_to(stream, &expression.root()?, name, optimized)
    }

    /// Optimize `node` and return its reconstructed graph or native null result.
    pub fn simplify(&self, node: &NodeHandle) -> Result<Option<NodeHandle>, String> {
        simplify_ast_via_llvm(node)
    }
}
