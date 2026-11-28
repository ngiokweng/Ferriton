# Optional native backends

Default builds need Rust 1.97+ and a C/C++ compiler for the included Capstone
5.0.7. They do not link Z3, Bitwuzla, LLVM, Python or Triton.

Enable each backend through the facade's Cargo features:

```toml
ferriton = { path = "../ferriton-0.1.0-sdk/rust/ferriton", features = ["z3"] }
```

Z3 uses the existing pinned Rust bindings (`z3` 0.25.0 / `z3-sys` 0.14.2)
and Z3 4.13.3. Set `Z3_LIBRARY_PATH_OVERRIDE` to the native library directory,
`Z3_SYS_Z3_HEADER` to `include/z3.h`, `Z3_SYS_Z3_VERSION=4.13.3`, and
`LIBCLANG_PATH` to a libclang directory for bindgen. Place the Z3 DLL directory
on the process `PATH` on Windows.

Bitwuzla uses the existing 0.11.0 Rust and native libraries. Set
`BITWUZLA_LIB_DIR` and `BITWUZLA_INCLUDE_DIR`; expose its DLL and dependent DLLs
on the process `PATH` on Windows.

LLVM uses LLVM 20.1.8 and Inkwell 0.11.0. Set `LLVM_SYS_201_PREFIX` to the SDK
root and expose `bin/LLVM-C.dll` through the process `PATH` on Windows. The core
build script links the dynamic LLVM C API. Its C++ API/static CRT is not linked
into the Rust library.

SDKs are separate native dependencies and are not embedded in the source ZIP.
The historical backend combination validation used Windows x64 MSVC. See the
current migration audit receipts for what was rerun on the current host.
