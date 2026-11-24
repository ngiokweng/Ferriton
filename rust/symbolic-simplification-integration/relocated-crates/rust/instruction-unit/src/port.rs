//! Verification facade over the single shared graph and instruction model.

#![forbid(unsafe_code)]

#[path = "../../ast-foundation-unit/src/port.rs"]
pub mod model;

pub fn scenario(request: String) -> Result<String, String> {
    model::scenario(request)
}
