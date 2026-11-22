# Binding-free semantics leaves

ADR-014 completed on 2026-11-21. The approved first integration unit from
[the AST design](../ast-plan.md) exposes the verified numeric, Modes and
SymbolicVariable implementations through three plain Rust libraries. Each
compiles the corresponding existing `src/port.rs`; no behavior is copied.
Only verification imports/helpers/tests gained feature guards. The existing
verification packages enable that feature by default and retain their generated
bindings and exact scenario API.

Use [numeric-core](../numeric-core/README.md), [modes-core](../modes-core/README.md)
and [symbolic-variable-core](../symbolic-variable-core/README.md) in Rust callers.
Modes and variable metadata have no production dependencies; the numeric core
uses existing num-bigint/num-traits. The consumer also links shared architecture
values and both CPU targets without Python initialization symbols or runtime
fallback. AST/context/expression graph implementation remains a separate unit.

## Verification

[validation.json](validation.json) records the checkpoint. The three individual
gates pass **12/12**, and exact diff matches **10,508/10,508** retained cases:

| Unit | Recorded cases | Typed consumer scenarios | Typed operations |
| --- | ---: | ---: | ---: |
| Numeric | 3,409 | 3,136 | 68,882 |
| Modes | 4,707 | 4,397 | 62,751 |
| SymbolicVariable | 2,392 | 1,997 | 10,660 |
| Total | 10,508 | 9,530 | 142,293 |

The release [typed consumer](typed-consumer.json) drives public core APIs for
every valid retained scenario, including 813 native error observations. The
remaining 978 requests are invalid verification transport inputs and stay covered
by exact gate/diff and full-corpus shadows. The Python test driver projects only
consumed arguments after Python JSON parsing, preserving duplicate-key/-0 behavior
and ignoring nonstandard values only in fields the adapter ignores. It compares
typed values and exact errors with untouched expected observations. It never
changes the recordings or inserts a JSON parser into production APIs.

All **68 workspace tests** pass, including four new external consumer tests.
Those four also pass with only the three core packages selected and no default
features, so workspace verification features cannot mask a Python dependency.
Formatting, locked clippy with warnings denied, the locked release workspace
build and the release example pass. The example and all typed corpus replays run
from an empty directory with PYTHONPATH/PYTHONHOME removed. The dependency audit
checks both production closures and the consumer's dev/build closure; none
contains PyO3 or original-runtime packages. JSON replay code and CPU example
dependencies are test/example dependencies of numeric-core, not its library API.

[Full-corpus shadows](shadow-result.json) match in all 12 unit/mode combinations
(old, shadow, new, kill switch). The eight-adapter map has no stale recordings.
All 39 original-source fingerprints match and the original checkout is clean.
Of 163 retained source/configuration/corpus artifacts, **155 are byte-identical**;
the eight documented changes are workspace Cargo files, three unit manifests and
three guarded port files. Removing only added guards recovers each original port
file exactly, including its method bodies, parser and tests. The lockfile adds
only three local packages; registry packages remain unchanged. No generated
binding, recording, known difference or float tolerance changed.

## Measurements and tool provenance

| Verification scenario | Native original | Rust bridge | Ratio |
| --- | ---: | ---: | ---: |
| Numeric | 250,251 ns | 42,953 ns | 5.83x |
| Modes | 25,842 ns | 13,366 ns | 1.93x |
| SymbolicVariable | 39,118 ns | 24,144 ns | 1.62x |

These timings include JSON/Python/native transport and measure the existing
scenario interface; they do not measure direct typed API speed or demonstrate
a speedup caused by this integration. The numeric original also constructs ASTs.
Validation is limited to this Windows host and the retained finite corpora.

As in earlier checkpoints, gates use the existing sibling source build
`../rust-anything/target/debug/rust-anything.exe`, version 2.1.0, SHA-256
`934eafa3443a274187ccf04fd79e638d041fb1891de60bbc5474bc3bbe2de878`.
It honors the already configured C++ `size_sources` fields; the installed release
does not and incorrectly sizes a native port against only its thin Python adapter.
The tool and configured size sources were not changed to obtain these results.

Reproduce from Ferriton's root with:

```powershell
python rust/semantics-leaves-integration/verify.py
```

The default runs every check. `--resume` reuses saved checks only when the complete
selected Rust/configuration fingerprint matches. The recorded run uses
`--skip-checked` to retain the successful workspace clippy and four core-only tests
already executed after the final Rust edits in this session; those receipts are
explicitly identified in workspace-checks.json. Other checks have captured logs.
The `before/` copies and baseline retain the eight original files for audit.

The next unit is the bounded AST/reference foundation's concrete adapter and
coverage plan in [ast-plan.md](../ast-plan.md). Graph lifetimes, deep anchors,
mixed contexts, cycles and pointer-dependent ordering still require their own
characterization. Full ARM execution, solvers and LLVM are not completed here.
