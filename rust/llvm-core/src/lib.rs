//! Native-compatible Triton/LLVM converters, keeping LLVM ownership explicit.

#[cfg(feature = "llvm")]
mod backend;
#[cfg(feature = "llvm")]
pub use backend::*;
