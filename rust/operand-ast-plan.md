# Decorated ARM register and immediate ASTs

ADR-056 proposes one extension of the existing binding-free symbolic registry
and ARM Context. It builds ASTs from the shift, extension and vector metadata
already carried by the shared Register and Immediate types. Native planning
is complete; production implementation remains at ADR-055.

The reference is Triton commit `0ff0315021c416995e169334b25eb84f818caaeb`,
not the newer sibling checkout. The [source inventory](operand-ast-planning/source-inventory.json),
[semantic research](research/operand-ast-contracts.md) and
[measured validation](operand-ast-planning/validation.json) describe this boundary.

## Native behavior

| Operation | Contract |
| --- | --- |
| Register source | Perform the concrete callback/read first, then look up the current symbolic owner and construct its alias projection or a constant. |
| Decoration precedence | Apply the first applicable category: extension, shift, vector index. These categories do not compose. |
| Immediate source | Construct its fixed-width constant and apply only shift metadata. Extension, vector and subtraction fields have no effect. |
| ASR/LSL/LSR | Use the existing AST factories, with the immediate count converted to a source-width bitvector. Large counts are legal helper inputs. |
| Register counts | Look up the named register, perform its own AST read, extract its low eight bits, and zero-extend to that register's width. Preserve source/count width errors. |
| RRX | Read ARM32 carry after constructing the source. Rotate the concatenated source/carry by one and extract the original width. AArch64 retains its invalid-register error. RRX_REG always reports its native explicit error. |
| ROR | With SYMBOLIZE_INDEX_ROTATION off, freeze the evaluated count in the retained graph. With it on, use the existing symbolic rotation expansion so later count changes propagate. |
| Extension | Extract the low 8/16/32/64 bits, extend by the stored amount, then shift using the resulting width. An unset extension amount remains zero. Do not infer a fresh destination width. |
| Vector index | Use the existing native VAS size table, including its total-arrangement sizes and 1Q=8 bytes. Only index -1 or size zero bypass extraction. Preserve unsigned index arithmetic and exact extraction errors. |
| Callbacks | Build the source before the count/carry callback. Later physical source writes do not change a built constant; retained symbolic references still observe variable updates. Failed read callbacks leave register-read suppression set. |
| LEA consumers | Use the same decorated register path for base and index. Retain ADR-055 force behavior, read order and atomic publication of the operand's new LEA/address. |

Six decoder fixtures run with both zero and nonzero sources. Their metadata
is the observed helper contract: ARM32 register ROR/RRX instructions may
decode into separate undecorated operands, and the AArch64 lane fixture has
VAS size zero, so the helper returns its whole vector. These observations
do not describe instruction execution. Shifted ADD and extended ADD witnesses
do exercise attached shift/extension metadata with nonzero sources.

## Proposed single implementation unit

1. Factor the current `register_ast_from_value` source projection from
   decoration, retaining the explicit already-read boundary for callback
   reentry. Add shared register/immediate decoration builders to the existing
   AST/registry implementation. Reuse existing AST factories and modes;
   introduce no parallel graph, registry, production crate or dependency.
2. Route `SymbolicRegistry::register_ast` through those builders. Resolve
   extra register IDs through `RegisterSource::get_register`, and construct
   their ASTs through the same register-state boundary. An extra-read closure
   must finish each source projection before the next read. Preserve existing
   public signatures where possible; expose explicit reader variants when
   callback access is required instead of adding pointers to the registry.
3. Add typed Context register/immediate AST entry points and corresponding
   scoped callback-view methods. Context dispatches each concrete read before
   borrowing the registry for owner lookup, releases that borrow, and only
   then performs any extra read. Reuse the existing callback lists and sticky
   suppression. A missing architecture preserves Context's native engine error.
4. Make Context LEA construction use the same complete register AST path.
   Keep the current undecorated inputs and force semantics identical. Decorated
   base/index width mismatches leave the previous operand node and address
   intact. Segment addition remains a separate unit.
