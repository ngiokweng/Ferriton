# Context memory disassembly with a mutable filter

ADR-108 is native planning only (2026-11-25), claim
`codex-filter-disassembly-plan-2026-11-25` (planning complete).
The user requested continuation after completed ADR-107. Approval of this
concrete unit and its nullable-filter, copy and allocation boundaries is
the next step before generating a bridge, recording or production edits.

[Primary-source contracts](research/filter-disassembly-contracts.md) |
[Native results](filter-disassembly-planning/native-results.json) |
[Validation](filter-disassembly-planning/validation.json) |
[Frozen inputs](filter-disassembly-planning/inputs.jsonl) |
[Measured retained map](filter-disassembly-planning/PORT_MAP.md).

## Order and proposed first unit

| Wave | Unit | State and dependencies |
| --- | --- | --- |
| 0 | Mutable-filter memory disassembly | Proposed first implementation; memory reads, single decode, BasicBlock and scoped Context are verified dependencies |
| Later | Active lifecycle/donor routing, graph/destructor lifetimes, ARM execution/IR | Separate plans; existing callback and alias boundaries still apply |

The bounded unit ports native `Context::disassembly(uint64, bool(*)(vector&))`.
Add documented owning and scoped methods in `rust/arm-context-core/src/lib.rs`:

```rust
pub fn disassemble_with_filter<F>(
    &mut self,
    address: u64,
    filter: Option<&mut F>,
) -> Result<BasicBlock, String>
where
    F: FnMut(&mut CallbackContext<'_>, &mut Vec<Instruction>)
        -> Result<bool, String> + ?Sized;
```

The filter receives the live working vector and short-lived access to the
same Context. This supports stateful closures, Context edits and nested
decoding of separate vectors without unsafe or a cloned CPU. The scoped
method delegates to the owner. `Option` preserves native null-filter error
precedence; a bare `None` may require an explicit callback type annotation.

Propose `rust/reference/filter_disassembly.py`, verification crate
`rust/filter-disassembly-unit`, evidence in `rust/filter-disassembly-integration`
and binding-free tests in `rust/arm-context-core/tests/filter_disassembly.rs`.
The verification package is the only proposed Cargo addition. Implement
the adapter port only in its generated crate's `src/port.rs`.

## Operation order and errors

Check architecture before inspecting the nullable filter. Unconfigured
Context returns exactly
`Context::checkArchitecture(): You must define an architecture.`
Configured Context with no filter returns exactly
`Architecture::disassembly(): Incorrect filterCallback.`
even for undefined starting memory. Neither case fetches memory or invokes
the filter. A configured undefined start with a filter returns an empty block.

For each defined memory cursor:

1. Fetch all sixteen bytes with wrapping u64 addresses and captured-address
   reads; missing tail bytes read zero without becoming defined.
2. Construct a fresh instruction at that cursor and decode through the
   actual current CPU, preserving incremental callbacks and IT state.
3. Reserve one working-vector slot and append an Instruction clone.
4. Advance the independent cursor by the fresh temporary's decoded size.
5. Invoke the mutable filter once. **True stops; false continues.**

The native header's opposite polarity is incorrect; executable
`architecture.cpp:287` is authoritative. Branch/control-flow flags do not
stop this overload automatically. It neither executes instructions nor
follows targets. All sixteen bytes are fetched before any filter decision,
including when the decoded instruction is only two bytes long.

Filters may clear, erase, reorder, duplicate, insert or edit instructions.
These changes affect the next filter input and returned vector, while the
cursor has already advanced. In particular, address edits, zero size or
full-u32 size metadata do not redirect decoding or trigger a decode-only
buffer-size guard. Clearing and returning true yields an empty block;
clearing and returning false continues at the original advanced cursor.
The next defined-start test observes filter memory writes/clears.

Keep cursor, instruction labels and physical PC separate. At cursor zero,
PC fallback labels the decoded instruction; the next fetch is still zero
plus decoded size. Filter PC/Thumb changes affect later operations through
the actual CPU. Never derive the next cursor from an edited vector element
or use BasicBlock::add, which would rebase labels.

Fetch/decode failure prevents that iteration's append and filter call.
Filter `Err` propagates without returning a partial block. All earlier
memory/PC/mode/IT changes, callback suppression and external closure state
remain. Successful stop also retains pending IT. A filter invokes directly,
without creating an ordinary callback suppression scope. Nested reads and
decodes dispatch registered callbacks according to their existing state.

A filter error caught inside a registered callback allows that callback's
normal cleanup. An error escaping its memory/register entry leaves that
kind sticky; subsequent direct retries observe the suppression. A direct
filter error alone does not suppress ordinary callbacks. Nested decoder
errors caught by the filter retain the nested CPU and suppression changes.

## Explicit copy, capacity and borrowing boundaries

Native first copies a decoded temporary into the working vector, then
copies the final filtered vector into BasicBlock. Preserve **both** clone
boundaries. Final construction must copy the working values without
rebasing, rather than moving the working vector into the returned block.

Native copied Instruction Thumb is uninitialized and never read in any
filter, returned-block or relocation observation. Rust applies ADR-029
clone(false) twice. A filter may explicitly set a working slot's Thumb
true; the final Rust return copy is false. This is a direct Rust test,
not equivalence for an undefined native field. Rust raw Vec mutation has
the already accepted move/allocation boundary; capacities, slot Thumb on
native relocation and full graph/destructor/alias lifetimes are separate.

