# R10 arbitrary-byte metadata

The native C++ `std::string` domain is now available through lossless byte APIs.
AST STRING/LET payloads, symbolic variable aliases/comments, expression comments
and disassembly, path comments and instruction/block text retain arbitrary bytes,
including embedded NUL and invalid UTF-8. Byte constructors, setters, getters,
name lookup, copies, native signed-byte string hashing and all three AST printers
operate on the original bytes. Solver let-symbol inventories use byte keys.
Owner/scoped and callback-free variable/expression symbolization, staged
memory/register/volatile expression creation and path comments have matching
byte entrypoints, including auxiliary and per-byte comment prefixes visible
before later callbacks. The [contracts](../migration-audit-r4-r10/CONTRACTS.md)
map these public APIs to their native source stages.

Existing UTF-8 constructors/setters remain available. Existing borrowed text
getters and Display provide a documented replacement-character view of newly
supported invalid inputs; their byte counterparts preserve the original. Fallible
String renderers reject invalid UTF-8 with a bytes-API diagnostic instead of
silently changing native output. `print_node_bytes`, formatted expression/comment
bytes and Python/SMT/DOT byte lifters provide exact native streams. Persistent
owner/scoped Context lifters use the same shared state and lifting guards.

The independent C++ observer returns Python bytes and the characterization seam
hex-encodes them, avoiding Python Unicode conversion. The matrix includes every
single byte, all 256 bytes together, embedded NUL, overlong sequences, lone
surrogate encodings, out-of-range code points, valid multilingual UTF-8, three
representations and ten metadata families. Only the DOT allocation identifier
is mapped to ROOT, using its independently obtained address; labels and every
other byte remain unchanged.

`rust/context-lea-planning/native-build/venv/Scripts/python.exe
rust/metadata-bytes-unit/verify.py` repeats native observations twice, rebuilds
the adapter, checks **8,184/8,184 exact cases**, runs four clean shadow modes,
benchmarks and runs the audited source-aware gate. The original 4,057-case
storage/stream corpus remains archived before adding DOT observations. Later
4,858- and 5,719-case snapshots remain sealed before additive Context and staged
symbolization cases. Every earlier corpus is an exact prefix of the final one.
The final supplement includes 2,421 native staged byte scenarios and 44 transport
edges: duplicate last-key behavior, integer `-0`, rejection of floating/bool
integers, malformed hex and missing/unknown fields.
Public Rust tests also cover byte alias identity, checked text access, expression
assignment/copy metadata, LET and enabled Z3/Bitwuzla byte-symbol errors.

The source-aware gate passes **12/12** with the original 3x+50 budget and
fingerprinted C++ sources. The strict v5 receipt retains **13/14**, failing only
source-size accounting because it counts the short Python loader rather than
the C++ implementation. Its recording, literal and test checks still pass.
No expected result, tolerance, known-diff waiver or activation is introduced.
The benchmark is a native-observer/JSON/bridge measurement, including fresh
Context creation; use [bench.json](../metadata-bytes-fixtures/bench.json) for
the measured run, not an application-wide acceleration claim. The final run is
**300.093 µs native / 13.406 µs Rust**, **22.385x** for this observation fixture.

Recordings, native source/DLL/tool fingerprints and production source pins are
stored separately under `metadata-bytes-fixtures/`. Full integration acceptance,
backend matrices and retained-case replay belong to
`migration-audit-r4-r10/`. Existing pointer-order, allocation-failure and native
malformed/dangling-object boundaries remain explicit; this module closes the
arbitrary-byte metadata gap within the safe typed object domain.
