# ARM effective-address native planning checkpoint

This checkpoint characterizes the next bounded wave 3a unit after ADR-038. The
observer uses the pinned Triton module and does not contain Rust production
code. The proposal and implementation boundary are in
[the one-unit proposal](../symbolic-address-plan.md).

| Evidence | Result |
| --- | ---: |
| Scenarios | 18, evenly split between ARM32 and AArch64 |
| Identical native runs per scenario | 10 |
| Operations per corpus run | 120 |
| Proposed implementation cases | 8: 4 per architecture |
| Operations in implementation cases | 68 |
| Invalid transport requests | 6 |
| Rust implementation started | No |

The exploratory corpus covers direct LEA construction, symbolic base/index
expressions, array load/store indexes, implicit register reads,
`ONLY_ON_SYMBOLIZED`, writeback, ARM32 negative shifted indexes, AArch64
sign-extended `wN` indexes, and native constructor/disassembly failures. The
proposed implementation subset is direct base/index/scale/displacement LEA
state and fixed-address symbolic array reads. Its eight cases are frozen
separately in [bridge-inputs.jsonl](bridge-inputs.jsonl); decoded stores,
writeback and instruction effects remain evidence for later units. `verify.py`
checks the pinned commit, binary hash, selected source hashes, repeatability
and independent contract assertions, then writes the frozen inputs and
observations.

Run from the repository root:

```powershell
python rust/symbolic-address-planning/verify.py
```

No adapter bridge, Rust build, diff, benchmark, shadow or gate is claimed until
the user approves the proposal.
