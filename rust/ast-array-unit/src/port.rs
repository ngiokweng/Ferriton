//! Verification facade over the shared AST graph implementation.
#![forbid(unsafe_code)]

#[path = "../../ast-foundation-unit/src/port.rs"]
pub mod model;

/// Exercise the ARRAY/SELECT/STORE behavior through the production graph.
pub fn scenario(request: String) -> Result<String, String> {
    model::scenario(request)
}
