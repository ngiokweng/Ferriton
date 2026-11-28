# Local validation environment

This audit rebuilds native references from the user-provided sibling checkout
`D:\Github\Triton`. Its clean revision is
`0ff0315021c416995e169334b25eb84f818caaeb`. This is the old reference revision;
it does not contain the separately accepted R01 MOV corrections retained in
Ferriton. Rebuilding this environment does not update old recordings or their
historical binary hashes.

All downloads and compiled products live under the ignored `target/` directory.
The tracked JSON files in this directory describe the newly built artifacts.
The original `rust/oracle-native`, planning inputs, and old verification
receipts remain unchanged. No global PATH or machine environment is modified.

```powershell
python rust\migration-audit-r11-r13\environment\bootstrap.py
python rust\migration-audit-r11-r13\environment\bootstrap.py --solvers
python rust\migration-audit-r11-r13\environment\llvm_sdk.py
python rust\migration-audit-r11-r13\environment\ast_oracles.py
. .\rust\migration-audit-r11-r13\environment\dev-env.ps1 -Llvm
python rust\migration-audit-r11-r13\environment\feature_matrix.py
```

The baseline native Python module is under
`target/migration-audit-r11-r13/native/triton-baseline/src/libtriton/Release`.
The Solver native module is under
`target/solver-native/triton-z3/src/libtriton/Release`; Python 3.12 also needs
the Z3 and Bitwuzla DLL directories registered with `os.add_dll_directory`.
Keep the returned directory handles alive while using those modules.

Capstone remains 5.0.7 at its recorded commit, Z3 4.13.3, Bitwuzla 0.11.0,
and LLVM 20.1.8. Archive SHA256 values match the existing pins. The old MPFR
archive URL now returns 404; the fallback mirror supplies bytes with the
same recorded SHA256. This does not upgrade MPFR.

The retained AST generators verify their exact historical LF inputs. On this
Windows checkout those files have CRLF endings. `ast_oracles.py` creates an
isolated LF copy in `target/` and runs the unchanged integrity assertions
there. Its receipt records both checkout and LF hashes. `ast_runtime.load`
verifies new binary hashes and native source fingerprints before returning
the same scenario transport for foundation, bitvector, transform, predicate,
statement, array or lowlevel observations.

`feature_matrix.py` tests and lints both the public `ferriton` facade and the
underlying Context across all eight combinations of LLVM, Z3 and Bitwuzla.
It also runs the direct Solver consumers. Acceptance requires unchanged
production sources, manifests and test sources throughout the complete run.
The SDK installation alone does not imply a rebuilt LLVM-enabled native
Triton oracle or validation of another host platform.
