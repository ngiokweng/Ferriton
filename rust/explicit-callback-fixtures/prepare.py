"""Preserve the preceding checkpoint and claim explicit lazy-input dispatch."""

import hashlib
import json
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/explicit-callback-integration"
APPROVED = ["Cargo.toml", "Cargo.lock", "rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/GLOSSARY.md", "rust/delivery-plan.md", "rust/PORT_MAP.md", "rust/arm-context-core/src/lib.rs"]


def main():
    """Save entry bytes once, breaking historical staging hardlinks before edits."""
    assert not (AUDIT / "baseline.json").exists()
    prior = json.loads((ROOT / "rust/memory-image-integration/baseline.json").read_text())
    names = set(prior["files"]) | set(APPROVED)
    for folder in ("memory-image-unit", "memory-image-fixtures", "memory-image-integration"):
        for path in (ROOT / "rust" / folder).rglob("*"):
            if path.is_file() and not any(p in ("before", "gated", "logs", "__pycache__", "target", ".rust-anything", "native-build", "shadow") for p in path.parts) and path.suffix not in (".dll", ".pyd", ".log"):
                names.add(path.relative_to(ROOT).as_posix())
    files = {n: hashlib.sha256((ROOT / n).read_bytes()).hexdigest() for n in sorted(names) if (ROOT / n).is_file()}
    for name in APPROVED:
        path, target = ROOT / name, AUDIT / "before" / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(path, target)
        raw = path.read_bytes()
        assert path.resolve().is_relative_to(ROOT.resolve())
        path.unlink()
        path.write_bytes(raw)
    (AUDIT / "baseline.json").write_text(json.dumps(dict(files=files, approved=APPROVED), indent=2) + "\n")
    path = ROOT / "rust/MAP.md"
    text = path.read_text(encoding="utf-8-sig").replace("## Current checkpoint:", "## Previous checkpoint:", 1)
    claim = """## Current claim: Explicit callback dispatch and lazy inputs (ADR-136)

Claimed by `codex-explicit-callback-2026-11-26` under the user's continuation
and ADR-112. [Plan](explicit-callback-plan.md). Complete both concrete-read
callback overloads on owner/scoped Context and execute lazy input 37 + 5 = 42
on AArch64, ARM and Thumb. Native recordings precede production changes.
Impact: local callback dispatch, LEA refresh, donor separation and reentry.
Integration requires affected gates, four shadows, all retained corpora,
workspace checks/builds, measured map and bridge-inclusive benchmark.

"""
    path.write_text(text.replace("# Triton Rust port map\n\n", "# Triton Rust port map\n\n" + claim, 1), encoding="utf-8")
    with (ROOT / "rust/DECISIONS.md").open("a", encoding="utf-8") as stream:
        stream.write("""
## ADR-136: Deliver explicit callback dispatch and lazy inputs

Status: implementation in progress (2026-11-26).

Context: Native Context exposes direct memory/register callback processing.
Rust exposes the AST overload, while concrete callback traversal is private.

Decision: Complete owner/scoped concrete-read dispatch and a binding-free
external input hydration workload on AArch64, ARM and Thumb under ADR-112.
Preserve local callback ownership, global-defined guards, LEA refresh, native
reentry and failure behavior. [Plan](explicit-callback-plan.md) and
[contracts](research/explicit-callback-contracts.md).

Consequences: No new production dependency, normalization, known difference,
source activation, solver/LLVM inclusion or release-target decision.
""")
    print(f"Preserved {len(files)} artifacts; claimed ADR-136", flush=True)


if __name__ == "__main__":
    main()