5. After approval, copy the adapter to `rust/reference/operand_ast.py`, adjusting
   only its relative observer path. Bridge it once as `operand-ast-unit` and
   record [all 4,917 frozen inputs](operand-ast-planning/combined-inputs.jsonl)
   before production edits. Port only generated `src/port.rs`; production
   behavior belongs in the existing binding-free cores. Preserve the old
   recordings and generated wrappers.
6. Add typed tests using both real ARM CPUs for decoration precedence,
   signed extension, count/carry reads, modes, alias widths, symbolic retention,
   callback ownership changes/errors and LEA publication. Run build, exact
   diff, benchmark, all four shadow modes and gate. Rebuild and replay the
   thirty retained adapters and run locked workspace checks. Report benchmark
   numbers as bridge/JSON/fixture measurements, not instruction-execution speed.

The analyzer lists `operand_ast.py` as the first and only wave-zero unit,
with one bridgeable export and PyO3 transport. There are no kept or blocked
units and no external dependencies in this slice. The high tuple-lookup and
key-set risks are resolved in the research. The observer has a native fixture
behind its Python facade; include both native `.cpp` sources in gate size
accounting, using the previously audited scoped tool path without disabling
any gate check.

The following wave remains separate: segment address addition, instruction
read-effect overloads, instruction execution/IR, other symbolic-operation
callbacks and simplification. Callback list/lifecycle mutation during
dispatch, manual helper calls with invalid enum casts, and consuming metadata
after catching a failed property setter also remain outside this unit's
bounded domain. Existing ARM property setter regression evidence is retained.
Solver and LLVM capability decisions remain open for the overall port.

## Evidence and reproduction

The initial 4,618 valid scenarios run ten times identically, with 6,629
independently computed semantic rows and 13,122 exact printer rows per pass.
Four alternate valid JSON forms and 124 malformed requests are also frozen.
The separate supplement adds 126 valid witnesses, 45 malformed requests,
304 independently computed rows and 534 printer rows per pass. Its 96 mode
witnesses cover every combination of the three relevant mode flags for a
rotation, signed extension and vector extraction, with concrete and symbolic
sources. Every supplemental request also runs ten times identically.

The complete input set has 4,917 cases: 4,744 native scenarios, four transport
variations and 169 malformed requests. Semantic expectations come from the
independent Python integer/state model, not the frozen native outputs.
Exact three-printer output is frozen alongside those checked values and
errors; the Python model does not independently implement the printers.
The supplement uses a second native library so the original observer and
its frozen outputs retain their exact fingerprints.

All thirty retained adapters freshly match all 34,048 existing cases in
native and Rust replay. The measured port map has no unported adapter or
changed upstream reference. This measures the characterization adapters,
not completion of Triton's public API. No new bridge, diff, benchmark or
gate result is claimed at this planning checkpoint.

The verifier preserves 2,177 preexisting files, three exact documentation
before-images and all 39 source-lock entries. It does not change production
Rust, Cargo manifests, old recordings or the sibling Triton checkout.
The workspace passes fmt, locked offline check, Clippy with warnings denied,
604 tests, debug-module builds and release compilation.

Use the isolated Python 3.14.6 runtime and pinned native build from the
[retained rebuild instructions](context-lea-plan.md#evidence-and-reproduction).
From the repository root:

```powershell
$operandPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$operandPythonRoot;$env:PATH"
python rust/operand-ast-planning/build.py
python rust/operand-ast-planning/verify.py
```

The verifier accepts `native`, `supplemental`, `workspace`, `retained` and
`report` separately. Run workspace compilation before retained DLL replay;
Windows locks a loaded DLL against relinking. The frozen historical replay
helper runs with this checkpoint's preservation boundary and the previously
verified source rebuild. Only obsolete binary pins are rebound in memory;
all original source checks and expected outputs still execute. The
[relocations](operand-ast-planning/manifest-relocations.json) preserve each
recording's LF/CRLF distinction in isolated copies. Rebuilding an observer
can change its binary fingerprint even with the same source; investigate
that difference and preserve the original inventory rather than replacing
recorded evidence.

Review and approve this concrete unit before bridge generation or production
implementation, following the rust-anything unit checkpoint.
