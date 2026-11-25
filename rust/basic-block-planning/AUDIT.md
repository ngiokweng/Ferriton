# BasicBlock native planning preservation

The entry workspace already contained the uncommitted ADR-100/ADR-101
memory-disassembly work. `baseline.json` fingerprints all 6,758 files
reported by `git ls-files --cached --others --exclude-standard` at entry,
excluding this new checkpoint and its research document. It records the
initial git status. No existing file was reset or staged.

Only `rust/MAP.md`, `rust/HANDOFF.md` and `rust/DECISIONS.md` may change from
that baseline. Exact original bytes are retained below `before/`; all 6,755
other files remain identical in place. `verify.py preserve` checks the
boundary, pinned original commit, original source/dependency fingerprints,
unchanged prior native observer and audited rust-anything tool.

The new native DLL reuses unchanged historical serializer sources by
include. Its source inventory fingerprints both serializers, the new
fixture/model/adapter/build/verifier and inspected primary sources. The
installed MSVC vector header is fingerprinted because initialized-slot
assignment behavior was researched there. The native copied Thumb field is
never read. Dedicated initialized-slot probes reserve storage first and
explicitly initialize every queried slot before assignment/erase.

`inputs.jsonl` and `observations.jsonl` are new planning evidence, not
rust-anything recordings or waivers. Native outputs were first checked
against source-derived transitions and ten additional exact repeats. Seed
operand/effect metadata remains complete native regression data rather than
an independent semantic implementation. Frozen evidence rejects overwrite.

The fresh map checks existing ADR-101 recording-normalized mirrors without
changing them, so original source-hash receipts retain bytes. Its 53 adapter
and 98,381 case counts describe only existing verification seams. Last diff
and workspace test results remain historical. There are no new production,
Cargo, bridge, gate, shadow, benchmark or activation changes. The planning
validation scope is intentionally limited to the new native seam and its
preservation checks.