Propose fallible top-level capacity reservation at both stages: one slot
after decode/before working append, and the complete filtered length in
an empty return block before cloning final values into its live vector.
Both return exactly
`Context::disassemble_with_filter(): Unable to reserve instruction capacity.`
on reservation failure. Retain earlier Context/filter effects. This is an
explicit Rust allocation diagnostic, not native exhaustion/message parity.
Nested String/operand/graph clone allocations and filter-requested Vec
allocations keep their existing standard behavior. No hard instruction
cap, timeout, successful truncation or exhaustion experiment is proposed.

The filter may borrow separate local instructions/vectors and reborrow
the same owner through CallbackContext. Aliases to the suspended working
vector/current temporary, recursion through the same active mutable filter,
active CPU lifecycle/donor replacement and arbitrary registered-callback
opcode/LEA/size edits remain separate. Editing the filter's own output
metadata is part of this unit.

## Native evidence and dependency fit

All 3,423 finite scenarios match a separately written native outer-loop
composition in every complete output row. There are 989 scenarios each for
ARM32, Thumb and AArch64, and 456 unconfigured scenarios. Ten additional
repeats produce 34,230 exact comparisons. One pass retains 155,597 ordered
defined rows and performs 341,871 explicit Python assertions. Six equivalent
JSON variants and 78 invalid requests freeze 3,507 future recording inputs.

The selected matrix covers seventeen program shapes, five cursor boundaries,
thirteen callback modes, five entry routes and twenty-four filter modes.
It covers clear/erase/drop/duplicate/reverse/label/size edits, zero and
u32::MAX metadata, explicit working Thumb writes without reads, null filters,
first/later filter exceptions, live mode/memory edits, nested count/stop/
distinct-filter decoding, IT and late decode/fetch errors. Two calls and
follow-up probes preserve retry state. Callback modes 7 and 12 both use
nested count(1) here; they are not distinct nested API evidence. Routes 3/4
test escaping errors followed by direct owner retry, without re-entering
the same sentinel callback after escape. This is not a full Cartesian matrix.

Python independently checks complete defined vector transitions, append
ordering, cursor isolation, true-stop polarity, architecture/null/error
precedence, block display/endpoints, exact sparse memory and live PC/mode.
It models callback suppression across calls and escaping entry errors, and
checks sixteen enabled or zero suppressed outer-fetch callbacks before
each successful filter invocation. For filter 3 and routes 0-2, the retained
checker also checks captured-byte timing/address order. General captured
buffers, incomplete late failures, nested decoder payloads and hidden IT
remain exact native regression evidence. Both native compositions share
the decoder, filter fixture and serializers. No final row is masked or
normalized. [Model review](filter-disassembly-planning/MODEL-REVIEW.md).

Analyzer selects `filter_disassembly.py` as start_here: one ready wave-0
PyO3 adapter, readiness 87 and priority 66. There are no keep, blocked or
external-dependency entries in this seam. Its listed risk sites at lines
28, 30, 32 and 33 were read: exception handling, exact key sets, tuple lookup
and strict integer domains. These are not UTF-16 offsets or observable
unordered output. Preserve bool/float rejection and duplicate-key behavior.

Production needs std and current binding-free cores only. Existing Capstone
remains a partial fit (Rust 5.0.6/native 5.0.7); bounded exact replay does
not establish arbitrary-opcode equivalence. ARM execution/IR, solver and
LLVM remain later work. Whole-library migration remains incomplete.

## Implementation acceptance sequence

After approval, claim only this implementation unit and preserve its dirty
entry boundary. Bridge the dedicated adapter and record every frozen input
before production changes; preserve cases and generated bindings. Introduce
no float tolerance, known difference, waiver or source activation.

Add meaningful binding-free tests for architecture/null/undefined precedence,
true/false and branch continuation, all vector-edit families, size zero/max,
zero-PC/wrapping/high-address cursor independence, both copy boundaries,
working Thumb writes and returned false, filter memory/mode edits, owner and
scoped entry, direct/caught/escaping errors and suppression/retry, nested
separate filtered calls, and IT retained after clear/stop/error.

Run build, exact diff on every recorded/frozen case, bridge-inclusive bench,
four shadow modes and gate. Report slowdowns; fixture/JSON/observation/bridge
timing does not establish direct API or application-speed improvement. Run
relevant retained diffs and required workspace fmt, locked offline all-target
check, warnings-denied Clippy, tests and debug/release builds. Preserve original
C++, dependency/source pins, historical verifiers and previous dirty work.
Update glossary/map/handoff and stop at this one unit.

## Preservation and reproduction

The 7,180-file entry boundary retains 7,177 unchanged in-place files and
three exact document before-images. Production/Cargo, prior recordings and
generated bindings retain their entry bytes. Fresh map-pin checks retain
56 adapters/106,090 cases with no source-pin changes. Previous Rust gate,
diff, workspace and benchmark results remain historical ADR-107 evidence.
This checkpoint validates the new native seam and planning only.

```powershell
$filterDecodePythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
& "$filterDecodePythonRoot/python.exe" rust/filter-disassembly-planning/build.py
& "$filterDecodePythonRoot/python.exe" rust/filter-disassembly-planning/verify.py
```

Phases are native, map and report, with isolated Python 3.14.6. Keep compile
and DLL-loaded verification in separate processes. Frozen evidence rejects
byte changes; native/tool rebuilds require separately audited artifacts.
Load rust-anything next and obtain approval of this concrete unit before
bridge generation, rust-anything recording or production implementation.
