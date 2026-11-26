//! The Rust port of `symbolic_export_complete.py`.
//!
//! Replace each `unimplemented!` with the port of the source function. Return `Err` where
//! the source throws or raises: the caller gets an error there too. After changing a
//! signature, run `rust-anything refresh` to regenerate the bindings. `rust-anything diff` checks
//! behavior against what the source recorded.

#![forbid(unsafe_code)]

/// Port of `full_scenario` (`symbolic_export_complete.py:9`).
pub fn full_scenario(request: String) -> Result<String, String> {
    let _ = &request;
    unimplemented!("port `full_scenario` from symbolic_export_complete.py")
}
