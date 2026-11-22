#![forbid(unsafe_code)]

#[path = "../../ast-foundation-unit/src/port.rs"]
pub mod model;

/// Observe the shared Rust registry through the verification bridge.
pub fn scenario(request: String) -> Result<String, String> {
    model::scenario(request)
}
