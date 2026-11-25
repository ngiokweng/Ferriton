"""Preserve the entry workspace before control-flow disassembly planning."""

from hashlib import sha256
import json
from pathlib import Path
import subprocess


def main():
    """Fingerprint existing files and archive the three allowed document changes."""
    here = Path(__file__).resolve().parent
    root = here.parents[1]
    target = here / "baseline.json"
    assert not target.exists(), "Never reseal the entry boundary."
    names = subprocess.check_output(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard", "-z"], cwd=root
    ).decode("utf-8").split("\0")
    excluded = ("rust/control-flow-disassembly-planning/", "rust/control-flow-disassembly-plan.md",
                "rust/research/control-flow-disassembly-contracts.md")
    files = {name: sha256((root / name).read_bytes()).hexdigest()
             for name in sorted(set(names)) if name and not name.startswith(excluded)}
    docs = ["rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md"]
    for name in docs:
        before = here / "before" / name
        before.parent.mkdir(parents=True, exist_ok=True)
        before.write_bytes((root / name).read_bytes())
    value = dict(files=files, docs=docs, initial_git_status=subprocess.check_output(
        ["git", "status", "--short"], cwd=root).decode("utf-8"))
    target.write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8", newline="\n")
    print(f"Entry boundary: {len(files)} files, {len(docs)} exact document before-images")


if __name__ == "__main__":
    main()
