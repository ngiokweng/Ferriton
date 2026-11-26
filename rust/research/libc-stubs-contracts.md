# Native ARM libc-stubs contract

Primary source is Triton `0ff0315021c416995e169334b25eb84f818caaeb`.
`src/libtriton/includes/triton/stubs.hpp:53-61` declares AArch64 libc's mutable
`std::vector<uint8> code` and `std::map<string,uint64> symbols`; no ARM32 stub
is declared. `src/libtriton/stubs/aarch64-libc.cpp:18-100` defines every symbol
and its offset. Its remaining initializer is the complete 79,935-byte image.
This module has no source functions or intentional error sites.

`bindings/python/namespaces/initStubsNamespace.cpp:67-104,136-142` copies the
vector into Python bytes and iterates the map in name order into the symbol
dictionary, exposing `STUBS.AARCH64.LIBC`. Name order is bytewise/lexicographic
for the native ASCII catalog. All 79 symbols, including internal table/helper
entries, belong to the contract. Do not truncate the image at the last named
function: writable storage, tables and tail sentinels remain part of the image.
Guest addresses add image base to the u64 offset with wrapping arithmetic,
consistent with the existing physical memory model; the native module itself
does not supply a loader or linker. Ordinary Context memory calls are the loader.

Rust exposes borrowed constants and independent mutable `StubImage` snapshots,
reusing the existing Context, memory and instruction types. Static default data
does not mutate when a caller patches its own copy. No image is invoked as host
machine code. Production embeds a source-extracted asset checked against native
STUBS; it does not parse C++, load the native oracle or read test recordings.
Asset provenance records the exact source and image hashes and includes the
upstream Apache license.

The characterization adapter validates bounded requests, projects the complete
data and runs eight real native routines at two load bases. Execution includes
stack/return setup, memory-image reads and output-memory comparisons. Observed
native `atoi(-42)` returns sign-extended u64. Native `ffs` computes a concrete
bit position along its branch path even when its input is symbolized; abs and
toupper retain symbolic result dependence. Preserve those observations.

An initial observer called a Python count method absent from this build. Its
source and erroneous recording are archived under `libc-stubs-integration/
initial-observer` before any Rust implementation. The observer was corrected
to use the existing path list and physical image readback, then recorded twice.
Full image coverage subsequently added one native tail-slice input through
rust-anything record. Every prior valid recorded byte remains an exact prefix;
the prior seal/input/cases are archived under `tail-coverage`. No expected
behavior was adjusted to match Rust; differential results are exact.

All stub data is ported. Running all possible inputs through every guest routine
is outside a finite differential claim; existing instruction/form, lifecycle,
solver/LLVM, DOT-equivalence and release-target limits still apply. The real-call
suite establishes the declared eight-routine characterization domain.
