"""Claim the complete ARM libc-stubs module and preserve entry evidence."""

import hashlib
import json
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/libc-stubs-integration"
APPROVED = ["Cargo.toml", "Cargo.lock", "rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/delivery-plan.md", "rust/PORT_MAP.md", "rust/arm-context-core/src/lib.rs"]


def main():
    """Preserve current files, including the previous uncommitted module, before edits."""
    AUDIT.mkdir(exist_ok=True)
    assert not (AUDIT / "baseline.json").exists()
    prior = json.loads((ROOT / "rust/ir-builder-integration/baseline.json").read_text())
    names = set(prior["files"]) | set(APPROVED)
    for folder in ("ir-builder-unit", "ir-builder-fixtures", "ir-builder-integration"):
        for path in (ROOT / "rust" / folder).rglob("*"):
            if path.is_file() and not any(p in ("before", "gated", "logs", "__pycache__", "target", ".rust-anything", "native-build", "shadow") for p in path.parts) and path.suffix not in (".dll", ".pyd", ".log"):
                names.add(path.relative_to(ROOT).as_posix())
    files = {name: hashlib.sha256((ROOT / name).read_bytes()).hexdigest() for name in sorted(names) if (ROOT / name).is_file()}
    for name in APPROVED:
        path, target = ROOT / name, AUDIT / "before" / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(path, target)
        # Historical verification copies can be hardlinked to live files.
        raw = path.read_bytes()
        path.unlink()
        path.write_bytes(raw)
    (AUDIT / "baseline.json").write_text(json.dumps(dict(files=files, approved=APPROVED), indent=2) + "\n")
    claim = """## Current module claim: Complete ARM libc stubs (ADR-139)

Claimed by `codex-libc-stubs-2026-11-26` under the user's continuation and
ADR-137. [Inventory](libc-stubs-plan.md). Port all of
`stubs/aarch64-libc.cpp` and its ARM declarations in `includes/triton/stubs.hpp`:
the full position-independent code image, every symbol/offset, lexicographic
iteration, independent owned copies and integration with memory-image loading,
symbol relocation and real AArch64 calls. No ARM32 stub exists in the original;
x86 stubs remain outside ADR-001. Stub bytes are executable guest data, never
host-native code. Existing instruction/form limits remain.

Acceptance: compare every code byte and symbol against pinned native STUBS,
exercise missing/Unicode names, wrapping relocation and independent mutations;
load and call real libc routines with native/Rust result and memory comparisons.
Impact: one new binding-free Context module and its existing memory/execution
callers; no shared behavior change. Run focused stub tests during development.
The single integration milestone requires the new gate, affected image/AArch64
gates, all retained corpora, workspace checks/tests/debug/release builds,
four shadows, measured map and bridge-inclusive timings.

"""
    path = ROOT / "rust/MAP.md"
    text = path.read_text(encoding="utf-8-sig").replace("## Current checkpoint:", "## Previous checkpoint:", 1)
    text = text.replace("## Previous checkpoint: Complete ARM IR-builder", claim + "## Previous checkpoint: Complete ARM IR-builder", 1)
    path.write_text(text, encoding="utf-8")
    with (ROOT / "rust/DECISIONS.md").open("a", encoding="utf-8") as stream:
        stream.write("""
## ADR-139: Port the complete ARM libc-stubs module

Status: implementation in progress (2026-11-26).

Decision: Complete the original ARM stubs module under ADR-137. Preserve the
complete AArch64 libc guest-code image and every symbol/offset, expose them
through the existing binding-free library, and integrate real memory-loaded
calls. Native `stubs.hpp` has no ARM32 libc image. x86 remains excluded.
Use existing memory and instruction engines; no new production dependency,
source activation, host execution, normalization or behavior waiver.
[Plan](libc-stubs-plan.md).
""")
    print(f"Preserved {len(files)} entry files; claimed complete ARM libc stubs", flush=True)


if __name__ == "__main__":
    main()
