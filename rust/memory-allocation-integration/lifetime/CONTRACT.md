# Native extracted-node and array-cell lifetime witnesses

This additive observer isolates two source-derived local-ownership contracts
without changing ADR-076's frozen planning corpus. Native source pin:
`0ff0315021c416995e169334b25eb84f818caaeb`. Source citations below are relative
to `rust/oracle-native/triton-pinned/`. Complete native JSON rows are in
`observations.json`; the runner independently derives and checks every row.

The matrix covers both ARM architectures, direct and OperandWrapper calls,
AST_OPTIMIZATIONS off/on and both witness modes: 16 scenarios. A baseline
and ten fresh comparisons run for each scenario. Ordinary ID allocation,
descending bytes, original-node physical synchronization, final allocation
and instruction attachment remain visible in the complete rows.

## Extracted `tmp`

Build `input = concat(bv(7, 8), variable(v))` with AST optimizations initially
off, set `v` to two, and release the fixture's strong variable handle. Set the
requested optimization mode and create a two-byte instruction store.
At the second byte-allocation root callback, replace `input` child one with
`bv(5, 8)` and return disjoint `bv(2, 8)` as the byte root. Only weak variable
observations are retained. Keep the input root and ordinary instruction/memory
owners; none of their surviving roots retain the original variable after
that mutation when optimization is enabled.

With optimization enabled, native EXTRACT simplification selects the actual
low variable node. The caller's `tmp` local therefore owns that detached node
through the implicit register read, concrete SET, and final-original root
and child callbacks. The variable is alive at all those points and expires
when the create operation returns. With optimization disabled, EXTRACT
retains the mutable concat rather than its detached child, so the variable
expires immediately during the input mutation. This is a negative control
with the same callback and final input.

Both modes physically write `0x705`, from the original mutated input,
whereas the symbolic low-byte owner evaluates to two. The three attached
expressions have IDs zero, one and two, and the actual returned tail is two.
Sources: `src/libtriton/engines/symbolic/symbolicEngine.cpp:980-981,999-1046`;
`src/libtriton/ast/astContext.cpp:820-843` and its `simplify_extract` rules;
`src/libtriton/engines/symbolic/symbolicSimplification.cpp:183-215`.

To reproduce in a binding-free Rust test, build the same graph with
`AstContext::concat`, release the original `VariableHandle`, register the
symbolic callback, use its scoped Context to inspect variable existence in
read/write/final callbacks, mutate the input concat with `set_child`, and
return a fresh constant for the low byte. Assert weak membership before and
after creation, final physical bytes `[5, 7]`, low owner value two and IDs
`[0, 1, 2]`. Preserve native `tmp` beyond the byte loop even if it differs
from the successfully allocated expression root.

## Array `cell`

Enable MEMORY_ARRAY. Symbolize byte `0x2000` with alias `old array source`,
then retain only weak observations of its current STORE expression and its
variable. This uses public APIs; no private memory-array state is forged.
Create a separately retained volatile ARRAY expression of GPR width and a
replacement STORE referencing it with index nine and value three. Set the
optimization mode and create a two-byte instruction store of `bv(0x702, 16)`.

At the first STORE-allocation root callback, call `concretizeAllMemory` to
remove both the current-array owner and all byte slots, then return that
disjoint replacement STORE. The native incoming `cell` still retains the
old current array through its reference. Both the old expression and its
variable remain alive in the returned replacement's index and value child
callbacks, despite no surviving memory owner or replacement AST retaining
them. Both are dead at the next byte's allocation root callback. The current
STORE allocation uses the replacement, then the next byte captures that
new array owner normally. Final physical bytes remain `[2, 7]`; attached
IDs are three, four and five and the returned tail is five.

This witness establishes lifetime through disjoint replacement-child
callbacks and expiry before the next allocation. It cannot distinguish the
caller's `cell` local from an equivalent allocator-owned strong input root,
or directly observe the callback-free gap between allocator return and the
array block's end. It therefore does not claim the precise machine-level
destruction instruction or require an extra lifetime beyond the observable
boundaries. Sources:
`src/libtriton/engines/symbolic/symbolicEngine.cpp:154-157,383-388,1007-1020`;
`src/libtriton/includes/triton/symbolicEngine.hpp:74-90`;
`src/libtriton/engines/symbolic/symbolicSimplification.cpp:183-215`.

To reproduce in a binding-free Rust test, seed the same ordinary symbolic
byte and retain its current array only weakly, create the separate ARRAY
expression and replacement STORE before registering callbacks, then clear
symbolic memory through the scoped Context at the first STORE root and
return the replacement. Use weak handles or immediate scalar membership
queries only. Assert old owners alive during replacement-child callbacks,
dead at the next outer root, exact final physical bytes, array owner origins
and instruction IDs. Do not hold an old expression or variable in test
closures; doing so destroys the isolation.

Native weak registry storage is documented at
`src/libtriton/includes/triton/symbolicEngine.hpp:74-90`. AST parent links are
weak and shallow fixtures avoid the manager's depth-10000 retention mechanism:
`src/libtriton/includes/triton/ast.hpp:85`;
`src/libtriton/ast/astContext.cpp:46-61`. Observation rows contain scalar values
only and never retain a queried strong owner across a callback boundary.

## Reproduction and boundary

Build and DLL-loading verification run in separate processes:

```powershell
python rust/memory-allocation-integration/lifetime/build.py
& rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe rust/memory-allocation-integration/lifetime/verify.py
```

The runner checks the pinned checkout, all retained source-lock/researched
fingerprints, native dependency DLL identities and isolated Python version.
It freezes source/binary provenance, exact rows and measured counts once;
later runs reject changed bytes. Only these finite scenarios are established.
There is no added bridge corpus, changed frozen plan, behavior waiver,
application speed measurement or complete public API equivalence claim.
