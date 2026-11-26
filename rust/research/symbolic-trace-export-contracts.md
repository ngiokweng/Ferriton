# Symbolic trace export contracts

Primary source: pinned Triton revision
`0ff0315021c416995e169334b25eb84f818caaeb` under
`rust/oracle-native/triton-pinned`. This research covers source contracts;
it does not claim a new native recording or Rust implementation.

## Capability boundary

Python and SMT export are complete symbolic-expression slices, rather than
individual AST pretty-printer calls. They have no solver dependency: their
classes depend on AST and SymbolicEngine, and LiftingEngine includes both
unconditionally. Only LLVM inheritance is feature-gated
([liftingEngine.hpp](../oracle-native/triton-pinned/src/libtriton/includes/triton/liftingEngine.hpp:50)).
Context wrappers check for a lifting engine before forwarding arguments
([context.cpp](../oracle-native/triton-pinned/src/libtriton/context/context.cpp:1389));
without architecture the exact error is
`Context::checkLifting(): Lifting engine is undefined, you should define an architecture first.`
([context.cpp](../oracle-native/triton-pinned/src/libtriton/context/context.cpp:222)).

Graphviz DOT has a different compatibility problem, described below. LLVM,
solver execution, synthesis, and changes to the original runtime are outside
this source-derived capability.

## Shared slice and state rules

Both exporters save the owner's AST representation, switch it to the target
representation, slice the expression, generate text, then restore the saved
representation. Restoration is an ordinary final statement, not an exception
guard. A slice/declaration/printer/assertion failure therefore leaves the
owner in the target representation
([liftingToPython.cpp](../oracle-native/triton-pinned/src/libtriton/engines/lifters/liftingToPython.cpp:66),
[liftingToSMT.cpp](../oracle-native/triton-pinned/src/libtriton/engines/lifters/liftingToSMT.cpp:115)).
An implementation that always restores mode on error changes behavior.

The slice includes the requested expression and every reference expression
found by unrolling child extraction. A null expression fails with
`SymbolicEngine::sliceExpressions(): expr cannot be null.`
([symbolicEngine.cpp](../oracle-native/triton-pinned/src/libtriton/engines/symbolic/symbolicEngine.cpp:487)).
Exporters sort expression IDs numerically before printing, so unordered-map
iteration does not reach Python/SMT SSA line order
([liftingToPython.cpp](../oracle-native/triton-pinned/src/libtriton/engines/lifters/liftingToPython.cpp:102),
[liftingToSMT.cpp](../oracle-native/triton-pinned/src/libtriton/engines/lifters/liftingToSMT.cpp:145)).

Used symbolic variables come from AST search, which follows reference roots,
visits a graph node once, and reverses its stack-discovery order. Exporters
put them in an ID-keyed ordered map, so declarations use ascending variable
IDs, deduplicate by ID, and retain the last encountered variable for an ID
([ast.cpp](../oracle-native/triton-pinned/src/libtriton/ast/ast.cpp:3717),
[liftingToPython.cpp](../oracle-native/triton-pinned/src/libtriton/engines/lifters/liftingToPython.cpp:81),
[liftingToSMT.cpp](../oracle-native/triton-pinned/src/libtriton/engines/lifters/liftingToSMT.cpp:128)).

Each variable is recreated/looked up through the *owner's* AST context before
declaration. That lookup is name-keyed and can fail for an existing live node
of a different width or an expired variable node. It must not be replaced
silently with a direct declaration of the searched node
([astContext.cpp](../oracle-native/triton-pinned/src/libtriton/ast/astContext.cpp:1018)).
Expression formatting itself reads the expression root's context; cross-context
expressions therefore need explicit characterization rather than assuming
that changing the owner mode changes every referenced context
([symbolicExpression.cpp](../oracle-native/triton-pinned/src/libtriton/engines/symbolic/symbolicExpression.cpp:87)).

The `icomment` flag controls only appended disassembly. Existing expression
comments always remain because `getFormattedExpression()` includes them.
For nonempty disassembly, append ` # ` in Python or ` ; ` in SMT when the
expression comment is empty; append ` - ` when it is nonempty. End every
expression line with LF
([liftingToPython.cpp](../oracle-native/triton-pinned/src/libtriton/engines/lifters/liftingToPython.cpp:105),
[liftingToSMT.cpp](../oracle-native/triton-pinned/src/libtriton/engines/lifters/liftingToSMT.cpp:152),
[symbolicExpression.cpp](../oracle-native/triton-pinned/src/libtriton/engines/symbolic/symbolicExpression.cpp:160)).
Aliases/comments/disassembly are emitted literally, not escaped or validated
as Python/SMT identifiers or source text
([astPythonRepresentation.cpp](../oracle-native/triton-pinned/src/libtriton/ast/representations/astPythonRepresentation.cpp:348),
[astSmtRepresentation.cpp](../oracle-native/triton-pinned/src/libtriton/ast/representations/astSmtRepresentation.cpp:350)).

## Python export

