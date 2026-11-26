"""Preserve entry artifacts and claim the complete ARM IR-builder module."""

import hashlib
import json
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/ir-builder-integration"
APPROVED = ["Cargo.toml", "Cargo.lock", "rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/delivery-plan.md", "rust/PORT_MAP.md", "rust/arm-context-core/src/lib.rs", "rust/arm-context-core/src/execution.rs"]


def main():
    """Snapshot existing evidence before any production or claim edits."""
    assert not (AUDIT / "baseline.json").exists()
    prior = json.loads((ROOT / "rust/explicit-callback-integration/baseline.json").read_text())
    names = set(prior["files"]) | set(APPROVED) | {"rust/RULES.md"}
    for folder in ("explicit-callback-unit", "explicit-callback-fixtures", "explicit-callback-integration"):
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
        # Historical staging used hardlinks; isolate live edit targets first.
        path.unlink()
        path.write_bytes(raw)
    (AUDIT / "baseline.json").write_text(json.dumps(dict(files=files, approved=APPROVED), indent=2) + "\n")
    claim = """## Current module claim: ARM IR Builder (ADR-138)

Claimed by `codex-ir-builder-2026-11-26` under the user's continuation and
ADR-137. [Module inventory and plan](ir-builder-plan.md). Complete native
IrBuilder construction/ownership mapping, instruction/block build routes,
pre/post initialization, effect/operand collection and expression removal,
with owner/scoped Context and a borrowed builder facade. Existing ARM handler
implementations are retained within their recorded form limits.

Acceptance: custom symbolic register and memory effects compute input + 5,
then a normal ARM instruction consumes that result on AArch64, ARM and Thumb.
Cover both post modes, reentry, partial failure, stale effects/LEA and block
fault/branch ordering. Impact: shared execution preparation/postprocessing,
NOP and all ARM execution callers; IR, allocation, lifecycle, callback and
AST effect-retention corpora/tests. Integration requires all retained native/
Rust corpora, affected gates, four shadows, workspace checks/builds and a
bridge-inclusive benchmark. No per-function delivery checkpoints.

"""
    path = ROOT / "rust/MAP.md"
    text = path.read_text(encoding="utf-8-sig").replace("## Current checkpoint:", "## Previous checkpoint:", 1)
    path.write_text(text.replace("## Previous checkpoint: Explicit", claim + "## Previous checkpoint: Explicit", 1), encoding="utf-8")
    with (ROOT / "rust/DECISIONS.md").open("a", encoding="utf-8") as stream:
        stream.write("""
## ADR-138: Complete the ARM IR-builder module

Status: implementation in progress (2026-11-26).

Decision: Under the user's continuation and ADR-137, complete the native
IrBuilder module for the accepted ARM scope, reusing existing semantics
routes and cores. Deliver its full contract inventory, borrowed Rust builder,
owner/scoped pre/post APIs, shared preparation/cleanup and executable custom
semantics consumers together. [Plan](ir-builder-plan.md).

Preserve native behavior, callback order, state before failures and historical
evidence. Existing source instruction/form, alias, solver/LLVM and release
boundaries remain. No new production dependency or source activation.
""")
    print(f"Preserved {len(files)} files; claimed complete IR-builder module", flush=True)


if __name__ == "__main__":
    main()
