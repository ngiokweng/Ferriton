//! LLVM feature/lifecycle guards and owner/scoped Context forwarding.

use super::*;

impl ArmContext {
    /// Export `node` with native function naming and optional target-independent O3.
    pub fn lift_to_llvm(
        &self,
        node: Option<&NodeHandle>,
        name: &str,
        optimized: bool,
    ) -> Result<String, String> {
        self.check_lifting()?;
        #[cfg(feature = "llvm")]
        {
            ferriton_llvm_core::lift_to_llvm(
                node.ok_or("TritonToLLVM::do_convert(): node cannot be null.")?,
                name,
                optimized,
            )
        }
        #[cfg(not(feature = "llvm"))]
        {
            let _ = (node, name, optimized);
            Err("Context::liftToLLVM(): Triton not built with LLVM".into())
        }
    }

    /// Export the shared expression and all referenced ASTs through LLVM.
    pub fn lift_expression_to_llvm(
        &self,
        expression: &ExpressionHandle,
        name: &str,
        optimized: bool,
    ) -> Result<String, String> {
        self.lift_to_llvm(Some(&expression.root()?), name, optimized)
    }

    /// Optimize `node` through LLVM, retaining its graph context and variable owners.
    pub fn simplify_ast_via_llvm(
        &self,
        node: Option<&NodeHandle>,
    ) -> Result<Option<NodeHandle>, String> {
        self.check_lifting()?;
        #[cfg(feature = "llvm")]
        {
            ferriton_llvm_core::simplify_ast_via_llvm(
                node.ok_or("TritonToLLVM::do_convert(): node cannot be null.")?,
            )
        }
        #[cfg(not(feature = "llvm"))]
        {
            let _ = node;
            Err("Context::simplifyAstViaLLVM(): Triton not built with LLVM".into())
        }
    }

    /// Dispatch in native precedence: Solver, LLVM, then symbolic callbacks.
    pub fn simplify_with_backends(
        &mut self,
        node: Option<&NodeHandle>,
        using_solver: bool,
        using_llvm: bool,
    ) -> Result<Option<NodeHandle>, String> {
        if using_solver {
            self.simplify_ast_via_solver(node).map(Some)
        } else if using_llvm {
            self.simplify_ast_via_llvm(node)
        } else {
            self.simplify(node).map(Some)
        }
    }
}

impl CallbackContext<'_> {
    /// Export a shared graph within this callback's live Context scope.
    pub fn lift_to_llvm(
        &self,
        node: Option<&NodeHandle>,
        name: &str,
        optimized: bool,
    ) -> Result<String, String> {
        self.owner.lift_to_llvm(node, name, optimized)
    }
    /// Export a symbolic expression within this callback's live Context scope.
    pub fn lift_expression_to_llvm(
        &self,
        expression: &ExpressionHandle,
        name: &str,
        optimized: bool,
    ) -> Result<String, String> {
        self.owner
            .lift_expression_to_llvm(expression, name, optimized)
    }
    /// Simplify through LLVM without retaining callback/Context borrows in LLVM.
    pub fn simplify_ast_via_llvm(
        &self,
        node: Option<&NodeHandle>,
    ) -> Result<Option<NodeHandle>, String> {
        self.owner.simplify_ast_via_llvm(node)
    }
    /// Select Solver, LLVM or symbolic callbacks with the native precedence.
    pub fn simplify_with_backends(
        &mut self,
        node: Option<&NodeHandle>,
        using_solver: bool,
        using_llvm: bool,
    ) -> Result<Option<NodeHandle>, String> {
        self.owner
            .simplify_with_backends(node, using_solver, using_llvm)
    }
}
