"""Record the capability claim and preserve its shared implementation entry bytes."""

import hashlib
import json
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/symbolic-assignment-integration"


def main():
    """Extend preservation before edits and publish the active claim and scope."""
    path = AUDIT / "baseline.json"
    baseline = json.loads(path.read_text())
    name = "rust/ast-foundation-unit/src/port.rs"
    target = AUDIT / "before" / name
    assert not target.exists()
    target.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(ROOT / name, target)
    baseline["approved"].append(name)
    baseline["files"][name] = hashlib.sha256((ROOT / name).read_bytes()).hexdigest()
    path.write_text(json.dumps(baseline, indent=2) + "\n")
    path = ROOT / "rust/MAP.md"
    text = path.read_text(encoding="utf-8-sig")
    text = text.replace("## Current checkpoint:", "## Previous checkpoint:", 1)
    claim = """## Current claim: Context manual symbolic state assignment (ADR-131)

Claimed by `codex-symbolic-assignment-2026-11-26`. Acceptance, dependency
closure, explicit limits and test-impact/milestone requirements are recorded
in [the capability plan](symbolic-assignment-plan.md). Inject input + 5 into
a parent register and memory, execute ARM load/add/store and obtain 84 for
input 37. Include owner/scoped callbacks, native failure order, live-root
replacement, array-mode transitions and memory symbolization inspection.

Native recordings precede implementation. Preserve every historical recording,
binding and receipt. Existing solver/LLVM, DOT, lifecycle and target boundaries
remain; no production dependency, tolerance or source activation is added.

"""
    path.write_text(text.replace("# Triton Rust port map\n\n", "# Triton Rust port map\n\n" + claim, 1), encoding="utf-8")
    with (ROOT / "rust/DECISIONS.md").open("a", encoding="utf-8") as stream:
        stream.write("""
## ADR-131: Deliver manual symbolic state assignment with ARM consumers

Status: implementation in progress (2026-11-26).

Context: The user requested continuing the complete Rust migration after
ADR-130. Context lacks the manual expression-assignment entry points even
though the lower-level engines can assign expressions. Callback-aware byte
publication, physical synchronization and native errors belong together.

Decision: Deliver owner/scoped register/memory assignment and memory
symbolization queries as one usable capability under ADR-112. Reuse the
existing engines; capture branch-selected array publication separately from
current callback-mutated modes. Record the native library before Rust edits.
[Plan](symbolic-assignment-plan.md) and [primary contracts](research/symbolic-assignment-contracts.md).

Consequences: Preserve exact observable behavior and all preceding evidence.
No new production dependency, tolerance, known difference, activation or
solver/LLVM/DOT/lifecycle/target policy is introduced.
""")
    inputs = []
    for arch in range(3):
        for mode in range(4):
            for seed in range(3):
                for action in range(6):
                    for hook in range(8):
                        for entry in range(2):
                            arg = dict(arch=arch, mode=mode, seed=seed, action=action, hook=hook, entry=entry)
                            inputs.append(dict(fn="scenario", args=[json.dumps(arg, separators=(",", ":"))]))
    path = ROOT / "rust/symbolic-assignment-fixtures/inputs.jsonl"
    inputs += [json.loads(line) for line in path.read_text().splitlines()][-4:]
    path.write_text("".join(json.dumps(row) + "\n" for row in inputs), encoding="utf-8")
    print(f"Claimed ADR-131 with {len(inputs)} native inputs")


if __name__ == "__main__":
    main()
