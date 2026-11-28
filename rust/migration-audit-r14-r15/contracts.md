# Maintained Rust delivery and source contracts

The selected product is a Rust library/source SDK for ARM32, Thumb and AArch64.
The [machine-readable contract](contracts.json) assigns every one of the pinned
Triton public include directory's **90 files** to a reviewed capability,
an explicit exclusion or native implementation support. It contains **25
delivered capability groups**, two excluded architecture groups, the excluded
original Python binding group and native build/support replacements: **29
contracts in total**. All **46 `test_*.py` caller files** in the original
unittest directory have a separate scope and execution disposition.

These are explicit inventory denominators. Headers contain overloads, helpers,
templates and declarations without definitions. A header's classification does
not assert that every spelling is a callable Rust method, nor that every legal
input has been proved equivalent. Rust uses its own names, types and safe
ownership contracts. The original `AstContext::getArraySize` declaration has no
matching definition in the native target and is not claimed as a callable API.

The [source inventory](contracts-inventory.json) records all thirteen production
core manifests, the `ferriton` facade and their implementation source trees.
Production build scripts are included in the source fingerprints.
This includes the eight shared implementations compiled from `*-unit` source
directories while excluding their PyO3 entry points. It also lists **syntactic
public declaration candidates**, with source locations. That candidate list
includes conditional/test declarations and re-exports; it does not resolve
visibility, trait methods, macro expansion, enum variants or feature
availability. It is a source-change detector, not a Rust API coverage metric.
Backend feature builds and public consumer tests establish actual compiled use.

| Contract | Rust capability | Reviewed evidence and retained boundary |
| --- | --- | --- |
| C01 | Fixed-width numeric evaluation | [Numeric](../numeric-unit/README.md); scalar widths 1..512, native cache quirks and errors, Rust representation of wide integers. |
| C02 | Architecture, register, immediate and memory operand values | [Values](../architecture-values-unit/README.md), [architecture metadata](../architecture-info-unit/CHECKPOINT.md), [Instruction](../instruction-integration/README.md); ARM targets and process-local pointer order. |
| C03 | Shift/extension/VAS/vector-index properties and operand ASTs | [Properties](../arm-operands-unit/README.md), [operands](../operand-ast-unit/CHECKPOINT.md); safe constructors and defined metadata domains. |
| C04 | AArch64 concrete CPU and decoder | [CPU](../aarch64-unit/README.md), [Capstone alignment](../decoder-alignment/CHECKPOINT.md); finite buffers/opcodes. |
| C05 | ARM32/Thumb CPU, IT state and decoder | [CPU](../arm32-unit/README.md), [decoder evidence](../decoder-alignment/CHECKPOINT.md); complete Thumb16 enumeration is distinct from all Thumb32 inputs. |
| C06 | ARM execution, prepared forms, instruction/block callers and IR hooks | [Forms](../arm-instruction-forms-unit/CHECKPOINT.md), [manifest](../arm-instruction-forms-integration/form-manifest.json), [IR](../ir-builder-unit/CHECKPOINT.md), [MOV correction](../aarch64-mov-lanes-unit/CHECKPOINT.md); 175 AArch64/92 ARM32 routes, finite original-handler scope. |
| C07 | Context/scoped callers, sessions, concrete state and concolic use | [Lifecycle](../engine-lifecycle-unit/CHECKPOINT.md), [state](../concrete-state-unit/CHECKPOINT.md), [concolic](../concolic-unit/CHECKPOINT.md); checked borrows and safe owners. |
| C08 | Execution modes | [Modes](../modes-unit/README.md); declared IDs and their separately characterized engine consumers. |
| C09 | Symbolic variables | [Variables](../symbolic-variable-unit/README.md), [bytes](../metadata-bytes-unit/CHECKPOINT.md); UTF-8 views retain their documented rules. |
| C10 | AST nodes, factories, identity, graph editing, parents and collection | [Foundation](../ast-foundation-unit/README.md), [arrays](../ast-array-unit/README.md), [low-level graph](../ast-lowlevel-unit/CHECKPOINT.md); 55 kinds and explicit relationship/init maintenance. |
| C11 | Python/SMT/Pcode AST representations | [Representations](../ast-statement-unit/README.md), [lossless output](../metadata-bytes-unit/CHECKPOINT.md); separate C++ printer classes are represented by Rust dispatch/functions. |
| C12 | Instruction, BasicBlock and effect containers | [Instruction](../instruction-integration/README.md), [BasicBlock](../basic-block-unit/CHECKPOINT.md), [slot operations](../value-container-unit/CHECKPOINT.md); copied Thumb, raw Vec and process-local address ordering boundaries. |
| C13 | Path constraints and path manager | [Constraint](../path-constraint-unit/README.md), [manager](../path-manager-integration/README.md); branch ordering and shared mutable predicates. |
| C14 | Symbolic engine, expressions, registers, byte/array memory and allocation | [Registry](../symbolic-registry-integration/README.md), [array memory](../symbolic-array-memory-integration/README.md), [copy](../symbolic-engine-copy-unit/README.md), [allocation](../symbolic-allocation-unit/IMPLEMENTATION_STATUS.md), [lifetime](../lifetime-audit-unit/CHECKPOINT.md); safe donor/owner rules and unordered snapshots. |
| C15 | Taint engine and execution integration | [Engine](../taint-engine-unit/README.md), [copy](../taint-engine-copy-unit/README.md), [Context](../context-taint-unit/CHECKPOINT.md); shared symbolic flags and pointer mode. |
| C16 | Callback registration, mutation, dispatch, exceptions and lifetime | [Context callbacks](../context-callback-unit/README.md), [registration](../callback-registration-unit/CHECKPOINT.md), [explicit dispatch](../explicit-callback-unit/CHECKPOINT.md), [lifetime](../lifetime-audit-unit/CHECKPOINT.md); active capture destruction and retired-engine lifetime differences remain measured policies. |
| C17 | Python/SMT program lifting | [Exports](../symbolic-export-unit/CHECKPOINT.md); dependency slices and byte renderers, distinct from original Python object bindings. |
| C18 | Persistent DOT lifting | [DOT](../dot-unit/CHECKPOINT.md); allocation IDs mapped across processes while sharing, edges and internal record order remain observable. |
| C19 | Solver engine, custom backend, models and query resources | [Solver](../solver-unit/CHECKPOINT.md), [public contract tests](../solver-core/tests/contracts.rs), [limits](../solver-core/tests/resources.rs); independent default-off native backends. |
| C20 | Public Z3/Bitwuzla AST interoperability | [Converters](../smt-converter-unit/CHECKPOINT.md), [public consumers](../solver-core/tests/converters.rs); backend context ownership and isolated Z3 print setter. |
| C21 | Synthesis, oracle entries/tables and results | [Synthesis](../synthesis-unit/CHECKPOINT.md), [public consumers](../synthesis-core/tests/contracts.rs); success domain and mutable table behavior. |
| C22 | LLVM forward/reverse conversion, persistent lifter and O3 | [LLVM](../llvm-unit/CHECKPOINT.md), [Context consumer](../arm-context-core/tests/llvm.rs); LLVM 20.1.8, no extra JIT/control-flow reconstruction promise. |
| C23 | Complete AArch64 guest libc image and all-symbol execution | [Image](../libc-stubs-unit/CHECKPOINT.md), [execution](../libc-stubs-execution-unit/CHECKPOINT.md); 79 symbols and finite initialized callers. |
| C24 | Arbitrary-byte metadata throughout the public object graph | [Bytes](../metadata-bytes-unit/CHECKPOINT.md); lossless storage/output distinct from UTF-8 convenience APIs. |
| C25 | Unified Rust facade and relocatable source SDK | [Facade](../ferriton/README.md), [delivery](../migration-audit-r11-r13/CONTRACTS.md), [compatibility](../distribution/COMPATIBILITY.md); source SDK, native optional dependencies, no publication/foreign API claim. |

