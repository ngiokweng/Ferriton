"""Preserve entry artifacts and claim the complete Context lifecycle capability."""

import hashlib
import json
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/engine-lifecycle-integration"
APPROVED = ["Cargo.toml", "Cargo.lock", "rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/GLOSSARY.md", "rust/delivery-plan.md", "rust/PORT_MAP.md", "rust/arm-context-core/src/lib.rs", "rust/arm-context-core/src/architecture_info.rs", "rust/arm-context-core/src/concrete_state.rs"]


def main():
    """Save exact entry hashes, detach historical hardlinks, and publish the claim."""
    assert not (AUDIT / "baseline.json").exists()
    prior = json.loads((ROOT / "rust/architecture-info-integration/baseline.json").read_text())
    names = set(prior["files"]) | set(APPROVED)
    for folder in ("architecture-info-unit", "architecture-info-fixtures", "architecture-info-integration"):
        for path in (ROOT / "rust" / folder).rglob("*"):
            if path.is_file() and not any(p in ("before", "gated", "logs", "__pycache__", "target", ".rust-anything", "native-build", "shadow") for p in path.parts) and path.suffix not in (".dll", ".pyd", ".log"):
                names.add(path.relative_to(ROOT).as_posix())
    files = {n:hashlib.sha256((ROOT / n).read_bytes()).hexdigest() for n in sorted(names) if (ROOT / n).is_file()}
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
    claim = """## Current claim: Context engine lifecycle and reusable analysis sessions (ADR-134)

Claimed by `codex-engine-lifecycle-2026-11-26` under the user's continuation
and ADR-112. [Plan](engine-lifecycle-plan.md). Remove and reinitialize analysis
engines independently of the ARM CPU; retain physical state, modes, callbacks
and live graph handles; configure AST rendering; execute a second analysis.
Characterize the pinned original before implementation. Impact includes shared
CPU ownership, concrete access/transplant, metadata, disassembly and all engine
guards. Integration requires all retained corpora, affected gates, shadows,
workspace checks/builds, measured map, dependency audit and fixture benchmark.
Existing solver/LLVM, native-undefined alias and target boundaries remain.

"""
    path.write_text(text.replace("# Triton Rust port map\n\n", "# Triton Rust port map\n\n" + claim, 1), encoding="utf-8")
    with (ROOT / "rust/DECISIONS.md").open("a", encoding="utf-8") as stream:
        stream.write("""
## ADR-134: Deliver Context engine lifecycle and reusable analysis sessions

Status: implementation in progress (2026-11-26).

Context: The user's continuation requests the complete accepted ARM migration.
Context still cannot represent a valid CPU after removing its analysis engines.
Native clients can preserve physical state while beginning a new analysis.

Decision: Deliver explicit engine removal/reinitialization, retained CPU and
graphs, reset integration, AST presentation controls and owner/scoped executable
callers as one capability under ADR-112. Preserve native guard ordering and
partial physical writes. [Plan](engine-lifecycle-plan.md) and
[contracts](research/engine-lifecycle-contracts.md).

Consequences: No new production dependency, source activation, tolerance, known
difference, solver/LLVM, DOT policy or release target is introduced. Native null
IR dereferences and destruction of a suspended symbolic receiver remain outside
defined native behavior; existing Rust guarded failures remain safe.
""")
    print(f"Preserved {len(files)} artifacts; claimed ADR-134", flush=True)


if __name__ == "__main__":
    main()
