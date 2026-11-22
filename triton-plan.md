# Rust migration plan: Triton (Python)

1 packages, 47 source files (22535 lines), 46 test files, 0 UI files, grouped into 11 units.

| Ready | Caution | Blocked | Keep in source language |
| ---: | ---: | ---: | ---: |
| 4 | 7 | 0 | 0 |

## Start here

Best first ports: safe to port (readiness) and worth porting (loops and string work, tests, size).

| # | Unit | Lines | Priority | Readiness | Tests | Bridge | Main risks |
| ---: | --- | ---: | ---: | ---: | ---: | --- | --- |
| 1 | `src/scripts/` | 241 | 77 | 82 | 0 | PyO3 | Division and modulo (11); Integer width and overflow (4) |
| 2 | `src/scripts/macos/` | 30 | 64 | 92 | 0 | PyO3 | String offsets and slicing (1); Dynamic typing (2) |
| 3 | `doc/autocomplete/` | 378 | 55 | 43 | 0 | PyO3 | Regexes built at runtime (6); String offsets and slicing (5); Hash iteration order (4) |
| 4 | `src/testers/arm32/crypto_test/` | 3186 | 23 | 0 | 0 | PyO3 | String offsets and slicing (2); Dynamic typing (167); Division and modulo (72) |
| 5 | `src/testers/x86/` | 2360 | 22 | 19 | 0 | PyO3 | Division and modulo (49); Dynamic typing (4); Number semantics (2) |
| 6 | `src/testers/arm32/` | 12454 | 16 | 0 | 0 | PyO3 | String offsets and slicing (4); Division and modulo (159); Dynamic typing (111) |

### `src/scripts/`

241 lines in 1 files, wave 0, priority 77, readiness 82, bridge **PyO3**.

- 1 PyPI dependencies not in the crate table: check them by hand.
- Leaf: imports no other unit.
- Division and modulo x11: `src/scripts/gen_oracle_table.py:52`, `src/scripts/gen_oracle_table.py:54`, `src/scripts/gen_oracle_table.py:84`
- Integer width and overflow x4: `src/scripts/gen_oracle_table.py:105`, `src/scripts/gen_oracle_table.py:118`, `src/scripts/gen_oracle_table.py:131`

### `src/scripts/macos/`

30 lines in 1 files, wave 0, priority 64, readiness 92, bridge **PyO3**.

- 1 PyPI dependencies not in the crate table: check them by hand.
- Leaf: imports no other unit.
- String offsets and slicing x1: `src/scripts/macos/delocate-wheel-custom.py:10`
- Dynamic typing x2: `src/scripts/macos/delocate-wheel-custom.py:7`, `src/scripts/macos/delocate-wheel-custom.py:17`

### `doc/autocomplete/`

378 lines in 3 files, wave 0, priority 55, readiness 43, bridge **PyO3**.

- 2 PyPI dependencies not in the crate table: check them by hand.
- Leaf: imports no other unit.
- Regexes built at runtime x6: `doc/autocomplete/generate_autocomplete.py:22`, `doc/autocomplete/generate_autocomplete.py:23`, `doc/autocomplete/generate_autocomplete.py:43`
- String offsets and slicing x5: `doc/autocomplete/function.py:47`, `doc/autocomplete/function.py:47`, `doc/autocomplete/generate_autocomplete.py:192`
- Hash iteration order x4: `doc/autocomplete/function.py:18`, `doc/autocomplete/function.py:19`, `doc/autocomplete/function.py:30`
- Dynamic typing x14: `doc/autocomplete/function.py:15`, `doc/autocomplete/function.py:24`, `doc/autocomplete/function.py:41`
- Class inheritance x1: `doc/autocomplete/function.py:13`
- Exceptions x2: `doc/autocomplete/function.py:1`, `doc/autocomplete/generate_autocomplete.py:1`

### `src/testers/arm32/crypto_test/`

3186 lines in 12 files, wave 0, priority 23, readiness 0, bridge **PyO3**.

