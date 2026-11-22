# Rust migration plan: reference (Python)

1 packages, 7 source files (534 lines), 0 test files, 0 UI files, grouped into 7 units.

| Ready | Caution | Blocked | Keep in source language |
| ---: | ---: | ---: | ---: |
| 7 | 0 | 0 | 0 |

## Start here

Best first ports: safe to port (readiness) and worth porting (loops and string work, tests, size).

| # | Unit | Lines | Priority | Readiness | Tests | Bridge | Main risks |
| ---: | --- | ---: | ---: | ---: | ---: | --- | --- |
| 1 | `numeric.py` | 54 | 68 | 85 | 0 | PyO3 | Dynamic typing (5); Integer width and overflow (2); Exceptions (2) |
| 2 | `architecture_values.py` | 83 | 62 | 79 | 0 | PyO3 | Hash iteration order (1); Dynamic typing (6); Integer width and overflow (3) |
| 3 | `symbolic_variable.py` | 47 | 61 | 85 | 0 | PyO3 | Dynamic typing (5); Integer width and overflow (3); Exceptions (1) |
| 4 | `modes.py` | 36 | 60 | 90 | 0 | PyO3 | Dynamic typing (4); Exceptions (1) |
| 5 | `aarch64.py` | 129 | 59 | 85 | 0 | PyO3 | Dynamic typing (8); Exceptions (2) |
| 6 | `arm32.py` | 134 | 58 | 85 | 0 | PyO3 | Dynamic typing (8); Exceptions (2) |
| 7 | `arm_operands.py` | 51 | 53 | 85 | 0 | PyO3 | Dynamic typing (4); Integer width and overflow (3); Exceptions (1) |

### `numeric.py`

54 lines in 1 files, wave 0, priority 68, readiness 85, bridge **PyO3**.

- 1 PyPI dependencies not in the crate table: check them by hand.
- Leaf: imports no other unit.
- No tests found: write characterization tests against the original code first.
- Dynamic typing x5: `numeric.py:29`, `numeric.py:36`, `numeric.py:40`
- Integer width and overflow x2: `numeric.py:36`, `numeric.py:42`
- Exceptions x2: `numeric.py:27`, `numeric.py:49`

### `architecture_values.py`

83 lines in 1 files, wave 0, priority 62, readiness 79, bridge **PyO3**.

- 1 PyPI dependencies not in the crate table: check them by hand.
- Leaf: imports no other unit.
- No tests found: write characterization tests against the original code first.
- Hash iteration order x1: `architecture_values.py:20`
- Dynamic typing x6: `architecture_values.py:32`, `architecture_values.py:44`, `architecture_values.py:44`
- Integer width and overflow x3: `architecture_values.py:68`, `architecture_values.py:68`, `architecture_values.py:81`
- Exceptions x1: `architecture_values.py:29`

### `symbolic_variable.py`

47 lines in 1 files, wave 0, priority 61, readiness 85, bridge **PyO3**.

- 1 PyPI dependencies not in the crate table: check them by hand.
- Leaf: imports no other unit.
- No tests found: write characterization tests against the original code first.
- Dynamic typing x5: `symbolic_variable.py:24`, `symbolic_variable.py:31`, `symbolic_variable.py:41`
- Integer width and overflow x3: `symbolic_variable.py:38`, `symbolic_variable.py:39`, `symbolic_variable.py:39`
- Exceptions x1: `symbolic_variable.py:29`

### `modes.py`

36 lines in 1 files, wave 0, priority 60, readiness 90, bridge **PyO3**.

- 1 PyPI dependencies not in the crate table: check them by hand.
- Leaf: imports no other unit.
- No tests found: write characterization tests against the original code first.
- Dynamic typing x4: `modes.py:19`, `modes.py:26`, `modes.py:35`
- Exceptions x1: `modes.py:24`

### `aarch64.py`

129 lines in 1 files, wave 0, priority 59, readiness 85, bridge **PyO3**.

- 1 PyPI dependencies not in the crate table: check them by hand.
- Leaf: imports no other unit.
- No tests found: write characterization tests against the original code first.
- Dynamic typing x8: `aarch64.py:16`, `aarch64.py:31`, `aarch64.py:38`
- Exceptions x2: `aarch64.py:68`, `aarch64.py:78`

## Order by package

Packages come after the workspace packages they use. Inside a package, port by wave: a unit's imports are in earlier waves.

### 1. reference (`.`, portable, 0 test files)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `modes.py` | ready | 36 | 90 | PyO3 | Dynamic typing (4); Exceptions (1) |
| 0 | `aarch64.py` | ready | 129 | 85 | PyO3 | Dynamic typing (8); Exceptions (2) |
| 0 | `arm32.py` | ready | 134 | 85 | PyO3 | Dynamic typing (8); Exceptions (2) |
| 0 | `arm_operands.py` | ready | 51 | 85 | PyO3 | Dynamic typing (4); Integer width and overflow (3) |
| 0 | `numeric.py` | ready | 54 | 85 | PyO3 | Dynamic typing (5); Integer width and overflow (2) |
| 0 | `symbolic_variable.py` | ready | 47 | 85 | PyO3 | Dynamic typing (5); Integer width and overflow (3) |
| 0 | `architecture_values.py` | ready | 83 | 79 | PyO3 | Hash iteration order (1); Dynamic typing (6) |

## PyPI dependencies

| Package | Units | Rust | Fit | Note |
| --- | ---: | --- | --- | --- |
| `triton` | 3 | ? | unknown |  |
| `-architecture-values-oracle` | 1 | ? | unknown |  |
| `-arm-operand-oracle` | 1 | ? | unknown |  |
| `-modes-oracle` | 1 | ? | unknown |  |
| `-symbolic-variable-oracle` | 1 | ? | unknown |  |

## Risk guide

- **Dynamic typing** (Medium): Values whose shape is checked at runtime need an explicit Rust enum or `serde_json::Value`.
- **Exceptions** (Low): Thrown errors become `Result`. Errors crossing the bridge must map back to the same JS error shape.
- **Integer width and overflow** (Medium): Python ints never overflow; C, Go and Java ints wrap or are undefined on overflow. Pick i64, i128 or a bignum crate deliberately, and use wrapping_* where the source wraps.
- **Hash iteration order** (High): Set and map iteration order comes from the source language's hash function. A port cannot reproduce it: sort before output, or make the order part of the contract.
