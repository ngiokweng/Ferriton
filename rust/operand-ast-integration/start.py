"""Archive the approved implementation boundary before bridge generation or core edits."""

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
    """Freeze existing files and claim only the user-approved operand AST unit."""
    path = HERE / "baseline.json"
    assert not path.exists(), "Do not replace the implementation baseline."
    previous = json.loads((ROOT / "rust/operand-ast-planning/baseline.json").read_text())
    names = set(previous["files"])
    names.update(subprocess.check_output(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard"],
        cwd=ROOT, text=True).splitlines())
    names = sorted(name for name in names if (ROOT / name).is_file()
                   and not name.startswith("rust/operand-ast-integration/"))
    for name in APPROVED:
        dest = HERE / "before" / name
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / name, dest)
    hashes = {name: sha256((ROOT / name).read_bytes()).hexdigest() for name in names}
    path.write_text(json.dumps({"approved": APPROVED, "files": hashes}, indent=2) + "\n",
                    encoding="utf-8", newline="\n")
    adapter = (ROOT / "rust/operand-ast-planning/adapter/operand_ast.py").read_text()
    adapter = adapter.replace(' / "native-build/Release/operand_ast_oracle.dll"',
                              ' / "operand-ast-planning/native-build/Release/operand_ast_oracle.dll"')
    (ROOT / "rust/reference/operand_ast.py").write_text(adapter, encoding="utf-8", newline="\n")
    with (ROOT / "rust/MAP.md").open("a", encoding="utf-8", newline="\n") as out:
        out.write("\n## Active operand AST implementation\n\n"
                  "Claim `codex-operand-ast-2026-11-23` (2026-11-23), ADR-057: "
                  "user approved the ADR-056 concrete unit. Record all 4,917 inputs before "
                  "production edits, then implement, diff, bench, shadow and gate.\n")
    with (ROOT / "rust/DECISIONS.md").open("a", encoding="utf-8", newline="\n") as out:
        out.write("\n## ADR-057: Implement decorated ARM operand AST construction\n\n"
                  "Status: accepted, implementation in progress (2026-11-23).\n\n"
                  "Context: The user explicitly approved implementation of ADR-056's "
                  "single concrete unit.\n\n"
                  "Decision: Follow [the approved plan](operand-ast-plan.md), retaining "
                  "the pinned native reference and every frozen recording. Extend existing "
                  "binding-free cores, add one characterization bridge, and stop after "
                  "the unit's complete implementation checkpoint.\n\n"
                  "Consequences: Source activation and subsequent units require their "
                  "own user instructions. All ADR-056 exclusions remain in effect.\n")
    print(f"Archived {len(hashes)} files and {len(APPROVED)} approved before-images.")


if __name__ == "__main__":
    main()
