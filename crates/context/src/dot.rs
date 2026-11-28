//! Public DOT exports share the configured lifting engine's persistent graph state.

use super::{ArmContext, CallbackContext, ExpressionHandle, NodeHandle};

impl ArmContext {
    /// Export an AST as exact bytes through this owner's persistent DOT lifter.
    pub fn lift_to_dot_bytes(&self, root: Option<&NodeHandle>) -> Result<Vec<u8>, String> {
        self.check_lifting()?;
        self.state()?.dot.borrow_mut().lift_ast_bytes(root)
    }

    /// Export SSA metadata as exact bytes through this owner's persistent DOT lifter.
    pub fn lift_expression_to_dot_bytes(
        &self,
        expression: Option<&ExpressionHandle>,
    ) -> Result<Vec<u8>, String> {
        self.check_lifting()?;
        self.state()?
            .dot
            .borrow_mut()
            .lift_expression_bytes(expression)
    }

    /// Export Python source while preserving arbitrary-byte metadata.
    pub fn lift_to_python_bytes(
        &self,
        expression: Option<&ExpressionHandle>,
        instruction_comments: bool,
    ) -> Result<Vec<u8>, String> {
        self.check_lifting()?;
        ferriton_ast_foundation_core::lift_to_python_bytes(
            &self.ast,
            expression,
            instruction_comments,
        )
    }

    /// Export SMT-LIB while preserving arbitrary-byte metadata and native errors.
    pub fn lift_to_smt_bytes(
        &self,
        expression: Option<&ExpressionHandle>,
        assertions: bool,
        instruction_comments: bool,
    ) -> Result<Vec<u8>, String> {
        self.check_lifting()?;
        ferriton_ast_foundation_core::lift_to_smt_bytes(
            &self.ast,
            expression,
            assertions,
            instruction_comments,
        )
    }

    /// Export `root` and referenced graphs as DOT, retaining earlier lifter nodes and metadata.
    /// Return the native lifting guard or traversal error; AST presentation is unchanged.
    pub fn lift_to_dot(&self, root: Option<&NodeHandle>) -> Result<String, String> {
        self.check_lifting()?;
        self.state()?.dot.borrow_mut().lift_ast(root)
    }

    /// Export `expression` and its SSA slice as DOT with instruction clusters and a legend.
    /// Return native lifting/slice errors while preserving successful earlier lifter state.
    pub fn lift_expression_to_dot(
        &self,
        expression: Option<&ExpressionHandle>,
    ) -> Result<String, String> {
        self.check_lifting()?;
        self.state()?.dot.borrow_mut().lift_expression(expression)
    }
}

impl CallbackContext<'_> {
    /// Export bytes through the owner's persistent DOT lifter during a callback.
    pub fn lift_to_dot_bytes(&self, root: Option<&NodeHandle>) -> Result<Vec<u8>, String> {
        self.owner.lift_to_dot_bytes(root)
    }

    /// Export SSA graph bytes through the owner's persistent DOT lifter during a callback.
    pub fn lift_expression_to_dot_bytes(
        &self,
        expression: Option<&ExpressionHandle>,
    ) -> Result<Vec<u8>, String> {
        self.owner.lift_expression_to_dot_bytes(expression)
    }

    /// Export Python bytes through the live owner during a callback.
    pub fn lift_to_python_bytes(
        &self,
        expression: Option<&ExpressionHandle>,
        instruction_comments: bool,
    ) -> Result<Vec<u8>, String> {
        self.owner
            .lift_to_python_bytes(expression, instruction_comments)
    }

    /// Export SMT-LIB bytes through the live owner during a callback.
    pub fn lift_to_smt_bytes(
        &self,
        expression: Option<&ExpressionHandle>,
        assertions: bool,
        instruction_comments: bool,
    ) -> Result<Vec<u8>, String> {
        self.owner
            .lift_to_smt_bytes(expression, assertions, instruction_comments)
    }

    /// Export `root` through the owner's persistent DOT lifter, returning text or its native error.
    pub fn lift_to_dot(&self, root: Option<&NodeHandle>) -> Result<String, String> {
        self.owner.lift_to_dot(root)
    }

    /// Export an SSA expression through the owner's persistent DOT lifter with its live metadata.
    pub fn lift_expression_to_dot(
        &self,
        expression: Option<&ExpressionHandle>,
    ) -> Result<String, String> {
        self.owner.lift_expression_to_dot(expression)
    }
}
