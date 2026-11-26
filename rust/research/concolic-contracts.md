# Context concolic replay contracts

Primary source is pinned Triton `0ff0315021c416995e169334b25eb84f818caaeb`.
Paths below are relative to `oracle-native/triton-pinned`.

- `src/libtriton/context/context.cpp:836-1045` checks the symbolic engine
  before value queries, variable/expression lookup and every path operation.
  These APIs delegate to the same live engine used by instruction processing.
- `src/libtriton/engines/symbolic/symbolicEngine.cpp:1311-1343` validates
  width, updates the AST variable and its cached ancestors, then writes the
  original physical register or memory through architecture callbacks. A
  failing callback leaves the new graph value and the previous physical value.
  Generic free variables update only their AST value.
- `symbolicEngine.cpp:323-363` evaluates symbolic values through ordinary
  register/memory AST reads; concrete callbacks still execute even for
  symbolized cells. Memory-area values perform ascending byte reads.
- `symbolicEngine.cpp:559-570` resymbolizes an existing expression by creating
  an undefined variable and preserving its evaluated value before replacing
  the expression root. Failed allocations consume their IDs.
- `src/libtriton/engines/symbolic/pathManager.cpp` keeps original taken-branch
  metadata when variable values change. Predicate caches reevaluate; no path
  exploration or solver is invoked. Push operations honor the existing modes.

Reuse the established source-derived registry/path methods. Keep borrows short
across concrete callbacks and use raw physical writes: ordinary Context writes
concretize symbolic owners. No original output is normalized.
