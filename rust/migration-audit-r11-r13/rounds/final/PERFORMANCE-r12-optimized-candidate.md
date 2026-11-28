# R12 release caller measurements

The original JSON/Python bridges are included. Every complete corpus is replayed against its retained expected results on both sides before timing. The separate direct Rust SDK measurement excludes this bridge and is not substituted for these rows.

| Workload | Cases | Native ms/case | Rust ms/case | Native/Rust |
| --- | ---: | ---: | ---: | ---: |
| solver / full-corpus | 6026 | 3.034380 | 2.270118 | 1.337x |
| solver / z3-simplify-historical | 9 | 4.073222 | 0.033230 | 122.578x |
| synthesis / full-corpus | 1068 | 3.914640 | 3.668246 | 1.067x |
| libc / full-corpus | 958 | 1.631446 | 1.236242 | 1.320x |
| libc-execution / full-corpus | 592 | 8.459949 | 8.125408 | 1.041x |
| ast-foundation / full-corpus | 879 | 0.151616 | 0.095530 | 1.587x |
| ast-bitvector / full-corpus | 3227 | 0.484787 | 0.326784 | 1.484x |
| ast-transform / full-corpus | 2081 | 0.476373 | 0.313847 | 1.518x |
| ast-predicate / full-corpus | 1554 | 1.702118 | 1.278196 | 1.332x |
| ast-statement / full-corpus | 994 | 3.230620 | 2.605999 | 1.240x |
| ast-lowlevel / full-corpus | 426 | 0.060959 | 0.044781 | 1.361x |

Recorded adapter cases: 17,805; native/Rust exact replays: 35,610.

Verdict: all measured workloads are faster.
