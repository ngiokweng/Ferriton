# AST bitvector transformations: source research

Research checkpoint: 2026-11-21. Triton paths below are relative to the sibling
`../Triton` checkout pinned to `0ff0315021c416995e169334b25eb84f818caaeb`.
Ferriton paths are relative to this repository. This is source research for a
bounded migration plan; it supplies no Rust differential or gate result.

## Coupled unit and dependencies

Extend the existing 23-kind graph with seven kinds: BSWAP, BVROL, BVROR, CONCAT,
EXTRACT, SX and ZX. Keep the established NodeHandle/AstContext, expression,
MemoryAccess, parent, duplication and lifetime implementation. These kinds are
not independent numeric helpers: their factories preserve or replace identity,
change graph shape with modes, create INTEGER children and use reference-aware
simplification. A separate AST would lose those contracts.

| Kind / enum ID | Init / hash in `src/libtriton/ast/ast.cpp` | Factory in `ast/astContext.cpp` |
| --- | --- | --- |
| BSWAP / 5 | 430 / 468 | 92 |
| BVROL / 47 | 1058 / 1094 | 377 and 393 |
| BVROR / 53 | 1120 / 1156 | 427 and 443 |
| CONCAT / 151 | 2270 / 2308 | 765; container overload in `includes/triton/astContext.hpp:213` |
| EXTRACT / 173 | 2489 / 2530 | 820 |
| SX / 239 | 3286 / 3323 | 998 |
| ZX / 251 | 3387 / 3423 | 1044 |

Enum IDs are declared in `includes/triton/astEnums.hpp:33`, `:44`, `:45`, `:65`,
`:69`, `:81`, `:83`. Symbolic rotation expands into the already ported BVSMOD,
BVSUB, BVSHL, BVLSHR and BVOR; it introduces no additional node family
(`astContext.cpp:393`, `:443`). Concat/extract simplification requires the
existing reference dereference and native structural equality, plus only this
family (`astContext.cpp:1133`, `:1214`). The established num-bigint/num-traits,
numeric and graph targets are sufficient dependencies; no new registry crate,
solver or LLVM capability is required by these sources.

## Constructors, contexts and factory order

BSWAP and rotation constructors inherit their value operand's context. EXTRACT
inherits its third child's context and creates high/low INTEGER nodes in that
context; SX/ZX likewise create an INTEGER extension child in their operand's
context (`ast.cpp:425`, `:1048`, `:1110`, `:2482`, `:3280`, `:3381`). Binary
CONCAT inherits its first child's context (`ast.cpp:2264`), while the container
constructor explicitly takes the receiving context
(`includes/triton/ast.hpp:606`; `astContext.hpp:220`). The receiving factory's
modes still decide folding/simplification, and folded constants belong to that
receiver. Mixed-context cases must observe both identities and ownership.

The CONCAT container factory returns the single element directly when length
is one, even if the receiver differs. An empty container instead constructs a
node and reaches the native two-child arity error. Binary CONCAT always creates
and initializes a node first. Both factory forms apply CONSTANT_FOLDING before
AST_OPTIMIZATIONS; they then try `simplify_concat`, and only collect the original
new CONCAT when neither path replaces it (`astContext.hpp:213`; `astContext.cpp:765`).
Observe transient parent registrations and cleanup when an initialized CONCAT
is replaced, rather than implementing the optimization before construction.

EXTRACT always returns the operand pointer for `low == 0 && high + 1 == width`,
without consulting modes. It next runs AST_OPTIMIZATIONS, then constructs and
initializes EXTRACT, then folds a nonsymbolized result (`astContext.cpp:820`).
SX/ZX return the operand for zero extension before allocation or validation,
again independent of modes; otherwise they initialize and then optionally fold
(`:998`, `:1044`). BSWAP always initializes and collects BSWAP; its factory has
no CONSTANT_FOLDING branch (`:92`). Preserve this difference.

## Rotation overloads and index capture

The native u32 overload creates an INTEGER count and initializes a rotation;
SYMBOLIZE_INDEX_ROTATION does not affect that overload (`astContext.cpp:377`,
`:427`; `ast.cpp:1048`, `:1110`). The AST-count overload behaves differently:

