#![forbid(unsafe_code)]

#[path = "../../ast-foundation-unit/src/port.rs"]
pub mod model;

/// Port of `scenario` (`path_manager.py:21`) over the shared AST foundation.
pub fn scenario(request: String) -> Result<String, String> {
    model::scenario(request)
}
