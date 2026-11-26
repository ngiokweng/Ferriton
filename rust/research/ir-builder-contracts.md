# ARM IR-builder module contracts (ADR-138)

The pinned `arch/irBuilder.cpp` owns four ISA builders. The accepted ARM-only
Rust Context already owns the two relevant routes and their engine/AST/mode
dependencies. A borrowed `IrBuilder` view exposes this ownership without a
second allocation, copies or dangling nullable engine pointers. It cannot
outlive or destroy the Context; engine replacement requires releasing its
exclusive borrow. Missing-engine guards use the existing Context contract.

Native `buildSemantics(Instruction&)` initializes all memory operand LEAs,
then runs pre, ISA dispatch, post and garbage collection. Direct `preIrInit`
only clears attached expressions and the five effect sets, then reads the
physical PC with callbacks if the instruction address is zero. It leaves
operand LEAs, undefined registers, sticky taint, condition-taken and other
instruction metadata untouched. Clearing precedes the PC callback and
survives failure. A failed concrete callback retains native suppression.
The Rust refactor separates this phase without changing ordinary execution.

Post recomputes sticky instruction taint from attached expressions. The
ONLY_ON_SYMBOLIZED branch takes precedence over ONLY_ON_TAINTED: it removes
concrete LEAs, non-symbolic or null effect roots and non-symbolic expressions
through the registry. Otherwise an untainted instruction under ONLY_ON_TAINTED
loses every LEA/effect and attached registry expression. Existing expression
removal performs native concretization and weak-owner changes. Post neither
runs pre nor advances PC. Repeated phase calls remain valid native operations.

The block loop stops at the first nonzero fault. A successful control-flow
instruction followed by another stored instruction throws after committing
the first instruction's state. The borrowed facade delegates to the existing
single/block execution implementation so the same rules apply to all callers.

The observer uses a legal protected-member pointer to the actual Context's
builder; it does not cast Context layout, copy implementation or alter the
pinned original. It seeds public native effect sets, operand LEAs, sticky
metadata and expression taint. Requests cover owner calls, borrowed-view calls
and callback-scoped entry, both cleanup modes and precedence, concrete and
symbolic inputs, null roots, repeated phases, PC mutation/failure, nested
lifecycle, prepared builds and ordinary custom-semantics consumers.

Before production changes, repeat-native checks exposed pointer-set ordering
when the fixture seeded a stale store at the custom store's exact operand key.
The development recording is archived in `ir-builder-integration/fixture-development`.
Using distinct input addresses removes that pointer tie, under the existing
pointer-order boundary. The final 4,963-case recording was repeated twice
before sealing and before any Rust edits. No Rust mismatch drove that fixture
change, and no normalization/tolerance/known difference was added.

The gate initially attributed an injected nested callback exception to the
exported scenario even though that exception is caught and recorded in its
returned observations. Callback fixture extraction into `ir_builder_callbacks.py`
corrects the static export boundary. The initial source, recording, seal and
failed gate remain archived in `ir-builder-integration/callback-extraction`.
Re-recording and two native repeats preserve every case byte exactly; no
gate waiver or loss of failure coverage is permitted.

Typed Rust ownership replaces null constructor parameters and manual deletes;
raw null-pointer construction and injected allocation failure are outside this
public API. Existing ARM decoded-form, malformed-prepared-input, active-engine
alias/destruction, solver/LLVM and release-target boundaries remain. The module
claim covers the complete common IR-builder contract within those boundaries,
not unbounded instruction-form equivalence or the full original library.
