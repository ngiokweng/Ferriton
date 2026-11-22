# AST statements, quantifiers and string metadata: source research

Research checkpoint: 2026-11-21. All Triton paths below are relative to the
clean sibling `../Triton` checkout pinned to
`0ff0315021c416995e169334b25eb84f818caaeb`. This is primary-source research
for native planning, not a Rust implementation or a gate/diff/benchmark claim.
The existing ownership and reference contracts continue from
[ast-graph-ownership.md](ast-graph-ownership.md) and
[ast-shared-contracts.md](ast-shared-contracts.md).

## One coherent six-kind unit

The remaining non-array kinds form a bounded graph/representation extension:
ASSERT, COMPOUND, DECLARE, FORALL, LET and STRING. LET creates a STRING child;
FORALL requires VARIABLE binders and an already supported logical body;
ASSERT wraps an already supported logical node; DECLARE accepts a VARIABLE
without needing arrays. All six reuse existing graph, context, modes, numeric
and variable types. Their factories and initialization have no solver, LLVM,
callback or execution-engine calls (locations below). No new registry crate
or missing third-party replacement is required; faithfully extend the shared
model rather than replacing observable graph behavior with another AST library.

| Kind / enum ID | Initialization / hash in `src/libtriton/ast/ast.cpp` | Factory / constructor |
| --- | --- | --- |
| ASSERT / 3 | 380 / 409 | `ast/astContext.cpp:83`; `ast.cpp:375` |
| COMPOUND / 149 | 2222 / 2248 | `includes/triton/astContext.hpp:201`; `ast.hpp:590` |
| DECLARE / 157 | 2329 / 2358 | `astContext.cpp:793`; `ast.cpp:2324` |
| FORALL / 179 | 2546 / 2581 | `astContext.hpp:255`; `ast.hpp:667` |
| LET / 199 | 2820 / 2849 | `astContext.cpp:900`; `ast.cpp:2813` |
| STRING / 233 | 3244 / 3265 | `astContext.cpp:989`; `ast.cpp:3239` |

IDs are declared at `includes/triton/astEnums.hpp:32`, `:64`, `:66`, `:70`,
`:75` and `:80`. COMPOUND and FORALL have native vector/list instantiations
(`ast/astContext.cpp:761`, `:847`; `ast/ast.cpp:3445`, `:3449`). There is no
binary COMPOUND/FORALL overload to invent and no singleton identity shortcut.

FORALL/LET/STRING also have solver-conversion branches, but those are downstream
capabilities. Z3 FORALL constructs an actual quantifier
(`ast/z3/tritonToZ3.cpp:208`); Z3 LET registers its binding in the converter's
symbol table and STRING resolves there, possibly throwing an undefined-symbol
error (`:255`, `:295`). Bitwuzla likewise has separate conversion branches
(`ast/bitwuzla/tritonToBitwuzla.cpp:219`, `:234`, `:260`). Native node evaluation
does not call those converters. This unit must not claim solver evaluation,
alias substitution, solver equivalence or solver-enabled oracle coverage.

## Node categories and evaluated caches

Only FORALL is logical among these six kinds. ASSERT remains nonlogical despite
requiring a logical first child; LET remains nonlogical even when its body is
logical. COMPOUND, DECLARE and STRING are also nonlogical. Width one alone does
not make a node logical (`ast/ast.cpp:91`). This affects existing IFF/LNOT/
LAND/LOR/LXOR/ITE validation and expression-root update suppression
(`ast.cpp:145`, `:152`). Test wrappers inside these existing operators rather
than inheriting child logical status by default.

ASSERT requires at least one child, then checks only the first child's logical
status before ordinary cache writes. It copies that child's width and masks
its evaluation to that width. It registers **all** children and accumulates
their symbolization and maximum depth, but additional children are not checked
for logical status and do not affect evaluation (`ast.cpp:380`). An ASSERT
cannot itself be the valid logical first child of another ASSERT.

COMPOUND requires at least one child, resets evaluation and width to zero,
and accumulates symbolization/depth and parent registration from every child
without validating their kinds (`ast.cpp:2222`). A singleton creates a new
COMPOUND, with zero-width metadata, instead of returning its child. Its zero
width is a normal supported metadata state, unlike the excluded width-zero
scalar execution domain.

