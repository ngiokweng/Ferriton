"""Preserve the completed milestone before claiming sparse image management."""

import hashlib
import json
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/memory-image-integration"
APPROVED = ["Cargo.toml", "Cargo.lock", "rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/GLOSSARY.md", "rust/delivery-plan.md", "rust/PORT_MAP.md", "rust/arm-context-core/src/lib.rs"]


def main():
    """Snapshot entry bytes and claim one capability without changing older evidence."""
    assert not (AUDIT / "baseline.json").exists()
    prior = json.loads((ROOT / "rust/engine-lifecycle-integration/baseline.json").read_text())
    names = set(prior["files"]) | set(APPROVED)
    for folder in ("engine-lifecycle-unit", "engine-lifecycle-fixtures", "engine-lifecycle-integration"):
        for path in (ROOT / "rust" / folder).rglob("*"):
            if path.is_file() and not any(p in ("before", "gated", "logs", "__pycache__", "target", ".rust-anything", "native-build", "shadow") for p in path.parts) and path.suffix not in (".dll", ".pyd", ".log"):
                names.add(path.relative_to(ROOT).as_posix())
    files = {n: hashlib.sha256((ROOT / n).read_bytes()).hexdigest() for n in sorted(names) if (ROOT / n).is_file()}
    for name in APPROVED:
        path, target = ROOT / name, AUDIT / "before" / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(path, target)
        # Historical staging trees may share hardlinks with live files.
        raw = path.read_bytes()
        assert path.resolve().is_relative_to(ROOT.resolve())
        path.unlink()
        path.write_bytes(raw)
    (AUDIT / "baseline.json").write_text(json.dumps(dict(files=files, approved=APPROVED), indent=2) + "\n")
    path = ROOT / "rust/MAP.md"
    text = path.read_text(encoding="utf-8-sig").replace("## Current checkpoint:", "## Previous checkpoint:", 1)
    claim = """## Current claim: Sparse memory images and range invalidation (ADR-135)

Claimed by `codex-memory-image-2026-11-26` under the user's continuation
and ADR-112. [Plan](memory-image-plan.md). Complete address/length queries and
physical invalidation beyond MemoryAccess's 64-byte limit, with owner/scoped
callers. Load, inspect, execute, invalidate and reload ARM program images.
Characterize zero lengths, holes, wrapping addresses, defined zero bytes,
symbolic/taint/exclusive retention, callbacks and detached CPUs first.
Impact: shared physical memory operations, disassembly and ARM execution.
Integration requires all retained corpora, affected gates, shadows, workspace
checks/builds, measured map, dependency audit and bridge-inclusive benchmark.

"""
    path.write_text(text.replace("# Triton Rust port map\n\n", "# Triton Rust port map\n\n" + claim, 1), encoding="utf-8")
    with (ROOT / "rust/DECISIONS.md").open("a", encoding="utf-8") as stream:
        stream.write("""
## ADR-135: Deliver sparse memory images and range invalidation

Status: implementation in progress (2026-11-26).

Context: Context has physical area reads/writes and sparse-memory inspection,
but its public definedness and clear methods require a bounded MemoryAccess.
Native image loaders can query and invalidate arbitrary address/length ranges.

Decision: Add the missing range overloads to owner/scoped Context and exercise
loading, disassembly, execution, invalidation and reloading together under
ADR-112. Preserve native guards, wrapping arithmetic and physical-only clears.
[Plan](memory-image-plan.md), [contracts](research/memory-image-contracts.md).

Consequences: Existing memory APIs remain compatible. No production dependency,
tolerance, known difference, source activation, solver/LLVM or target changes.
""")
    print(f"Preserved {len(files)} artifacts; claimed ADR-135", flush=True)


if __name__ == "__main__":
    main()
