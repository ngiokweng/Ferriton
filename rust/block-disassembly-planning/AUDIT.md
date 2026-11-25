# Context block-disassembly planning preservation

The entry workspace already contained uncommitted ADR-101/ADR-103 production,
Cargo, planning and verification work. `baseline.json` fingerprints 6,897
files from `git ls-files --cached --others --exclude-standard`, excluding
this new planning checkpoint, plan and research. No file was reset or staged.

Only `rust/MAP.md`, `rust/HANDOFF.md` and `rust/DECISIONS.md` may change.
Their exact entry bytes are retained in `before/`; the other 6,894 files
remain identical in place. `verify.py preserve` checks every initial file,
the pinned original commit/clean source tree, source-lock and accumulated
source pins, native Triton/Capstone DLLs and audited rust-anything tool.
Existing verifiers retain their own historical boundaries and are not resealed.

The new C++ observer includes the unchanged complete defined-field serializer
and fixtures from earlier checkpoints. It finishes vector growth before
initializing every live slot Thumb and never copies/reallocates those queried
slots afterward. No copied native uninitialized Thumb is read. Snapshot
assignment only targets an initialized serializer scratch Instruction.
Native source/dependency/observer/tool and fixture source hashes are retained
in `source-inventory.json`. DLL-loaded verification and compilation run in
separate processes.

Each block-overload output is compared in full to a source-derived loop of
native single-instruction decoding and ten further exact native repeats.
Python source-derived invariants supplement that decomposition; both native
paths share the same CPU decoder. Complete decoded fields, late errors and
IT state effects remain regression evidence rather than an independent decoder.
There is no field masking, normalization, float tolerance or known difference.
The JSON encoding of display LF preserves its text value.

`inputs.jsonl` and `observations.jsonl` are frozen native planning artifacts,
not rust-anything recordings, a gated Rust port or activation. The new
analyzer ran against the adapter only. A fresh map-pin check uses ADR-103's
existing mirrors without rewriting their source-hash receipts: 54 adapters,
99,812 cases and no changed-upstream unit. Previous diffs, gates, tests and
benchmarks remain historical. No production Rust/Cargo changes justify
rerunning them at this planning checkpoint.
