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
the default EL0 controls, explicit EL1 selection and Flat replay behavior, including
callback reads, symbolic reevaluation, unchanged addresses, MTE/DC support parity,
fixed implicit configuration, live explicit MRS/MSR, and exclusion of configuration
taint. The MOPS catalog fixture executes all 120 stage IDs in EL0, EL1 and Flat.
Existing privileged-control fixtures select EL1 explicitly.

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