- With SYMBOLIZE_INDEX_ROTATION disabled, it snapshots `rot->evaluate()` into
  an INTEGER child. Later updates of the original count variable do not reach
  the rotation. The full u512 payload is retained in the INTEGER and its hash
  and printer text, but initialization obtains only its low u32 and then takes
  modulo operand width (`astContext.cpp:412`, `:462`; `ast.cpp:1068`, `:1130`).
- With the mode enabled, it builds
  `or(shl(value, smod(rot, bv(width,width))),
  lshr(value, sub(bv(width,width), smod(rot,bv(width,width)))))` for left rotation;
  right rotation swaps the shifts (`astContext.cpp:401`, `:451`). This is
  **signed** modulo, has two separately invoked modulo factories, and retains
  the symbolic count. Existing folding/optimization modes apply at every nested
  factory, and mixed-width counts can fail in a nested operation. The width
  constant itself masks its payload, notably at width 1.

The rotation node's second child must actually be INTEGER: `getInteger<u32>`
checks its node kind, rather than evaluating arbitrary numeric children
(`includes/triton/ast.hpp:937`). Direct native constructors and later mutations
therefore differ from the AST-count factory's capture path. Record low-u32
boundaries, full INTEGER text, symbolic count updates, mismatched widths and all
eight combinations of rotation/folding/optimization modes.

Rotation initialization masks the final result but does not mask the operand
before performing the two shifts (`ast.cpp:1074`, `:1136`). An unmasked BVOR child
can feed bits above its declared width into the result, including at count zero
through the shift by `width`. Replacing this with a conventional masked-width
rotate would change source behavior. Width-zero operands reach modulo zero and
are outside the proposed positive-width scalar domain.

## Numeric caches and width changes

BSWAP requires width divisible by eight. It initializes with the low byte and
appends bytes at offsets 8 through width-8; bits above declared width are ignored
(`ast.cpp:434`, `:442`, `:447`). Width zero passes the alignment test but the
loop's `index != size` condition does not promptly terminate, so it must not be
used as a scalar characterization input.

CONCAT sums child widths using u32, checks only that the total is at most 512,
and repeatedly shifts/ORs raw child cache values in a fixed u512. It does not
mask each child or mask the result to its declared width (`ast.cpp:2277`,
`:2285`). A raw high bit from BVOR can therefore survive as a high cached CONCAT
bit or overlap a neighboring concatenated field. Normal factory constant
folding remasks through the existing BV constructor and can change the result's
cached high bits. Extra children are all significant for CONCAT evaluation.

EXTRACT obtains high/low by low-u32 conversion of INTEGER children, checks
`low > high`, writes `size = high - low + 1`, computes masked shifted evaluation,
resets level/symbolization, and only then checks size/high against the source
width (`ast.cpp:2499`). Bounds and additions are u32; oversized extraction and
mutation cases must observe the resulting partial caches without treating
intermediate invalid widths as a valid scalar API domain.

SX/ZX obtain a low-u32 extension and write the u32 sum of extension and source
width before checking for size above 512 (`ast.cpp:3295`, `:3396`). Large
extensions can wrap that sum back below 512; they are not automatically rejected
by the native node. Record selected defined positive wrapped results if they
are included in the accepted domain. Do not silently replace wrapping addition
with checked addition or reject those cases through the numeric constant
constructor.

SX tests whether the **entire** raw `value >> (source_width - 1)` is zero, not
whether the one declared sign bit is set. A raw BVOR high bit can therefore
trigger sign extension when the declared sign bit is zero. It ORs the raw value
with the complement of the source mask and then masks to the new width
(`ast.cpp:3304`). ZX masks to the *new* width, not the old width, so raw high
bits newly inside that width survive (`:3403`). Zero-extension identity paths
skip both operations and retain the existing raw cache.

These rules need raw cached BigUint inputs, following the already checked
`BitVector::from_evaluated` boundary where applicable. Helpers that call the
constant constructor or assume every child cache is width-masked are unsuitable.

## Reference-aware concat/extract simplification

