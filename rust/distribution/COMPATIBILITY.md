# Compatibility boundaries

The Rust API covers ARM32, Thumb and AArch64. x86 and RISC-V remain outside the
accepted architecture scope. APIs retain their existing Rust names and types;
`ferriton` re-exports the original production crates, preserving type identity.

The reference baseline is Triton revision
`0ff0315021c416995e169334b25eb84f818caaeb`, with separately recorded AArch64 MOV
lane/taint corrections. The full image and 79 symbol offsets of the AArch64 libc
stub are included. An executed-symbol inventory and exact differential results
are recorded separately from data completeness.

The safe Rust API retains checked donor borrowing, live callback captures until
return, and retired-engine owners until Context destruction. These ownership
rules differ from native raw-pointer/destructor behavior. Typed container edits
cover the measured native slot rules; arbitrary Vec manipulation and pointer
ordering across different processes do not promise C++ equivalence.

Byte APIs preserve arbitrary metadata bytes. UTF-8 convenience views/renderers
keep the previously documented replacement/error rules. Undefined native object
states, dangling pointers, uninitialized copied Thumb fields and allocation
failure behavior are outside the verified safe-object contract.

Instruction support follows the reference handlers and documented forms, rather
than the entire ARM ISA. Explicit faults/errors remain observable. Benchmarks
cover specified workloads; bridge timings do not establish whole-application
speedups. Current platform validation is Windows x64 MSVC.

The SDK does not activate source-language replacements, load Triton/Python at
run time, or implement the original Python object API or C++ ABI. crates.io
publication and validation on additional platforms are separate release work.
