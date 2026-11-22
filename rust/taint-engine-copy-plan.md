# ARM TaintEngine copy and dependency assignment

ADR-050 completes the native planning checkpoint after the ADR-049 direct
taint implementation. The proposed first unit is callback-free copy
construction and assignment of the existing ARM32/AArch64 `TaintEngine`.
It includes the distinction between shared modes, a borrowed symbolic engine
and a borrowed CPU. Approval of this concrete implementation unit is pending.

## Native evidence

The observer links the pinned Triton DLL at commit
`0ff0315021c416995e169334b25eb84f818caaeb`. All 180 scenarios produce
identical output in ten executions each. A complete pass produces 1,500
observation rows and checks 13,564 independent contract assertions. Twenty-five
malformed requests have stable responses. There are 36 scenarios for each of
copy, same-architecture assignment, cross-architecture assignment,
self-assignment and destruction of the source taint object.

The fixtures cover both ARM CPUs, empty and populated register/byte sets,
AArch64 aliases, u64 wrapping addresses, distinct CPU objects of the same
architecture, independent mode owners, two distinct symbolic registries with
colliding numeric expression IDs, and none/bitvector/aligned/array graphs.
They retain old byte handles and replace current owners after copying.

All 27 existing adapters freshly replay exactly 32,708/32,708 cases against
both the original and Rust. The planning baseline hashes 1,737 existing files.
All 1,733 outside the four documentation updates retain their hashes; exact
before-images of those four are archived. All 39 source-lock entries and the
pinned native source, DLL and worktree status remain unchanged.
[Reproduction](taint-engine-copy-planning/README.md) |
[Validation](taint-engine-copy-planning/validation.json)

These are native characterization results. No new Rust bridge, recorded Rust
unit, production implementation, gate result or performance claim belongs to
this checkpoint. The existing adapter map remains at 27 units.

## Required behavior

| Operation or dependency | Native contract |
| --- | --- |
| Copy construction | Copy the register-ID and byte-address sets into independent containers; share the source modes and retain its symbolic-engine and CPU references. |
| Assignment | Replace both sets, share source modes and adopt the source symbolic-engine pointer. Retain the receiving engine's CPU reference. |
| CPU state | Copying or assigning a taint engine changes neither physical CPU's register or memory values. The `CpuInterface` base assignment is not a derived ARM CPU state copy and cannot rebind a C++ reference. |
| Register enumeration | A constructed copy resolves copied IDs through the source CPU. Same-architecture assignment resolves through the destination CPU's own register objects. Cross-architecture assignment preserves the copied raw IDs but enumeration fails in the destination CPU when those IDs are invalid there. An empty set enumerates successfully until a foreign ID is added. |
| Mode alias | Pointer-taint queries follow later changes to the source mode handle. Changes to the old destination mode handle no longer control the assigned engine. |
| Independent sets | Register/byte mutations in one copy leave the other's membership unchanged. Assignment discards preexisting destination members. Self-assignment retains all state and dependencies. |
| Current symbolic owners | Memory propagation targets the source symbolic registry, including after a current byte owner is replaced. It does not update the destination registry merely because that registry belongs to the receiving CPU. Equal expression IDs do not establish object identity. |
| Retained expression flags | Propagation updates current byte objects in place; retained replaced owners remain distinct. An array root that aliases the current byte expression observes the same taint change. Wide aligned owners and register expression flags retain their existing direct-operation behavior. |
| Return values | Preserve ADR-049's native immediate-union quirk: return false and reset current byte-expression flags while leaving the byte-membership set intact. Copy/assignment does not correct that behavior. |
| Lifetime | A copied taint object remains usable after destruction of the source taint object, while its separately borrowed CPU and symbolic engine remain alive. The source modes are shared ownership. No dangling-pointer behavior is part of this proposal. |

The CPU distinction is visible through public `getTaintedRegisters()` object
identity, not private-memory inspection. For a source ARM32 engine assigned
to an AArch64 receiver, enumeration returns
`AArch64Cpu::getRegister(): Invalid register for this architecture.`; the
opposite assignment reports the corresponding `Arm32Cpu` error. Memory
propagation still updates the source symbolic registry in both directions.

## Proposed single implementation unit

1. Stage the frozen adapter as `rust/reference/taint_engine_copy.py`, pointing
   to this checkpoint's native observer. Analyze it and generate a dedicated
   PyO3 characterization crate at `rust/taint-engine-copy-unit`. Record all
   205 frozen inputs before changing the production core. Preserve the
   existing 27 adapters and recordings byte for byte.
2. Reuse the binding-free `TaintEngine` in
   `rust/ast-foundation-unit/src/port.rs`. Add copy construction with `Clone`
   and explicit `assign_from(&mut self, source: &Self)` for its shared mode
   handle and independent register/byte sets. Do not add a parallel taint
   implementation or reimplement AST, memory or register behavior.
