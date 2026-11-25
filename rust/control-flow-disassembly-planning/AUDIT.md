# Control-flow disassembly planning preservation

The entry workspace already contained uncommitted production, Cargo,
planning and verification work through ADR-105. `baseline.json` fingerprints
7,037 existing files from `git ls-files --cached --others --exclude-standard`,
excluding this new planning directory, plan and research. Nothing was reset,
staged or committed.

Only `rust/MAP.md`, `rust/HANDOFF.md` and `rust/DECISIONS.md` may change.
Their exact entry bytes are archived in `before/`; all other 7,034 initial
files remain identical in place, including production Rust, root Cargo,
prior cases/generated bindings and historical verifiers/evidence. The new
verifier checks this boundary, original commit/clean source tree, source-lock
and accumulated source pins, native Triton/Capstone DLLs and the audited
rust-anything executable. Old verifiers are not resealed.

The new native observer includes the unchanged memory and single-instruction
fixture/defined-field serializers. Returned/copy/reallocated native Thumb
is never read. CPU Thumb is observed separately; serializer scratch assignment
does not make an uninitialized native flag observable. Complete defined
instruction payloads, block display/endpoints, ordered callback/failure rows,
sparse memory and follow-up hidden-IT probes are retained. Source/dependency,
observer DLL, tool and fixture sources have SHA-256 receipts. Compilation
and DLL-loaded verification run in separate processes.

Each of 4,306 complete native overload outputs equals a source-derived outer
loop using native byte reads and single-instruction decoding. Ten further
repeats yield 43,060 exact comparisons. Python performs 436,777 explicit
source-derived assertions/pass; the full output retains 215,104 rows/pass.
Both paths share the CPU decoder: complete decoded metadata, late failures
and hidden IT outcomes remain regression observations. There is no field
projection, normalization, tolerance or known difference. JSON display LF
escaping preserves the original text value.

The source/model review also records limits: Python captured-buffer and
termination assertions apply to successful outer results, and callback-count
assertions are conditional on observed callbacks. Dispatch completeness,
including an entirely absent callback stream, remains native composition
and repetition evidence. See MODEL-REVIEW.md; no frozen verifier is changed
to inflate the independent-model claim.

The 4,379 frozen inputs and observations are native planning artifacts,
not rust-anything recordings, a Rust bridge or a gated port. Analyze ran
against this dedicated seam. A fresh retained map-pin check uses ADR-105's
existing mirrors and preserves recording receipts: 55 adapters, 101,500
cases, no changed-upstream unit. Existing diff/gate/workspace/benchmark
results remain historical. No production Rust/Cargo edits, new Rust
diff/gate/benchmark/shadow or original-source activation occurs.