DECLARE requires at least one child and the first child's actual kind must be
VARIABLE_NODE or ARRAY_NODE. An expression reference to a variable is rejected;
there is no dereference before this check. In this non-array unit, successful
DECLARE copies the actual variable's width/evaluation, remains nonlogical and
accumulates symbolization/depth/parents from every child; extra children have
no sort restriction (`ast.cpp:2329`). Array declaration is an explicit later
capability, not a prerequisite for variable declarations.

FORALL checks minimum two children, then every child except the final child
must have actual VARIABLE_NODE kind, then the final child must be logical.
Empty binders therefore fail minimum arity even with a logical body; variable
references and DECLARE wrappers are not accepted binders. It writes width one
and **evaluation zero regardless of body truth**, then registers all children
and accumulates symbolization/depth (`ast.cpp:2546`). Duplicate variable binders
are not rejected. Bound variables remain symbolized inputs and retain ordinary
concrete-value update relations; initialization does not enumerate their value
domain. Appending an extra child changes which child counts as the body, so the
former body becomes another checked binder rather than an ignored suffix.

LET requires at least three children, then requires child zero to have actual
STRING_NODE kind. It copies child two's width and **raw** evaluation without
masking, with no required relation between alias, binding expression and body.
It registers and accumulates symbolization/depth from every child, including
the binding and any extra children (`ast.cpp:2820`). The constructor inserts a
new context-owned STRING alias, then expression and body (`:2813`). There is no
native node-level name resolution, shadowing environment or alias substitution.
A STRING used as body retains zero width/evaluation even when its text matches
the alias. A logical body does not make LET logical (`:91`).

STRING stores its `std::string` payload, resets evaluation/width to zero,
depth to one and symbolization to false, and computes its string hash
(`ast.cpp:3239`, `:3244`, `:3260`). Its init does **not** iterate or register
children. If ordinary `addChild` attaches children, their widths, evaluations,
depths, hashes and symbolization do not feed STRING caches. Generic traversal
still sees those slots (`ast.cpp:252`, `:3667`, `:3739`). A child installed via
`setChild` is separately registered by that mutation operation; do not conflate
that with STRING init registration (`:257`).

## Context, modes, identity and ownership

All six factories always allocate, initialize and collect; none consults
CONSTANT_FOLDING, AST_OPTIMIZATIONS or SYMBOLIZE_INDEX_ROTATION (factory table).
Thus successful construction retains its kind in every mode combination, and
equal-looking STRINGs/LETs are separate objects. Ordinary graph collection only
retains depth anchors at nonzero multiples of 10,000
(`ast/astContext.cpp:46`). Existing mode-sensitive descendants may still differ
when built first, so compare the six factories over already fixed operands.

ASSERT and DECLARE inherit their first operand's context (`ast.cpp:375`,
`:2324`); FORALL inherits the **body** context (`includes/triton/ast.hpp:667`);
LET inherits the **binding expression** context and creates its alias STRING
through that context (`ast.cpp:2813`); COMPOUND and explicit STRING inherit the
receiving AstContext (`ast.hpp:590`; `astContext.cpp:989`). Mixed contexts are
accepted without a same-context check. Receiver modes and retention context
must not override these constructor contexts. A LET's alias child can be
retrieved, shared and mutated as an actual graph handle.

Parents use weak counted relations. All ordinary successful init loops in
ASSERT/COMPOUND/DECLARE/FORALL/LET call setParent for every slot, so repeated
init increments counts; repeated child handles retain slot multiplicity even
though getParents returns one live handle per parent (`ast.cpp:212`, `:233`,
and each init above). STRING has the distinct no-loop behavior. Destruction
erases its parent entries from every nonnull ordinary child (`ast.cpp:44`).
Do not introduce a second ownership model for statement nodes.

## Hashes, mutation errors and copies

ASSERT multiplies unpositioned hashes of all children; COMPOUND/DECLARE/FORALL/
LET multiply `hash2n(child_hash,index+1)` factors. Each begins with its enum ID
times child count when nonzero, then applies depth rotation (hash table above).
`hash2n` repeatedly squares modulo 2^512; rotation masks by 511, retaining the
existing OR-one rule on a nonzero shift (`ast.cpp:3483`, `:3491`). Extra children
affect these hashes even if fixed-prefix printers/evaluators ignore them.

