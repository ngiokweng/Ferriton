# R09 defined value-container operations

The shared binding-free API now provides `BasicBlock::replace_instruction`,
`insert_instruction`, `erase_instructions` and `resize_instructions`. These
operate on instruction values without rebasing addresses. Assignment and
shifts retain initialized destination Thumb flags; newly copied slots safely
initialize Thumb false and new default slots match native initialization.
Invalid positions/ranges return false as a safe API extension. Raw
`instructions_mut()` remains the documented Rust Vec accessor.

`EffectSet::entries_by_address` exposes native pair-comparator behavior:
first-key order followed by each live AST's process-local address, including
null before live owners. This provides an ordered local view while the
existing group accessor remains available. Addresses allocated in different
processes cannot promise the same labelled sequence. No cross-process pointer
identity or allocator/reallocation parity is claimed.

The independent native C++ observer reserves its vector capacity before
initializing Thumb and querying insertion, replacement, erase and resize.
It does **not read** newly copy-constructed native Thumb fields, which are
uninitialized in Triton. Those specific result slots carry null in both
observers; direct Rust tests separately establish their safe false policy.
Every defined native field observed by the fixture is compared exactly.
Native effect tests independently verify strict address ordering and null
placement; Rust tests use the actual live addresses of their own allocations.

Run `rust/context-lea-planning/native-build/venv/Scripts/python.exe
rust/value-container-unit/verify.py`. Native replay repeats all **531** cases
twice, rebuilt Rust diff is **531/531**, strict v5 gate is **14/14**, and all
four shadow modes have zero mismatches. Two adapter tests retain four
assertions. Three additional binding-free tests exercise invalid range safety,
destination-slot flags, default initialization and local effect identity.
Cases cover each valid edit position/range, sizes 0–6 and wrapped addresses
through u64::MAX. The existing full Instruction/BasicBlock corpora remain the
regression evidence for complete operand, opcode, effect and expression data.

The complete fixture benchmark is **5.243 µs native / 1.785 µs Rust**
(**2.938x**). It includes scalar fixture creation, JSON, native observation
and bridge overhead; no whole-application speed claim or source activation
is made. Native source/DLL, corpus, manifest and verifier-tool hashes are
preserved under `value-container-fixtures/recording-seal.json`; historical
recordings and receipts remain unchanged.

R09's arbitrary external C++ vector reallocation, uninitialized native reads
and cross-process equivalent-key pointer sequence remain explicit boundaries.
The new typed operations cover defined slot semantics without claiming those
boundaries are equivalent to arbitrary Rust Vec operations.
