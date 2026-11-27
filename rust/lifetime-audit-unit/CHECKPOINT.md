# R07/R08 lifetime compatibility audit

The authorized R04–R10 continuation adds independent native evidence for the
remaining defined exceptional callback exits and cross-architecture populated
array assignment. Existing production behavior already matches these witnesses;
the audit adds verification and explicit ownership contracts.

`python rust/lifetime-audit-unit/verify.py` rebuilds the separate observer,
executes each of 40 native requests twice in isolated processes, runs four
additional isolated boundary probes, rebuilds the Rust adapter, replays all
101 recorded cases, benchmarks, checks the four shadow modes and runs the
source-aware gate plus 45 affected typed Context tests. Two adapter tests
independently assert the error, suppression, array identity and physical-write
contracts. [Validation](../lifetime-audit-fixtures/validation.json) binds the
source, recording and audited gate runner; [native probes](../lifetime-audit-fixtures/native-probes.json)
also seal the pinned native DLL and its dependencies.

The strict 5.0 gate's sole failing check is source size: it counts the
35-line Python transport and ignores the C++ implementation of the observer.
[Its original result](../lifetime-audit-fixtures/gate-strict-5.json) is retained.
The previously audited source-aware gate includes the actual Python/C++
`size_sources`, uses the unchanged 3x+50 budget, and passes 12/12 checks.
The strict 5.0 result is 13/14, including its additional literal and test
preservation checks; only its wrapper-only size accounting fails.
No recorded result, tolerance, known difference or production algorithm is
changed to obtain a passing result.

The complete adapter corpus measures 73.538 microseconds per native call and
9.637 microseconds per Rust call (7.631x). This includes invalid requests,
fixture construction, observations, JSON and the bridge; it does not measure
direct callback dispatch or application-wide performance.

## Defined exceptional exits and assignment

For ARM32 and AArch64, all five callback kinds may clear or erase their active
registration and then throw. Symbolic simplification additionally covers a
null return. Both native and Rust preserve the exact failure before any
invalidated-iterator advance. The snapshots and fresh same-kind retries expose
unchanged physical writes, sticky concrete suppression and unsuppressed
symbolic dispatch. Ordinary return after erasing the active iterator remains
the previously approved safe Rust stop-traversal extension.

Populated cross-architecture array assignment is exercised in both directions
over eight memory seeds. Native `SymbolicEngine::operator=` copies source
architecture/context/tables but omits `memoryArray`
([source](../oracle-native/triton-pinned/src/libtriton/engines/symbolic/symbolicEngine.cpp:75)).
The destination therefore keeps its old-width array while sharing the copied
source byte expressions. A memory AST read reports
`SelectNode::init(): Size of indexing must be equal.`; a subsequent byte
assignment succeeds, replaces the destination array and updates the **source**
physical CPU while leaving the old destination CPU unchanged. The Rust core
matches the error, retained identity and subsequent successful mutation.

Direct `Context::processCallbacks` does not suspend a symbolic engine method:
removing/recreating engines inside that explicit symbolic callback returns
the retained value 7, then a new expression gets ID 0, in both implementations.
The new typed test covers that supported distinction.

## Observed ownership differences retained explicitly

The boundary probes measure real differences; these are not declared native
undefined behavior and are not hidden in normalization or a known-diff file.

- Erasing/clearing the native active callable releases its captured sentinel
  **inside** the callback. Rust's active `Rc` retains captures until the
  invocation returns/errors. A typed test checks both retention and prompt
  release after unwind. Only the after-unwind lifetime enters the exact corpus.
- Native repeated live `initEngines` overwrites raw pointers without deleting
  their owners ([source](../oracle-native/triton-pinned/src/libtriton/context/context.cpp:539)).
  A weak variable remains live even after Context destruction because the old
  engine is leaked. Rust retains displaced engines through the Context lifetime
  and releases them on Context drop. Explicitly retained expression aliases
  continue to work. The new tests document both safe contracts.
- Rust concrete-state donors stay alive through an `Rc` retained by the
  destination; the native CPU stores a nonowning callback pointer. Rust returns
  `Concrete callback owner is already borrowed.` when a caller holds a donor
  borrow. A new test proves the error commits no callback work or physical
  mutation and can be retried after releasing the borrow. Another proves donor
  retention and release at destination drop. These are supported Rust ownership
  semantics, not exact raw-pointer/destructor equivalence.

Deleting an engine while one of its methods is suspended is excluded only
where source inspection proves a later dereference of the deleted engine.
For example, `newSymbolicExpression` resumes after callbacks and writes through
`this->symbolicExpressions`
([source](../oracle-native/triton-pinned/src/libtriton/engines/symbolic/symbolicEngine.cpp:393));
compound simplification can subsequently access `this->callbacks`
([source](../oracle-native/triton-pinned/src/libtriton/engines/symbolic/symbolicSimplification.cpp:183)).
The direct explicit-dispatch witness above must not be lumped into that
use-after-free disposition. Arbitrary destructor reentry and aliases remain
outside a full compatibility claim.

These results close the specific uncharacterized throw/null and populated
mixed-architecture array gaps. They do **not** establish universal callback
capture/destructor timing, arbitrary donor reentry or leaked-owner lifetime
equivalence. Production remains safe and binding-free, and no source-language
activation occurs.