- 2 PyPI dependencies not in the crate table: check them by hand.
- Leaf: imports no other unit.
- String offsets and slicing x2: `src/testers/arm32/crypto_test/crypto_test-nothumb-O0-run.py:173`, `src/testers/arm32/crypto_test/crypto_test-thumb-O0-run.py:139`
- Dynamic typing x167: `src/testers/arm32/crypto_test/crypto_test-nothumb-O0-run.py:22`, `src/testers/arm32/crypto_test/crypto_test-nothumb-O0-run.py:26`, `src/testers/arm32/crypto_test/crypto_test-nothumb-O0-run.py:52`
- Division and modulo x72: `src/testers/arm32/crypto_test/crypto_test-nothumb-O0-run.py:210`, `src/testers/arm32/crypto_test/crypto_test-nothumb-O0-run.py:304`, `src/testers/arm32/crypto_test/crypto_test-nothumb-O0-run.py:322`
- Exceptions x36: `src/testers/arm32/crypto_test/crypto_test-nothumb-O0-run.py:325`, `src/testers/arm32/crypto_test/crypto_test-nothumb-O0-run.py:343`, `src/testers/arm32/crypto_test/crypto_test-nothumb-O0-run.py:356`

### `src/testers/x86/`

2360 lines in 1 files, wave 0, priority 22, readiness 19, bridge **PyO3**.

- 2 PyPI dependencies not in the crate table: check them by hand.
- Leaf: imports no other unit.
- Division and modulo x49: `src/testers/x86/unicorn_test_x86.py:2295`, `src/testers/x86/unicorn_test_x86.py:2297`, `src/testers/x86/unicorn_test_x86.py:2305`
- Dynamic typing x4: `src/testers/x86/unicorn_test_x86.py:2056`, `src/testers/x86/unicorn_test_x86.py:2175`, `src/testers/x86/unicorn_test_x86.py:2292`
- Number semantics x2: `src/testers/x86/unicorn_test_x86.py:2442`, `src/testers/x86/unicorn_test_x86.py:2443`
- Exceptions x1: `src/testers/x86/unicorn_test_x86.py:2427`

## Order by package

Packages come after the workspace packages they use. Inside a package, port by wave: a unit's imports are in earlier waves.

### 1. Triton (`.`, portable, 46 test files)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `src/testers/unittests/` | caution | 8 | 100 | PyO3 | Dynamic typing (1) |
| 0 | `src/stubs/` | ready | 9 | 98 | PyO3 | Division and modulo (1) |
| 0 | `src/scripts/macos/` | ready | 30 | 92 | PyO3 | String offsets and slicing (1); Dynamic typing (2) |
| 0 | `doc/` | ready | 75 | 84 | PyO3 | String offsets and slicing (21) |
| 0 | `src/scripts/` | ready | 241 | 82 | PyO3 | Division and modulo (11); Integer width and overflow (4) |
| 0 | `src/testers/riscv/` | caution | 1274 | 50 | PyO3 | Division and modulo (12); Dynamic typing (6) |
| 0 | `doc/autocomplete/` | caution | 378 | 43 | PyO3 | Regexes built at runtime (6); String offsets and slicing (5) |
| 0 | `src/testers/x86/` | caution | 2360 | 19 | PyO3 | Division and modulo (49); Dynamic typing (4) |
| 0 | `src/testers/aarch64/` | caution | 2520 | 15 | PyO3 | Division and modulo (6); Integer width and overflow (4) |
| 0 | `src/testers/arm32/` | caution | 12454 | 0 | PyO3 | String offsets and slicing (4); Division and modulo (159) |
| 0 | `src/testers/arm32/crypto_test/` | caution | 3186 | 0 | PyO3 | String offsets and slicing (2); Dynamic typing (167) |

## PyPI dependencies

| Package | Units | Rust | Fit | Note |
| --- | ---: | --- | --- | --- |
| `triton` | 7 | ? | unknown |  |
| `unicorn` | 4 | ? | unknown |  |
| `lief` | 2 | ? | unknown |  |
| `delocate` | 1 | ? | unknown |  |
| `function` | 1 | ? | unknown |  |

## Risk guide