`simplify_concat` scans from right to left, dereferences each operand, flattens
nested CONCATs, and requires contiguous extracts from structurally equal
dereferenced targets (`astContext.cpp:1133`). It remembers the rightmost
extract's original source handle for the resulting extraction. Equality here
means equal evaluation, width, hash and level, rather than equal pointers
(`ast.cpp:158`). A duplicate source graph can qualify; differing cached hashes
can prevent optimization. The resulting extraction can itself use an identity
fast path. Cases need nested CONCATs, references to concatenations/extractions,
gaps, overlap, reversed order, structurally equal distinct nodes and unequal
targets (`astContext.cpp:1151`, `:1199`, `:1210`).

`simplify_extract` declines optimization for `high <= low` or high outside width,
so a one-bit extraction is deliberately not simplified by this routine. It
dereferences the candidate and walks into an enclosing CONCAT part, returning
an exact part or translating bounds when the extraction fits entirely inside
one part. It can walk through nested concatenations and SX/ZX low portions,
then combine an extract-of-extract by adding the inner low bound
(`astContext.cpp:1214`, `:1226`, `:1266`, `:1300`). A source REFERENCE may remain
in the returned graph when no transformation applies. Record returned identity,
context, hash, shape and later expression-root updates, in addition to value.

## Initialization, mutation, hashes and copies

Required minimum arities are BSWAP 1, rotation/CONCAT/SX/ZX 2, EXTRACT 3. Most
nodes evaluate only their required prefix; all children register parents, affect
symbolization and maximum depth, and contribute to hash. CONCAT instead uses
every child in width/evaluation as well (`ast.cpp:452`, `:1078`, `:1140`, `:2278`,
`:2514`, `:3307`, `:3407`). Extra children are not rejected by exact-arity checks.

The six ordered kinds multiply positional `hash2n(child_hash,index+1)` factors;
BSWAP multiplies ordinary child hashes. Every hash begins with type times child
count and ends with the existing depth-dependent 512-bit rotation
(`ast.cpp:468`, `:1094`, `:1156`, `:2308`, `:2530`, `:3323`, `:3423`). `hash2n`
repeatedly squares, not ordinary exponentiation by its integer argument; the
rotation masks depth to 511 and ORs 1 when its shift is nonzero
(`ast.cpp:3483`, `:3491`). Include depths 511/512/513 and reordered extra children.

`setChild` commits the edge and parent-count change before reinitializing
ancestors (`ast.cpp:257`). Failure is not transactional. For these new kinds:

- BSWAP alignment, rotation INTEGER-kind checks and EXTRACT `low > high` fail
  before updating the node's ordinary caches.
- Oversized CONCAT has already reset level/symbolization and changed size; its
  evaluation and hash are still old (`ast.cpp:2274`).
- EXTRACT's bounds-outside-source failure leaves its new size/evaluation and
  reset level/symbolization, but does not refresh hash (`:2505`).
- SX/ZX oversize failure leaves the new size while other caches remain old
  (`:3298`, `:3399`). The SX error text names `SxNode::SxNode()`.

Observe state after each caught error and a later recovery, including repeated
`init`, `init(true)`, copy/unroll, expression-root replacement, references, mixed
contexts and parent multiplicities. Native copy dispatch explicitly includes
all seven kinds (`ast.cpp:3532`, `:3543`, `:3544`, `:3564`, `:3568`, `:3588`,
`:3590`) and uses the existing identity-preserving traversal. VARIABLE remains
shared and ordinary `Clone` remains different from graph duplication
(`ast.cpp:3589`, `:3611`). The foundation ownership research continues to apply.

## All three printers

All paths below are under `src/libtriton/ast/representations/`.

| Kind | SMT source | Python source | Pcode source |
| --- | --- | --- | --- |
| BSWAP | `astSmtRepresentation.cpp:103` | `astPythonRepresentation.cpp:103` | `astPcodeRepresentation.cpp:103` |
| BVROL / BVROR | `:180` / `:187` | `:180` / `:187` | `:180` / `:187` |
| CONCAT | `:333` | `:333` | `:333` |
| EXTRACT | `:388` | `:384` | `:390` |
| SX | `:514` | `:514` | `:523` |
| ZX | `:531` | `:537` | `:546` |

