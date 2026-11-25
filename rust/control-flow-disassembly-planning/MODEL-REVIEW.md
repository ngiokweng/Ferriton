# Native/model review boundaries

A separate read-only primary-source review checked the native outer-loop
composition, transitive copied-Thumb serializer usage, finite fixture
termination and the proposed direct BasicBlock vector append. No correctness
defect was found in those paths. The fixtures end through a defined control
flow flag, undefined next start, or a caught finite fetch/decode error.

The Python checker is an orchestration checker with these limits:

- Captured-buffer and termination assertions are inside the successful
  outer-result branch of corpus.py. On errors it checks observed callback
  ordering/state, sparse memory, persistent state and absence of a partial
  result, while complete failure/probe rows remain native regression data.
- The successful-result callback-count assertion is conditional on observed
  callback rows. Python alone would not reject an entirely missing callback
  stream; native overload/composition equality and ten repeated native runs
  retain callback-dispatch completeness as regression evidence.
- Both native paths use the same CPU decoder. Decoded text/IDs/operands,
  late conversion failures and hidden IT outcomes are complete observations,
  not an independent ARM decoder implementation.

Every complete row is retained in observations.jsonl without projection.
No frozen fixture, verifier, observation or receipt was changed after the
review. A future implementation must still match all 4,379 frozen inputs
and add the direct Rust tests named in the plan.
