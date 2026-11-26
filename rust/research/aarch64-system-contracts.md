# AArch64 address, system, fault and authentication contracts

Research for the F4h capability. Ground truth is the pinned source under
`rust/oracle-native/triton-pinned`, commit
`0ff0315021c416995e169334b25eb84f818caaeb`, and its existing native Python
build loaded by `reference/aarch64_dataflow.py::_native`. No production
source or historical recording was changed during this research.

## Native handler inventory

| Family | Native instruction ids | Handler source lines |
| --- | --- | --- |
| ADR / ADRP | 8 / 9 | `aarch64Semantics.cpp:1207`, `:1230` |
| DMB / DSB / ISB | 66 / 68 / 150 | `:2268`, `:2274`, `:2373` |
| MRS / MSR | 209 / 210 | `:4807`, `:4825` |
| BRK / SVC | 32 / 377 | `:1702`, `:6286` |
| PACIA / PACIB / PACIZA / PACIZB | 223 / 227 / 231 / 232 | `:5031`, `:5044`, `:5057`, `:5065` |
| BLRAA / BLRAAZ / BLRAB / BLRABZ | 23 / 24 / 25 / 26 | `:1497`, `:1522`, `:1547`, `:1572` |
| BRAA / BRAAZ / BRAB / BRABZ | 28 / 29 / 30 / 31 | `:1618`, `:1639`, `:1660`, `:1681` |

All source line references above are in
`src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp`. Dispatch is at
`:269-452`. These 21 handlers form one coherent capability; SIMD handlers
and forms remain a separate capability. Neither AArch64 W-register forms
nor the existing shared ARM32 implementations change architecture scope.

## Shared execution and partial-state order

`arch/irBuilder.cpp:64-154` initializes memory LEAs, performs pre-IR cleanup,
then calls the architecture handler and post-IR cleanup. Pre-IR clears
previous expressions and read/write/load/store/immediate effects and reads
the current PC only if the instruction address is zero. Post-IR derives
instruction taint, applies ONLY_ON_SYMBOLIZED / ONLY_ON_TAINTED cleanup and
collects garbage. A thrown callback skips the remaining stages and leaves
completed mutations in place. A nonzero native fault still runs post-IR.
Block execution returns the first fault before considering the
instruction-after-branch rule (`irBuilder.cpp:116-137`).

Ordinary fallthrough uses `controlFlow_s` (`aarch64Semantics.cpp:455-466`):
create a 64-bit constant from the instruction's live next address, publish
the PC expression with comment `Program Counter`, then clear PC taint and
the expression's taint. It does not read the previous PC AST, set
conditionTaken or add a path. Publication callbacks run before the taint
clear. The source operands are linked before destination publication.

Expression creation simplifies the input, installs the symbolic expression,
synchronizes the concrete parent through its write callback and records the
written effect, then the handler assigns taint. See
`engines/symbolic/symbolicEngine.cpp:393-430`, `:1116-1168` and
`:928-964`. Read callbacks come from obtaining a concrete register value;
an already symbolic register can avoid that concrete read.

### Reentrant fault latch is observable

`AArch64Semantics::buildSemantics` resets its shared `exception` field to
NO_FAULT at entry (`:270`) and returns that field at exit (`:451`). BRK
sets it to FAULT_BP **before** publishing PC (`:1703-1707`). A reentrant
instruction on the same context may overwrite the outer return value.
This is not equivalent to returning a local fault associated with the
outer instruction.

Fresh native probes with a once-only SYMBOLIC_SIMPLIFICATION callback:

| Outer instruction | Nested instruction | Nested fault | Outer fault |
| --- | --- | --- | --- |
| BRK #0 | NOP | 0 | 0 |
| SVC #0 | BRK #0 | 2 | 2 |
| DMB SY | BRK #0 | 2 | 2 |

The fault latch belongs to the owner architecture semantics instance. It
must be reset at every AArch64 handler entry, including NOP/undefined and
previously ported handlers. IrBuilder captures that return before post-IR,
then returns it after cleanup; callback errors
still return their errors and preserve completed state. Native exception
ids are NO_FAULT 0, FAULT_BP 2 and FAULT_UD 3
(`includes/triton/archEnums.hpp:58-61`).

## Per-family behavior

### ADR and ADRP

Read operand[1]'s AST and publish it unchanged to operand[0], with comment
`ADR operation` or `ADRP operation`. The decoder has already resolved the
PC-relative target; adding PC or rebuilding a page computation here changes
the AST. No PC read is linked to the instruction. After publication, query
source taint and current PC taint and set destination taint to their OR,
then publish the ordinary fallthrough PC. Thus a callback can affect the
PC taint used for the destination. A symbolic PC does not make the resolved
immediate target symbolic. Zero-register destination retains the common
immutable-register publication behavior.

### MRS and MSR

Both handlers read operand[1], publish the same AST to operand[0] using
`MRS operation` / `MSR operation`, assign destination taint from the source
**after** publication, then perform ordinary PC update. No privilege,
timer, counter, device or architectural side effect is modeled. System
registers are ordinary stored registers. In particular NZCV is an
independent mutable **64-bit** parent register
(`includes/triton/aarch64.spec:655`), not a packed view of N/Z/C/V. A fresh
probe set N=1 then NZCV=0xa0000000 and still read N=1, Z=0.