SMT uses `(bswap<width> value)`, indexed rotates/extract/extension text and
`(concat ...)`. Python/Pcode use bswap/rol/ror helper calls. Python CONCAT emits
nested shift/OR text while Pcode emits `concat(...)`. Python EXTRACT uses a
cached-width hexadecimal mask, omits the shift when narrowed low is zero, and
never prints high explicitly. Pcode EXTRACT narrows both INTEGER bounds to u32;
SMT renders the full INTEGER children. Thus mutated INTEGER values above u32
can produce text deliberately different from narrowed evaluation. SX in Python
and Pcode checks narrowed extension zero before deciding whether to emit the
helper, while SMT always emits the stored extension node. ZX Python/Pcode
render only their operand. These are exact text contracts, including masks and
formatting, rather than an executable-language equivalence claim.

Printing with insufficient children is not uniformly safe: SMT/Pcode CONCAT
explicitly throw at fewer than two children (`astSmtRepresentation.cpp:338`,
`astPcodeRepresentation.cpp:338`), while Python CONCAT indexes using `size-1`
and can underflow when empty. Keep the existing malformed-printer exclusion
and observe arity errors/caches separately. Printing valid-arity nodes whose
INTEGER slots were replaced with the wrong kind can throw in Python/Pcode;
those errors should be caught as printer observations, not hidden by a blanket
guard if that state is inside the characterized mutation contract.

## Native error inventory and evidence to collect

Selected init errors occur at `ast.cpp:432`, `:435`, `:438`, `:1063`, `:1066`,
`:1125`, `:1128`, `:2272`, `:2283`, `:2292`, `:2494`, `:2497`, `:2503`, `:2512`,
`:3290`, `:3293`, `:3300`, `:3391`, `:3394`, `:3401`. Wrong INTEGER-kind paths
share the error at `includes/triton/ast.hpp:941`. Factory allocation failures
are separate source branches at their table locations; the container allocator
uses `Node builders - Not enough memory` (`astContext.hpp:222`). An error
inventory should explicitly mark allocation and array branches excluded and
observe every other selected error, together with post-error state.

Useful unchanged original tests are `test_ast_eval.py:226` (BSWAP), `:621` and
`:660` (rotations), and transformation methods in
`src/testers/unittests/test_ast_simplification.py:536` through `:680`. The two
eval rotation methods create their nodes before toggling the mode (`:655`,
`:695`), so executing them alone does not cover construction with symbolic
index mode enabled. Add explicit pre-construction mode cases. Native printer
examples are in `test_ast_representation.py:169`, `:175`, `:188`, `:192`, `:204`.
Solver assertions from unchanged tests are unavailable on the retained
solver-disabled oracle and must not be presented as new solver validation.

Recommended corpus areas are every valid output/input width, all 64 aligned
BSWAP widths and all misalignments, integer/u32 rotation overloads, symbolic
rotation updates and eight mode combinations, extension wrap/error boundaries,
binary/vector/list concat overloads with zero/one/many elements, extraction
boundaries and all simplification paths, raw BVOR composition, full printers,
mutations/error recovery, weak-parent counts, expression/reference propagation,
mixed contexts and duplication at hash-depth boundaries. Run the original twice
per input with exact agreement; no normalization, known differences or float
tolerance is proposed.

## Proposed bounded domain and deferred behavior

Retain finite acyclic graphs with sharing, mixed contexts, normal allocation,
valid UTF-8 text and positive scalar operand widths 1..512 on the current
Windows native build. BSWAP requires byte alignment; successful CONCAT and
ordinary EXTRACT/extension outputs remain positive and at most 512. INTEGER
payloads can be full u512 where the native API permits them; they are metadata
children and not width-zero scalar operands. Handle explicit native errors
without creating a new arbitrary invalid-width numeric API.

Selected u32-wrapping extension/bound cases require a concrete accepted
subdomain in the plan: reproduce native defined positive results and post-error
snapshots, and exclude generated width-zero scalar execution/hanging states.
Arrays and their selected error branches, allocation failure, null-pointer
undefined behavior, arbitrary cycles, raw address-dependent parent ordering,
multiple simultaneously failing ancestor branches, and malformed-arity printer
calls retain explicit exclusions. Comparison/logical/ITE, strings/let/quantifiers,
arrays, instruction effects, engines, ARM execution, solver/LLVM services and
additional platform builds are later checkpoints. None is needed to replace
these seven transformation kinds with a concrete-only approximation.
