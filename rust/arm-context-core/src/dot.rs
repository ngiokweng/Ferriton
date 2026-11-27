//! Public DOT exports share the configured lifting engine's persistent graph state.

use super::{ArmContext, CallbackContext, ExpressionHandle, NodeHandle};

impl ArmContext {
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
