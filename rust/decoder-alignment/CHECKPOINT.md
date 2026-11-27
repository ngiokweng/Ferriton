# R06: decoder version alignment

Authorized by the 2026-11-27 request to continue migration audit R04–R10.
R06 is complete at the module level; the wider integration replay is recorded
separately by the coordinating migration audit.

Production now compiles Capstone **5.0.7** from the exact upstream release
commit `52c66920fc7bfa15fd9626dfd9f646c698aaa99b`, matching the retained native
oracle. `capstone` remains 0.14.0 and `capstone-sys` remains 0.18.0; the former
uses the checked-in system crate by path. The original registry source/checksum
is preserved in prior lockfile evidence. The current lockfile intentionally
selects the local system crate. No other dependency upgrade is required.

[Source manifest](source-manifest.json) fingerprints all 319 vendored release
files and the downloaded archive. [Binding manifest](binding-manifest.json)
fingerprints the unchanged Rust declarations/build script. The
[patch audit](patch-differences.json) records the relevant 5.0.6→5.0.7 changes:
generic string-buffer bounds checks and bounded skipdata copies, plus version
metadata. The ARM/AArch64 decoders, tables and architecture headers are identical;
the only public-header change is the patch-version macro. Source validation
also checks the native oracle's ARM/ARM64/platform/Capstone headers, ignoring
CRLF versus LF only. `full` detail and architecture feature switches are preserved.

The new complete-decoder observer uses the binding-free production CPU cores.
It compares disassembly text, opcode, widths, IDs, addressing, flags and all
Python-visible operand properties/errors with the unchanged native CPU API.
It characterizes **121,603 byte buffers** in 951 domain scenarios: every 16-bit
Thumb word (65,536), 4,096 seeded arbitrary 32-bit words per architecture,
existing real bytecodes, input lengths 0–16, unaligned addresses and addresses
near unsigned wrap. Each buffer starts with a fresh CPU so Thumb IT lifetime
does not contaminate independent inputs. 111 generated edge cases bring the
immutable recording to **1,062 scenarios**.

The first diff found an existing AArch64 observer defect: inputs longer than
one instruction returned all supplied bytes as `code`, while native returned
the first decoded instruction's bytes. Production's public JSON decoder now
returns `insn.bytes()`; the typed update path already had native size behavior.
The initial failed diff remains in `diff-initial.json`, and a Rust regression
test covers long buffers. No recording, tolerance or expected output was edited.

Final [diff](diff.json) is **1,062/1,062**, the strict [gate](gate.json) passes
**14/14**, and [native replay](native-replay.json) repeats every recorded case
twice. All four [shadow modes](shadows.json) pass with zero mismatches.
The complete-observer [benchmark](bench.json) measures **13.253 ms native versus
2.657 ms Rust per scenario, 4.989×**. These batches include fresh contexts,
observation, JSON and bridge overhead; this is not isolated decoding throughput
or an application-wide acceleration claim.

This is source-version alignment plus finite behavioral evidence. It does not
claim exhaustive 32-bit opcode coverage or implement new ISA routes. Arbitrary
malformed C++ ownership/state and other-platform release validation remain in
their own audit items. No source activation or original fallback was introduced.

Reproduce from the repository root with the native interpreter:

```powershell
$python = 'rust/context-lea-planning/native-build/venv/Scripts/python.exe'
& $python rust/decoder-alignment/verify.py --phase source
& $python rust/decoder-alignment/verify.py --phase native
& $python rust/decoder-alignment/verify.py --phase checks
& $python rust/decoder-alignment/verify.py --phase shadows
```

`checks` performs build, exact diff, strict gate and benchmark. The authoritative
lockfile is workspace-root `Cargo.lock`; Cargo checks use `--locked`. Historical
recordings and gates are not overwritten by this verifier.
