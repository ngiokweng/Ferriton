//! ARM32 and AArch64 execution, ASTs and symbolic engines through one Rust crate.
//!
//! Optional solver and LLVM backends are disabled by default. See the repository
//! README and `docs/backends.md` for setup and examples.
#![forbid(unsafe_code)]

pub use ferriton_aarch64_core as aarch64;
pub use ferriton_architecture_values_core as values;
pub use ferriton_arm_context_core as context;
pub use ferriton_arm_operands_core as operands;
pub use ferriton_arm32_core as arm32;
pub use ferriton_ast_foundation_core as ast;
pub use ferriton_concrete_cpu_core as cpu;
pub use ferriton_llvm_core as llvm;
pub use ferriton_modes_core as modes;
pub use ferriton_numeric_core as numeric;
pub use ferriton_solver_core as solver;
pub use ferriton_symbolic_variable_core as variables;
pub use ferriton_synthesis_core as synthesis;

pub use ast::{AstContext, BasicBlock, Instruction, MemoryAccess, NodeHandle};
pub use context::stubs;
pub use context::{
    Aarch64MemoryModel, Architecture, ArmContext, CallbackContext, ExecutionFault,
    InstructionHandle,
};