### Barriers, SVC and BRK

DMB, DSB and ISB only publish ordinary PC. Barrier option operands are
discarded by the decoder (`aarch64Cpu.cpp:570-573`); no memory ordering or
exclusive-monitor clearing is modeled. SVC first reads/links operand[0]'s
immediate AST, then ordinary PC; it sets no exception. BRK does not read
its immediate at all: set FAULT_BP, then ordinary PC. Both decode as
nonbranch/non-control-flow instructions in the pinned native library.
BRK #0 returns 2 and SVC #0 returns 0 without reentry. A callback failure
while publishing BRK's PC remains an error, not a successful breakpoint.

### Pointer-signing forms

PACIA and PACIB obtain operand[1]'s AST solely to link the diversifier as
an input and trigger its read callbacks. They do not read, write,
concretize, simplify, authenticate or taint the pointer in operand[0].
PACIZA and PACIZB do not read their pointer operand at all. All four then
publish ordinary PC. Pointer AST/taint and memory remain intact; only
the normal PC expression can trigger simplification/write callbacks.

### Authenticated branches and calls

BRAA/BRAAZ/BRAB/BRABZ read only operand[0]'s target AST, publish it to PC,
assign PC taint from the current target source, mark conditionTaken=true,
and push the **returned** PC expression as a path. A diversifier in
operand[1] is ignored, including its AST, taint and read callbacks.
Expression comments are `BRAA operation - Program Counter`, etc.

BLRAA/BLRAAZ/BLRAB/BLRABZ first build a next-address constant and read
operand[0]'s target AST; publish X30 with `BLRAA operation - Link Register`
and PC with `BLRAA operation - Program Counter` (corresponding mnemonic for
each form). Both publications finish before either taint assignment.
Then assign X30 taint from the current source, assign PC taint from the
current source, mark taken and push the returned PC expression. If target
is X30, source AST was captured before overwriting it, while taint queries
occur after both publications and can observe callback changes.

Existing `arm-context-core/src/execution_controlflow.rs::branch_register_live`
already has the required BR/BLR publication and taint staging. Reusing it
requires recognizing ids 23-26 as calls, 28-31 as branches, preserving exact
mnemonic comments, and avoiding the outer default fallthrough PC update.
No PAC validation or pointer stripping should be invented.

## Decoder and oracle limits

The native Python OPCODE namespace omits all authentication names above;
this is an export omission, not missing native handler support. Raw
encodings decode and execute correctly:

| Instruction | Little-endian machine word value |
| --- | --- |
| PACIA X2,X1 / PACIB X2,X1 | 0xdac10022 / 0xdac10422 |
| PACIZA X2 / PACIZB X2 | 0xdac123e2 / 0xdac127e2 |
| BRAA X1,X2 / BRAB X1,X2 | 0xd71f0822 / 0xd71f0c22 |
| BRAAZ X1 / BRABZ X1 | 0xd61f083f / 0xd61f0c3f |
| BLRAA X1,X2 / BLRAB X1,X2 | 0xd73f0822 / 0xd73f0c22 |
| BLRAAZ X1 / BLRABZ X1 | 0xd63f083f / 0xd63f0c3f |

Authenticated branch/call forms have both native branch and control_flow
flags true. PACIA/PACIB/PACIZA/PACIZB have both false. PACIASP (id225)
decodes but returns FAULT_UD; PACIA1716/PACIAZ, other PAC/AUT/RETAA/RETAB
forms absent from native dispatch must not be claimed as implemented
semantics merely because a decoder recognizes them.

MRS/MSR decoder represents supported named system registers as ordinary
register operands: `aarch64Cpu.cpp:542-553` and
`aarch64Specifications.cpp:43-67`. Mapping of SYS_REG_SPEC is gated by
CS_API_MAJOR >= 5. Existing Rust capstone wrapper's Sys operand preserves
the numeric union value (`rust/vendor/capstone/src/arch/arm64.rs:75-78`);
RegMrs/RegMsr are distinct variants and do not automatically have the
same acceptance policy.

Fresh successful native MRS probes cover NZCV, TPIDR_EL0, TPIDRRO_EL0,
SCTLR_EL1, CNTFRQ_EL0, CNTPCT_EL0, CNTVCT_EL0, MIDR_EL1, MPIDR_EL1 and
ID_AA64PFR0_EL1. MSR NZCV,X2 and MSR TPIDR_EL0,X2 also succeed. TPIDR2_EL0
decodes a one-bit `unknown` source then fails with
`AArch64Cpu::getConcreteRegisterValue(): Invalid register.`; unknown
encodings and unsupported PSTATE/immediate forms can fail decoding with
`AArch64Cpu::disassembly(): Invalid operand.`. Preserve established decode
rejection boundaries; do not infer missing system-register support from
hardware documentation or the newer Rust decoder alone.

Acceptance evidence should include resolved ADR/ADRP target/page boundaries,
tainted/symbolic PC with concrete target, system-register round trips and
independent NZCV state, ignored barrier options and PAC targets/modifiers,
raw authenticated call/return programs, pre/post-IR filters, replacement
roots, alias targets, callback failures and reentrant fault changes.
