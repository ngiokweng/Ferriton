"""Freeze the approved instruction-read implementation boundary before recording."""

from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
APPROVED = (
    "Cargo.toml", "Cargo.lock", "rust/MAP.md", "rust/HANDOFF.md",
    "rust/DECISIONS.md", "rust/GLOSSARY.md",
    "rust/ast-foundation-unit/src/port.rs", "rust/arm-context-core/src/lib.rs",
)


def main():
    """Archive prior work and claim only the explicitly approved single unit."""
    path = HERE / "baseline.json"
    assert not path.exists(), "Never replace the implementation baseline."
    previous = json.loads((ROOT / "rust/instruction-read-planning/baseline.json").read_text())
    names = set(previous["files"])
    names.update(subprocess.check_output(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard"],
        cwd=ROOT, text=True).splitlines())
    names = sorted(name for name in names if (ROOT / name).is_file()
                   and not name.startswith("rust/instruction-read-integration/"))
    for name in APPROVED:
        dest = HERE / "before" / name
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / name, dest)
    hashes = {name: sha256((ROOT / name).read_bytes()).hexdigest() for name in names}
    path.write_text(json.dumps({"approved": APPROVED, "files": hashes}, indent=2) + "\n",
                    encoding="utf-8", newline="\n")
    adapter = (ROOT / "rust/instruction-read-planning/candidate/instruction_read.py").read_text()
    adapter = adapter.replace(' / "native-build"', ' / "instruction-read-planning/native-build"')
    (ROOT / "rust/reference/instruction_read.py").write_text(adapter, encoding="utf-8", newline="\n")
    with (ROOT / "rust/MAP.md").open("a", encoding="utf-8", newline="\n") as out:
        out.write("\n## Active instruction-read implementation\n\n"
                  "Claim `codex-instruction-read-2026-11-23`, ADR-059: user explicitly approved "
                  "ADR-058's concrete plan. Record all frozen inputs before production edits, "
                  "then implement, diff, bench, shadow and gate this unit only.\n")
    with (ROOT / "rust/DECISIONS.md").open("a", encoding="utf-8", newline="\n") as out:
        out.write("\n## ADR-059: Implement instruction-aware ARM operand AST reads\n\n"
                  "Status: accepted, implementation in progress (2026-11-23).\n\n"
                  "Context: The user explicitly approved Rust implementation and gate validation "
                  "of [ADR-058's concrete plan](instruction-read-plan.md).\n\n"
                  "Decision: Extend the existing binding-free cores and add one characterization "
                  "bridge. Preserve the old-address memory projection, mutable operands, sequential "
                  "effect publication, node identity, partial failures and sticky callback suppression. "
                  "Preserve all frozen planning evidence and stop at this implementation checkpoint.\n\n"
                  "Consequences: All ADR-058 boundaries remain in effect; no source activation, "
                  "new production dependency or instruction execution is authorized by this unit.\n")
    print(f"Archived {len(hashes)} files and {len(APPROVED)} approved before-images.")


if __name__ == "__main__":
    main()