STRING hashes **bytes of std::string**, not Unicode scalar values or UTF-16:
for index starting at one, it rotates `char XOR hash XOR hash2n(hash,index)` by
that same `char`, then finally rotates by depth one (`ast.cpp:3265`). Plain
`char` signedness is target-dependent. For signed negative chars, integral-to-
u512 conversion preserves their modulo-2^512 representation
(`includes/triton/uintwide_t.h:1384`, `:4325`); the rotation receives the char
converted to u32 before its low-nine-bit mask. Explicitly characterize UTF-8
high bytes on the supported Windows oracle; neither Rust `chars()` nor an
unexamined unsigned-byte hash is equivalent. Other-target agreement requires
a separate platform decision/evidence.

All selected init validation precedes ordinary cache updates. Failed direct
init therefore leaves the old caches untouched; failed `setChild` nevertheless
commits slot and parent changes first (`ast.cpp:257`). Preserve stale caches,
new child edges, copied partial state and subsequent recovery. With
`init(true)`, each successful init writes ordinary caches, initializes parents,
then hashes itself; an ancestor throw can leave the child's new width/value/
depth/symbolization with an old hash (init locations in the table; shared
`initParents` at `ast.cpp:181`). Pointer-dependent sibling progress remains
excluded under the existing contract; isolate failing chains.

All six have shallow-copy dispatch entries (`ast.cpp:3531`, `:3563`, `:3565`,
`:3569`, `:3574`, `:3587`). Generic duplication/unroll copies caches and string
payloads and then rewires ordinary child slots with parent registration, without
reinitializing caches (`:3523`, `:3611`). VARIABLE nodes remain shared (`:3589`).
This also means duplicated STRING extra children can acquire parent links that
normal STRING init does not create. Retain existing reference snapshot behavior
and root replacement rules; no functional-expression rewrite is implied.

The original Python `AstContext.duplicate()` explicitly calls
`newInstance(node, true)` (`bindings/python/objects/pyAstContext.cpp:1180`,
`:1185`), so that public Python operation is an unrolling copy. The native
observation seam's `duplicate` operation uses the C++ default normal copy,
whereas its `unroll` operation uses true (`ast/ast.cpp:3633`). Capture the
unchanged Python duplication test as `unroll`; conflating these operations
loses reference type/depth behavior even when hashes happen to agree.

## Exact representations and safe invalid-state observations

All paths in this table are under `src/libtriton/ast/representations/`.

| Kind | SMT printer | Python printer | Pcode printer |
| --- | --- | --- | --- |
| ASSERT | `astSmtRepresentation.cpp:96` | `astPythonRepresentation.cpp:96` | `astPcodeRepresentation.cpp:96` |
| COMPOUND | `:320` | `:320` | `:320` |
| DECLARE | `:350` | `:348` | `:354` |
| FORALL | `:395` | `:397` | `:401` |
| LET | `:446` | `:448` | `:452` |
| STRING | `:507` | `:507` | `:516` |

ASSERT prints `(assert P)` in SMT and `assert(P)` in Python/Pcode, using only
child zero. COMPOUND prints all children in order, separated by newline with
no trailing separator. LET prints `(let ((alias expression)) body)` in SMT;
Python/Pcode print **only the body**, without any binding text/substitution.
STRING emits its entire raw payload with no quotes, escaping or normalization
(printer table). Whitespace/newline, parentheses, quotes, backslashes, Unicode
and empty strings are observable content rather than valid-identifier checks.

Variable DECLARE prints `(declare-fun NAME () (_ BitVec WIDTH))`,
`NAME = int(input())` or `NAME = input()` respectively. FORALL prints
`(forall ((NAME (_ BitVec WIDTH)) ...) BODY)` in SMT and
`forall([NAME, ...], BODY)` in Python/Pcode. Both query current symbolic-variable
metadata, using the alias when nonempty and the internal name otherwise;
alias changes can alter text without changing node hashes/caches (printer table).

DECLARE printers validate its current first child kind and can safely observe
invalid-sort mutation states. SMT throws
`AstSmtRepresentation::print(DeclareNode): Invalid sort.`
(`astSmtRepresentation.cpp:367`); Python intentionally uses that **same SMT
name** in its error (`astPythonRepresentation.cpp:362`); Pcode throws
`AstPcodeRepresentation::print(DeclareNode): Invalid sort.`
(`astPcodeRepresentation.cpp:368`). Preserve those exact messages.

