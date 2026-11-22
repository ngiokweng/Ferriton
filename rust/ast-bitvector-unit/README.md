# Scalar bitvector AST extension

The adapter ports `ast_bitvector.py` through a verification-only PyO3 facade.
It imports the same production graph source as the binding-free
`ferriton-ast-foundation-core`; it does not create a second graph model. The
shared AST supports the original six foundation kinds plus these 17 operators:
subtraction, multiplication, negation, unsigned/signed division and remainder,
signed modulo, AND/OR/NOT/NAND/NOR/XNOR, and left/logical-right/arithmetic-right
shifts.

The implementation preserves Triton's mixed-width, unmasked BVOR cache behavior
and its distinction between full-width factory shift-count checks and u32 node
evaluation. Evaluating a child uses `BitVector::from_evaluated`, which preserves
cached high bits while validating the positive-width u512 domain.

The recorded adapter corpus matches exactly: 3,227/3,227. Its gate passes all
12 checks. Run the four-mode corpus replay with:

```powershell
python rust/ast-bitvector-unit/check_shadow.py
```

The [integration checkpoint](../ast-bitvector-integration/README.md) records
the foundation/numeric gates, pure Rust consumer, deep small-stack checks,
workspace validation and bridge benchmark. The adapter benchmark is slower
than the Python baseline because its JSON/PyO3 crossing dominates; it is not a
typed-core performance measurement.
