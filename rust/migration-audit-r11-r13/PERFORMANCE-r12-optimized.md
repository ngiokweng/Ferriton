# R12 release caller measurements

The original JSON/Python bridges are included. Every complete corpus is replayed against its retained expected results on both sides before timing. The separate direct Rust SDK measurement excludes this bridge and is not substituted for these rows.

| Workload | Cases | Native ms/case | Rust ms/case | Native/Rust |
| --- | ---: | ---: | ---: | ---: |
| solver / full-corpus | 6026 | 3.016776 | 2.205826 | 1.368x |
| solver / z3-simplify-historical | 9 | 3.861381 | 0.032581 | 118.515x |
| synthesis / full-corpus | 1068 | 3.862156 | 3.587239 | 1.077x |
| libc / full-corpus | 958 | 1.653002 | 1.237538 | 1.336x |
| libc-execution / full-corpus | 592 | 8.316996 | 13.144214 | 0.633x |
| ast-foundation / full-corpus | 879 | 0.149506 | 0.092051 | 1.624x |
| ast-bitvector / full-corpus | 3227 | 0.471252 | 0.323815 | 1.455x |
| ast-transform / full-corpus | 2081 | 0.452716 | 0.296168 | 1.529x |
| ast-predicate / full-corpus | 1554 | 1.635931 | 1.244803 | 1.314x |
| ast-statement / full-corpus | 994 | 3.188692 | 2.553704 | 1.249x |
| ast-lowlevel / full-corpus | 426 | 0.059840 | 0.044704 | 1.339x |

Recorded adapter cases: 17,805; native/Rust exact replays: 35,610.

Verdict: slower workloads remain; no user acceptance is assumed.