FORALL printers instead reinterpret every binder as VariableNode without a
type check (printer table). Printing an invalid binder after failed mutation
is undefined behavior and must be guarded, including when nested beneath a
different rendered node. A valid-binder but nonlogical-body error can safely be
rendered. Insufficient-arity printing is excluded for fixed-slot printers;
COMPOUND's empty size-minus-one loop is also unsafe. A normal empty STRING
can safely stream to an empty result, but `AbstractNode::str()` returns nullptr
for an empty stream (`ast.cpp:285`), so use stream-based oracle rendering.

Core `std::string` plus stream insertion is length-aware and can contain NUL.
The Python STRING/LET entry points instead pass `PyStr_AsString` directly to
implicit std::string construction (`bindings/python/objects/pyAstContext.cpp:1428`,
`:1603`), and Py3 maps it to `PyUnicode_AsUTF8`
(`includes/triton/py3c_compat.h:36`): embedded NUL truncates at those Python
entry points. Python `getString()`/`str(node)` also use C-string output
(`bindings/python/objects/pyAstNode.cpp:279`, `:437`). Keep the core payload
contract distinct from those transport observations; the native planning seam
must state whether it preserves input lengths or intentionally captures that
Python truncation. Existing valid-UTF-8 domain excludes arbitrary invalid byte
payloads. No silent normalization of NUL or Unicode is justified.

## Error inventory and proposed fixtures

The selected six init functions have ten explicit reachable validation throws
in the non-array domain; STRING has none. Allocation failure is excluded under
the established ordinary-allocation domain (factories/table; collection
allocation at `includes/triton/astContext.hpp:204`, `:258`).

| Kind | Native init error sites in `ast/ast.cpp` |
| --- | --- |
| ASSERT | `:382` minimum one child; `:385` logical first child |
| COMPOUND | `:2224` minimum one child |
| DECLARE | `:2331` minimum one child; `:2334` variable-or-array actual kind |
| FORALL | `:2550` minimum two children; `:2554` all binders variables; `:2558` logical body |
| LET | `:2822` minimum three children; `:2825` STRING alias actual kind |

Characterize all ten errors, all three printer throw sites and shared child
errors before implementation. Include precedence with several invalid slots,
post-error caches/parents, repeated init, recovery, snapshots/copies/unroll,
extra children and new-kind search. Use valid metadata widths zero, variable/
body scalar widths 1..512, nested FORALL and logical type transitions, actual
variable versus reference binders, repeated binders, distinct variable aliases,
binding/body mixed contexts, non-folding mode combinations and depths
511/512/513. Compose LET raw high-cache bodies through existing BVOR cases and
logical-body LET/ASSERT through existing checks; do not normalize raw values.

Mine the original representation fixture rows for all six kinds
(`src/testers/unittests/test_ast_representation.py:168`, `:187`, `:189`, `:198`,
`:203`, `:206`) and its unchanged representation methods (`:209`, `:215`).
The full fixture currently uses already ported kinds plus these six, so a
complete unchanged-method capture is preferable if the adapter can preserve
its setup. The duplication fixture includes LET/STRING and its unchanged
hash-check method (`test_ast_duplication.py:70`, `:75`, `:80`). Solver conversion
`test_ast_conversion.py:338` is excluded from unchanged-method coverage on the
solver-free oracle. The Python lifting helper that returns True for forall
(`test_ast_representation.py:114`) is generated representation support, not
evidence that native FORALL evaluates true.

The proposed unit retains finite acyclic sharing, ordinary allocation, current
Windows behavior, existing positive-width scalar operands and valid UTF-8.
COMPOUND/STRING and LET bodies may carry their defined zero-width metadata;
this does not authorize general zero-width scalar arithmetic, BSWAP or rotation.
Arrays/declaration branches, solver/LLVM, caller-created cycles, raw pointer/
null UB, invalid FORALL binder printing, malformed arity printing and native
address-dependent error progress remain excluded/deferred. Extend the single
shared source and binding-free target only after the concrete native plan is
approved; require retained/new exact diffs, gates, typed/deep consumer, shadows,
benchmark and preservation checks at the implementation checkpoint.
