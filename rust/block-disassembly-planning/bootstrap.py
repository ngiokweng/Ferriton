"""Capture the entry workspace before this native-only planning checkpoint."""

from hashlib import sha256
import json
from pathlib import Path
import subprocess


def main():
    """Archive allowed document before-images and fingerprint all existing files."""
    here = Path(__file__).resolve().parent
    root = here.parents[1]
    target = here / "baseline.json"
    assert not target.exists(), "The entry boundary must never be resealed."
    paths = subprocess.check_output(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard", "-z"], cwd=root
    ).decode("utf-8").split("\0")
    excluded = ("rust/block-disassembly-planning/", "rust/block-disassembly-plan.md",
                "rust/research/block-disassembly-contracts.md")
    files = {name: sha256((root / name).read_bytes()).hexdigest()
             for name in sorted(set(paths)) if name and not name.startswith(excluded)}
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
