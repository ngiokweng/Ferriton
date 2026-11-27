# Direct SMT converter verification adapter

This generated PyO3 adapter characterizes the public converters in
`ferriton-solver-core` against a separately built C++ observer using the immutable
Triton/Z3/Bitwuzla native reference. Production callers use the binding-free core.

See [checkpoint](CHECKPOINT.md) for API ownership, finite domain, native pins,
exact differential, gates, benchmarks and reproduction commands.
