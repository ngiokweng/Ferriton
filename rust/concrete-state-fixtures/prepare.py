"""Preserve entry bytes and claim concrete-state transplant before implementation."""

import hashlib
import json
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/concrete-state-integration"
APPROVED = ["Cargo.toml", "Cargo.lock", "rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/GLOSSARY.md", "rust/delivery-plan.md", "rust/arm-context-core/src/lib.rs", "rust/arm-context-core/src/cpu.rs", "rust/arm-context-core/src/simplification.rs", "rust/aarch64-unit/src/port.rs", "rust/arm32-unit/src/port.rs"]


def main():
    """Save immutable before-images, detach source hardlinks and publish one capability claim."""
    assert not (AUDIT / "baseline.json").exists()
    prior = json.loads((ROOT / "rust/symbolic-assignment-integration/baseline.json").read_text())
    names = set(prior["files"]) | set(APPROVED)
    for folder in ("symbolic-assignment-unit", "symbolic-assignment-fixtures", "symbolic-assignment-integration"):
        for path in (ROOT / "rust" / folder).rglob("*"):
            if path.is_file() and not any(part in ("before", "gated", "cache-before", "shadow-generated", "logs", "__pycache__", "target", ".rust-anything", "native-build") for part in path.parts) and path.suffix not in (".dll", ".pyd", ".log"):
                names.add(path.relative_to(ROOT).as_posix())
    files = {name:hashlib.sha256((ROOT / name).read_bytes()).hexdigest() for name in sorted(names) if (ROOT / name).is_file()}
    for name in APPROVED:
        path = ROOT / name
        target = AUDIT / "before" / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(path, target)
        # Prior map staging hardlinked some sources. Only replace the checked workspace file.
        assert path.resolve().is_relative_to(ROOT.resolve())
        raw = path.read_bytes()
        path.unlink()
        path.write_bytes(raw)
    (AUDIT / "baseline.json").write_text(json.dumps(dict(files=files, approved=APPROVED), indent=2) + "\n")
    path = ROOT / "rust/MAP.md"
    text = path.read_text(encoding="utf-8-sig").replace("## Current checkpoint:", "## Previous checkpoint:", 1)
    claim = """## Current claim: Concrete-state transplant and ARM callers (ADR-132)

Claimed by `codex-concrete-state-2026-11-26` under the user's continuation
and ADR-112. [Plan](concrete-state-plan.md). Copy donor physical registers,
sparse memory and exclusive tags, clear destination symbolic bindings,
retain destination analysis state and decoder mode, then execute ARM
load/add/store: donor input 37 plus memory 5 yields 42.
Include owner/scoped entry, donor callback identity, failures, repeated and
chained copies, Thumb/IT state, independence and architecture errors.
Native recordings precede implementation; preserve historical evidence.
Existing solver/LLVM, DOT, lifecycle and target boundaries remain.

"""
    path.write_text(text.replace("# Triton Rust port map\n\n", "# Triton Rust port map\n\n" + claim, 1), encoding="utf-8")
    with (ROOT / "rust/DECISIONS.md").open("a", encoding="utf-8") as stream:
        stream.write("""
## ADR-132: Deliver concrete-state transplant with ARM consumers

Status: implementation in progress (2026-11-26).

Context: The user requested continuing the complete Rust migration after
ADR-131. Native Context concrete-state assignment is still missing; CPU
snapshotting alone loses destination decoder state and callback provenance.

Decision: Deliver one capability under ADR-112, reusing the existing CPU,
symbolic and callback engines. Copy physical state and exclusive tags,
concretize destination memory/register owners, retain analysis state and
route concrete callbacks to their captured native owner. Use retained Rc
ownership for the donor; conflicting Rust borrows return an ownership error.
Characterize before implementation and test real ARM consumers.
[Plan](concrete-state-plan.md), [contracts](research/concrete-state-transplant-contracts.md).

Consequences: No production dependency, tolerance, known difference, source
activation, solver/LLVM, DOT, new target or changed lifecycle policy.
""")
    inputs = [dict(fn="scenario", args=[json.dumps(dict(arch=arch, mode=mode, seed=seed, hook=hook, action=action, entry=entry), separators=(",", ":"))])
              for arch in range(3) for mode in range(3) for seed in range(3) for hook in range(5) for action in range(4) for entry in range(2)]
    for arch in range(3, 6): inputs.append(dict(fn="scenario", args=[json.dumps(dict(arch=arch, mode=0, seed=0, hook=0, action=0, entry=0))]))
    for text in ('{}', '{"arch":0.0,"mode":0,"seed":0,"hook":0,"action":0,"entry":0}', '{"arch":-0,"mode":0,"seed":0,"hook":0,"action":0,"entry":0}', '{"arch":1,"arch":0,"mode":0,"seed":0,"hook":0,"action":0,"entry":0}'):
        inputs.append(dict(fn="scenario", args=[text]))
    path = ROOT / "rust/concrete-state-fixtures/inputs.jsonl"
    path.write_text("".join(json.dumps(row) + "\n" for row in inputs), encoding="utf-8")
    print(f"Preserved {len(files)} entry artifacts; claimed ADR-132; {len(inputs)} requests")


if __name__ == "__main__":
    main()
