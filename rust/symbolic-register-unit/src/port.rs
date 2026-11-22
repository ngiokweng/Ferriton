//! Differential adapter for the register-state operations in the shared AST core.
#![forbid(unsafe_code)]

/// Run the captured SymbolicEngine register workloads through the binding-free implementation.
pub fn scenario(request: String) -> Result<String, String> {
    ferriton_ast_foundation_observer::scenario(request)
}
