//! Verification facade over the single production graph implementation.
#![forbid(unsafe_code)]

#[path = "../../ast-foundation-unit/src/port.rs"]
pub mod model;

/// Observe the same graph model as the foundation and binding-free core targets.
pub fn scenario(request: String) -> Result<String, String> {
    model::scenario(request)
}