- **String offsets and slicing** (High): JS indexes strings in UTF-16 code units, Rust in UTF-8 bytes. Offsets that cross the boundary must be converted, or non-ASCII text gets wrong ranges silently.
- **Regexes built at runtime** (High): Patterns come from data or config in JS syntax. Rust regex syntax differs, so user-visible behavior can change. Pin it with tests on real patterns.
- **Dynamic typing** (Medium): Values whose shape is checked at runtime need an explicit Rust enum or `serde_json::Value`.
- **Exceptions** (Low): Thrown errors become `Result`. Errors crossing the bridge must map back to the same JS error shape.
- **Class inheritance** (Medium): Class hierarchies become traits plus composition; `instanceof` checks become enums.
- **Number semantics** (Low): JS numbers are f64; bitwise ops truncate to i32; parseInt is lenient. Pick Rust integer types deliberately. Printing differs: `${n}` gives `1e+21`, `1e-7` and `0` for -0 where Rust's `{}` does not, so use `js::number_to_string`. `Math.round` rounds halves up (-2.5 gives -2), Rust's `round` away from zero: use `js::math_round`. `toFixed` rounds exact halves up ((2.5).toFixed(0) is "3"), Rust's `{:.0}` to even.
- **Integer width and overflow** (Medium): Python ints never overflow; C, Go and Java ints wrap or are undefined on overflow. Pick i64, i128 or a bignum crate deliberately, and use wrapping_* where the source wraps.
- **Division and modulo** (Medium): Python `//` and `%` floor toward negative infinity; Rust `/` and `%` truncate: use `div_euclid`/`rem_euclid` or explicit floor math. C division by zero is undefined.
- **Hash iteration order** (High): Set and map iteration order comes from the source language's hash function. A port cannot reproduce it: sort before output, or make the order part of the contract.

## Whole app

Shape: **cli**.

