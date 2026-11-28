# R12 reproducible performance validation

The old benchmark files remain historical evidence. These scripts save measurements
under new labels and never overwrite an existing result. Full recorded corpora are
checked on both sides before timing; the full caller, JSON transport and Python
bridge are included. The separate direct SDK consumer measures warmed Rust calls.

After the workspace release build and gates finish, run
`python rust/migration-audit-r11-r13/performance-run-all.py`. It measures the ten
modules sequentially and writes `performance-validation.json` and `PERFORMANCE.md`.

Prepare the local native dependencies using `environment/bootstrap.py` and import
`environment/dev-env.ps1 -Solvers`. Build the workspace in release mode, or add
`--build` to an individual workload. No benchmark claims an improvement merely
because an optimized Rust subset passes.

```powershell
. .\rust\migration-audit-r11-r13\environment\dev-env.ps1 -Solvers
python rust\migration-audit-r11-r13\performance.py --module solver --profile release --label final --repeats 3 --dll-dir target\solver-native\z3-4.13.3-x64-win\bin --dll-dir target\solver-native\bitwuzla-shared
python rust\migration-audit-r11-r13\performance.py --module synthesis --profile release --label final --repeats 3 --dll-dir target\solver-native\z3-4.13.3-x64-win\bin --dll-dir target\solver-native\bitwuzla-shared
python rust\migration-audit-r11-r13\performance.py --module libc --profile release --label final --repeats 3 --native-dir target\migration-audit-r11-r13\native\triton-baseline\src\libtriton\Release --dll-dir target\migration-audit-r11-r13\native\triton-baseline\src\libtriton\Release
python rust\migration-audit-r11-r13\performance.py --module libc-execution --profile release --label final --repeats 3 --native-dir target\migration-audit-r11-r13\native\triton-baseline\src\libtriton\Release --dll-dir target\migration-audit-r11-r13\native\triton-baseline\src\libtriton\Release
```

For each of `ast-foundation`, `ast-bitvector`, `ast-transform`, `ast-predicate`,
`ast-statement` and `ast-lowlevel`, run:

```powershell
python rust\migration-audit-r11-r13\performance.py --module ast-lowlevel --profile release --label final --repeats 3 --fresh-ast-oracle
python rust\migration-audit-r11-r13\performance-core.py --label final
python rust\migration-audit-r11-r13\performance-summary.py
```

The relocated AST loader verifies newly built observers, their DLLs and the original
C++ source hashes. It retains historical wrappers and their old binary assertions.
Final receipts include the actual loaded Rust/original artifact hashes, recording
hashes, current source hashes, CPU/platform, every timing sample and exact replay
counts. Release and debug measurements are labeled separately. These are bounded
caller workloads; no claim is made about all possible applications or hardware.

`performance-baseline-source.json` snapshots the original production files and the
baseline Solver DLL before the optimization. The long baseline Solver process
completed after source edits; its end-of-run source inventory is supplemented by
that explicit build-source snapshot. Final measurements use rebuilt artifacts.