The 25 groups overlap where state/callers are shared. The native-header
classification itself is disjoint, so its denominator does not count a header
twice. The machine-readable contract provides exact native filenames, Rust
implementation anchors and evidence paths for every group.

Original Python tests retain their original source and fingerprints. Their
mapping identifies relevant capability groups, including mixed architecture
files and x86-only exclusions. It **does not claim the complete original
Python suite runs against Ferriton**: the original object bindings are outside
the selected product. Module checkpoints report the selected captured methods
and calls actually executed; Rust public consumers and workspace tests are
separate evidence. Files without a complete rerun are explicitly marked
`source_inventory_only_not_rerun_as_original_python_suite`. This unresolved
execution coverage is visible instead of being counted as delivered tests.

The original C++ ABI and Python object/operator namespace, x86/x86-64 and
RISC-V architectures, crates.io publication, undefined native object states,
dangling pointer behavior and allocation-failure equivalence remain excluded.
Native build/export macros and private implementation helpers are recorded as
support replaced by Cargo, Rust errors and dependency crates. General native
engine libraries (Capstone, Z3, Bitwuzla, LLVM) remain dependencies. They have
not been rewritten by this migration.

All R01–R15 items have a maintained status in `contracts.json`. R07/R08 retain
the tested ownership differences; R11 and R12 retain finite caller/workload
scope. R14 records CI/dependency tooling separately from host acceptance:
preparing a Linux/macOS workflow is not evidence that it has run successfully.
R15 closes the inventory/documentation ambiguity and provides a reproducible
validation entry; it does not assert universal public-API equivalence.

Run the contract validator from any checkout; it requires only Python 3.11+:

```text
python rust/migration-audit-r14-r15/contracts.py
```

Additionally verify every original header and caller file against the actual
pinned checkout:

```text
python rust/migration-audit-r14-r15/contracts.py --native-root ../Triton
```

Production manifests/source drift, a missing evidence link/implementation
anchor, an unclassified native include/caller file, absent facade features and
reintroduced stale current statuses fail validation. Fingerprints normalize
CRLF to LF and otherwise preserve every byte. The default check compares the
maintained source inventory with current sources; it cannot inspect a native
checkout that is not present. Its receipt states whether native content was
checked. It never changes recordings, expectations or historical receipts.

After reviewing an intended production/native-scope change, update its module
contract, repeat the appropriate behavioral/build/consumer checks and explicitly
refresh the inventory:

```text
python rust/migration-audit-r14-r15/contracts.py --native-root ../Triton --refresh
```

Refresh does not supply behavioral evidence. New native files require explicit
classification before even a refresh can succeed. All old plan/checkpoint
instructions are historical once superseded; the current audit and this
contract describe continuation. Adapter counts and recorded-case totals remain
evidence of finite regressions, not the denominator of all original APIs.
