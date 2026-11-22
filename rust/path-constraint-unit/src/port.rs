//! Verification facade over the shared AST and PathConstraint model.
#![forbid(unsafe_code)]

#[path = "../../ast-foundation-unit/src/port.rs"]
pub mod model;

/// Observe PathConstraint behavior through the production shared model.
pub fn scenario(request: String) -> Result<String, String> {
    model::scenario(request)
}
