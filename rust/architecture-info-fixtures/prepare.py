"""Preserve the current checkpoint and claim architecture inspection before porting."""

import hashlib
import json
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/architecture-info-integration"
APPROVED = ["Cargo.toml", "Cargo.lock", "rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/GLOSSARY.md", "rust/delivery-plan.md", "rust/PORT_MAP.md", "rust/arm-context-core/src/lib.rs", "rust/arm-context-core/src/cpu.rs"]


def main():
    """Save entry hashes and before-images, detach staging hardlinks, then publish the claim."""
    assert not (AUDIT / "baseline.json").exists()
    prior = json.loads((ROOT / "rust/concrete-state-integration/baseline.json").read_text())
    names = set(prior["files"]) | set(APPROVED)
    for folder in ("concrete-state-unit", "concrete-state-fixtures", "concrete-state-integration"):
        for path in (ROOT / "rust" / folder).rglob("*"):
            if path.is_file() and not any(p in ("before", "gated", "logs", "__pycache__", "target", ".rust-anything", "native-build", "shadow") for p in path.parts) and path.suffix not in (".dll", ".pyd", ".log"):
                names.add(path.relative_to(ROOT).as_posix())
    files = {n:hashlib.sha256((ROOT / n).read_bytes()).hexdigest() for n in sorted(names) if (ROOT / n).is_file()}
    for name in APPROVED:
        path, target = ROOT / name, AUDIT / "before" / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(path, target)
        assert path.resolve().is_relative_to(ROOT.resolve())
        raw = path.read_bytes()
        path.unlink()
        path.write_bytes(raw)
    (AUDIT / "baseline.json").write_text(json.dumps(dict(files=files, approved=APPROVED), indent=2) + "\n")
    path = ROOT / "rust/MAP.md"
    text = path.read_text(encoding="utf-8-sig").replace("## Current checkpoint:", "## Previous checkpoint:", 1)
    claim = """## Current claim: ARM architecture inspection and patch preparation (ADR-133)

Claimed by `codex-architecture-info-2026-11-26` under the user's continuation
and ADR-112. [Plan](architecture-info-plan.md). Discover the selected ARM
architecture, register/parent inventory, classification, sizes and endianness;
obtain its raw NOP, place it in a program and execute through owner/scoped APIs.
Characterize unconfigured queries, foreign/invalid IDs, altered parent metadata,
architecture switches and Thumb state before implementation. Reuse CPU metadata.
Impact: Context metadata and NOP callers, ARM CPU/value metadata, lifecycle and
scoped callbacks. At integration run affected gates, all retained native/Rust
corpora, shadows, workspace fmt/check/Clippy/tests/debug/release, measured map,
dependency audit and bridge-inclusive benchmark. Existing solver/LLVM, DOT,
lifecycle and release-target decisions remain.

"""
    path.write_text(text.replace("# Triton Rust port map\n\n", "# Triton Rust port map\n\n" + claim, 1), encoding="utf-8")
    with (ROOT / "rust/DECISIONS.md").open("a", encoding="utf-8") as stream:
        stream.write("""
## ADR-133: Deliver ARM architecture inspection and patch preparation

Status: implementation in progress (2026-11-26).

Context: Following ADR-132, Context still lacks the architecture metadata
facade and raw NOP factory needed for callers selecting ARM targets at runtime.

Decision: Deliver register inventories, parent resolution, classification,
endianness, sizes and raw NOP construction with owner/scoped callers as one
capability under ADR-112. Reuse the existing CPU/value/Instruction model;
record the pinned native implementation before changing Rust behavior.
[Plan](architecture-info-plan.md), [contracts](research/architecture-info-contracts.md).

Consequences: No new production dependency, original activation, tolerance,
known difference, solver/LLVM, DOT normalization or target is introduced.
""")
    print(f"Preserved {len(files)} artifacts; claimed ADR-133", flush=True)


if __name__ == "__main__":
    main()
