# R12 release caller measurements

The original JSON/Python bridges are included. Every complete corpus is replayed against its retained expected results on both sides before timing. The separate direct Rust SDK measurement excludes this bridge and is not substituted for these rows.

| Workload | Cases | Native ms/case | Rust ms/case | Native/Rust |
| --- | ---: | ---: | ---: | ---: |
| solver / full-corpus | 6026 | 3.430870 | 2.217592 | 1.547x |
| solver / z3-simplify-historical | 9 | 4.088470 | 0.034942 | 117.007x |
| synthesis / full-corpus | 1068 | 3.816510 | 3.633365 | 1.050x |
| libc / full-corpus | 958 | 1.621303 | 1.395461 | 1.162x |
| libc-execution / full-corpus | 592 | 8.408070 | 14.231448 | 0.591x |
| ast-foundation / full-corpus | 879 | 0.149165 | 0.101544 | 1.469x |
| ast-bitvector / full-corpus | 3227 | 0.480363 | 0.352488 | 1.363x |
| ast-transform / full-corpus | 2081 | 0.466360 | 0.336669 | 1.385x |
| ast-predicate / full-corpus | 1554 | 1.674078 | 1.350108 | 1.240x |
| ast-statement / full-corpus | 994 | 3.155288 | 2.546072 | 1.239x |
| ast-lowlevel / full-corpus | 426 | 0.060814 | 0.089804 | 0.677x |

Recorded adapter cases: 17,805; native/Rust exact replays: 35,610.

Verdict: slower workloads remain; no user acceptance is assumed.
