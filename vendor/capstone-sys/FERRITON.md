# Capstone source alignment

This is `capstone-sys` 0.18.0 with its Rust bindings and build script unchanged.
The bundled C implementation is Capstone 5.0.7, tag commit
`52c66920fc7bfa15fd9626dfd9f646c698aaa99b`, matching Ferriton's native oracle.
The source archive, file SHA256 manifest, ABI comparison, behavioral witnesses
and strict acceptance results are in [decoder alignment](../../decoder-alignment/CHECKPOINT.md).

The original crate bundled 5.0.6. Every architecture C/header/include file is
retained from the selected release so upstream feature switches keep working.
The Cargo build enables the requested architectures and full detail exactly as
before. No system DLL, network fetch or Python dependency is needed at build or
runtime. Upstream licenses remain alongside the C and Rust implementations.

The sole exported-header change is `CS_VERSION_EXTRA` from 6 to 7; architecture
types, layouts, discriminants and signatures are identical. The pregenerated
Rust bindings are therefore reused without changing any FFI declarations.
