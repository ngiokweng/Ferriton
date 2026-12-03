# Testing Ferriton

Run the normal functional suite with:

```text
cargo test --workspace
```

Tests cover bitvector arithmetic, concrete CPU state and decoding, representative
ARM instruction execution, symbolic registers and memory, taint propagation,
path constraints, callbacks, AST operations and public backend interfaces.
They use Rust APIs and explicit examples of Ferriton behavior. No reference
implementation or external recording is required.

`cargo test -p ferriton-arm-context-core --test functional aarch64_memory_model` checks
the default EL0 controls, explicit EL1 selection and the public Flat model, including
callback reads, symbolic reevaluation, unchanged addresses, MTE/DC support parity,
fixed implicit configuration, live explicit MRS/MSR, and exclusion of configuration
taint. The MOPS catalog fixture executes all 120 stage IDs in EL0, EL1 and Flat.
Existing privileged-control fixtures select EL1 explicitly.

`cargo test -p ferriton-analysis --test replay_environment` checks the virtual
replay environment through public analysis sessions: default/observed system reads,
MSR-to-MRS symbolic propagation, encoded register cells, observed hardware counters,
live endian controls, DC zero block sizes and preserved adjacent bytes, sparse zero
memory, stores and loads with omitted/partial events, cache/TLB maintenance, waits,
contradictory evidence and memory invalidated by opaque calls. Regressions also
cover failed stores without write events, AT's implicit PAR output, opaque SYS
effects, encoded counter/timer reads, shared SET/CLR state, and deterministic
DC ZVA fallback with omitted, partial or complete write events. DC fallback checks
block boundaries, live sizes, address guards, uncertain controls and conflicting
memory evidence. Session regressions
also keep unmodeled partial-write gaps distinct from native writes. The AArch64 bank
identity test covers the complete 16-bit system-register encoding namespace with
op0 equal to 2 or 3; this tests storage identities rather than architectural access
permission or complete system-instruction semantics.

Restricted-interval regressions preserve recorded starting-state provenance and
keep earlier memory unknown until a read observation or native write establishes
its value. Only replay from the original virtual entry uses sparse zero defaults.
Opaque BL/BLR regressions distinguish callee targets from return continuations,
including backward calls and BLR through the link register.

Keep regression tests small and focused on supported behavior. For instruction
families, use representative widths, condition outcomes and boundary values
instead of Cartesian products of every input combination. Add a regression when
fixing a bug; update tests deliberately when Ferriton's product behavior changes.
Compatibility with another product is not an automatic acceptance requirement.

After configuring the native libraries described in [backends](backends.md), run:

```text
python scripts/native.py run -- cargo test --workspace --all-features
python scripts/native.py run -- cargo clippy --workspace --all-targets --all-features -- -D warnings
python scripts/test_native.py
```

Backend tests execute solver queries and conversions. Default-feature success
does not establish that optional libraries are installed correctly. Individual
features can also be selected, for example `--features ferriton/z3`.

Build and test the source distribution independently of the checkout with:

```text
python scripts/package.py --verify
```

Use `--offline` when Cargo's dependency cache is populated. Add `--all-features`
to verify a distribution against all configured native backends.
Use `python scripts/native.py run -- python scripts/package.py --verify --all-features`
to supply managed SDK paths to the extracted build. SDKs stay outside both
`target/` and the source archive.