| Entry point | Kind | Found from |
| --- | --- | --- |
| `doc/autocomplete/generate_autocomplete.py` | cli | `if __name__ == '__main__'` at doc/autocomplete/generate_autocomplete.py:399 |
| `src/scripts/gen_oracle_table.py` | cli | `if __name__ == '__main__'` at src/scripts/gen_oracle_table.py:281 |
| `src/scripts/macos/delocate-wheel-custom.py` | cli | `if __name__ == '__main__'` at src/scripts/macos/delocate-wheel-custom.py:39 |
| `src/testers/aarch64/unicorn_test_aarch64.py` | cli | `if __name__ == '__main__'` at src/testers/aarch64/unicorn_test_aarch64.py:2634 |
| `src/testers/arm32/crypto_test/crypto_test-nothumb-O0-run.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/crypto_test/crypto_test-nothumb-O0-run.py:405 |
| `src/testers/arm32/crypto_test/crypto_test-nothumb-O1-run.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/crypto_test/crypto_test-nothumb-O1-run.py:350 |
| `src/testers/arm32/crypto_test/crypto_test-nothumb-O2-run.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/crypto_test/crypto_test-nothumb-O2-run.py:343 |
| `src/testers/arm32/crypto_test/crypto_test-nothumb-O3-run.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/crypto_test/crypto_test-nothumb-O3-run.py:343 |
| `src/testers/arm32/crypto_test/crypto_test-nothumb-Os-run.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/crypto_test/crypto_test-nothumb-Os-run.py:343 |
| `src/testers/arm32/crypto_test/crypto_test-nothumb-Oz-run.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/crypto_test/crypto_test-nothumb-Oz-run.py:343 |
| `src/testers/arm32/crypto_test/crypto_test-thumb-O0-run.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/crypto_test/crypto_test-thumb-O0-run.py:373 |
| `src/testers/arm32/crypto_test/crypto_test-thumb-O1-run.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/crypto_test/crypto_test-thumb-O1-run.py:353 |
| `src/testers/arm32/crypto_test/crypto_test-thumb-O2-run.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/crypto_test/crypto_test-thumb-O2-run.py:353 |
| `src/testers/arm32/crypto_test/crypto_test-thumb-O3-run.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/crypto_test/crypto_test-thumb-O3-run.py:353 |
| `src/testers/arm32/crypto_test/crypto_test-thumb-Os-run.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/crypto_test/crypto_test-thumb-Os-run.py:353 |
| `src/testers/arm32/crypto_test/crypto_test-thumb-Oz-run.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/crypto_test/crypto_test-thumb-Oz-run.py:353 |
| `src/testers/arm32/unicorn_test_arm32_branch_arm_1.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/unicorn_test_arm32_branch_arm_1.py:333 |
| `src/testers/arm32/unicorn_test_arm32_branch_arm_2.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/unicorn_test_arm32_branch_arm_2.py:332 |
| `src/testers/arm32/unicorn_test_arm32_branch_pc_arm_1.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/unicorn_test_arm32_branch_pc_arm_1.py:352 |
| `src/testers/arm32/unicorn_test_arm32_branch_pc_arm_2.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/unicorn_test_arm32_branch_pc_arm_2.py:336 |
| `src/testers/arm32/unicorn_test_arm32_branch_thumb_1.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/unicorn_test_arm32_branch_thumb_1.py:225 |
| `src/testers/arm32/unicorn_test_arm32_branch_thumb_2.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/unicorn_test_arm32_branch_thumb_2.py:207 |
| `src/testers/arm32/unicorn_test_arm32_branch_thumb_3.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/unicorn_test_arm32_branch_thumb_3.py:204 |
| `src/testers/arm32/unicorn_test_arm32_branch_thumb_4.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/unicorn_test_arm32_branch_thumb_4.py:204 |
| `src/testers/arm32/unicorn_test_arm32_data_arm.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/unicorn_test_arm32_data_arm.py:5495 |
| `src/testers/arm32/unicorn_test_arm32_data_thumb.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/unicorn_test_arm32_data_thumb.py:354 |
| `src/testers/arm32/unicorn_test_arm32_interworking_arm_1.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/unicorn_test_arm32_interworking_arm_1.py:204 |
| `src/testers/arm32/unicorn_test_arm32_interworking_arm_2.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/unicorn_test_arm32_interworking_arm_2.py:195 |
| `src/testers/arm32/unicorn_test_arm32_interworking_thumb.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/unicorn_test_arm32_interworking_thumb.py:206 |
| `src/testers/arm32/unicorn_test_arm32_it_thumb.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/unicorn_test_arm32_it_thumb.py:497 |
| `src/testers/arm32/unicorn_test_arm32_loadstore_arm_1.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/unicorn_test_arm32_loadstore_arm_1.py:1512 |
| `src/testers/arm32/unicorn_test_arm32_loadstore_arm_2.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/unicorn_test_arm32_loadstore_arm_2.py:214 |
| `src/testers/arm32/unicorn_test_arm32_loadstore_arm_3.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/unicorn_test_arm32_loadstore_arm_3.py:209 |
| `src/testers/arm32/unicorn_test_arm32_loadstore_arm_4.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/unicorn_test_arm32_loadstore_arm_4.py:200 |
| `src/testers/arm32/unicorn_test_arm32_loadstore_arm_5.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/unicorn_test_arm32_loadstore_arm_5.py:313 |
| `src/testers/arm32/unicorn_test_arm32_loadstore_thumb_1.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/unicorn_test_arm32_loadstore_thumb_1.py:312 |
| `src/testers/arm32/unicorn_test_arm32_loadstore_thumb_2.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/unicorn_test_arm32_loadstore_thumb_2.py:193 |
| `src/testers/arm32/unicorn_test_arm32_loadstore_thumb_3.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/unicorn_test_arm32_loadstore_thumb_3.py:193 |
| `src/testers/arm32/unicorn_test_arm32_loadstore_thumb_5.py` | cli | `if __name__ == '__main__'` at src/testers/arm32/unicorn_test_arm32_loadstore_thumb_5.py:246 |
| `src/testers/riscv/unicorn_test_riscv32.py` | cli | `if __name__ == '__main__'` at src/testers/riscv/unicorn_test_riscv32.py:558 |
| `src/testers/riscv/unicorn_test_riscv64.py` | cli | `if __name__ == '__main__'` at src/testers/riscv/unicorn_test_riscv64.py:630 |
| `src/testers/x86/unicorn_test_x86.py` | cli | `if __name__ == '__main__'` at src/testers/x86/unicorn_test_x86.py:2370 |

### Every dependency

| Dependency | Declared | Used by | Rust | Fit | Note |
| --- | --- | --- | --- | --- | --- |
| `triton` | no | 7 | ? | unknown |  |
| `unicorn` | no | 4 | ? | unknown |  |
| `lief` | no | 2 | ? | unknown |  |
| `delocate` | no | 1 | ? | unknown |  |
| `function` | no | 1 | ? | unknown |  |

### Pieces, in port order

- wave 0: `doc/` (75 lines)
- wave 0: `doc/autocomplete/` (378 lines)
- wave 0: `src/scripts/` (241 lines)
- wave 0: `src/scripts/macos/` (30 lines)
- wave 0: `src/stubs/` (9 lines)
- wave 0: `src/testers/aarch64/` (2520 lines)
- wave 0: `src/testers/arm32/` (12454 lines)
- wave 0: `src/testers/arm32/crypto_test/` (3186 lines)
- wave 0: `src/testers/riscv/` (1274 lines)
- wave 0: `src/testers/unittests/` (8 lines)
- wave 0: `src/testers/x86/` (2360 lines)