3. Preserve ADR-049's explicit dependency boundary: the typed core stores no
   CPU or symbolic-engine borrow. Its caller passes the source symbolic
   registry for propagation after either copy or assignment; register
   enumeration receives the source CPU after construction and the receiving
   CPU after assignment. Document this distinction. The verification harness
   tracks those existing owners safely; it must not alias the destination CPU
   to the source on assignment as the SymbolicRegistry observer does.
4. Keep CPU and registry owners alive for every use. Handle self-assignment
   through a safe snapshot where required by Rust borrowing. Avoid raw CPU
   pointers, `unsafe`, a new Context implementation or a dependency cycle.
   Sharing the mode `Rc` is sufficient for this core's owned dependency.
5. Add binding-free tests with both actual CPU cores. Check copied-container
   independence, aliases, assignment over populated state, retained CPU
   selection, cross-architecture enumeration errors, dynamic source modes,
   source-registry propagation, colliding numeric IDs, replacement of byte
   owners, aligned/array flags, wrapping bytes, self-assignment and survival
   after dropping the source taint state with borrowed dependencies alive.
6. Build, exact-diff, benchmark including the bridge, replay old/shadow/new
   and original-override modes, and run gate. Use the repository's pinned
   source-built gate tool and its native `size_sources` convention; waive no
   gate checks. Rebuild affected shared-source adapters, replay all retained
   cases and directly affected gates, and run locked workspace formatting,
   check, Clippy, tests and release build. Stop after this single unit's gate
   passes and report its actual diff and benchmark results.

The actual production change is bounded to copying existing state. The new
PyO3 module and native observer are verification infrastructure. The accepted
typed API continues to use explicit CPU and registry arguments; this unit
does not introduce an owning Context just to conceal their different native
assignment policies.

## Sources and risks to review before coding

Paths below refer to the pinned Triton checkout. The
[source inventory](taint-engine-copy-planning/source-inventory.json) records
their hashes, along with the observer and adapter source hashes.

| Source | Required review |
| --- | --- |
| `src/libtriton/engines/taint/taintEngine.cpp:17-42` | Constructor dependencies, independent set copies, shared modes, symbolic pointer adoption and CPU-reference assignment. |
| `src/libtriton/includes/triton/taintEngine.hpp:53-68` | Modes shared pointer, raw symbolic pointer, CPU reference and protected set storage. |
| `src/libtriton/includes/triton/cpuInterface.hpp:42-99` | Abstract interface and lack of a CPU-rebinding operation; `getRegister` is virtual. |
| `src/libtriton/engines/taint/taintEngine.cpp:46-104` | Register enumeration through the retained CPU, wrapped byte queries and pointer-mode lookup. |
| `src/libtriton/engines/taint/taintEngine.cpp:260-375` | Memory propagation queries the current borrowed symbolic registry and mutates byte-expression flags. |
| `src/libtriton/engines/taint/taintEngine.cpp:548-567` | Existing immediate/untainted-register union return and flag behavior. |
| `src/libtriton/arch/arm/arm32/arm32Cpu.cpp:209-217` and `src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:329-337` | Per-CPU register-object ownership and the exact foreign-ID lookup errors. |
| `src/libtriton/context/context.cpp:539-565` | Context normally couples taint, modes, symbolic engine and CPU; direct engine assignment can separate those dependencies. |
| `rust/ast-foundation-unit/src/port.rs:1051-1090` | Current explicit dependency contract, shared mode handle and set storage. Keep it binding free. |

Callbacks were inspected for the next boundary but are not included here.
Their four independent reentry flags and exception/lifecycle behavior require
their own native fixtures before a Context design or execution slice.

## Analyzer, dependency fit and order

The analyzer reports one package (`adapter`), one ready PyO3 unit at wave 0
and `start_here = ["taint_engine_copy.py"]`. The unit exports `scenario`.
There are no `keep`, `blocked`, `none`-fit or `unknown`-fit dependencies in
this bounded adapter. The broader C++ execution inventory is unchanged;
analyzing this Python fixture does not establish whole-library completion.

The reported string-offset risks at adapter lines 34-35 are tuple lookups of
fixed enum labels, not string slicing. The unordered-iteration risk at line
29 is request-key validation; result sets are sorted by the observer. Dynamic
JSON types and malformed requests retain the frozen boundary behavior.

Production uses existing std sets, `Rc<RefCell<Modes>>`, CPU traits, registry
and expression handles; no new crate is proposed. The native Triton DLL and
Python `ctypes` are explicit test-only dependencies. UI/editor code has no
unit here. x86/RISC-V execution, Context callbacks/reentry, IR and ARM
instruction execution, solvers and LLVM remain outside this unit, in that
dependency order where required by the accepted semantics plan.

## Implementation approval checkpoint

Claim `codex-taint-engine-copy-plan-2026-11-22` covers this plan and its
native evidence only. Review the proposed single unit, particularly source
registry adoption combined with destination CPU retention, before generating
the bridge or editing Rust. The rust-anything skill requires approval of the
concrete plan and first unit at this point.
