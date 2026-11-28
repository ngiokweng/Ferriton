//! Position-independent ARM guest images and their native symbol tables.
//!
//! These bytes execute through the ARM Context, independently of the host ISA.

use std::collections::BTreeMap;

/// An independently mutable guest image and its image-relative symbol offsets.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StubImage {
    /// Complete guest code and data, including the original image's writable area.
    pub code: Vec<u8>,
    /// Symbols in native name order; offsets are relative to the image base.
    pub symbols: BTreeMap<String, u64>,
}

impl StubImage {
    /// Copy the complete pinned AArch64 libc image and symbols into owned containers.
    pub fn aarch64_libc() -> Self {
        Self {
            code: aarch64::libc::CODE.to_vec(),
            symbols: aarch64::libc::SYMBOLS
                .iter()
                .map(|&(name, offset)| (name.to_owned(), offset))
                .collect(),
        }
    }

    /// Resolve `name` at `base`, wrapping the guest address; return None if absent.
    pub fn symbol_address(&self, base: u64, name: &str) -> Option<u64> {
        self.symbols
            .get(name)
            .map(|offset| base.wrapping_add(*offset))
    }
}

/// Stub images provided by the original for the AArch64 calling convention.
pub mod aarch64 {
    /// Complete native libc guest code and its symbol offsets.
    pub mod libc {
        /// Pinned Triton guest image; provenance and license accompany the asset.
        pub const CODE: &[u8] = include_bytes!("stubs/aarch64-libc.bin");

        include!("stubs/symbols.rs");

        /// Resolve native `name` at guest `base`; return None for an unknown symbol.
        pub fn symbol_address(base: u64, name: &str) -> Option<u64> {
            SYMBOLS
                .binary_search_by_key(&name, |&(symbol, _)| symbol)
                .ok()
                .map(|index| base.wrapping_add(SYMBOLS[index].1))
        }
    }
}