Every call emits the exact helper preamble, even for a constant expression:
`select`, `store`, `sx`, `rol`, `ror`, `forall`, `bswap`, including blank lines.
Preserve the source's arithmetic and formatting; `forall` deliberately returns
`True`, and `store` mutates its argument
([liftingToPython.cpp](../oracle-native/triton-pinned/src/libtriton/engines/lifters/liftingToPython.cpp:27)).

After the helpers, emit declarations for all ARRAY nodes in AST-search order,
then variables in ascending ID order, then all sorted slice expressions.
There is no additional array deduplication by printed name
([liftingToPython.cpp](../oracle-native/triton-pinned/src/libtriton/engines/lifters/liftingToPython.cpp:89)).
Python ARRAY declarations are `Memory = bytearray()` and variable
declarations are `alias_or_name = int(input())`
([astPythonRepresentation.cpp](../oracle-native/triton-pinned/src/libtriton/ast/representations/astPythonRepresentation.cpp:348)).
All ARRAY nodes share the literal printed name `Memory`, so distinct arrays
can produce repeated declarations
([astPythonRepresentation.cpp](../oracle-native/triton-pinned/src/libtriton/ast/representations/astPythonRepresentation.cpp:88)).
Do not improve those statements into allocated memory or argument-based input.

## SMT export

Every call emits the exact `bswap8`, `bswap16`, `bswap32`, `bswap64` function
preamble, regardless of which operations the graph uses
([liftingToSMT.cpp](../oracle-native/triton-pinned/src/libtriton/engines/lifters/liftingToSMT.cpp:27)).
Only symbolic variables are declared here; unlike Python export there is no
separate search/declaration pass for ARRAY nodes
([liftingToSMT.cpp](../oracle-native/triton-pinned/src/libtriton/engines/lifters/liftingToSMT.cpp:139)).
Preserve existing formatted array expressions, including the native bare-ARRAY
`declare-fun` parentheses
([symbolicExpression.cpp](../oracle-native/triton-pinned/src/libtriton/engines/symbolic/symbolicExpression.cpp:146)).

When `assert_` is false, print every sorted slice expression. When true:

- Remove the greatest numeric expression ID from the sorted list, even if it
  is not the requested expression. This distinction matters for constructed
  forward references or nonmonotonic ID graphs.
- Print the remaining definitions with the same comment rules.
- Flatten only direct LAND nodes in the requested expression's AST. Do not
  dereference a reference to LAND as part of this step and do not deduplicate
  repeated conjuncts. The stack/reverse traversal emits nested LAND leaves
  in original child order.
- Wrap each leaf with the AST ASSERT constructor and print it, then emit
  `(check-sat)` and `(get-model)`, each ending in LF.

These rules are explicit in
[liftingToSMT.cpp](../oracle-native/triton-pinned/src/libtriton/engines/lifters/liftingToSMT.cpp:145).
A nonlogical leaf fails with
`AssertNode::init(): Must take a logical node as argument.`
([ast.cpp](../oracle-native/triton-pinned/src/libtriton/ast/ast.cpp:380)).
This failure occurs after the owner's mode has changed and does not restore it.
Returning SMT text does not execute a solver.

## DOT requires a compatibility decision

DOT identifiers are native node addresses, produced by
`reinterpret_cast<size_t>(node)`. They appear in cluster names, node names,
edges and the root legend link; pointer-sorted maps/sets also affect order
([liftingToDot.cpp](../oracle-native/triton-pinned/src/libtriton/engines/lifters/liftingToDot.cpp:42),
[liftingToDot.cpp](../oracle-native/triton-pinned/src/libtriton/engines/lifters/liftingToDot.cpp:433)).
Consequently byte-for-byte output is allocation/process dependent and cannot
be reproduced using an independent Rust graph. Stripping only numeric IDs
also discards graph structure and would not be a valid equivalence proof.
Stable IDs, graph isomorphism or another normalization would require an
explicit compatibility decision under the existing exact-output policy.

The native lifter also retains `information`, `expressions`, `nodes`, `edges`
and `uniqueid` as fields; calls do not clear them. Repeated exports on one
Context can accumulate old graph nodes, edges and metadata, while variable
child occurrences get additional small unique IDs. This is observable even
after address normalization
([liftingToDot.hpp](../oracle-native/triton-pinned/src/libtriton/includes/triton/liftingToDot.hpp:50),
[liftingToDot.cpp](../oracle-native/triton-pinned/src/libtriton/engines/lifters/liftingToDot.cpp:28),
[liftingToDot.cpp](../oracle-native/triton-pinned/src/libtriton/engines/lifters/liftingToDot.cpp:421)).
Keep DOT explicitly open while delivering deterministic Python/SMT export;
do not introduce unapproved normalization into recordings or claim DOT parity.

## Existing Rust building blocks and coverage priorities

The production graph already implements expression slicing, numeric sorted-map
construction primitives, graph search, expression formatting, declarations,
ASSERT construction and the three representations. These are reusable rather
than duplicate graph/render logic:

- [SymbolicRegistry::slice_expressions](../ast-foundation-unit/src/port.rs:2967).
- [ExpressionHandle metadata and formatting](../ast-foundation-unit/src/port.rs:3039).
- [NodeHandle type/children/context](../ast-foundation-unit/src/port.rs:369).
- [AstContext::declare](../ast-foundation-unit/src/port.rs:5371),
  [AstContext::variable](../ast-foundation-unit/src/port.rs:5430).
- [search](../ast-foundation-unit/src/port.rs:9705).

If lifting lives outside the graph module it needs a typed way to obtain a
VARIABLE node's symbolic-variable handle; current NodeKind storage is private.
The smallest extension should expose that actual handle, preserving owner-pool
lookups, rather than infer variable identity from its rendered alias.

Record complete ARM32/AArch64 callers producing symbolic register/memory
expressions, both comments flags and both SMT assertion modes, all owner
representation modes, reference DAGs, unused expressions, duplicate variables,
arrays, nested/repeated LAND leaves, errors and mode-after-failure. Include
cross-context inputs before claiming their semantics. Valid Python exports
with supported identifiers can additionally be executed against independent
integer/byte models; that supplements exact native text comparison rather than
replacing it. Do not promise executable Python or solver-valid SMT for aliases
and AST forms the native exporter prints without validation.

## Python binding limitations and a separate C++ recording seam

The pinned Python `liftToSMT` binding lists three keyword names but parses
`"|OO"`, while passing three output pointers. A third argument cannot reach
the C++ `icomment` parameter through that binding
([pyTritonContext.cpp](../oracle-native/triton-pinned/src/libtriton/bindings/python/objects/pyTritonContext.cpp:2417)).
Both Python/SMT return paths pass `stream.str().c_str()` to
`xPyString_FromString`, whose implementation uses the null-terminated Python
string constructor
([pyTritonContext.cpp](../oracle-native/triton-pinned/src/libtriton/bindings/python/objects/pyTritonContext.cpp:2403),
[pyXFunctions.cpp](../oracle-native/triton-pinned/src/libtriton/bindings/python/pyXFunctions.cpp:45)).
The existing Python setter paths also truncate comment and alias input at NUL
([pySymbolicExpression.cpp](../oracle-native/triton-pinned/src/libtriton/bindings/python/objects/pySymbolicExpression.cpp:287),
[pySymbolicVariable.cpp](../oracle-native/triton-pinned/src/libtriton/bindings/python/objects/pySymbolicVariable.cpp:166)).
These are binding transport behaviors; they are not the C++ stream contract.

Keep existing sealed Python-adapter recordings byte-for-byte. A separate,
explicitly marked C++ supplement can expose all flags and length-aware text
without changing the original or its expected outputs. The minimal extension
includes `Python.h`, `triton/pythonObjects.hpp`, `triton/context.hpp` and
`triton/exceptions.hpp`, obtains native objects using
`PyTritonContext_AsTritonContext` and
`PySymbolicExpression_AsSymbolicExpression`, calls the native method and
returns `PyUnicode_FromStringAndSize(text.data(), text.size())`
([pythonObjects.hpp](../oracle-native/triton-pinned/src/libtriton/includes/triton/pythonObjects.hpp:310)).
The object layouts are public in that header, at lines 204 and 239. Avoid the
`PyTritonContext_Check` macro in an independent extension: it references
`TritonContext_Type`, whereas the header declares `TritonContextObject_Type`;
the independent module should not link private Python type globals. Validate
against cached exact type objects supplied by the controlled Python fixture,
or check the pinned `tp_name` and exact `tp_basicsize` before applying the
layout macros. This seam is for controlled oracle fixtures, not a new general
extension API.

For NUL-containing C++ fields, use `PyUnicode_AsUTF8AndSize` and construct
`std::string(data, size)` before calling `setComment`, `setAlias` or
`writeBackDisassembly`; Python setters cannot create those inputs faithfully.
For native null-expression probes, translate `None` into an empty
`SharedSymbolicExpression` and call the Context wrapper, preserving its
lifting-check-before-slice order. The Python adapter's earlier type rejection
remains a separate contract.

The existing
[foundation CMake project](../ast-foundation-planning/native/CMakeLists.txt:1)
provides the required build pattern: `find_package(Python3 COMPONENTS
Interpreter Development.Module REQUIRED)`, `Python3_add_library(... MODULE
observe.cpp)`, C++17, source/build Triton include directories, Capstone headers,
and the pinned `triton.lib`. Copy the matching `triton.dll` beside the new
module. Use the retained CPython 3.14.6 runtime, which includes its headers and
`libs/python314.lib`. The minimal
[callback observer builder](../callback-thumb-planning/build.py:1) obtains
Visual Studio's CMake from
[rebuild.py](../context-lea-planning/rebuild.py:36), configures with
`-G "Visual Studio 18 2026"` and explicit source/build/Capstone/Python paths,
then builds with `--config Release --parallel 4`. This does not require
rebuilding or editing the pinned original library.