### Decisions for the user

**D1** (shape): The app is a cli, entered through doc/autocomplete/generate_autocomplete.py, src/scripts/gen_oracle_table.py, src/scripts/macos/delocate-wheel-custom.py, src/testers/aarch64/unicorn_test_aarch64.py, src/testers/arm32/crypto_test/crypto_test-nothumb-O0-run.py, src/testers/arm32/crypto_test/crypto_test-nothumb-O1-run.py, src/testers/arm32/crypto_test/crypto_test-nothumb-O2-run.py, src/testers/arm32/crypto_test/crypto_test-nothumb-O3-run.py, src/testers/arm32/crypto_test/crypto_test-nothumb-Os-run.py, src/testers/arm32/crypto_test/crypto_test-nothumb-Oz-run.py, src/testers/arm32/crypto_test/crypto_test-thumb-O0-run.py, src/testers/arm32/crypto_test/crypto_test-thumb-O1-run.py, src/testers/arm32/crypto_test/crypto_test-thumb-O2-run.py, src/testers/arm32/crypto_test/crypto_test-thumb-O3-run.py, src/testers/arm32/crypto_test/crypto_test-thumb-Os-run.py, src/testers/arm32/crypto_test/crypto_test-thumb-Oz-run.py, src/testers/arm32/unicorn_test_arm32_branch_arm_1.py, src/testers/arm32/unicorn_test_arm32_branch_arm_2.py, src/testers/arm32/unicorn_test_arm32_branch_pc_arm_1.py, src/testers/arm32/unicorn_test_arm32_branch_pc_arm_2.py, src/testers/arm32/unicorn_test_arm32_branch_thumb_1.py, src/testers/arm32/unicorn_test_arm32_branch_thumb_2.py, src/testers/arm32/unicorn_test_arm32_branch_thumb_3.py, src/testers/arm32/unicorn_test_arm32_branch_thumb_4.py, src/testers/arm32/unicorn_test_arm32_data_arm.py, src/testers/arm32/unicorn_test_arm32_data_thumb.py, src/testers/arm32/unicorn_test_arm32_interworking_arm_1.py, src/testers/arm32/unicorn_test_arm32_interworking_arm_2.py, src/testers/arm32/unicorn_test_arm32_interworking_thumb.py, src/testers/arm32/unicorn_test_arm32_it_thumb.py, src/testers/arm32/unicorn_test_arm32_loadstore_arm_1.py, src/testers/arm32/unicorn_test_arm32_loadstore_arm_2.py, src/testers/arm32/unicorn_test_arm32_loadstore_arm_3.py, src/testers/arm32/unicorn_test_arm32_loadstore_arm_4.py, src/testers/arm32/unicorn_test_arm32_loadstore_arm_5.py, src/testers/arm32/unicorn_test_arm32_loadstore_thumb_1.py, src/testers/arm32/unicorn_test_arm32_loadstore_thumb_2.py, src/testers/arm32/unicorn_test_arm32_loadstore_thumb_3.py, src/testers/arm32/unicorn_test_arm32_loadstore_thumb_5.py, src/testers/riscv/unicorn_test_riscv32.py, src/testers/riscv/unicorn_test_riscv64.py, src/testers/x86/unicorn_test_x86.py. Port every entry point, in that shape?

> Yes: a clap front door (`app front-door`) takes every command over first

**D2** (dependency triton): Which crate replaces triton (used by 7 units)?

> Research it against primary sources into rust/research/triton.md before porting what uses it

**D3** (dependency unicorn): Which crate replaces unicorn (used by 4 units)?

> Research it against primary sources into rust/research/unicorn.md before porting what uses it

**D4** (dependency lief): Which crate replaces lief (used by 2 units)?

> Research it against primary sources into rust/research/lief.md before porting what uses it

**D5** (dependency delocate): Which crate replaces delocate (used by 1 unit)?

> Research it against primary sources into rust/research/delocate.md before porting what uses it

**D6** (dependency function): Which crate replaces function (used by 1 unit)?

> Research it against primary sources into rust/research/function.md before porting what uses it

